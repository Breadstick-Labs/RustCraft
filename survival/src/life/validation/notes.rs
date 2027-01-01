//! Command timing, saved pitch and transient sound are independent.
use super::*;
use rustcraft_voxel::machines::{Instrument, Note};

const P: Cell = [15, 116, 0];
const HIT: Aim = Aim {
    feet: [15.5, 115., 3.5],
    hit: Some((P, [15, 116, 1])),
    ..AIM
};

fn setup(w: &mut World, base: Block, cover: Block) -> Life {
    w.set(15, 115, 0, base);
    w.set(15, 116, 0, Block::NoteBlock);
    w.set(15, 117, 0, cover);
    Life::default()
}

#[test]
fn every_base_tunes_through_a_save_even_when_covered() {
    let mut w = World::new(33);
    for &base in Block::ALL {
        let mut pitches = Vec::new();
        let mut totals = Vec::new();
        let mut voice = None;
        let brass = [
            Instrument::Trumpet,
            Instrument::ExposedTrumpet,
            Instrument::WeatheredTrumpet,
            Instrument::OxidizedTrumpet,
        ];
        match base.launch_id() {
            218 => assert_eq!(Instrument::above(base), Instrument::Drum),
            221 | 226..=229 => assert_eq!(Instrument::above(base), Instrument::Harp),
            219 | 220 | 224 | 225 => assert_eq!(
                Instrument::above(base),
                brass[usize::from(base.variant() % 4)]
            ),
            _ => {}
        }

        for cover in [Block::Air, Block::Glass, Block::Stone, Block::Water] {
            let mut l = setup(&mut w, base, cover);
            let mut a = Explorer::default();
            let mut total = 0;
            for n in 1..=26 {
                l.time += 1;
                let was_powered = l.machines.signal(P) > 0;
                l.step_machines(&mut w, &[]);
                // A powered base can play the previous pitch on a rising edge
                // before this tick's independent tuning command.
                let rising = !was_powered && l.machines.signal(P) > 0 && cover == Block::Air;
                let triggered = l
                    .notes
                    .iter()
                    .filter(|note| note.tick == l.time)
                    .collect::<Vec<_>>();
                assert_eq!(
                    triggered.len(),
                    usize::from(rising),
                    "{base:?} {cover:?} step {n}"
                );
                if rising {
                    assert_eq!((triggered[0].at, triggered[0].pitch), (P, (n - 1) % 25));
                }
                let before = l.notes.len();
                l.act(&mut w, &mut a, HIT, false, Some(Command::Use));
                let pitch = n % 25;
                assert_eq!(l.machines.note_pitch(P), pitch);
                let now = &l.notes[before..];
                assert!(now.iter().all(|note| note.tick == l.time));
                total += now.len();
                if cover == Block::Air {
                    assert_eq!(now.len(), 1);
                    assert_eq!((now[0].at, now[0].pitch), (P, pitch));
                    pitches.push(now[0].pitch);
                    assert_eq!(*voice.get_or_insert(now[0].instrument), now[0].instrument);
                } else {
                    assert!(now.is_empty());
                }
                if n == 12 {
                    l = reload(&l);
                    assert!(l.notes.is_empty());
                    assert_eq!(l.machines.note_pitch(P), 12);
                }
            }
            totals.push(total);
            w.set(15, 117, 0, Block::Air);
            l.time += 1;
            l.step_machines(&mut w, &[]);
            l.act(&mut w, &mut a, HIT, true, Some(Command::Attack));
            let taps = l
                .notes
                .iter()
                .filter(|n| n.tick == l.time)
                .collect::<Vec<_>>();
            assert_eq!(taps.len(), 1);
            assert_eq!((taps[0].pitch, Some(taps[0].instrument)), (1, voice));
        }
        assert_eq!(totals, [26, 0, 0, 0]);
        record(
            "note_base",
            base.state_id(),
            json!({
                "name":format!("{base:?}"), "material":base.launch_id(), "instrument":voice.unwrap(),
                "pitches":pitches, "events":totals, "uncovered":1, "saved":12
            }),
        );
    }
}

