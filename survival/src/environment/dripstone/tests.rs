use super::*;
use crate::{
    crafting::CraftGrid,
    life::{Explorer, Life},
    mining::harvest_state,
    placement,
};
use rustcraft_voxel::player::Player;

const P: Cell = [15, 100, -16];
const FEET: Point = [15.5, 101., -15.5];

fn save(w: &World) -> World {
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    World::from_bytes(&bytes).unwrap()
}

fn round_trip(env: &Environment) -> Environment {
    serde_json::from_slice(&serde_json::to_vec(env).unwrap()).unwrap()
}

#[test]
fn dripstone_registry_drops_crafting_and_saved_states() {
    let mut w = World::new(91);
    let blocks: Vec<_> = Block::ALL
        .iter()
        .copied()
        .filter(|b| matches!(b.launch_id(), 4251 | 4252))
        .collect();
    assert_eq!(blocks.len(), 21);
    for (i, &b) in blocks.iter().enumerate() {
        let stack = Stack::one(b.launch_id());
        assert!(stack.valid());
        assert!(!Stack { meta: 1, ..stack }.valid());
        assert_eq!(placement::pick(b), Some(stack));
        assert_eq!(
            placement::block(stack),
            Block::from_launch_id(b.launch_id())
        );
        let hand = harvest_state(b, 0, false, true).unwrap();
        let wood = harvest_state(b, 270, false, true).unwrap();
        assert_eq!((wood.ticks, wood.drop), (23, Some(stack)));
        if let Some((down, n)) = b.pointed_dripstone() {
            assert_eq!((hand.ticks, hand.drop), (45, Some(stack)));
            assert!(b.can_waterlog());
            assert_eq!(
                b.with_waterlogged(!b.is_waterlogged()),
                Block::dripstone(down, n, !b.is_waterlogged())
            );
            assert_eq!(
                b.with_waterlogged(false)
                    .with_waterlogged(b.is_waterlogged()),
                b
            );
        } else {
            assert_eq!((hand.ticks, hand.drop), (150, None));
            assert_eq!(b.mining_state(), DripstoneBlock);
        }
        w.set(15 + i as i32, 100, -16, b);
    }
    let mut restored = save(&w);
    for (i, &b) in blocks.iter().enumerate() {
        assert_eq!(restored.get(15 + i as i32, 100, -16), b);
    }
    let mut grid = CraftGrid::default();
    for i in [0, 1, 3, 4] {
        grid.slots[i] = Some(Stack::one(4252));
    }
    assert_eq!(grid.result(false), Some(Stack::one(4251)));
    grid.slots[0] = None;
    assert_eq!(grid.result(false), None);
}

fn pool() -> World {
    let mut w = World::new(91);
    for y in 101..=127 {
        w.set(15, y, -16, Air);
    }
    w.set(15, 100, -16, Stone);
    w.set(15, 101, -16, Water);
    w
}

#[test]
fn spike_placement_joining_support_and_flooded_drops() {
    let mut w = pool();
    let mut env = Environment::default();
    let low = [15, 101, -16];
    let high = [15, 102, -16];
    let roof = [15, 103, -16];
    let place = |w: &mut World, hit, at| {
        placement::prepare(w, PointedDripstone, (hit, at), [0.; 3], [0.; 3])
    };
    assert!(place(&mut w, roof, high).is_none());
    w.set(15, 103, -16, Stone);
    assert_eq!(
        place(&mut w, P, low),
        Some((WetPointedDripstone, [0, -1, 0]))
    );
    assert_eq!(
        place(&mut w, roof, high),
        Some((HangingPointedDripstone, [0, 1, 0]))
    );
    env.set(&mut w, 0, low, WetPointedDripstone);
    env.set(&mut w, 0, high, HangingPointedDripstone);
    // A pair placed while sneaking remains separated on neighbor updates.
    env.update(&mut w, 1, low, Default::default());
    assert_eq!(get(&mut w, low), WetPointedDripstone);
    env.join_spikes(&mut w, 2, high, HangingPointedDripstone);
    assert_eq!(get(&mut w, high), HangingPointedDripstoneMerge);
    assert_eq!(get(&mut w, low), WetPointedDripstoneMerge);
    env.set(&mut w, 3, P, Air);
    env.update(&mut w, 4, low, Default::default());
    assert_eq!(get(&mut w, low), Water);
    assert_eq!(env.detached, vec![(low, Stack::one(4252))]);
    env.update(&mut w, 5, high, Default::default());
    assert_eq!(get(&mut w, high), HangingPointedDripstone);
    assert!(env.falling.is_empty());
}

