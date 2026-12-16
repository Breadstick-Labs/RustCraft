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

#[test]
fn an_upper_relay_delivers_one_item_across_a_save_on_the_firing_tick() {
    use crate::life::{Body, Life};
    fn drops(life: &Life) -> Vec<(u16, u8)> {
        let mut items: Vec<_> = life
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) => Some((s.id, s.count)),
                _ => None,
            })
            .collect();
        items.sort_unstable();
        items
    }
    for (side, d) in SIDES {
        let along = [d[2], 0, -d[0]];
        let against = d.map(|x| -x);
        let base = seam(d, 0);
        let at = |i, y| add(seam(d, i), [0, y, 0]);
        for cap in [Air, Glass, Stone, Slab] {
            for relay in ["lever", "repeater", "dust"] {
                let key = format!("{side}/{cap:?}/{relay}");
                let mut w = World::new(71);
                let mut life = Life::default();
                life.rules.spawn_animals = false;
                life.rules.spawn_monsters = false;
                let m = &mut life.machines;
                place(&mut w, m, base, Dispenser, along);
                place(&mut w, m, at(0, 1), cap, d);
                place(&mut w, m, at(1, 0), Glass, d);
                let (switch, mount) = match relay {
                    "lever" => {
                        place(&mut w, m, at(1, 1), Stone, d);
                        (at(2, 1), against)
                    }
                    "repeater" => {
                        place(&mut w, m, at(1, 1), Stone, d);
                        for i in [2, 3] {
                            place(&mut w, m, at(i, 0), Stone, d);
                        }
                        place(&mut w, m, at(2, 1), Repeater, against);
                        (at(3, 1), DOWN)
                    }
                    _ => {
                        place(&mut w, m, at(1, 2), Glass, d);
                        place(&mut w, m, at(0, 2), Stone, d);
                        place(&mut w, m, at(0, 3), RedstoneWire, d);
                        (at(1, 3), DOWN)
                    }
                };
                let [x, y, z] = switch;
                w.set(x, y, z, Lever);
                m.edit(&mut w, switch, d.map(|n| n as f32), mount);
                for id in [4, 5, 35] {
                    assert!(m.load_dispenser(&mut w, base, id, 0, 64));
                }
                m.tick(&mut w, 0);
                assert!(m.take_effects().is_empty());
                let viewers = [at(-4, 0).map(|v| v as f32 + 0.5)];
                let mut first = None;
                let mut delivered = None;
                let mut snapshots = Vec::new();
                for t in 1..=32 {
                    if matches!(t, 1 | 16) {
                        assert!(life.machines.interact(&mut w, switch, t));
                    }
                    if matches!(t, 8 | 26) {
                        let [x, y, z] = at(-1, 0);
                        w.set(x, y, z, if t == 8 { Dirt } else { Air });
                        life.machines.neighbor_change([x, y, z]);
                    }
                    life.tick(&mut w, &viewers);
                    if life.machines.signal(base) > 0 {
                        first.get_or_insert(t);
                    }
                    // Capture a complete world step. The machine's transient
                    // action has already become a persistent dropped stack.
                    if matches!(t, 6 | 11 | 12 | 22 | 28) {
                        let mut bytes = Vec::new();
                        w.snapshot().write_to(&mut bytes).unwrap();
                        w = World::from_bytes(&bytes).unwrap();
                        life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
                        snapshots.push((life.time, drops(&life)));
                    }
                    let items = drops(&life);
                    if !items.is_empty() {
                        delivered.get_or_insert(t);
                    }
                    if t < 12 {
                        assert!(items.is_empty(), "{key} {t} {items:?}");
                    } else {
                        assert_eq!(items, [(4, 1)], "{key} {t}");
                    }
                }
                assert_eq!(first, Some(8), "{key}");
                assert_eq!(delivered, Some(12), "{key}");
                assert_eq!(life.machines.signal(base), 0, "{key}");
                place(&mut w, &mut life.machines, base, Air, d);
                life.tick(&mut w, &viewers);
                let recovered = drops(&life);
                assert_eq!(recovered, [(4, 1), (5, 1), (35, 1)], "{key}");
                record(
                    "dispenser_save",
                    key,
                    json!({
                        "powered":first,"delivered":delivered,"saves":snapshots,"recovered":recovered
                    }),
                );
            }
        }
    }
}