#[test]
fn fresh_presses_play_without_retuning_or_interrupting_mining() {
    let mut w = World::new(33);
    for mode in [Mode::Survival, Mode::Hardcore, Mode::Creative] {
        let mut l = setup(&mut w, Block::WoodenSlab, Block::Air);
        let mut a = Explorer {
            mode,
            ..Default::default()
        };
        l.act(&mut w, &mut a, HIT, false, Some(Command::Use));
        // Edits after the command must not change the sound it produced.
        w.set(15, 115, 0, Block::NetherStairs);
        for (tick, mining, cmd) in [
            (1, false, Some(Command::RepeatUse)),
            (2, true, Some(Command::Attack)),
            (3, true, Some(Command::EndMeal)),
            (4, true, Some(Command::Attack)),
            (5, false, None),
            (6, true, None),
        ] {
            l.time = tick;
            l.step_machines(&mut w, &[]);
            l.act(&mut w, &mut a, HIT, mining, cmd);
            if mode == Mode::Creative {
                if tick == 2 {
                    assert_eq!(at(&mut w, P), Block::Air);
                    assert_eq!(l.machines.note_pitch(P), 0);
                    break;
                }
            } else if tick == 4 {
                assert!((a.progress - 3. / 24.).abs() < 0.001);
            }
        }
        let ticks: Vec<_> = l.notes.iter().map(|n| n.tick).collect();
        assert_eq!(l.notes[0].instrument, Instrument::Bass);
        assert!(
            l.notes[1..]
                .iter()
                .all(|n| n.instrument == Instrument::Drum)
        );
        assert!(l.notes.iter().all(|n| n.pitch == 1));
        if mode == Mode::Creative {
            assert_eq!(ticks, [0]);
        } else {
            assert_eq!(ticks, [0, 2, 4, 6]);
            assert_eq!(l.machines.note_pitch(P), 1);
        }
        record(
            "note_trigger",
            format!("{mode:?}"),
            json!({"ticks":ticks,"setting":l.machines.note_pitch(P)}),
        );
    }
}

#[test]
fn power_rises_play_once_after_reload_and_uncovering_does_not_retrigger() {
    let mut w = World::new(33);
    let mut l = setup(&mut w, Block::GlassPane, Block::Air);
    let lever = [16, 116, 0];
    w.set(16, 115, 0, Block::Stone);
    w.set(16, 116, 0, Block::Lever);
    l.machines.edit(&mut w, lever, [0.; 3], [0, -1, 0]);
    l.act(
        &mut w,
        &mut Explorer::default(),
        HIT,
        false,
        Some(Command::Use),
    );
    let mut ticks = Vec::new();
    for tick in 1..=10 {
        l.time = tick;
        if tick == 2 {
            l = reload(&l);
            assert!(l.notes.is_empty());
        }
        if tick == 4 || tick == 6 {
            w.set(
                15,
                117,
                0,
                if tick == 4 { Block::Glass } else { Block::Air },
            );
            l.machines.neighbor_change([15, 117, 0]);
        }
        if [1, 3, 5, 7, 9].contains(&tick) {
            assert!(l.machines.interact(&mut w, lever, tick));
        }
        l.step_machines(&mut w, &[]);
        assert_eq!(
            l.machines.signal(P) > 0,
            matches!(tick, 1 | 2 | 5 | 6 | 9 | 10)
        );
        for n in l.notes.iter().filter(|n| n.tick == tick) {
            assert_eq!((n.at, n.pitch, n.instrument), (P, 1, Instrument::Hat));
            ticks.push(tick);
        }
    }
    assert_eq!(ticks, [1, 9]);
    record(
        "note_trigger",
        "power",
        json!({"ticks":ticks,"setting":l.machines.note_pitch(P)}),
    );
}

#[test]
fn a_distant_bank_cannot_consume_a_local_listeners_budget() {
    let mut w = World::new(33);
    let mut l = setup(&mut w, Block::Sand, Block::Air);
    for x in 128..384 {
        w.set(x, 116, 0, Block::NoteBlock);
        w.set(x, 117, 0, Block::Air);
        assert!(l.machines.interact(&mut w, [x, 116, 0], 0));
    }
    l.step_machines(&mut w, &[]);
    l.act(
        &mut w,
        &mut Explorer::default(),
        HIT,
        false,
        Some(Command::Use),
    );
    assert_eq!(l.notes.len(), 257);
    let hear = |tick| {
        Note::audible(&l.notes, tick, HIT.feet)
            .map(|(note, _)| note)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        hear(0),
        [Note {
            at: P,
            tick: 0,
            pitch: 1,
            instrument: Instrument::Snare
        }]
    );
    assert_eq!(hear(9), hear(0));
    assert!(hear(10).is_empty());
    record(
        "note_trigger",
        "range",
        json!({"events":l.notes.len(),"local":[hear(0).len(),hear(9).len(),hear(10).len()]}),
    );
}

