use super::*;
use crate::{ItemSet, mining::harvest_state, placement};

const P: Cell = [15, 110, -16];
const FEET: Point = [15.5, 111., -15.5];

fn reload(env: &Environment) -> Environment {
    serde_json::from_slice(&serde_json::to_vec(env).unwrap()).unwrap()
}

#[test]
fn every_pose_has_only_its_intended_item_and_tool_speed() {
    let mut count = [0; 4];
    for &b in Block::ALL {
        let id = b.launch_id();
        if !(4385..=4388).contains(&id) {
            continue;
        }
        count[(id - 4385) as usize] += 1;
        let stack = Stack::one(id);
        let obtainable = id != 4386;
        assert_eq!(stack.valid(), obtainable);
        assert_eq!(ItemSet::Current.allows(stack), obtainable);
        assert!(!ItemSet::Chest.allows(stack));
        assert!(!Stack { meta: 1, ..stack }.valid());
        assert_eq!(placement::pick(b), obtainable.then_some(stack));
        if obtainable {
            assert_eq!(placement::block(stack), Block::from_launch_id(id));
        } else {
            assert_eq!(placement::block(stack), None);
        }
        use rustcraft_voxel::machines::Instrument;
        assert_eq!(
            Instrument::above(b),
            if id == 4386 {
                Instrument::Harp
            } else {
                Instrument::Chime
            }
        );
        let opacity = if b.is_waterlogged() {
            3
        } else {
            u8::from(id < 4387)
        };
        assert_eq!(rustcraft_voxel::lighting::opacity(b), opacity);
        let hand = harvest_state(b, 0, false, true).unwrap();
        let wood = harvest_state(b, 270, false, true).unwrap();
        let ticks = match id {
            4386 => (15, 15),
            4387 => (45, 23),
            _ => (15, 8),
        };
        assert_eq!((hand.ticks, wood.ticks), ticks, "{b:?}");
        assert_eq!(hand.drop, (id >= 4387).then_some(stack));
        assert_eq!(wood.drop, hand.drop);
        if id >= 4387 {
            assert!(b.can_waterlog());
            assert_eq!(
                b.with_waterlogged(!b.is_waterlogged())
                    .with_waterlogged(b.is_waterlogged()),
                b
            );
        } else {
            assert_eq!(b.ice_friction(), Some(0.98));
        }
    }
    assert_eq!(count, [4, 4, 12, 20]);
}

#[test]
fn crystal_faces_follow_the_anchor_and_release_water() {
    let mut w = World::new(91);
    for offset in ADJ {
        let mut env = Environment::default();
        let hit @ [x, y, z] = add(P, offset);
        w.set(x, y, z, Stone);
        w.set(15, 110, -16, Water);
        let place = |w: &mut World| placement::prepare(w, IceCrystal, (hit, P), [0.; 3], [0.; 3]);
        let (b, anchor) = place(&mut w).unwrap();
        assert_eq!(anchor, offset);
        assert_eq!(b.support(), Some(offset));
        assert_eq!(b.ice_crystal_facing(), Some(offset.map(|v| -v)));
        assert!(b.is_waterlogged());
        assert_eq!(b.emission(), 4);
        env.set(&mut w, 0, P, b);
        env.set(&mut w, 1, hit, Air);
        env.update(&mut w, 2, P, Default::default());
        assert_eq!(get(&mut w, P), Water);
        assert_eq!(env.detached, vec![(P, Stack::one(4387))]);
        w.set(x, y, z, HoneyBlock);
        assert!(place(&mut w).is_none());
        w.set(x, y, z, Air);
    }
}

#[test]
fn blue_ice_requires_horizontal_contact_and_an_update() {
    let mut env = Environment::default();
    let mut w = World::new(91);
    w.set(15, 110, -16, Water);
    w.set(15, 109, -16, BlueIce);
    env.update(&mut w, 0, P, Default::default());
    assert_eq!(get(&mut w, P), Water);
    w.set(16, 110, -16, BlueIce);
    assert_eq!(get(&mut w, P), Water);
    env.wake(1, [16, 110, -16]);
    env.tick(&mut w, 2, &[FEET]);
    assert_eq!(get(&mut w, P), BrittleIce);
    env.tick(&mut w, 3, &[FEET]);
    assert_eq!(get(&mut w, P), BrittleIce1);
}

