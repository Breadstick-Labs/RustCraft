use super::*;
use Block::*;

fn offset(p: Cell, d: Cell, n: i32) -> Cell {
    std::array::from_fn(|i| p[i] + d[i] * n)
}

#[test]
fn switching_live_wire_feeds_preserves_light_and_actions() {
    let mut w = World::new(98);
    for (direction, d) in SIDES {
        let side = [d[2], 0, -d[0]];
        let center = seam(d, 0);
        // The passing line powers its support. All three receivers sample
        // that same cube, including when the last unit of power changes hands.
        let support = offset(center, DOWN, 1);
        let note = offset(support, side, -1);
        let load = offset(support, side, 1);
        let gauge = offset(support, DOWN, 1);
        for (first, second) in [(1, 1), (2, 15), (15, 5), (15, 15)] {
            for reverse in [false, true] {
                let a = seam(d, first);
                let b = seam(d, -second);
                let mut m = Machines::default();
                place(&mut w, &mut m, support, Stone, d);
                for i in -second + 1..first {
                    place(&mut w, &mut m, seam(d, i), RedstoneWire, d);
                }
                for p in [a, b] {
                    place(&mut w, &mut m, p, Lever, d);
                }
                place(&mut w, &mut m, note, NoteBlock, d);
                place(&mut w, &mut m, gauge, Trapdoor, d);
                place(&mut w, &mut m, load, Dispenser, side);
                for meta in [1, 2, 3] {
                    assert!(m.load_dispenser(&mut w, load, 35, meta, 64));
                }
                let mut events = Vec::new();
                for t in 0..=20 {
                    match t {
                        0 => assert!(m.interact(&mut w, a, t)),
                        8 => {
                            for p in if reverse { [b, a] } else { [a, b] } {
                                assert!(m.interact(&mut w, p, t));
                            }
                            resume(&mut m);
                        }
                        12 | 13 => assert!(m.interact(&mut w, b, t)),
                        16 => resume(&mut m),
                        _ => (),
                    }
                    m.tick(&mut w, t);
                    let expected = match t {
                        0..=7 => 16 - first,
                        12 => 0,
                        _ => 16 - second,
                    } as u8;
                    assert_eq!(m.signal(center), expected);
                    assert_eq!(m.adjacent(&mut w, gauge), expected);
                    assert_eq!(read(&mut w, gauge).is_open_trapdoor(), expected > 0);
                    assert_eq!(read(&mut w, center) == LitWire, expected > 0);
                    for changed in m.take_changes() {
                        if t == 8 {
                            assert_ne!(changed, center);
                            if first == second {
                                assert_ne!(changed, gauge);
                            }
                        }
                    }
                    for effect in m.take_effects() {
                        match effect {
                            Effect::Note { at, .. } if at == note => events.push((t, 0)),
                            Effect::Dispense { item: 35, meta, .. } => events.push((t, meta)),
                            _ => panic!("{effect:?}"),
                        }
                    }
                }
                assert_eq!(events, [(0, 0), (4, 1), (13, 0), (17, 2)]);
                let ticks_for = |note| {
                    events
                        .iter()
                        .filter(|(_, meta)| (*meta == 0) == note)
                        .map(|(tick, _)| *tick)
                        .collect::<Vec<_>>()
                };
                record(
                    "wire_transfer",
                    format!("{direction}/{first}/{second}/{reverse}"),
                    json!({"note_ticks":ticks_for(true),"dispense_ticks":ticks_for(false),
                              "final_strength":m.signal(center)}),
                );
                place(&mut w, &mut m, load, Air, d);
                resume(&mut m);
                assert_eq!(m.take_spills(), [(load, 35, 3, 1)]);
            }
        }
    }
}