#[test]
fn record_notes_in_range_do_not_depend_on_a_second_listener() {
    let mut w = World::new(33);
    w.set(15, 116, 0, Block::Jukebox);
    let farther = [55.5, 116.5, 0.5];
    for players in [&[farther][..], &[farther, HIT.feet][..]] {
        let mut l = Life::default();
        l.furnishings.records.insert(
            P,
            crate::furnishings::Record {
                disc: 2256,
                started: 0,
            },
        );
        l.time = 5;
        l.tick_furnishings(&mut w, players);
        assert_eq!(l.notes.len(), 1);
        assert_eq!(Note::audible(&l.notes, 5, farther).count(), 1);
    }
}

#[test]
fn placing_a_head_changes_the_next_call_but_keeps_the_tuned_pitch() {
    use rustcraft_voxel::machines::HeadSound;
    let mut w = World::new(33);
    let mut l = setup(&mut w, Block::Clay, Block::Air);
    let mut a = Explorer::default();
    l.act(&mut w, &mut a, HIT, false, Some(Command::Use));
    assert_eq!(l.notes.last().unwrap().instrument, Instrument::Flute);
    let top = [15, 117, 0];
    let place = Aim {
        hit: Some((P, top)),
        can_place: true,
        ..HIT
    };
    a.pack.items.belt[HIT.slot] = Some(Stack::one(4326));
    l.act(&mut w, &mut a, place, false, Some(Command::Use));
    assert_eq!(at(&mut w, top).head().unwrap().base, Block::ZombieHead);
    assert!(a.pack.items.belt[HIT.slot].is_none());
    assert_eq!(l.machines.note_pitch(P), 1);
    assert_eq!(l.notes.len(), 1);
    let mut l = reload(&l);
    l.act(&mut w, &mut a, HIT, false, Some(Command::Use));
    assert_eq!(l.machines.note_pitch(P), 2);
    assert_eq!(
        l.notes[0].instrument,
        Instrument::Imitate(HeadSound::Zombie)
    );
    w.set(15, 117, 0, Block::Air);
    l.play_note(&mut w, P, l.machines.note_pitch(P));
    assert_eq!(l.notes[1].instrument, Instrument::Flute);
    assert_eq!(l.notes[1].pitch, 2);
}

#[test]
fn crouching_uses_either_building_hand_against_a_note_without_retuning_it() {
    let top = [15, 117, 0];
    let side = [15, 116, 1];
    for (offhand, stack, target, expected) in [
        (false, Stack::one(1), top, Block::Stone),
        (false, Stack::one(1), side, Block::Stone),
        (true, Stack::one(4326), top, Block::ZombieHead),
        (true, Stack::one(1), side, Block::Stone),
    ] {
        let mut w = World::new(33);
        let mut l = setup(&mut w, Block::Clay, Block::Air);
        let mut a = Explorer::default();
        let mut view = rustcraft_voxel::player::Player::new(w.seed());
        view.feet = HIT.feet;
        view.sneaking = true;
        // Empty hands still tune while sneaking.
        l.act_from(&mut w, &mut a, HIT, false, Some(Command::Use), Some(&view));
        assert_eq!(l.machines.note_pitch(P), 1);
        a.pack.items.belt[HIT.slot] = (!offhand).then_some(stack);
        a.gear.offhand = offhand.then_some(stack);
        let aim = Aim {
            hit: Some((P, target)),
            can_place: true,
            ..HIT
        };
        let out = l.act_from(&mut w, &mut a, aim, false, Some(Command::Use), Some(&view));
        assert_eq!(out.changed, Some(target));
        assert_eq!(a.interaction.hand == crate::life::Hand::Off, offhand);
        assert!(a.pack.items.belt[HIT.slot].is_none());
        assert!(a.gear.offhand.is_none());
        assert_eq!(l.machines.note_pitch(P), 1);
        assert_eq!(l.notes.len(), 1);
        let placed = at(&mut w, target);
        assert_eq!(placed.head().map_or(placed, |h| h.base), expected);
    }
}

#[test]
fn a_normal_side_press_with_a_head_still_tunes_the_note() {
    let mut w = World::new(33);
    let mut l = setup(&mut w, Block::Clay, Block::Air);
    let mut a = Explorer::default();
    let stack = Stack::one(4326);
    a.pack.items.belt[HIT.slot] = Some(stack);
    let side = Aim {
        can_place: true,
        ..HIT
    };
    let out = l.act(&mut w, &mut a, side, false, Some(Command::Use));
    assert_eq!(out.changed, None);
    assert_eq!(l.machines.note_pitch(P), 1);
    assert_eq!(l.notes.last().unwrap().instrument, Instrument::Flute);
    assert_eq!(a.pack.items.belt[HIT.slot], Some(stack));
}
