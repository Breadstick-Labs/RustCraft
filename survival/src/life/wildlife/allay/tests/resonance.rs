use super::*;
use crate::furnishings::Record;

const BOX: Cell = [3, 100, -2];
const NOTE: Cell = [3, 101, -2];
const DEPOT: Point = [3.5, 102.5, -1.5];
const OTHER: Cell = [0, 101, 0];

fn play(l: &mut Life, w: &mut World) {
    w.set(3, 100, -2, Block::Jukebox);
    l.furnishings.records.insert(
        BOX,
        Record {
            disc: 2256,
            started: l.time,
        },
    );
}

#[test]
fn only_uncovered_notes_in_range_can_arrive_and_wool_blocks_vibrations() {
    let (mut l, mut w, id) = pen();
    let depot = |l: &Life| l.families.allays[&id].rhythm.depot();
    w.set(3, 101, -2, Block::NoteBlock);
    w.set(3, 102, -2, Block::Stone);
    l.play_note(&mut w, NOTE, 5);
    assert!(l.notes.is_empty());
    w.set(3, 102, -2, Block::Air);
    w.set(1, 101, -2, Block::from_launch_id(35).unwrap());
    l.play_note(&mut w, NOTE, 5);
    assert_eq!(l.notes.len(), 1);
    w.set(17, 101, -2, Block::NoteBlock);
    l.play_note(&mut w, [17, 101, -2], 8);
    for _ in 0..20 {
        visit(&mut l, &mut w, 8, HOME);
        assert!(depot(&l).is_none());
    }
    l.entities[0].at = NEST;
    w.set(1, 101, -2, Block::Stone);
    l.play_note(&mut w, NOTE, 9);
    for _ in 0..2 {
        visit(&mut l, &mut w, 8, HOME);
        assert!(depot(&l).is_none());
    }
    l = save(&l);
    visit(&mut l, &mut w, 8, HOME);
    assert_eq!(depot(&l), Some(DEPOT));
    w.set(3, 101, -2, Block::Air);
    visit(&mut l, &mut w, 8, HOME);
    assert!(depot(&l).is_none());
}

#[test]
fn note_overrides_the_owner_until_six_hundred_ticks_after_the_last_arrival() {
    let (mut l, mut w, id) = pen();
    let depot = |l: &Life| l.families.allays[&id].rhythm.depot();
    w.set(3, 101, -2, Block::NoteBlock);
    w.set(0, 101, 0, Block::NoteBlock);
    give(&mut l, Stack::one(1));
    l.play_note(&mut w, NOTE, 9);
    for _ in 0..3 {
        visit(&mut l, &mut w, 7, HOME);
    }
    assert_eq!(depot(&l), Some(DEPOT));
    l.entities[0].at = [2., 102., -1.5];
    pile(&mut l, Stack::one(1), [2., 102., -1.5], 11);
    l.play_note(&mut w, OTHER, 2);
    visit(&mut l, &mut w, 7, HOME);
    assert_eq!(depot(&l), Some(DEPOT));
    assert_eq!(l.brains[&id].plan.destination, DEPOT);
    assert_eq!(l.visible(HOME)[0].mob_signal(), MobSignal::Strike(0));
    assert!(l.families.allays[&id].cargo.is_none());
    // Renew the same source with a different pitch. The distance is three ticks.
    l.entities[0].at = NEST;
    l.play_note(&mut w, NOTE, 1);
    for i in 1..=602 {
        l.entities[0].at = NEST;
        if i == 4 {
            l.play_note(&mut w, OTHER, 3);
            l = save(&l);
        }
        visit(&mut l, &mut w, 7, HOME);
        assert_eq!(depot(&l), Some(DEPOT), "{i}");
    }
    l.entities[0].at = NEST;
    l.families.allays.get_mut(&id).unwrap().cargo = Some(Stack::one(1));
    visit(&mut l, &mut w, 7, HOME);
    assert!(depot(&l).is_none());
    assert_ne!(l.brains[&id].plan.destination, DEPOT);
}