#[test]
fn a_delayed_branch_can_take_over_a_load_on_its_deadline() {
    let mut w = World::new(89);
    for (direction, d) in SIDES {
        let cross = [d[2], 0, -d[0]];
        let at = |x, z| offset(seam(d, x), cross, z);
        for width in [3, 4, 5] {
            let mut m = Machines::default();
            place(&mut w, &mut m, at(0, 0), Lever, d);
            for i in 1..=5 {
                place(&mut w, &mut m, at(i, 0), RedstoneWire, d);
            }
            for (x, z) in [(1, 1), (1, 2), (4, 2), (5, 2), (6, 2), (6, 1)] {
                place(&mut w, &mut m, at(x, z), RedstoneWire, d);
            }
            for i in [2, 3] {
                place(&mut w, &mut m, at(i, 2), Repeater, d);
            }
            let load = at(6, 0);
            place(&mut w, &mut m, load, Dispenser, d);
            for id in [4, 5] {
                assert!(m.load_dispenser(&mut w, load, id, 0, 64));
            }
            let mut actions = Vec::new();
            for t in 0..=14 {
                if t == 0 || t == width {
                    assert!(m.interact(&mut w, at(0, 0), t));
                }
                if t == 4 || t == 6 {
                    resume(&mut m);
                }
                m.tick(&mut w, t);
                for e in m.take_effects() {
                    if let Effect::Dispense { item, .. } = e {
                        actions.push((t, item));
                    }
                }
            }
            record(
                "wire_branch",
                format!("{direction}/{width}"),
                json!({"dispense_ticks":actions.iter().map(|(t,_)| t).collect::<Vec<_>>()}),
            );
            // A true one-step gap ends exactly on the first action's deadline.
            assert_eq!(
                actions,
                if width == 3 {
                    vec![(4, 4), (8, 5)]
                } else {
                    vec![(4, 4)]
                }
            );
        }
    }
}

#[test]
fn facing_side_repeaters_cancel_pending_edges_and_hold_either_output() {
    let mut w = World::new(526);
    for (direction, d) in SIDES {
        let p = seam(d, 0);
        let rear = seam(d, -1);
        for sign in [-1, 1] {
            let side = [sign * d[2], 0, -sign * d[0]];
            let lock = offset(p, side, 1);
            for inward in [false, true] {
                let f = if inward { side.map(|i| -i) } else { d };
                let switch = offset(lock, f, -1);
                let mut m = Machines::default();
                for (at, b, dir) in [
                    (p, Repeater, d),
                    (rear, Lever, d),
                    (lock, Repeater, f),
                    (switch, Lever, f),
                ] {
                    place(&mut w, &mut m, at, b, dir);
                }
                assert!(m.interact(&mut w, p, 0)); // four ticks
                let mut high = Vec::new();
                for t in 0..=32 {
                    if t == 0 || t == 16 {
                        assert!(m.interact(&mut w, rear, t));
                    }
                    if matches!(t, 1 | 6 | 15 | 22) {
                        assert!(m.interact(&mut w, switch, t));
                    }
                    if matches!(t, 3 | 5 | 8 | 17 | 23 | 25) {
                        resume(&mut m);
                    }
                    m.tick(&mut w, t);
                    assert_eq!(
                        m.signal(lock) > 0,
                        (3..8).contains(&t) || (17..24).contains(&t)
                    );
                    assert_eq!(read(&mut w, lock), Block::repeater(f, m.signal(lock) > 0));
                    let expected = if inward { 12..28 } else { 4..20 };
                    assert_eq!(read(&mut w, p), Block::repeater(d, expected.contains(&t)));
                    if m.signal(p) > 0 {
                        high.push(t);
                    }
                    assert_eq!(m.signal(p) > 0, expected.contains(&t), "{d:?} tick {t}");
                }
                record(
                    "repeater_lock",
                    format!("{direction}/{sign}/{inward}"),
                    json!({"high_from":high.first(),"low_after":high.last().map(|t|t+1),"high_ticks":high.len()}),
                );
            }
        }
    }
}