#[test]
fn unsupported_hanging_stack_falls_once_and_hits_only_on_landing() {
    let mut w = pool();
    let mut env = Environment::default();
    w.set(15, 101, -16, Air);
    w.set(15, 110, -16, WetHangingPointedDripstoneFrustum);
    w.set(15, 109, -16, HangingPointedDripstone);
    let upper = [15, 110, -16];
    env.update(&mut w, 1, upper, Default::default());
    assert_eq!(get(&mut w, upper), Water);
    assert_eq!(w.get(15, 109, -16), Air);
    assert_eq!(env.falling.len(), 2);
    for t in 2..8 {
        env.tick_gravity(&mut w, t, &[FEET]);
    }
    assert!(env.detached.is_empty());
    assert!(env.spike_impacts.is_empty());
    let mut env = round_trip(&env);
    for t in 8..60 {
        env.tick_gravity(&mut w, t, &[FEET]);
    }
    assert_eq!(env.detached, vec![([15, 101, -16], Stack::one(4252)); 2]);
    assert!(env.falling.is_empty());
    assert_eq!(env.spike_damage(FEET, 0.3, 1.8), Some(40));
    assert_eq!(env.spike_damage([16.5, 101., -15.5], 0.3, 1.8), None);
    let mut life = Life::default();
    life.environment = env;
    let mut a = Explorer::default();
    a.vitals.health = 1;
    life.tick_actor(&mut w, &mut a, FEET, false);
    assert_eq!(a.vitals.health, 0);
    assert_eq!(a.vitals.death_message(), "Skewered by a falling stalactite");
    life.environment.tick(&mut w, 60, &[FEET]);
    assert!(life.environment.spike_impacts.is_empty());
}

#[test]
fn survival_spike_placement_consumes_one_and_sneaking_prevents_join() {
    use crate::life::{Aim, Command};
    for sneak in [false, true] {
        let mut w = pool();
        let mut life = Life::default();
        let mut a = Explorer::default();
        let mut player = Player::new(91);
        player.relocate([15.5, 101., -13.5]);
        player.sneaking = sneak;
        w.set(15, 101, -16, PointedDripstone);
        w.set(15, 103, -16, Stone);
        let high = [15, 102, -16];
        a.pack.items.belt[0] = Some(Stack::one(4252));
        let aim = Aim {
            feet: player.feet,
            direction: [0., 0.35, -0.95],
            slot: 0,
            hit: Some(([15, 103, -16], high)),
            can_place: true,
        };
        let out = life.act_from(
            &mut w,
            &mut a,
            aim,
            false,
            Some(Command::Use),
            Some(&player),
        );
        assert_eq!(out.changed, Some(high));
        assert_eq!(a.pack.items.belt[0], None);
        life.environment.tick(&mut w, 1, &[player.feet]);
        assert_eq!(
            get(&mut w, high),
            Block::dripstone(true, u8::from(!sneak), false)
        );
        assert_eq!(
            w.get(15, 101, -16),
            Block::dripstone(false, u8::from(!sneak), false)
        );
    }
}