#[test]
fn duplicate_is_fresh_and_both_cooldowns_survive_reloading() {
    for mode in [Mode::Survival, Mode::Creative] {
        let (mut l, mut w, id) = pen();
        play(&mut l, &mut w);
        give(&mut l, Stack::one(1));
        pile(&mut l, Stack::one(1), NEST, 20);
        visit(&mut l, &mut w, 8, HOME);
        assert_eq!(
            l.visible(HOME)[0].allay(),
            crate::life::AllayPose {
                holding: true,
                delivering: true,
                dancing: true,
                ready: true
            }
        );
        let mut guest = actor(
            8,
            Some(Stack {
                id: 655,
                count: 2,
                meta: 0,
            }),
        );
        guest.mode = mode;
        press(&mut l, &mut w, &mut guest, RepeatUse);
        assert_eq!(l.entities.len(), 1);
        press(&mut l, &mut w, &mut guest, Use);
        assert_eq!(l.entities.len(), 2);
        assert_eq!(
            guest.pack.items.belt[0].unwrap().count,
            if mode == Mode::Creative { 2 } else { 1 }
        );
        let child = l.next_id;
        assert!(matches!(l.entities[1].body, Body::Creature(Allay)));
        assert_eq!(l.entities[1].at, l.entities[0].at);
        assert_eq!(
            l.allay_pose(id),
            crate::life::AllayPose {
                holding: true,
                delivering: true,
                dancing: true,
                ready: false
            }
        );
        assert_eq!(
            l.allay_pose(child),
            crate::life::AllayPose {
                holding: false,
                delivering: false,
                dancing: false,
                ready: false
            }
        );
        assert_eq!(l.allay_stacks().count(), 2);
        l = save(&l);
        assert!(!l.duplicate_allay(&w, &mut guest, 0, 0));
        assert!(!l.duplicate_allay(&w, &mut guest, 0, 1));
        for tick in 1..=6000 {
            for e in &mut l.entities {
                e.at = NEST;
            }
            visit(&mut l, &mut w, 8, HOME);
            if tick == 5999 {
                l = save(&l);
            }
            for target in [id, child] {
                assert_eq!(l.allay_pose(target).ready, tick == 6000);
            }
        }
        assert_eq!(
            l.allay_pose(id),
            crate::life::AllayPose {
                holding: true,
                delivering: true,
                dancing: false,
                ready: true
            }
        );
        assert_eq!(
            l.allay_pose(child),
            crate::life::AllayPose {
                holding: false,
                delivering: false,
                dancing: false,
                ready: true
            }
        );
        assert!(!l.duplicate_allay(&w, &mut guest, 0, 0));
        play(&mut l, &mut w);
        visit(&mut l, &mut w, 8, HOME);
        assert!(l.duplicate_allay(&w, &mut guest, 0, 0));
        assert_eq!(l.entities.len(), 3);
    }
}

#[test]
fn dance_stops_on_damage_distance_or_ejection_and_ordinary_shards_remain_samples() {
    let (mut l, mut w, id) = pen();
    let mut a = actor(7, Some(Stack::one(655)));
    press(&mut l, &mut w, &mut a, Use);
    assert_eq!(l.allay_sample(id), Some(Stack::one(655)));
    assert_eq!(l.entities.len(), 1);
    play(&mut l, &mut w);
    l.entities[0].at = [13.5, 100.5, -1.5];
    visit(&mut l, &mut w, 8, HOME);
    assert_eq!(
        l.allay_pose(id),
        crate::life::AllayPose {
            holding: true,
            delivering: false,
            dancing: true,
            ready: true
        }
    );
    l.entities[0].at[0] = 13.6;
    visit(&mut l, &mut w, 8, HOME);
    assert_eq!(
        l.allay_pose(id),
        crate::life::AllayPose {
            holding: true,
            delivering: false,
            dancing: false,
            ready: true
        }
    );
    l.entities[0].at = NEST;
    visit(&mut l, &mut w, 8, HOME);
    let mut guest = actor(8, Some(Stack::one(655)));
    l.furnishings.records.clear();
    assert!(!l.duplicate_allay(&w, &mut guest, 0, 0));
    visit(&mut l, &mut w, 8, HOME);
    assert_eq!(
        l.allay_pose(id),
        crate::life::AllayPose {
            holding: true,
            delivering: false,
            dancing: false,
            ready: true
        }
    );
    play(&mut l, &mut w);
    visit(&mut l, &mut w, 8, HOME);
    assert_eq!(
        l.allay_pose(id),
        crate::life::AllayPose {
            holding: true,
            delivering: false,
            dancing: true,
            ready: true
        }
    );
    l.entities[0].health -= 1;
    assert!(!l.duplicate_allay(&w, &mut guest, 0, 0));
    visit(&mut l, &mut w, 8, HOME);
    assert_eq!(
        l.allay_pose(id),
        crate::life::AllayPose {
            holding: true,
            delivering: false,
            dancing: false,
            ready: true
        }
    );
    assert_eq!(guest.pack.items.belt[0], Some(Stack::one(655)));
}

#[test]
fn allay_hears_the_nearest_unblocked_chime_at_emission_across_a_seam() {
    let source = [16, 101, -2];
    let closer = [12, 101, -2];
    for (range, travel) in [(15.99, 15), (16., 16), (16.01, 0)] {
        for order in [vec![source], vec![source, closer], vec![closer, source]] {
            for damped in [false, true] {
                let (mut l, mut w, id) = pen();
                l.entities[0].at = [16.5 - range, 101.14, -1.5];
                w.set(16, 101, -2, Block::NoteBlock);
                w.set(16, 102, -2, Block::Air);
                w.set(12, 101, -2, Block::NoteBlock);
                w.set(
                    15,
                    101,
                    -2,
                    if damped {
                        Block::from_launch_id(35).unwrap()
                    } else {
                        Block::Stone
                    },
                );
                for &p in &order {
                    l.play_note(&mut w, p, 5);
                }
                let (arrival, target) = if order.len() > 1 {
                    (if range < 16. { 11 } else { 12 }, [12.5, 102.5, -1.5])
                } else {
                    (if damped { 0 } else { travel }, [16.5, 102.5, -1.5])
                };
                l = save(&l);
                for turn in 1..=17 {
                    visit(&mut l, &mut w, 7, HOME);
                    if turn == 1 && order.len() == 1 && arrival > 0 {
                        // A later strike must not overtake one already in flight.
                        l.play_note(&mut w, closer, 9);
                    }
                    assert_eq!(
                        l.families.allays[&id].rhythm.depot(),
                        (arrival > 0 && turn >= arrival).then_some(target),
                        "{range} {order:?} {damped} turn {turn}"
                    );
                }
            }
        }
    }
}

