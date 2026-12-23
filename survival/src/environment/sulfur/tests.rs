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
fn sulfur_registry_drops_crafting_and_saved_states() {
    let mut w = World::new(91);
    let blocks: Vec<_> = Block::ALL
        .iter()
        .copied()
        .filter(|b| matches!(b.launch_id(), 4248 | 4249))
        .collect();
    assert_eq!(blocks.len(), 25);
    for (i, &b) in blocks.iter().enumerate() {
        let stack = Stack::one(b.launch_id());
        assert!(stack.valid());
        assert_eq!(placement::pick(b), Some(stack));
        assert_eq!(
            placement::block(stack),
            Block::from_launch_id(b.launch_id())
        );
        let hand = harvest_state(b, 0, false, true).unwrap();
        let wood = harvest_state(b, 270, false, true).unwrap();
        assert_eq!((wood.ticks, wood.drop), (23, Some(stack)));
        if let Some((down, n)) = b.sulfur_spike() {
            assert_eq!((hand.ticks, hand.drop), (45, Some(stack)));
            assert!(b.can_waterlog());
            assert_eq!(
                b.with_waterlogged(!b.is_waterlogged()),
                Block::spike(down, n, !b.is_waterlogged())
            );
            assert_eq!(
                b.with_waterlogged(false)
                    .with_waterlogged(b.is_waterlogged()),
                b
            );
        } else {
            assert_eq!((hand.ticks, hand.drop), (150, None));
            assert_eq!(b.mining_state(), PotentSulfur);
        }
        w.set(15 + i as i32, 100, -16, b);
    }
    let mut restored = save(&w);
    for (i, &b) in blocks.iter().enumerate() {
        assert_eq!(restored.get(15 + i as i32, 100, -16), b);
    }
    let mut grid = CraftGrid::default();
    for i in [0, 1, 3, 4] {
        grid.slots[i] = Some(Stack::one(4249));
    }
    assert_eq!(grid.result(false), Some(Stack::one(4135)));
    grid.slots.fill(Some(Stack::one(4135)));
    assert_eq!(grid.result(true), Some(Stack::one(4248)));
    assert_eq!(grid.result(false), None);
    grid.slots = [None; 9];
    grid.slots[0] = Some(Stack::one(4248));
    assert_eq!(grid.result(true), None);
}

fn pool() -> World {
    let mut w = World::new(91);
    for x in 15..=19 {
        w.set(x, 100, -16, Stone);
        w.set(x, 101, -16, Water);
        for y in 102..=126 {
            w.set(x, y, -16, Air);
        }
    }
    w.set(15, 100, -16, PotentSulfur);
    w
}

#[test]
fn surface_gas_crosses_seams_refreshes_and_expires() {
    let mut w = pool();
    let mut life = Life::default();
    let mut a = Explorer::default();
    let far = [18.5, 101., -15.5];
    assert!(w.sulfur_gas(far, 0.3, 1.8));
    assert!(!w.sulfur_gas([19.5, 101., -15.5], 0.3, 1.8));
    assert!(!w.sulfur_gas([18.5, 102., -15.5], 0.3, 1.8));
    w.set(18, 102, -16, Stone);
    assert!(!w.sulfur_gas(far, 0.3, 1.8));
    w.set(18, 102, -16, Air);
    w.set(18, 101, -16, FlowingWater);
    assert!(!w.sulfur_gas(far, 0.3, 1.8));
    w.set(18, 101, -16, Water);
    for _ in 0..90 {
        life.tick_actor(&mut w, &mut a, far, false);
    }
    assert!(a.gear.effects.contains(&crate::alchemy::SULFUR_GAS));
    w.set(15, 100, -16, Sulfur);
    assert!(!w.sulfur_gas(far, 0.3, 1.8));
    for _ in 0..79 {
        life.tick_actor(&mut w, &mut a, far, false);
    }
    assert!(a.gear.active(crate::alchemy::Effect::Nausea).is_some());
    life.tick_actor(&mut w, &mut a, far, false);
    assert!(a.gear.active(crate::alchemy::Effect::Nausea).is_none());
}