#[test]
fn every_spike_profile_matches_collision_and_mirrors_around_its_anchor() {
    use rustcraft_voxel::shape;
    for wet in [true, false] {
        for n in 0..5 {
            let up = Block::dripstone(false, n, wet);
            let down = Block::dripstone(true, n, wet);
            let floor = shape::at(up, [Air; 4], true);
            let ceiling = shape::at(down, [Air; 4], true);
            assert_eq!(floor.parts().len(), 2);
            assert_eq!(ceiling.parts().len(), 2);
            assert_eq!(floor.parts(), shape::at(up, [Air; 4], false).parts());
            assert_eq!(ceiling.parts(), shape::at(down, [Air; 4], false).parts());
            assert_eq!(floor.parts()[0].min[1], 0);
            assert_eq!(floor.parts()[1].max[1], if n == 0 { 11 } else { 16 });
            assert_eq!(floor.parts()[0].min[0], [5, 5, 4, 3, 2][n as usize]);
            for (a, b) in floor.parts().iter().zip(ceiling.parts()) {
                assert_eq!(a.min[1], 16 - b.max[1]);
                assert_eq!(a.max[1], 16 - b.min[1]);
            }
        }
    }
}

const TIP: Cell = [15, 110, -16];

fn build(w: &mut World, length: i32, feed: Block) -> Cell {
    for i in 0..length {
        w.set(
            15,
            110 + i,
            -16,
            Block::dripstone(true, if i == 0 { 0 } else { 2 }, false),
        );
    }
    w.set(15, 110 + length, -16, Stone);
    w.set(15, 111 + length, -16, feed);
    [15, 109 + length, -16]
}

fn roll_tick(w: &World, root: Cell, roll: u8) -> u64 {
    (1..100_000)
        .find(|&t| plants::roll(w.seed(), t, root) as u8 == roll)
        .unwrap()
}

#[test]
fn a_single_tip_fills_in_steps_and_removal_cancels_a_pending_drop() {
    let basin = [15, 108, -16];
    for feed in [Water, Lava] {
        let mut w = pool();
        let tip = build(&mut w, 1, feed);
        for [x, _, z] in SIDES {
            w.set(15 + x, 112, -16 + z, Stone);
        }
        w.set(15, 108, -16, Cauldron);
        let mut env = Environment::default();
        // Use a winning draw for both liquids. The distance from the tip
        // to the cauldron is two blocks, with exactly one air cell between.
        let mut tick = 0;
        let levels: &[_] = if feed == Lava {
            &[LavaCauldron]
        } else {
            &[CauldronOne, CauldronTwo, CauldronFull]
        };
        // The last trial starts empty again and loses its tip in flight.
        for level in levels.iter().copied().chain([Cauldron]) {
            if level == Cauldron {
                w.set(15, 108, -16, Cauldron);
            }
            let before = get(&mut w, basin);
            tick = (tick + 1..tick + 10_000)
                .find(|&t| (plants::roll(w.seed(), t, tip) as u8) < 15)
                .unwrap();
            env.plant_tick(&mut w, tick, 0, tip);
            assert!(!env.drip_queue(feed).is_empty());
            if level == Cauldron {
                assert!(env.set(&mut w, tick + 1, tip, Air));
            }
            env.tick_drips(&mut w, tick + 51, &[FEET]);
            assert_eq!(get(&mut w, basin), before);
            tick += 52;
            env.tick_drips(&mut w, tick, &[FEET]);
            assert_eq!(get(&mut w, basin), level);
            assert!(env.drip_queue(feed).is_empty());
            assert_eq!(w.get(15, 112, -16), feed);
        }
    }
}

#[test]
fn liquid_chances_boundaries_recheck_and_reload() {
    for (feed, vessel, roll, expected) in [
        (Water, Cauldron, 44, CauldronOne),
        (Water, CauldronOne, 44, CauldronTwo),
        (Water, CauldronTwo, 44, CauldronFull),
        (Water, CauldronFull, 44, CauldronFull),
        (Water, Cauldron, 45, Cauldron),
        (Water, PowderCauldronOne, 0, PowderCauldronOne),
        (Water, LavaCauldron, 0, LavaCauldron),
        (Lava, Cauldron, 14, LavaCauldron),
        (Lava, Cauldron, 15, Cauldron),
        (Lava, CauldronTwo, 0, CauldronTwo),
        (Lava, PowderCauldronFull, 0, PowderCauldronFull),
        (FlowingWater, Cauldron, 0, Cauldron),
        (FlowingLava, Cauldron, 0, Cauldron),
        (WetPointedDripstone, Cauldron, 0, CauldronOne),
    ] {
        let mut w = pool();
        let top = build(&mut w, 10, feed);
        w.set(15, 100, -16, vessel);
        w.set(15, 101, -16, Air);
        w.set(15, 114, -16, WetHangingPointedDripstoneMiddle);
        let t = roll_tick(&w, top, roll);
        let mut env = Environment::default();
        env.plant_tick(&mut w, t, 0, top);
        assert_eq!(
            !env.water_drips.is_empty() || !env.lava_drips.is_empty(),
            vessel != expected,
            "{feed:?} {vessel:?} {roll}"
        );
        let mut env = round_trip(&env);
        let mut w = save(&w);
        env.tick_drips(&mut w, t + 59, &[FEET]);
        assert_eq!(get(&mut w, P), vessel);
        env.tick_drips(&mut w, t + 60, &[FEET]);
        assert_eq!(get(&mut w, P), expected, "{feed:?} {vessel:?} {roll}");
        assert_eq!(w.get(15, 121, -16), feed);
        assert!(env.water_drips.is_empty() && env.lava_drips.is_empty());
    }
}