#[test]
fn restoring_rear_power_before_a_falling_deadline_keeps_the_repeater_high() {
    let mut w = World::new(526);
    for (direction, d) in SIDES {
        let input = seam(d, -1);
        let p = seam(d, 0);
        for setting in 0..4 {
            let mut m = Machines::default();
            place(&mut w, &mut m, input, Lever, d);
            place(&mut w, &mut m, p, Repeater, d);
            for _ in 0..setting {
                assert!(m.interact(&mut w, p, 0));
            }
            let delay = 2 * (setting + 1);
            let mut high = Vec::new();
            for t in 0..=35 {
                if matches!(t, 0 | 12 | 13 | 25) {
                    assert!(m.interact(&mut w, input, t));
                }
                if matches!(t, 13 | 14 | 26) {
                    resume(&mut m);
                }
                m.tick(&mut w, t);
                if m.signal(p) > 0 {
                    high.push(t);
                }
                assert_eq!(m.signal(p) > 0, (delay..25 + delay).contains(&t));
            }
            record(
                "repeater_gap",
                format!("{direction}/{delay}"),
                json!({"high_from":high.first(),"low_after":high.last().map(|t|t+1),"high_ticks":high.len()}),
            );
        }
    }
}

#[test]
fn a_returning_pulse_meets_the_switch_once_per_period() {
    let mut w = World::new(523);
    for (direction, d) in SIDES {
        for sign in [-1, 1] {
            let side = [sign * d[2], 0, -sign * d[0]];
            let at = |x, z| offset(seam(d, x), side, z);
            for delay in [2, 8] {
                let period = delay * 4;
                for width in [1, period - 1, period, period + 1] {
                    let mut m = Machines::default();
                    for (x, z) in [(0, 0), (2, 0), (0, 2), (2, 2)] {
                        place(&mut w, &mut m, at(x, z), RedstoneWire, d);
                    }
                    for (x, z, f) in [
                        (1, 0, d),
                        (2, 1, side),
                        (1, 2, d.map(|i| -i)),
                        (0, 1, side.map(|i| -i)),
                    ] {
                        place(&mut w, &mut m, at(x, z), Repeater, f);
                        for _ in 1..delay / 2 {
                            assert!(m.interact(&mut w, at(x, z), 0));
                        }
                    }
                    place(&mut w, &mut m, at(-1, 0), Lever, d);
                    // Sample the corner through its support without adding
                    // a dust branch or another tick to the loop.
                    let support = offset(at(2, 2), DOWN, 1);
                    let note = offset(support, d, 1);
                    place(&mut w, &mut m, support, Stone, d);
                    place(&mut w, &mut m, note, NoteBlock, d);
                    let mut notes = Vec::new();
                    for t in 0..period * 3 {
                        if t == 0 || t == width {
                            assert!(m.interact(&mut w, at(-1, 0), t));
                        }
                        if t == period || t == width || t == period + 1 {
                            resume(&mut m);
                        }
                        m.tick(&mut w, t);
                        if t >= period && width >= period - 1 {
                            assert_eq!(m.signal(at(0, 0)), 15);
                        }
                        for e in m.take_effects() {
                            if let Effect::Note { at, .. } = e {
                                assert_eq!(at, note);
                                notes.push(t);
                            }
                        }
                    }
                    record(
                        "repeater_loop",
                        format!("{direction}/{sign}/{delay}/{width}"),
                        json!({"note_ticks":notes}),
                    );
                    let first = 2 * delay;
                    assert_eq!(
                        notes,
                        if width == 1 {
                            vec![first, first + period, first + 2 * period]
                        } else {
                            vec![first]
                        }
                    );
                }
            }
        }
    }
}

#[test]
fn a_torch_samples_its_mount_after_an_equal_deadline_in_every_direction() {
    let mut w = World::new(175);
    for (direction, d) in SIDES {
        let mut m = Machines::default();
        let [lever, relay, mount, torch, note] = [-2, -1, 0, 1, 2].map(|i| seam(d, i));
        place(&mut w, &mut m, lever, Lever, d);
        place(&mut w, &mut m, relay, Repeater, d);
        place(&mut w, &mut m, mount, Stone, d);
        w.set(torch[0], torch[1], torch[2], RedstoneTorch);
        m.edit(&mut w, torch, [0.; 3], d.map(|n| -n));
        place(&mut w, &mut m, note, NoteBlock, d);
        let mut actions = Vec::new();
        for t in 0..=18 {
            if matches!(t, 0 | 6 | 8 | 12) {
                assert!(m.interact(&mut w, lever, t));
            }
            if matches!(t, 2 | 10 | 14) {
                resume(&mut m);
            }
            m.tick(&mut w, t);
            assert_eq!(m.signal(torch) > 0, t >= 16);
            assert_eq!(read(&mut w, torch) == RedstoneTorch, t >= 16);
            for e in m.take_effects() {
                if matches!(e, Effect::Note { .. }) {
                    actions.push(t);
                }
            }
        }
        assert_eq!(actions, [16]);
        record("inverter_return", direction, json!({"note_ticks":actions}));
    }
}