#[test]
fn gas_and_geysers_pass_through_plants_but_stop_at_collision_shapes() {
    let mut w = pool();
    let far = [18.5, 101., -15.5];
    for cover in [LilyPad, OpenTrapdoor] {
        w.set(18, 102, -16, cover);
        assert!(!w.sulfur_gas(far, 0.3, 1.8), "{cover:?}");
        assert!(w.sulfur_gas(FEET, 0.3, 1.8));
        w.set(18, 102, -16, Air);
        w.set(15, 102, -16, cover);
        assert!(!w.sulfur_gas(far, 0.3, 1.8), "{cover:?}");
        assert!(!w.sulfur_gas(FEET, 0.3, 1.8));
        w.set(15, 102, -16, Air);
    }
    for plant in [Seagrass, Kelp] {
        w.set(18, 101, -16, plant);
        assert!(w.sulfur_gas(far, 0.3, 1.8), "{plant:?}");
        w.set(18, 101, -16, Water);
        w.set(15, 101, -16, plant);
        assert_eq!(w.sulfur_spring(P), Some((101, 0)), "{plant:?}");
        w.set(15, 101, -16, Water);
    }
    w.set(15, 99, -16, Lava);
    w.set(15, 100, -16, ContinuousPotentSulfur);
    w.set(15, 102, -16, Torch);
    w.set(15, 104, -16, OpenTrapdoor);
    assert_eq!(w.sulfur_spring(P), Some((101, 2)));
    w.set(15, 101, -16, OpenTrapdoor.with_waterlogged(true));
    assert_eq!(w.sulfur_spring(P), None);
}

#[test]
fn continuous_spring_needs_source_heat_and_one_to_four_clear_sources() {
    let mut w = pool();
    let mut env = Environment::default();
    w.set(15, 99, -16, FlowingLava);
    env.tick_plants(&mut w, 1, 0, &[FEET]);
    assert_eq!(get(&mut w, P), WetPotentSulfur);
    assert_eq!(w.sulfur_spring(P), Some((101, 0)));
    w.set(15, 99, -16, Lava);
    for h in 1..=4 {
        w.set(15, 100 + h, -16, Water);
        env.tick_plants(&mut w, 2, 0, &[FEET]);
        assert_eq!(get(&mut w, P), ContinuousPotentSulfur);
        assert_eq!(w.sulfur_spring(P), Some((100 + h, 5 * h)));
        assert_eq!(w.geyser_top(FEET, 0.3, 1.8), Some(101 + 6 * h));
    }
    let mut w = save(&w);
    assert_eq!(get(&mut w, P), ContinuousPotentSulfur);
    let mut actor = Player::new(91);
    actor.relocate(FEET);
    for _ in 0..12 {
        actor.step(&mut w, Default::default(), false, 0.05);
    }
    assert!(actor.feet[1] > 105.);
    w.set(15, 99, -16, FlowingLava);
    assert_eq!(w.geyser_top(FEET, 0.3, 1.8), None);
    w.set(15, 99, -16, Lava);
    w.set(15, 110, -16, Stone);
    assert_eq!(w.sulfur_spring(P), Some((104, 5)));
    for b in [Stone, Water, FlowingWater] {
        w.set(15, 105, -16, b);
        assert_eq!(w.sulfur_spring(P), None);
    }
    w.set(15, 105, -16, Air);
    w.set(15, 102, -16, FlowingWater);
    assert_eq!(w.sulfur_spring(P), None);
    w.set(15, 101, -16, Air);
    env.tick_plants(&mut w, 3, 0, &[FEET]);
    assert_eq!(get(&mut w, P), PotentSulfur);
}

#[test]
fn periodic_springs_retain_position_based_timers_through_reload() {
    for h in 1..=4 {
        let mut env = Environment::default();
        let mut b = PotentSulfur;
        let sleep = duration(P, h, false);
        let burst = duration(P, h, true);
        let extra = (h - 1) as u16;
        assert!((300..=600).contains(&(sleep - 200 * extra)));
        assert!([20, 40].contains(&(burst - 20 * extra)));
        for t in 0..sleep + burst {
            if t == sleep / 2 || t == sleep + 3 {
                env = round_trip(&env);
            }
            b = env.periodic_spring(P, h, b);
            assert_eq!(
                b,
                if t < sleep {
                    DormantPotentSulfur
                } else {
                    EruptingPotentSulfur
                }
            );
        }
        assert_eq!(env.periodic_spring(P, h, b), DormantPotentSulfur);
        assert_eq!(env.springs[&P].remaining, sleep - 1);
    }
    {
        let mut w = pool();
        let mut env = Environment::default();
        w.set(15, 99, -16, MagmaBlock);
        env.tick_plants(&mut w, 1, 0, &[FEET]);
        assert_eq!(get(&mut w, P), DormantPotentSulfur);
        env.springs.get_mut(&P).unwrap().remaining = 0;
        env.tick_plants(&mut w, 2, 0, &[FEET]);
        assert_eq!(get(&mut w, P), EruptingPotentSulfur);
        assert_eq!(w.sulfur_spring(P), Some((101, 5)));
        env.set(&mut w, 3, P, Stone);
        assert!(env.springs.is_empty());
    }
}