#[test]
fn standing_cooldown_is_saved_and_shattering_crosses_a_column_seam() {
    let mut env = Environment::default();
    let mut w = World::new(91);
    w.set(15, 110, -16, BrittleIce);
    w.set(16, 110, -16, BrittleIce3);
    w.set(17, 110, -16, BrittleIce);
    for t in 0..=72 {
        env.tick(&mut w, t, &[FEET, FEET]);
        if t == 16 {
            env = reload(&env);
        }
        if t < 72 {
            assert_eq!(get(&mut w, P).brittle_age(), Some(1 + (t / 24) as u8));
        }
    }
    assert_eq!(get(&mut w, P), Air);
    assert_eq!(w.get(16, 110, -16), Air);
    assert_eq!(w.get(17, 110, -16), BrittleIce1);
    assert!(env.brittle_pressure.is_empty());
}

#[test]
fn pressure_resumes_immediately_but_loot_and_strays_are_exempt() {
    let mut env = Environment::default();
    let mut w = World::new(91);
    let mut life = Life::default();
    w.set(15, 110, -16, BrittleIce);
    life.entity(FEET, Body::Creature(Creature::Stray), 10);
    life.entity(FEET, Body::Drop(Stack::one(4387)), 1);
    for t in 1..=5 {
        if t == 2 || t == 4 {
            life.entity(FEET, Body::Creature(Creature::Cow), 10);
        }
        env.tick_occupied(
            &mut w,
            t,
            0,
            &[FEET],
            FarmOccupants {
                entities: &life.entities,
                ..Default::default()
            },
        );
        if t == 2 {
            life.entities.pop();
        }
        assert_eq!(get(&mut w, P).brittle_age(), Some((t / 2) as u8));
    }
    env.tick(&mut w, 6, &[[15.5, 111.125, -15.5]]);
    assert_eq!(get(&mut w, P), BrittleIce2);
    w.set(15, 111, -16, SnowLayer);
    let height = rustcraft_voxel::shape::at(SnowLayer, [Air; 4], true)
        .bounds()
        .unwrap()
        .max[1];
    env.tick(&mut w, 7, &[[15.5, 111. + f32::from(height) / 16., -15.5]]);
    assert_eq!(get(&mut w, P), BrittleIce3);
}

#[test]
fn frost_walker_disk_checks_air_source_water_and_occupants() {
    let mut life = Life::default();
    let mut w = World::new(91);
    for x in 15..=19 {
        w.set(x, 110, -16, Water);
    }
    w.set(16, 111, -16, Stone);
    w.set(18, 110, -17, Water);
    w.set(15, 110, -17, FlowingWater);
    w.set(15, 110, -18, WetIcicle);
    w.set(15, 110, -19, Water);
    life.entity([15.5, 110., -18.5], Body::Creature(Creature::Cow), 10);
    let players = [FEET, [17.5, 110., -15.5]];
    assert_eq!(life.freeze_water(&mut w, P, 0, &players), 0);
    assert_eq!(life.freeze_water(&mut w, P, 1, &players), 2);
    assert_eq!(get(&mut w, P), FrostedIce);
    assert_eq!(w.get(18, 110, -16), FrostedIce);
    assert_eq!(life.freeze_water(&mut w, P, 2, &players), 2);
    assert_eq!(w.get(19, 110, -16), FrostedIce);
    assert_eq!(w.get(18, 110, -17), FrostedIce);
    assert_eq!(life.environment.thaw.live().scheduled.len(), 4);
}

#[test]
fn frost_age_obeys_light_and_scheduled_thaws_survive_reload() {
    let mut env = Environment::default();
    let mut w = World::new(91);
    env.set(&mut w, 0, P, FrostedIce);
    let mut t = 0;
    for next in [FrostedIce, FrostedIce1, FrostedIce2, FrostedIce3, Water] {
        env = reload(&env);
        let due = env.thaw.deadline(P).expect("pending melt");
        assert!((20..=40).contains(&(due - t)));
        let hour = if t == 0 { 18000 } else { 6000 };
        t = due;
        env.tick_rime(&mut w, t, hour, &[FEET], Default::default());
        assert_eq!(get(&mut w, P), next);
    }
    assert!(env.thaw.is_empty());
}