#[test]
fn only_open_dry_short_columns_and_an_unobstructed_path_drip() {
    let mut w = pool();
    w.set(15, 100, -16, Cauldron);
    w.set(15, 101, -16, Air);
    for (length, obstacle, expected) in [
        (11, Air, false),
        (10, Water, false),
        (10, Lava, false),
        (1, OpenTrapdoor, true),
        (2, Ladder, true),
        (9, Torch, true),
        (4, Trapdoor, false),
        (8, Glass, false),
    ] {
        let mut env = Environment::default();
        let top = build(&mut w, length, Water);
        w.set(15, 104, -16, obstacle);
        let t = roll_tick(&w, top, 0);
        env.plant_tick(&mut w, t, 0, top);
        assert_eq!(
            !env.water_drips.is_empty(),
            expected,
            "{length} {obstacle:?}"
        );
    }
    let top = build(&mut w, 2, Water);
    w.set(15, 104, -16, Air);
    let t = roll_tick(&w, top, 0);
    for tip in [
        WetHangingPointedDripstone,
        HangingPointedDripstoneMerge,
        PointedDripstone,
    ] {
        let mut env = Environment::default();
        w.set(15, 110, -16, tip);
        env.plant_tick(&mut w, t, 0, top);
        assert!(env.water_drips.is_empty());
    }
    w.set(15, 110, -16, HangingPointedDripstone);
    for (y, block) in [
        (113, Lava),
        (112, Air),
        (110, Air),
        (104, Stone),
        (100, PowderCauldronTwo),
    ] {
        let mut env = Environment::default();
        let old = w.get(15, y, -16);
        env.plant_tick(&mut w, t, 0, top);
        assert!(!env.water_drips.is_empty());
        env.set(&mut w, t + 1, [15, y, -16], block);
        env.tick_drips(&mut w, t + 60, &[FEET]);
        assert_eq!(get(&mut w, P), if y == 100 { block } else { Cauldron });
        w.set(15, y, -16, old);
    }
    w.set(15, 100, -16, Air);
    w.set(15, 99, -16, Cauldron);
    let mut env = Environment::default();
    env.plant_tick(&mut w, t, 0, top);
    assert!(env.water_drips.is_empty());
}

