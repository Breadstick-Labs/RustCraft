//! Compare a line ending at a block with the same line passing beside it.
use super::*;
use Block::*;

fn add(a: Cell, b: Cell) -> Cell {
    std::array::from_fn(|i| a[i] + b[i])
}

#[test]
fn only_the_end_of_a_line_powers_a_load_through_a_passive_cube() {
    for (side, d) in SIDES {
        let across = [d[2], 0, -d[0]];
        let [wire, relay, load] = [0, 1, 2].map(|i| seam(d, i));
        for (name, block, receiver, powered) in [
            ("through", Stone, Repeater, true),
            ("last_unit", Stone, NoteBlock, true),
            ("weak", Stone, RedstoneWire, false),
            ("glass", Glass, Repeater, false),
            ("reverse", Stone, Repeater, false),
            ("parallel", Stone, Repeater, false),
            ("corner", Stone, Repeater, false),
            ("raised", Stone, Repeater, false),
            ("capped", Stone, Repeater, true),
            ("recess", Stone, Repeater, false),
            ("side_lock", Stone, Repeater, false),
            ("side_back", Stone, Repeater, true),
            ("two_blocks", Stone, Stone, false),
        ] {
            let mut w = World::new(234);
            let mut m = Machines::default();
            let length = if name == "last_unit" { 15 } else { 1 };
            let tap = add(wire, across);
            let switch = if name == "parallel" {
                tap
            } else {
                seam(d, -length)
            };
            for i in 1 - length..=0 {
                let p = seam(d, i);
                place(&mut w, &mut m, add(p, DOWN), Stone, d);
                place(&mut w, &mut m, p, RedstoneWire, d);
            }
            place(&mut w, &mut m, add(switch, DOWN), Stone, d);
            place(&mut w, &mut m, switch, Lever, d);
            place(&mut w, &mut m, relay, block, d);
            place(&mut w, &mut m, add(load, DOWN), Stone, d);
            place(
                &mut w,
                &mut m,
                load,
                receiver,
                if name == "reverse" { d.map(|v| -v) } else { d },
            );
            let target = if name == "two_blocks" {
                let t = seam(d, 3);
                place(&mut w, &mut m, add(t, DOWN), Stone, d);
                place(&mut w, &mut m, t, Repeater, d);
                t
            } else {
                load
            };
            match name {
                "raised" | "capped" => {
                    place(&mut w, &mut m, tap, Stone, d);
                    place(&mut w, &mut m, add(tap, [0, 1, 0]), RedstoneWire, d);
                    if name == "capped" {
                        place(&mut w, &mut m, add(wire, [0, 1, 0]), Stone, d);
                    }
                }
                "recess" => {
                    let low = add(tap, DOWN);
                    place(&mut w, &mut m, add(low, DOWN), Stone, d);
                    place(&mut w, &mut m, low, RedstoneWire, d);
                }
                "corner" | "side_lock" | "side_back" => {
                    place(&mut w, &mut m, add(tap, DOWN), Stone, d);
                    place(
                        &mut w,
                        &mut m,
                        tap,
                        if name == "corner" {
                            RedstoneWire
                        } else {
                            Repeater
                        },
                        if name == "side_lock" { across } else { d },
                    );
                }
                _ => (),
            }
            let mut levels = Vec::new();
            for t in 0..=12 {
                if t == 1 || t == 9 {
                    assert!(m.interact(&mut w, switch, t));
                }
                if matches!(t, 2 | 6 | 10) {
                    resume(&mut m);
                }
                m.tick(&mut w, t);
                let delay = if receiver == Repeater { 2 } else { 0 };
                let expected = if powered && (1 + delay..9 + delay).contains(&t) {
                    16 - length
                } else {
                    0
                };
                let level = if receiver == NoteBlock {
                    // The last unit of dust power must reach the note block
                    // through the cube, even though its response is binary.
                    assert_eq!(m.signal(target), if expected > 0 { 15 } else { 0 });
                    m.adjacent(&mut w, target)
                } else {
                    m.signal(target)
                };
                assert_eq!(i32::from(level), expected, "{side} {name} at {t}");
                assert_eq!(
                    i32::from(m.signal(wire)),
                    if (1..9).contains(&t) { 16 - length } else { 0 }
                );
                levels.push(level);
            }
            record(
                "wire_end",
                format!("{side}/{name}"),
                json!({"levels":levels}),
            );
        }
    }
}