#[test]
fn thinning_frost_melts_only_direct_neighbors() {
    let mut env = Environment::default();
    let mut w = World::new(91);
    for x in 15..=17 {
        env.set(&mut w, 0, [x, 110, -16], FrostedIce);
    }
    env.set(&mut w, 1, P, Air);
    assert_eq!(w.get(16, 110, -16), Water);
    assert_eq!(w.get(17, 110, -16), FrostedIce);
    w.set(18, 110, -16, FrostedIce3);
    w.set(19, 110, -16, FrostedIce);
    w.set(19, 110, -15, FrostedIce);
    w.set(20, 110, -16, FrostedIce);
    env.thaw.schedule(2, [18, 110, -16]);
    env.tick_rime(&mut w, 2, 6000, &[FEET], Default::default());
    assert_eq!(w.get(18, 110, -16), Water);
    assert_eq!(w.get(19, 110, -16), FrostedIce1);
    assert_eq!(w.get(17, 110, -16), Water);
}

#[test]
fn only_free_dry_tips_under_packed_ice_grow_to_five() {
    let mut w = World::new(91);
    let mut env = Environment::default();
    let grow = |w: &mut World, env: &mut Environment, p: Cell| {
        let t = (0..)
            .find(|&t| plants::roll(w.seed(), t, p) % 5625 < 64)
            .unwrap();
        let b = get(w, p);
        env.tick_icicle(w, t, p, b);
    };
    w.set(15, 111, -16, Stone);
    w.set(15, 110, -16, HangingIcicle);
    grow(&mut w, &mut env, P);
    assert_eq!(w.get(15, 109, -16), Air);
    w.set(15, 111, -16, PackedIce);
    w.set(15, 110, -16, WetHangingIcicle);
    grow(&mut w, &mut env, P);
    assert_eq!(w.get(15, 109, -16), Air);
    w.set(15, 110, -16, HangingIcicle);
    w.set(15, 107, -16, MagmaBlock);
    grow(&mut w, &mut env, P);
    assert_eq!(w.get(15, 109, -16), Air);
    w.set(15, 107, -16, Air);
    for y in (106..=110).rev() {
        let tip = [15, y, -16];
        assert_eq!(get(&mut w, tip), HangingIcicle);
        grow(&mut w, &mut env, tip);
        env.update(&mut w, 1000, tip, Default::default());
    }
    assert_eq!(w.get(15, 105, -16), Air);
}

#[test]
fn heat_releases_only_the_nonbase_run_and_falling_ice_survives_reload() {
    let mut w = World::new(91);
    let mut env = Environment::default();
    w.set(15, 111, -16, PackedIce);
    w.set(15, 110, -16, HangingIcicleBase);
    w.set(15, 109, -16, WetHangingIcicleFrustum);
    w.set(15, 108, -16, HangingIcicle);
    w.set(15, 100, -16, Stone);
    w.set(16, 109, -16, IceCrystal);
    assert!(!melts_icicle(&mut w, [15, 109, -16]));
    w.set(16, 109, -16, Torch);
    assert!(melts_icicle(&mut w, [15, 109, -16]));
    env.tick_icicle(&mut w, 1, P, HangingIcicleBase);
    env.tick_icicle(&mut w, 2, [15, 109, -16], WetHangingIcicleFrustum);
    assert_eq!(get(&mut w, P), HangingIcicleBase);
    assert_eq!(w.get(15, 109, -16), Water);
    assert_eq!(w.get(15, 108, -16), Air);
    assert_eq!(env.falling.len(), 2);
    let mut env = reload(&env);
    for t in 3..60 {
        env.tick_gravity(&mut w, t, &[FEET]);
    }
    assert_eq!(env.detached, vec![([15, 101, -16], Stack::one(4388)); 2]);
    assert!(env.spike_damage([15.5, 101., -15.5], 0.3, 1.8).is_some());
    let mut w = World::with_generator(91, Generator::Nether);
    w.set(15, 109, -16, IcicleFrustum);
    w.set(15, 110, -16, Icicle);
    env.tick_icicle(&mut w, 60, P, Icicle);
    assert_eq!(env.detached.last(), Some(&(P, Stack::one(4388))));
}