#[test]
fn spike_placement_joining_support_and_flooded_drops() {
    let mut w = pool();
    let mut env = Environment::default();
    let low = [15, 101, -16];
    let high = [15, 102, -16];
    let roof = [15, 103, -16];
    let place =
        |w: &mut World, hit, at| placement::prepare(w, SulfurSpike, (hit, at), [0.; 3], [0.; 3]);
    assert!(place(&mut w, roof, high).is_none());
    w.set(15, 103, -16, Stone);
    assert_eq!(place(&mut w, P, low), Some((WetSulfurSpike, [0, -1, 0])));
    assert_eq!(
        place(&mut w, roof, high),
        Some((HangingSulfurSpike, [0, 1, 0]))
    );
    env.set(&mut w, 0, low, WetSulfurSpike);
    env.set(&mut w, 0, high, HangingSulfurSpike);
    // A pair placed while sneaking remains separated on neighbor updates.
    env.update(&mut w, 1, low, Default::default());
    assert_eq!(get(&mut w, low), WetSulfurSpike);
    env.join_spikes(&mut w, 2, high, HangingSulfurSpike);
    assert_eq!(get(&mut w, high), HangingSulfurSpikeMerge);
    assert_eq!(get(&mut w, low), WetSulfurSpikeMerge);
    env.set(&mut w, 3, P, Air);
    env.update(&mut w, 4, low, Default::default());
    assert_eq!(get(&mut w, low), Water);
    assert_eq!(env.detached, vec![(low, Stack::one(4249))]);
    env.update(&mut w, 5, high, Default::default());
    assert_eq!(get(&mut w, high), HangingSulfurSpike);
    assert!(env.falling.is_empty());
}

#[test]
fn random_growth_needs_dry_tips_short_sulfur_anchor_and_open_floor() {
    let mut w = pool();
    let mut env = Environment::default();
    let tip = [15, 110, -16];
    let below = [15, 109, -16];
    w.set(15, 101, -16, Air);
    w.set(15, 110, -16, HangingSulfurSpike);
    w.set(15, 111, -16, Stone);
    env.grow_spike(&mut w, 1, tip, false);
    assert_eq!(get(&mut w, below), Air);
    w.set(15, 111, -16, Sulfur);
    w.set(15, 110, -16, WetHangingSulfurSpike);
    env.grow_spike(&mut w, 2, tip, true);
    assert_eq!(w.get(15, 101, -16), Air);
    w.set(15, 110, -16, HangingSulfurSpike);
    w.set(15, 100, -16, Air);
    env.grow_spike(&mut w, 3, tip, true);
    assert_eq!(get(&mut w, below), Air);
    assert_eq!(w.get(15, 101, -16), Air);
    w.set(15, 100, -16, Stone);
    env.grow_spike(&mut w, 4, tip, true);
    assert_eq!(w.get(15, 101, -16), SulfurSpike);
    w.set(15, 101, -16, WetSulfurSpike);
    env.grow_spike(&mut w, 5, tip, true);
    assert_eq!(w.get(15, 102, -16), Air);
    let tick = (1..10000)
        .find(|&t| {
            let r = plants::roll(w.seed(), t, tip);
            r % 5625 < 64 && r >> 63 == 0
        })
        .unwrap();
    env.plant_tick(&mut w, tick, 0, tip);
    assert_eq!(get(&mut w, below), HangingSulfurSpike);
    env.grow_spike(&mut w, tick + 1, below, false);
    let third = [15, 108, -16];
    assert_eq!(get(&mut w, third), HangingSulfurSpike);
    env.grow_spike(&mut w, tick + 2, third, false);
    assert_eq!(w.get(15, 107, -16), Air);
    env.update(&mut w, tick + 3, below, Default::default());
    env.update(&mut w, tick + 4, tip, Default::default());
    assert_eq!(get(&mut w, below), HangingSulfurSpikeFrustum);
    assert_eq!(get(&mut w, tip), HangingSulfurSpikeBase);
}

#[test]
fn unsupported_hanging_stack_falls_once_and_hits_only_on_landing() {
    let mut w = pool();
    let mut env = Environment::default();
    w.set(15, 101, -16, Air);
    w.set(15, 110, -16, WetHangingSulfurSpikeFrustum);
    w.set(15, 109, -16, HangingSulfurSpike);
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
    assert_eq!(env.detached, vec![([15, 101, -16], Stack::one(4249)); 2]);
    assert!(env.falling.is_empty());
    assert_eq!(env.spike_damage(FEET, 0.3, 1.8), Some(16));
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
        w.set(15, 101, -16, SulfurSpike);
        w.set(15, 103, -16, Stone);
        let high = [15, 102, -16];
        a.pack.items.belt[0] = Some(Stack::one(4249));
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
            Block::spike(true, u8::from(!sneak), false)
        );
        assert_eq!(
            w.get(15, 101, -16),
            Block::spike(false, u8::from(!sneak), false)
        );
    }
}

#[test]
fn every_spike_profile_matches_collision_and_mirrors_around_its_anchor() {
    use rustcraft_voxel::shape;
    for wet in [true, false] {
        for n in 0..5 {
            let up = Block::spike(false, n, wet);
            let down = Block::spike(true, n, wet);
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