#[test]
fn allay_keeps_the_route_and_cargo_while_only_the_depot_column_is_absent() {
    let note = [16, 101, -2];
    let target = [16.5, 102.5, -1.5];
    let pos = rustcraft_voxel::ChunkPos::at(16, -2);
    for removed in [false, true] {
        let (mut l, mut w, id) = pen();
        let item = Stack::one(1);
        give(&mut l, item);
        for x in 13..=17 {
            for y in 100..=105 {
                w.set(x, y, -2, Block::Air);
            }
        }
        w.set(16, 101, -2, Block::NoteBlock);
        let home = [14.5, 100., -1.5];
        l.entities[0].at = [14.5, 101.14, -1.5];
        l.play_note(&mut w, note, 5);
        visit(&mut l, &mut w, 7, home);
        l = save(&l);
        l.families.allays.get_mut(&id).unwrap().cargo = Some(item);
        w.unload(pos);
        for _ in 0..3 {
            visit(&mut l, &mut w, 7, home);
            let c = &l.families.allays[&id];
            assert_eq!(c.rhythm.depot(), Some(target));
            assert_eq!(c.cargo, Some(item));
            assert!(w.loaded(pos).is_none());
        }
        l = save(&l);
        w.set(
            16,
            101,
            -2,
            if removed {
                Block::Air
            } else {
                Block::NoteBlock
            },
        );
        visit(&mut l, &mut w, 7, home);
        let c = &l.families.allays[&id];
        assert_eq!(c.rhythm.depot(), (!removed).then_some(target));
        assert_eq!(c.cargo, None);
        assert_eq!(l.brains[&id].plan.destination == target, !removed);
        assert_eq!(
            l.entities
                .iter()
                .filter(|e| matches!(e.body,Body::Drop(s) if s==item))
                .count(),
            1
        );
    }
}

#[test]
fn a_player_delivery_checks_the_block_directly_under_the_actual_target() {
    use crate::progress::Goal as Award;

    for prone in [false, true] {
        let (mut l, mut w, id) = pen();
        let cake = Stack::one(354);
        give(&mut l, cake);
        l.families.allays.get_mut(&id).unwrap().cargo = Some(cake);
        w.set(0, 101, 0, Block::NoteBlock);
        l.entities[0].at = [0.5, 102.1, -1.5];
        let mut player = Observer::at([0.5, 102., 0.5]);
        player.owner = 7;
        player.position_only = false;
        if prone {
            player.height = rustcraft_voxel::player::PRONE_HEIGHT;
            player.eye = above(player.feet, rustcraft_voxel::player::PRONE_EYE);
        }
        l.time += 1;
        l.wildlife_step(&mut w, &[player]);
        let courier = &l.families.allays[&id];
        assert!(courier.rhythm.depot().is_none());
        assert!(courier.cargo.is_none());
        let mut owner = actor(7, None);
        l.deliver_progress(&mut owner);
        assert_eq!(owner.journal.has(Award::AllayCake), prone);
    }
}

#[test]
fn cake_requires_note_delivery_and_retrieval_credits_the_actual_collector() {
    use crate::progress::Goal as Award;
    for item in [354, 1] {
        let (mut l, mut w, _) = pen();
        w.set(3, 101, -2, Block::NoteBlock);
        give(&mut l, Stack::one(item));
        l.play_note(&mut w, NOTE, 9);
        for _ in 0..3 {
            visit(&mut l, &mut w, 7, HOME);
        }
        let mut owner = actor(7, None);
        l.record_progress(&mut owner, HOME);
        assert!(!owner.journal.has(Award::AllayCake));
        let at = [2., 102., -1.5];
        l.entities[0].at = at;
        pile(&mut l, Stack::one(item), at, 11);
        visit(&mut l, &mut w, 7, HOME);
        l = save(&l);
        l.record_progress(&mut owner, HOME);
        assert_eq!(owner.journal.has(Award::AllayCake), item == 354);
        assert!(!owner.journal.has(Award::AllayDelivery));
        let e = l
            .entities
            .iter_mut()
            .find(|e| matches!(e.body, Body::Drop(_)))
            .unwrap();
        e.age = 15;
        let feet = e.at;
        let mut collector = actor(8, None);
        l.collect_drops(&mut collector, feet);
        assert!(collector.journal.has(Award::AllayDelivery));
        assert!(!collector.journal.has(Award::AllayCake));
    }
}