#[test]
fn unfinished_lines_survive_a_checkpoint_before_the_receiver_runs() {
    let mut w = World::new(4);
    let mut m = Machines::default();
    let lever = [-1, 116, 0];
    let note = [0, 115, -1];
    place(&mut w, &mut m, lever, Lever, EAST);
    place(&mut w, &mut m, [0, 115, 0], Stone, EAST);
    place(&mut w, &mut m, note, NoteBlock, EAST);
    // A bank of idle wires plus a live corner exceeds one work budget.
    for x in 0..91 {
        for z in 0..91 {
            place(&mut w, &mut m, [x, 116, z], RedstoneWire, EAST);
        }
    }
    assert!(m.interact(&mut w, lever, 0));
    m.tick(&mut w, 0);
    assert!(m.take_effects().is_empty());
    let saved = serde_json::to_vec(&m).unwrap();
    let mut restored: Machines = serde_json::from_slice(&saved).unwrap();
    let mut notes = 0;
    for t in 1..=4 {
        restored.tick(&mut w, t);
        for effect in restored.take_effects() {
            assert!(matches!(effect, Effect::Note { at, .. } if at == note));
            notes += 1;
        }
    }
    assert_eq!(notes, 1);
    assert_eq!(read(&mut w, [0, 116, 0]), LitWire);
    record(
        "wire_resume",
        "over_budget",
        json!({"notes":notes,"wires":91*91,"strength":restored.signal([0,116,0])}),
    );
}

#[test]
fn saved_dust_inputs_stay_compatible_until_the_receiver_is_replaced() {
    for device in [Dispenser, NoteBlock, Piston, StickyPiston, Trapdoor] {
        let mut w = World::new(36);
        let mut m = Machines::default();
        let switch = seam(EAST, -2);
        for i in -2..=1 {
            let p = seam(EAST, i);
            place(&mut w, &mut m, offset(p, DOWN, 1), Stone, EAST);
            let block = if p == switch { Lever } else { RedstoneWire };
            place(&mut w, &mut m, p, block, EAST);
        }
        // Old hatches could read dust below them. The other receivers
        // could read a passing line even when it pointed past their side.
        let side = [0, 0, 1];
        let tap = if device == Trapdoor { [0, 1, 0] } else { side };
        let [old, fresh] = [-1, 0].map(|i| offset(seam(EAST, i), tap, 1));
        for p in [old, fresh] {
            place(&mut w, &mut m, p, device, side);
        }
        let mut saved = serde_json::to_value(&m).unwrap();
        let node = saved["nodes"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|entry| entry[0] == json!(old))
            .unwrap();
        assert_eq!(
            node[1].as_object_mut().unwrap().remove("directed_dust"),
            Some(json!(true))
        );
        let mut m: Machines = serde_json::from_value(saved).unwrap();
        for t in [0, 5, 10] {
            resume(&mut m);
            assert!(m.interact(&mut w, switch, t));
            m.tick(&mut w, t);
            let on = t != 5;
            assert_eq!(m.signal(seam(EAST, 0)), if on { 14 } else { 0 });
            assert_eq!(m.signal(old), if on { 15 } else { 0 }, "{device:?} at {t}");
            assert_eq!(m.signal(fresh), 0, "{device:?} at {t}");
        }
        place(&mut w, &mut m, old, Air, side);
        place(&mut w, &mut m, old, device, side);
        resume(&mut m);
        m.tick(&mut w, 11);
        assert_eq!(m.signal(seam(EAST, -1)), 15);
        assert_eq!(m.signal(old), 0, "replaced {device:?}");
    }
}

