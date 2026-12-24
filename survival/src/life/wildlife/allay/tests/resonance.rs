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
        assert_eq!(l.visible(HOME)[0].fleece, 15);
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
        assert_eq!(l.allay_flags(id), 7);
        assert_eq!(l.allay_flags(child), 0);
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
                assert_eq!(l.allay_flags(target) & 8 != 0, tick == 6000);
            }
        }
        assert_eq!(l.allay_flags(id), 11);
        assert_eq!(l.allay_flags(child), 8);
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
    assert_eq!(l.allay_flags(id), 13);
    l.entities[0].at[0] = 13.6;
    visit(&mut l, &mut w, 8, HOME);
    assert_eq!(l.allay_flags(id), 9);
    l.entities[0].at = NEST;
    visit(&mut l, &mut w, 8, HOME);
    let mut guest = actor(8, Some(Stack::one(655)));
    l.furnishings.records.clear();
    assert!(!l.duplicate_allay(&w, &mut guest, 0, 0));
    visit(&mut l, &mut w, 8, HOME);
    assert_eq!(l.allay_flags(id), 9);
    play(&mut l, &mut w);
    visit(&mut l, &mut w, 8, HOME);
    assert_eq!(l.allay_flags(id), 13);
    l.entities[0].health -= 1;
    assert!(!l.duplicate_allay(&w, &mut guest, 0, 0));
    visit(&mut l, &mut w, 8, HOME);
    assert_eq!(l.allay_flags(id), 9);
    assert_eq!(guest.pack.items.belt[0], Some(Stack::one(655)));
}