#[test]
fn growth_requires_water_rock_and_free_tips_and_stops_at_eight() {
    let mut w = pool();
    let mut env = Environment::default();
    let top = build(&mut w, 7, Water);
    env.grow_dripstone(&mut w, 1, TIP, false);
    assert_eq!(w.get(15, 109, -16), Air);
    w.set(15, 117, -16, DripstoneBlock);
    for feed in [Lava, Air, FlowingWater] {
        w.set(15, 118, -16, feed);
        env.grow_dripstone(&mut w, 1, TIP, false);
        assert_eq!(w.get(15, 109, -16), Air);
    }
    w.set(15, 118, -16, Water);
    w.set(15, 101, -16, Air);
    w.set(15, 100, -16, Air);
    env.grow_dripstone(&mut w, 2, TIP, true);
    assert_eq!(w.get(15, 109, -16), Air);
    assert_eq!(w.get(15, 101, -16), Air);
    w.set(15, 100, -16, Stone);
    env.grow_dripstone(&mut w, 3, TIP, true);
    assert_eq!(w.get(15, 101, -16), PointedDripstone);
    w.set(15, 101, -16, WetPointedDripstone);
    env.grow_dripstone(&mut w, 4, TIP, true);
    assert_eq!(w.get(15, 102, -16), Air);
    w.set(15, 110, -16, WetHangingPointedDripstone);
    env.grow_dripstone(&mut w, 5, TIP, false);
    assert_eq!(w.get(15, 109, -16), Air);
    w.set(15, 110, -16, HangingPointedDripstone);
    let t = (1..10_000)
        .find(|&t| {
            let r = plants::roll(w.seed(), t, TIP);
            (r >> 8) % 5625 < 64 && r >> 63 == 0
        })
        .unwrap();
    env.plant_tick(&mut w, t, 0, TIP);
    assert_eq!(w.get(15, 109, -16), HangingPointedDripstone);
    env.grow_dripstone(&mut w, t + 1, [15, 109, -16], false);
    assert_eq!(w.get(15, 108, -16), Air);
    for y in 110..=top[1] {
        env.update(&mut w, t + 2, [15, y, -16], Default::default());
    }
    assert_eq!(get(&mut w, TIP), HangingPointedDripstoneFrustum);
    assert_eq!(w.get(15, 111, -16), HangingPointedDripstoneMiddle);
    assert_eq!(get(&mut w, top), HangingPointedDripstoneBase);
}

#[test]
fn mud_converts_without_a_cauldron_except_in_the_nether() {
    for g in [Generator::Tall, Generator::TallNether] {
        let mut w = World::with_generator(91, g);
        w.set(15, 109, -16, Air);
        let top = build(&mut w, 3, Mud);
        let t = roll_tick(&w, top, 44);
        let mut env = Environment::default();
        env.plant_tick(&mut w, t, 0, top);
        assert_eq!(w.get(15, 114, -16), if g.is_nether() { Mud } else { Clay });
        assert!(env.water_drips.is_empty());
    }
}

#[test]
fn lava_is_contained_lit_and_only_burns_below_the_rim() {
    use crate::alchemy::{Dose, Effect};
    use rustcraft_voxel::{player::contact, shape};
    let mut w = pool();
    let mut life = Life::default();
    assert_eq!(Block::from_launch_id(118), Some(Cauldron));
    assert_eq!(LavaCauldron.launch_id(), 118);
    assert_eq!(LavaCauldron.emission(), 15);
    assert!(!LavaCauldron.is_fluid());
    assert_eq!(placement::pick(LavaCauldron), Some(Stack::one(380)));
    assert_eq!(placement::block(Stack::one(380)), Some(Cauldron));
    assert_eq!(
        harvest_state(LavaCauldron, 0, false, true).unwrap().drop,
        None
    );
    assert_eq!(
        harvest_state(LavaCauldron, 270, false, true).unwrap().drop,
        Some(Stack::one(380))
    );
    assert_eq!(
        shape::cauldron_contents(LavaCauldron),
        shape::cauldron_contents(CauldronFull)
    );
    assert_eq!(shape::cauldron_water(LavaCauldron), None);
    assert_eq!(LavaCauldron.cauldron_fill(), Some(3));
    for level in 0..=3 {
        for basin in [Block::cauldron(level), Block::powder_cauldron(level)] {
            assert_eq!(basin.cauldron_fill(), Some(level));
            assert_eq!(
                shape::cauldron_contents(basin).map(|bounds| bounds.max[1]),
                (level > 0).then_some(5 + 3 * level)
            );
        }
    }
    life.environment
        .set(&mut w, 0, [15, 101, -16], LavaCauldron);
    life.environment.set(&mut w, 0, [16, 101, -16], Water);
    let mut w = save(&w);
    let inside = [15.5, 101.3125, -15.5];
    assert!(!contact(&mut w, [15.5, 101.875, -15.5]).lava);
    assert!(!contact(&mut w, [15.2, 101.3125, -15.5]).lava);
    assert!(contact(&mut w, inside).lava);
    for resistant in [false, true] {
        let mut a = Explorer::default();
        if resistant {
            a.gear.effects.push(Dose {
                effect: Effect::FireResistance,
                ticks: 200,
                amplifier: 0,
                splash: false,
            });
        }
        life.tick_actor(&mut w, &mut a, inside, false);
        assert_eq!(a.vitals.health, if resistant { 20 } else { 16 });
        assert_eq!(a.vitals.fire_ticks, if resistant { 0 } else { 300 });
    }
    for t in 1..32 {
        life.environment.tick(&mut w, t, &[FEET]);
    }
    assert_eq!(w.get(15, 101, -16), LavaCauldron);
    assert_eq!(w.get(16, 101, -16), Water);
}

