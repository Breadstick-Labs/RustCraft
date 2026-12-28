//! Full world turns in paired source and continuously fed stream pens.
use super::*;
use Block::{Air, Lava, Stone, Water};
use Creature::{Cow, Strider};

const OBSERVER: Point = [12.5, Y as f32, 0.5];

/// A narrow pen. Open the back at floor level to supply a stream from a
/// separate source. Tick zero for each subject is after the first spread.
fn pen(liquid: Block, stream: bool) -> (Life, World) {
    let (mut life, mut w) = arena();
    for y in Y..=Y + 2 {
        for x in -2..=1 {
            for z in -1..=1 {
                if z != 0 || x != 0 && !(stream && x == -1 && y == Y) {
                    w.set(x, y, z, Stone);
                }
            }
        }
    }
    if liquid != Air {
        let bucket = if liquid == Lava { 327 } else { 326 };
        let source = [-i32::from(stream), Y, 0];
        assert_eq!(life.use_bucket(&mut w, source, bucket), Some(325));
        if stream {
            ticks(&mut life, &mut w, OBSERVER, 30);
            let flow = if liquid == Lava {
                Block::lava(2)
            } else {
                Block::water(1)
            };
            assert_eq!(w.get(0, Y, 0), flow);
        }
    }
    (life, w)
}

fn reload(life: &mut Life, w: &mut World) {
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    *w = World::from_bytes(&bytes).unwrap();
    for x in -2..=1 {
        for z in -1..=0 {
            w.install(
                rustcraft_voxel::ChunkPos { x, z },
                rustcraft_voxel::Column::empty_for(w.generator()),
            );
        }
    }
    *life = serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap();
}

#[test]
fn lava_damage_and_immunity_follow_the_same_clock_in_a_source_and_a_stream() {
    for (liquid, stream) in [(Air, false), (Lava, false), (Lava, true)] {
        for kind in [Cow, Strider] {
            let (mut life, mut w) = pen(liquid, stream);
            life.entity(point(0, 0), Body::Creature(kind), kind.max_hp());
            let id = life.next_id;
            let burns = kind == Cow && liquid == Lava;
            for tick in 1..=25 {
                life.tick(&mut w, &[OBSERVER]);
                if tick == 5 {
                    reload(&mut life, &mut w);
                }
                let hp = life.entities.iter().find(|e| e.id == id).map(|e| e.health);
                let expected = match tick {
                    _ if !burns => Some(kind.max_hp()),
                    1..=10 => Some(6),
                    11..=20 => Some(2),
                    _ => None,
                };
                assert_eq!(hp, expected, "{kind:?} {liquid:?} stream={stream} t={tick}");
                assert_eq!(life.burning.contains_key(&id), burns && hp.is_some());
                if let Some(hp) = hp {
                    let frame = life.visible(OBSERVER);
                    let visible = frame.iter().find(|e| e.id == id).unwrap();
                    assert_eq!(visible.health, hp);
                    assert_eq!(visible.flame_bounds().is_some(), burns);
                }
            }
        }
    }
}

#[test]
fn a_cow_and_a_drop_touch_only_the_occupied_depth_of_a_lava_cell() {
    for (block, below, above) in [
        (Lava, 0.887, 0.890),
        (Block::lava(2), 0.665, 0.668),
        (Block::lava(6), 0.220, 0.223),
        (Air, 0.0, 0.223),
    ] {
        for height in [below, above] {
            let (mut life, mut w) = arena();
            w.set(0, Y, 0, block);
            // A neighboring deep cell must not fill the tip by interpolation.
            w.set(-1, Y, 0, Lava);
            w.set(1, Y, 0, Stone);
            let feet = [0.5, Y as f32 + height, 0.5];
            life.entity(feet, Body::Creature(Cow), 10);
            let cow = life.next_id;
            life.drop_stack(feet, Stack::one(3));
            let dirt = life.next_id;
            // Cancel the first gravity step to isolate initial contact.
            life.pickups.deliver(dirt, [0., 0.04, 0.]);
            life.tick(&mut w, &[OBSERVER]);
            let burns = height == below && block != Air;
            assert_eq!(
                mob(&life, cow).health,
                if burns { 6 } else { 10 },
                "{block:?} height={height}"
            );
            assert_eq!(life.burning.contains_key(&cow), burns);
            assert_eq!(
                life.entities.iter().any(|e| e.id == dirt),
                !burns,
                "{block:?} height={height}"
            );
        }
    }
}