#[test]
fn icicle_stalagmite_damage_uses_the_tip_height_and_rounds_up() {
    let mut w = World::new(91);
    let mut life = Life::default();
    w.set(15, 109, -16, Stone);
    w.set(15, 110, -16, Icicle);
    for (height, damage) in [(1., 0), (1.25, 1), (4., 6)] {
        let mut actor = crate::life::Explorer::default();
        let y = 110.6875;
        life.tick_actor(&mut w, &mut actor, [15.5, y + height, -15.5], false);
        life.tick_actor(&mut w, &mut actor, [15.5, y, -15.5], false);
        assert_eq!(actor.vitals.health, 20 - damage);
    }
}

#[test]
fn sampled_icicle_melts_at_five_block_light_but_not_four() {
    let mut w = World::new(91);
    let mut env = Environment::default();
    // P is in section (0,6,-1) at local (15,14,0).
    w.set(15, 109, -16, IcicleFrustum);
    w.set(15, 110, -16, Icicle);
    let t = (1..100_000)
        .find(|&t| {
            let bits = plants::roll(w.seed(), t, [0, 6, -1]);
            (0..3).any(|i| (bits >> (12 * i)) & 4095 == 0xe0f)
        })
        .unwrap();
    w.set(26, 110, -16, Glowstone);
    env.tick_plants(&mut w, t, 6000, &[FEET]);
    assert_eq!(get(&mut w, P), Icicle);
    w.set(25, 110, -16, Glowstone);
    env.tick_plants(&mut w, t, 6000, &[FEET]);
    assert_eq!(get(&mut w, P), Air);
    assert_eq!(env.detached, vec![(P, Stack::one(4388))]);
}

#[test]
fn frozen_water_supports_cane_until_broken_with_silk() {
    let mut w = World::new(91);
    let mut life = Life::default();
    let cane = [16, 111, -16];
    w.set(16, 110, -16, Sand);
    w.set(16, 111, -16, SugarCane);
    w.set(15, 110, -16, Water);
    assert_eq!(life.freeze_water(&mut w, P, 1, &[FEET]), 1);
    life.environment.tick(&mut w, 1, &[FEET]);
    assert_eq!(get(&mut w, cane), SugarCane);
    life.environment.set(&mut w, 2, P, Air);
    life.environment.tick(&mut w, 3, &[FEET]);
    assert_eq!(get(&mut w, cane), Air);
    assert!(life.environment.thaw.is_empty());
}

#[test]
fn creative_lists_just_the_three_portable_stacks() {
    for (key, id) in [
        ("brittle_ice", 4385),
        ("ice_crystal", 4387),
        ("icicle", 4388),
    ] {
        let mut matches = crate::creative::search(key);
        let (index, stack, _) = matches.next().unwrap();
        assert!(matches.next().is_none());
        assert_eq!(crate::creative::key(index as usize), Some(key));
        assert_eq!(
            stack,
            Stack {
                id,
                meta: 0,
                count: 64
            }
        );
    }
    assert!(crate::creative::search("frosted_ice").next().is_none());
}

#[test]
fn sheltered_ice_needs_internal_light_and_dense_ice_resists_aging() {
    let mut w = World::new(91);
    let mut env = Environment::default();
    w.set(15, 110, -16, FrostedIce);
    for [dx, _, dz] in SIDES {
        w.set(15 + dx, 110, -16 + dz, FrostedIce);
    }
    let miss = (1..100)
        .find(|&t| !plants::roll(w.seed(), t, P).is_multiple_of(3))
        .unwrap();
    let hit = (miss + 40..)
        .find(|&t| plants::roll(w.seed(), t, P).is_multiple_of(3))
        .unwrap();
    env.thaw.schedule(miss, P);
    env.tick_rime(&mut w, miss, 6000, &[FEET], Default::default());
    assert_eq!(get(&mut w, P), FrostedIce);
    env.tick_rime(&mut w, hit, 6000, &[FEET], Default::default());
    assert_eq!(get(&mut w, P), FrostedIce1);
    w.set(15, 113, -16, Torch);
    assert!(bright_enough(&mut w, P, 0, 11));
    assert!(!bright_enough(&mut w, P, 0, 12));
}