#[test]
fn impacts_use_run_length_distance_armor_and_reject_bad_saves() {
    for (length, distance, hp) in [(1, 1, 0), (1, 4, 18), (7, 4, 21), (8, 10, 40)] {
        let mut env = Environment::default();
        let mut w = pool();
        w.set(15, 101, -16, Air);
        env.falling_spike([15, 101 + distance, -16], 4252, length);
        let mut saved = serde_json::to_value(&env).unwrap();
        saved["falling"][0]["spike_length"] = 0.into();
        assert!(serde_json::from_value::<Environment>(saved).is_err());
        let mut env = round_trip(&env);
        for t in 1..=40 {
            env.tick_gravity(&mut w, t, &[FEET]);
        }
        assert_eq!(env.spike_damage(FEET, 0.3, 1.8).unwrap_or(0), hp);
        if hp == 18 {
            let mut life = Life::default();
            life.environment = env;
            let mut actor = Explorer::default();
            actor.gear.armor[0] = Some(Stack::one(298));
            actor.gear.armor[1] = Some(Stack::one(299));
            life.tick_actor(&mut w, &mut actor, FEET, false);
            assert!(actor.vitals.health > 7);
            assert_eq!(actor.gear.armor[0].unwrap().meta, 6);
            assert_eq!(actor.gear.armor[1].unwrap().meta, 3);
        }
    }
}

#[test]
fn upward_tip_doubles_fall_distance_even_on_a_short_jump() {
    let mut w = pool();
    let mut life = Life::default();
    for (b, distance, hp) in [
        (PointedDripstone, 1.25, 1),
        (PointedDripstone, 4., 7),
        (Stone, 4., 1),
    ] {
        w.set(15, 101, -16, b);
        let mut a = Explorer::default();
        let y = if b == Stone { 102. } else { 101.6875 };
        life.tick_actor(&mut w, &mut a, [15.5, y + distance, -15.5], false);
        life.tick_actor(&mut w, &mut a, [15.5, y, -15.5], false);
        assert_eq!(a.vitals.health, 20 - hp);
    }
}

#[test]
fn a_sampled_hanging_tip_refills_after_a_distant_player_returns() {
    let mut w = pool();
    let mut env = Environment::default();
    let tip = build(&mut w, 1, Water);
    w.set(15, 100, -16, Cauldron);
    w.set(15, 101, -16, Air);
    // Section [0, 6, -1] contains the tip at (15, 14, 0). Exercise
    // the section index and actual random-tick dispatcher after reload.
    let mut w = save(&w);
    assert_eq!(get(&mut w, tip), HangingPointedDripstone);
    let t = (1..1_000_000)
        .find(|&t| {
            let bits = plants::roll(w.seed(), t, [0, 6, -1]);
            (0..3).any(|i| (bits >> (12 * i)) & 4095 == 0xe0f)
                && (plants::roll(w.seed(), t, tip) as u8) < 45
        })
        .unwrap();
    env.tick_plants(&mut w, t, 0, &[FEET]);
    assert!(!env.water_drips.is_empty());
    env.tick(&mut w, t + 60, &[[400., 101., 400.]]);
    assert_eq!(get(&mut w, P), Cauldron);
    let mut env = round_trip(&env);
    env.tick(&mut w, t + 160, &[FEET]);
    assert_eq!(get(&mut w, P), CauldronOne);
    assert!(env.water_drips.is_empty());
}
