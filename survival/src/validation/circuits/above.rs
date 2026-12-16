//! A dispenser can use the input above its case. Only an edge schedules work.
use super::*;
use Block::*;

fn add(a: Cell, b: Cell) -> Cell {
    std::array::from_fn(|i| a[i] + b[i])
}

#[test]
fn a_dispenser_recognizes_an_upper_input_across_a_seam() {
    for (side, d) in SIDES {
        let across = [d[2], 0, -d[0]];
        let base = seam(d, 0);
        let upper = |i| add(seam(d, i), [0, 1, 0]);
        for cap in [Air, Glass, Stone, Slab] {
            for layout in ["wall", "overhead", "end", "parallel", "repeater", "outward"] {
                let mut w = World::new(71);
                let mut m = Machines::default();
                place(&mut w, &mut m, base, Dispenser, across);
                place(&mut w, &mut m, upper(0), cap, d);
                for item in [4, 5, 1] {
                    assert!(m.load_dispenser(&mut w, base, item, 0, 64));
                }
                // Isolate the upper path. Nothing can conduct down through
                // the glass and power the side of the dispenser directly.
                let switch = match layout {
                    "wall" | "overhead" => {
                        let at = if layout == "wall" {
                            upper(1)
                        } else {
                            add(upper(0), [0, 1, 0])
                        };
                        place(&mut w, &mut m, add(at, d), Stone, d);
                        w.set(at[0], at[1], at[2], Lever);
                        m.edit(&mut w, at, d.map(|n| n as f32), d);
                        at
                    }
                    _ => {
                        for i in [1, 2] {
                            place(&mut w, &mut m, seam(d, i), Glass, d);
                        }
                        let driver = if layout == "parallel" {
                            let driver = add(upper(1), across.map(|n| -n));
                            let next = add(upper(1), across);
                            for p in [driver, next] {
                                place(&mut w, &mut m, add(p, DOWN), Glass, d);
                            }
                            place(&mut w, &mut m, next, RedstoneWire, across);
                            driver
                        } else {
                            upper(2)
                        };
                        let (wire, dir) = match layout {
                            "repeater" => (Repeater, d.map(|n| -n)),
                            "outward" => (Repeater, d),
                            _ => (RedstoneWire, d),
                        };
                        place(&mut w, &mut m, upper(1), wire, dir);
                        place(&mut w, &mut m, driver, Lever, d);
                        driver
                    }
                };
                let mut levels = Vec::new();
                let mut events = Vec::new();
                for t in 0..=23 {
                    if matches!(t, 1 | 7 | 13 | 19) {
                        assert!(m.interact(&mut w, switch, t));
                    }
                    if matches!(t, 3 | 5 | 9 | 15 | 17 | 21) {
                        resume(&mut m);
                    }
                    if matches!(t, 4 | 10 | 16 | 22) {
                        place(
                            &mut w,
                            &mut m,
                            seam(d, -1),
                            if t == 4 || t == 16 { Dirt } else { Air },
                            d,
                        );
                    }
                    m.tick(&mut w, t);
                    levels.push(m.signal(base));
                    for effect in m.take_effects() {
                        if let Effect::Dispense { item, .. } = effect {
                            events.push((t, item));
                        }
                    }
                }
                let expected = match layout {
                    "parallel" | "outward" => vec![],
                    "repeater" => vec![(7, 4), (19, 5)],
                    _ => vec![(5, 4), (17, 5)],
                };
                assert_eq!(events, expected, "{side} {layout} {cap:?}");
                assert_eq!(m.signal(base), 0);
                record(
                    "dispenser_upper",
                    format!("{side}/{cap:?}/{layout}"),
                    json!({"levels":levels,"events":events}),
                );
            }
        }
    }
}