#[test]
fn lava_burns_unprotected_players_until_they_enter_water() {
    use crate::alchemy::{Dose, Effect};
    for stream in [false, true] {
        for protected in [false, true] {
            let (mut life, mut w) = pen(Lava, stream);
            life.rules.natural_regeneration = false;
            let mut actor = Explorer::default();
            if protected {
                actor.gear.effects.push(Dose {
                    effect: Effect::FireResistance,
                    ticks: 100,
                    amplifier: 0,
                    splash: false,
                });
            }
            for tick in 1..=25 {
                life.tick(&mut w, &[point(0, 0)]);
                life.tick_actor(&mut w, &mut actor, point(0, 0), false);
                let hits = if protected { 0 } else { 1 + (tick - 1) / 10 };
                assert_eq!(
                    actor.vitals.health,
                    20 - 4 * hits,
                    "stream={stream} t={tick}"
                );
                assert_eq!(actor.vitals.fire_ticks, if protected { 0 } else { 300 });
            }
            life.tick_actor(&mut w, &mut actor, OBSERVER, false);
            assert_eq!(actor.vitals.fire_ticks, if protected { 0 } else { 299 });
            let hp = actor.vitals.health;
            w.set(12, Y, 0, Water);
            life.tick_actor(&mut w, &mut actor, OBSERVER, false);
            w.set(12, Y, 0, Air);
            for _ in 0..30 {
                life.tick_actor(&mut w, &mut actor, OBSERVER, false);
            }
            assert_eq!((actor.vitals.fire_ticks, actor.vitals.health), (0, hp));
        }
    }
}

#[test]
fn a_strider_follows_warped_fungus_across_a_lava_lake_without_burning() {
    let (mut life, mut w) = arena();
    for x in -3..=5 {
        for z in -3..=3 {
            w.set(x, Y - 3, z, Stone);
            for y in Y - 2..Y {
                w.set(x, y, z, Lava);
            }
        }
    }
    let id = add(&mut life, Strider, 0, 0);
    let (mut actor, player) = player(7, 6);
    actor.pack.items.belt[0] = Some(Stack {
        meta: 1,
        ..Stack::one(158)
    });
    for _ in 0..40 {
        life.tick_players(&mut w, [(&actor, &player)]);
        let strider = mob(&life, id);
        assert_eq!(strider.health, 20);
        assert!(!life.burning.contains_key(&id));
        assert!(strider.at[1] >= Y as f32 - 0.2, "{:?}", strider.at);
    }
    assert!(mob(&life, id).at[0] > 3.5, "{:?}", mob(&life, id).at);
}

#[test]
fn wet_striders_are_hurt_on_contact_and_every_ten_ticks_even_after_reload() {
    for stream in [false, true] {
        let (mut life, mut w) = pen(Water, stream);
        let id = add(&mut life, Strider, 0, 0);
        for tick in 1..=30 {
            life.tick(&mut w, &[OBSERVER]);
            if tick == 5 {
                reload(&mut life, &mut w);
            }
            assert_eq!(
                mob(&life, id).health,
                19 - (tick - 1) / 10,
                "stream={stream} t={tick}"
            );
            assert!(!life.burning.contains_key(&id));
        }
    }
}

#[test]
fn a_strider_above_a_trickle_stays_dry_until_its_body_touches_water() {
    for (gap, health) in [(0.25, 20), (0.02, 19)] {
        let (mut life, mut w) = arena();
        w.set(0, Y, 0, Block::WaterFlow7);
        life.entity([0.5, Y as f32 + gap, 0.5], Body::Creature(Strider), 20);
        let id = life.next_id;
        life.tick(&mut w, &[OBSERVER]);
        assert_eq!(mob(&life, id).health, health, "gap={gap}");
    }
}

#[test]
fn experience_and_drops_float_and_pay_once() {
    check_rewards(false, 8);
}

#[test]
fn experience_and_drops_drift_and_pay_once() {
    check_rewards(true, 8);
    check_rewards(true, 10);
}