#[test]
fn branching_a_live_line_releases_the_load_until_the_branch_is_removed() {
    for (side, d) in SIDES {
        for device in [NoteBlock, Dispenser, Repeater] {
            let mut w = World::new(11);
            let mut m = Machines::default();
            let [lever, dust, stone, load] = [-1, 0, 1, 2].map(|i| seam(d, i));
            let branch = add(dust, [d[2], 0, -d[0]]);
            for p in [lever, dust, branch, load] {
                place(&mut w, &mut m, add(p, DOWN), Stone, d);
            }
            for (p, b) in [
                (lever, Lever),
                (dust, RedstoneWire),
                (stone, Stone),
                (load, device),
            ] {
                place(&mut w, &mut m, p, b, d);
            }
            if device == Dispenser {
                for _ in 0..3 {
                    assert!(m.load_dispenser(&mut w, load, 4, 0, 64));
                }
            }
            let mut events = Vec::new();
            let mut levels = Vec::new();
            for t in 0..=22 {
                match t {
                    1 => assert!(m.interact(&mut w, lever, t)),
                    7 => place(&mut w, &mut m, branch, RedstoneWire, d),
                    12 => place(&mut w, &mut m, branch, Air, d),
                    18 => place(&mut w, &mut m, dust, Air, d),
                    _ => (),
                }
                if matches!(t, 3 | 7 | 12 | 14 | 18) {
                    resume(&mut m);
                }
                m.tick(&mut w, t);
                let delay = if device == Repeater { 2 } else { 0 };
                assert_eq!(m.signal(dust), 15 * u8::from((1..18).contains(&t)));
                let live =
                    (1 + delay..7 + delay).contains(&t) || (12 + delay..18 + delay).contains(&t);
                assert_eq!(
                    m.signal(load),
                    15 * u8::from(live),
                    "{side} {device:?} at {t}"
                );
                levels.push(m.signal(load));
                for event in m.take_effects() {
                    if matches!(event, Effect::Note { .. } | Effect::Dispense { .. }) {
                        events.push(t);
                    }
                }
            }
            assert_eq!(
                events,
                match device {
                    NoteBlock => vec![1, 12],
                    Dispenser => vec![5, 16],
                    _ => vec![],
                }
            );
            record(
                "wire_branch_load",
                format!("{side}/{device:?}"),
                json!({"levels":levels,"events":events}),
            );
        }
    }
}

#[test]
fn upper_dust_needs_an_endpoint_even_after_a_live_branch_edit() {
    for (side, d) in SIDES {
        let across = [d[2], 0, -d[0]];
        let load = seam(d, 0);
        let at = |x, z| add(add(seam(d, x), [0, 1, 0]), across.map(|v| v * z));
        for device in [Piston, StickyPiston, WoodDoor, IronDoor] {
            for layout in ["end", "parallel", "bend", "junction", "edit"] {
                let mut w = World::new(71);
                let mut m = Machines::default();
                place(&mut w, &mut m, add(load, DOWN), Stone, d);
                place(&mut w, &mut m, load, device, across);
                let wire = at(1, 0);
                let tap = at(1, 1);
                let switch = if layout == "parallel" {
                    at(1, -1)
                } else {
                    at(2, 0)
                };
                for cell in [wire, tap, switch, at(1, -1)] {
                    place(&mut w, &mut m, add(cell, DOWN), Glass, d);
                }
                place(&mut w, &mut m, wire, RedstoneWire, d);
                place(&mut w, &mut m, switch, Lever, d);
                if matches!(layout, "parallel" | "bend" | "junction") {
                    place(&mut w, &mut m, tap, RedstoneWire, across);
                }
                if layout == "junction" {
                    place(&mut w, &mut m, at(1, -1), RedstoneWire, across);
                }
                let mut levels = Vec::new();
                for t in 0..21 {
                    if t == 1 || t == 16 {
                        assert!(m.interact(&mut w, switch, t));
                    }
                    if layout == "edit" && matches!(t, 6 | 11) {
                        place(
                            &mut w,
                            &mut m,
                            tap,
                            if t == 6 { RedstoneWire } else { Air },
                            across,
                        );
                    }
                    if matches!(t, 3 | 6 | 9 | 11 | 14 | 17) {
                        resume(&mut m);
                    }
                    if layout == "edit" && matches!(t, 6 | 11) {
                        // Re-sample the upper input on a genuine neighbor update.
                        // A distant branch edit need not wake an idle piston.
                        place(
                            &mut w,
                            &mut m,
                            seam(d, -1),
                            if t == 6 { Dirt } else { Air },
                            d,
                        );
                    }
                    m.tick(&mut w, t);
                    let powered = (1..16).contains(&t);
                    let active =
                        powered && (layout == "end" || layout == "edit" && !(6..11).contains(&t));
                    levels.push(m.signal(load));
                    assert_eq!(m.signal(wire), 15 * u8::from(powered));
                    assert_eq!(
                        m.signal(load),
                        15 * u8::from(active),
                        "{side} {layout} {device:?} tick {t}"
                    );
                    if matches!(device, Piston | StickyPiston) {
                        assert_eq!(read(&mut w, add(load, across)).is_piston_head(), active);
                    } else {
                        assert_eq!(read(&mut w, at(0, 0)).is_open_door(), active);
                    }
                }
                record(
                    "wire_upper",
                    format!("{side}/{device:?}/{layout}"),
                    json!({"levels":levels}),
                );
            }
        }
    }
}