#[test]
fn load_legacy_dirty_devices_and_due_work_together() {
    let mut w = World::new(36);
    let mut m = Machines::default();
    let [lever, wire, note, relay] = [-1, 0, 1, 2].map(|i| seam(EAST, i));
    place(&mut w, &mut m, lever, Lever, EAST);
    place(&mut w, &mut m, wire, RedstoneWire, EAST);
    place(&mut w, &mut m, note, NoteBlock, EAST);
    place(&mut w, &mut m, relay, Repeater, EAST);
    // A legacy world kept the axis only in the machine node.
    w.set(relay[0], relay[1], relay[2], Repeater);
    assert!(m.interact(&mut w, lever, 0));
    let mut save = serde_json::to_value(&m).unwrap();
    let obj = save.as_object_mut().unwrap();
    obj.remove("lines");
    obj.remove("receivers");
    obj.insert("dirty".into(), json!([lever, wire, note, relay]));
    // A pre-upgrade deadline could already have been moved to dirty.
    for n in obj["nodes"].as_array_mut().unwrap() {
        if n[0] == json!(relay) {
            n[1]["pending"] = json!([1, 15]);
        }
    }
    let mut m: Machines = serde_json::from_value(save).unwrap();
    for t in 1..=4 {
        m.tick(&mut w, t);
        assert_eq!(m.signal(relay) > 0, t < 3);
        assert_eq!(
            read(&mut w, relay),
            if t < 3 { PoweredRepeater } else { Repeater }
        );
        assert_eq!(m.take_effects().len(), usize::from(t == 1));
        resume(&mut m);
    }
}

#[test]
fn saved_world_handoff_spends_exactly_one_item_and_announces_one_note() {
    use crate::life::{Body, Life};
    for (direction, d) in SIDES {
        let mut w = World::new(71);
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        let side = [d[2], 0, -d[0]];
        let [a, wire, b] = [-1, 0, 1].map(|i| seam(d, i));
        let viewers = [-6, 6].map(|i| offset(wire, d, i).map(|n| n as f32 + 0.5));
        let support = offset(wire, DOWN, 1);
        let note = offset(support, side, -1);
        let load = offset(support, side, 1);
        for (p, block) in [
            (a, Lever),
            (b, Lever),
            (wire, RedstoneWire),
            (load, Dispenser),
            (note, NoteBlock),
        ] {
            w.set(p[0], p[1] - 1, p[2], Stone);
            place(&mut w, &mut life.machines, p, block, side);
        }
        for id in [4, 35] {
            assert!(life.machines.load_dispenser(&mut w, load, id, 0, 64));
        }
        let mut notes = Vec::new();
        for t in 1..=15 {
            if matches!(t, 1 | 5) {
                assert!(life.machines.interact(&mut w, a, life.time));
            }
            if t == 5 {
                assert!(life.machines.interact(&mut w, b, life.time));
            }
            if matches!(t, 5 | 6 | 9) {
                // Store the dirty handoff, its executed action and a point
                // immediately before an erroneous second action would fire.
                let mut terrain = Vec::new();
                w.snapshot().write_to(&mut terrain).unwrap();
                w = World::from_bytes(&terrain).unwrap();
                life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            }
            life.tick(&mut w, &viewers);
            for tone in &life.notes {
                if tone.tick == t {
                    notes.push((t, tone.at));
                }
            }
            let drops: Vec<_> = life
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(s) => Some((s.id, s.count)),
                    _ => None,
                })
                .collect();
            if t < 5 {
                assert!(drops.is_empty());
            } else {
                assert_eq!(drops, [(4, 1)]);
            }
            let changes = life.take_changes();
            if t > 1 {
                assert!(!changes.contains(&wire));
            }
            assert_eq!(read(&mut w, wire), LitWire);
        }
        assert_eq!(notes, [(1, note)]);
        place(&mut w, &mut life.machines, load, Air, d);
        let spills = life.machines.take_spills();
        assert_eq!(spills, [(load, 35, 0, 1)]);
        record(
            "wire_resume",
            direction,
            json!({"notes":notes.len(),"remaining_item":spills[0].1,"remaining_count":spills[0].3}),
        );
    }
}