fn check_rewards(channel: bool, end: i32) {
    let (mut life, mut w) = arena();
    for x in -1..=end {
        for z in -1..=1 {
            for y in Y..=Y + 1 {
                if z != 0 || x == -1 || x == end {
                    w.set(x, y, z, Stone);
                } else if !channel || (x == 0 && y == Y) {
                    life.change(&mut w, [x, y, z], Water);
                }
            }
        }
    }
    let away = point(-12, 0);
    ticks(&mut life, &mut w, away, if end == 10 { 40 } else { 50 });
    let start = point(1, 0);
    life.encounter.drop_experience(5, start, life.time);
    life.drop_stack(start, Stack::one(3));
    // Java 26.4 from rest. Orbs and drops rise together but take
    // different impulses in moving water. Save mid-drift to test momentum.
    let mut previous = 0;
    for (tick, rise, orb_dx, drop_dx) in [
        (1, 0.0005, 0.01386, 0.01386),
        (10, 0.02591, 0.69805, 1.27468),
        (20, 0.09282, 2.42803, 4.64493),
    ] {
        ticks(&mut life, &mut w, away, tick - previous);
        previous = tick;
        let at = life.encounter.view(away).rewards[0];
        let item = life
            .entities
            .iter()
            .find(|e| matches!(e.body, Body::Drop(_)))
            .unwrap();
        assert!((at[1] - start[1] - rise).abs() < 0.001, "{tick}: {at:?}");
        assert!((item.at[1] - at[1]).abs() < 0.001);
        if channel {
            assert!((at[0] - start[0] - orb_dx).abs() < 0.001, "{tick}: {at:?}");
            assert!(
                (item.at[0] - start[0] - drop_dx).abs() < 0.001,
                "{tick}: {:?}",
                item.at
            );
        }
        if tick == 10 {
            reload(&mut life, &mut w);
        }
    }
    reload(&mut life, &mut w);
    ticks(&mut life, &mut w, away, 40);
    let reward = life.encounter.view(away).rewards[0];
    let drop = life
        .entities
        .iter()
        .find(|e| matches!(e.body, Body::Drop(_)))
        .unwrap()
        .at;
    if channel {
        if end == 8 {
            assert_eq!(drop[0], 7.875, "{drop:?}");
        } else {
            assert!((drop[0] - start[0] - 8.01281).abs() < 0.001, "{drop:?}");
        }
        assert!(reward[0] > start[0] + 4., "{reward:?}");
    } else {
        assert!((reward[1] - start[1] - 0.63950).abs() < 0.001, "{reward:?}");
        assert!((drop[1] - reward[1]).abs() < 0.001, "{drop:?}");
    }
    let mut actor = Explorer::default();
    for at in [reward, drop, reward, drop] {
        life.tick_actor(&mut w, &mut actor, at, false);
    }
    assert_eq!(actor.gear.progress, 5);
    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(3)));
    assert!(life.encounter.view(away).rewards.is_empty());
}

#[test]
fn drain_recovers_only_fire_resistant_drops_once_even_after_death_or_reload() {
    let inventory = [3, 276, 539, 644];
    for (liquid, stream) in [(Air, false), (Lava, false), (Lava, true)] {
        // Isolate each loose item, then spill the entire inventory together.
        let individual = inventory.chunks(1).map(|one| (one, false));
        for (ids, death) in individual.chain([(&inventory[..], true)]) {
            for save in [false, true] {
                let (mut life, mut w) = pen(liquid, stream);
                let at = point(0, 0);
                if death {
                    let mut victim = Explorer::default();
                    for (slot, &id) in ids.iter().enumerate() {
                        victim.pack.items.belt[slot] = Some(Stack::one(id));
                    }
                    assert!(life.hit_player(&mut victim, at, 30, false));
                    assert_eq!(victim.vitals.health, 0);
                } else {
                    life.drop_stack(at, Stack::one(ids[0]));
                }
                ticks(&mut life, &mut w, OBSERVER, 5);
                if save {
                    reload(&mut life, &mut w);
                }
                ticks(&mut life, &mut w, OBSERVER, 95);
                let expected: Vec<_> = ids
                    .iter()
                    .copied()
                    .filter(|&id| liquid == Air || matches!(id, 539 | 644))
                    .collect();
                let mut live: Vec<_> = life
                    .visible(OBSERVER)
                    .iter()
                    .filter_map(|e| {
                        let Body::Drop(s) = e.body else { return None };
                        if liquid == Lava {
                            let surface = w.loaded_lava_surface(e.at).unwrap();
                            assert!(at[1] < e.at[1] && e.at[1] < surface);
                        }
                        assert_eq!(s.count, 1);
                        Some(s.id)
                    })
                    .collect();
                live.sort_unstable();
                assert_eq!(
                    live, expected,
                    "{liquid:?} stream={stream} items={ids:?} death={death} reload={save}"
                );
                if liquid != Air {
                    assert_eq!(
                        life.use_bucket(&mut w, [-i32::from(stream), Y, 0], 325),
                        Some(327)
                    );
                    ticks(&mut life, &mut w, OBSERVER, 90);
                }
                assert_eq!(w.get(0, Y, 0), Air);
                let mut collector = Explorer::default();
                life.tick_actor(&mut w, &mut collector, at, false);
                life.tick_actor(&mut w, &mut collector, at, false);
                let mut recovered: Vec<_> = collector
                    .pack
                    .items
                    .belt
                    .iter()
                    .flatten()
                    .map(|s| {
                        assert_eq!(s.count, 1);
                        s.id
                    })
                    .collect();
                recovered.sort_unstable();
                assert_eq!(recovered, expected);
                assert!(
                    !life
                        .entities
                        .iter()
                        .any(|e| matches!(e.body, Body::Drop(_)))
                );
            }
        }
    }
}

#[test]
fn a_burning_shulker_releases_its_protected_contents_once() {
    use crate::travel::Dimension;
    let (mut life, mut w) = pen(Air, false);
    let box_cell = [0, Y, 0];
    assert!(life.change(&mut w, box_cell, Block::BlueShulkerBox));
    *life.storage_slot(box_cell, 0).unwrap() = Some(Stack::one(3));
    *life.storage_slot(box_cell, 1).unwrap() = Some(Stack::one(644));
    assert!(life.change(&mut w, box_cell, Lava));
    let Body::Drop(packed) = life.entities[0].body else {
        panic!()
    };
    assert!(packed.is_shulker_box() && life.exact_home(packed));
    life.tick(&mut w, &[OBSERVER]);
    assert!(!life.exact_home(packed));
    reload(&mut life, &mut w);
    ticks(&mut life, &mut w, OBSERVER, 25);
    assert_eq!(life.entities.len(), 1);
    assert!(matches!(life.entities[0].body, Body::Drop(s) if s == Stack::one(644)));
    assert!(Life::valid_apiaries([(Dimension::Overworld, &life)], []));
}

#[test]
fn a_toss_that_enters_lava_cannot_reach_a_hopper_on_the_next_tick() {
    for liquid in [Air, Lava] {
        let (mut life, mut w) = pen(liquid, false);
        let hopper = [0, Y - 1, 0];
        assert!(life.change(&mut w, hopper, Block::Hopper));
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(Stack::one(3));
        life.act(
            &mut w,
            &mut actor,
            Aim {
                feet: point(0, 0),
                direction: [0., -1., 0.],
                ..aim(0.5)
            },
            false,
            Some(Command::Toss),
        );
        assert_eq!(actor.pack.items.belt[0], None);
        ticks(&mut life, &mut w, OBSERVER, 5);
        reload(&mut life, &mut w);
        ticks(&mut life, &mut w, OBSERVER, 40);
        let expected = (liquid == Air).then_some(Stack::one(3));
        assert_eq!(life.hopper(hopper).unwrap()[0], expected, "{liquid:?}");
        assert!(
            !life
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Drop(_)))
        );
    }
}

#[test]
fn a_ready_hopper_cannot_take_burning_mob_loot_before_its_first_turn() {
    let (mut life, mut w) = pen(Lava, false);
    let hopper = [0, Y - 1, 0];
    assert!(life.change(&mut w, hopper, Block::Hopper));
    life.entity(point(0, 0), Body::Creature(Cow), 1);
    life.tick(&mut w, &[OBSERVER]);
    assert!(
        life.entities
            .iter()
            .any(|e| matches!(e.body, Body::Drop(s) if s.id == 364))
    );
    life.drop_stack(point(0, 0), Stack::one(644));
    reload(&mut life, &mut w);
    ticks(&mut life, &mut w, OBSERVER, 20);
    let mut expected = [None; 5];
    expected[0] = Some(Stack::one(644));
    assert_eq!(life.hopper(hopper).unwrap(), &expected);
    assert!(
        !life
            .entities
            .iter()
            .any(|e| matches!(e.body, Body::Drop(_)))
    );
}

#[test]
fn burning_stacks_cannot_merge_with_a_neighbor_on_the_dry_bank() {
    for liquid in [Air, Lava] {
        let (mut life, mut w) = arena();
        w.set(0, Y, 0, liquid);
        life.time = 39;
        for x in [0.8, 1.2] {
            life.drop_stack([x, Y as f32, 0.5], Stack::one(3));
        }
        life.tick(&mut w, &[OBSERVER]);
        assert_eq!(life.entities.len(), 1);
        let Body::Drop(stack) = life.entities[0].body else {
            panic!()
        };
        assert_eq!(stack.count, if liquid == Lava { 1 } else { 2 });
    }
}
