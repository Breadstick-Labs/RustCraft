use rustcraft_voxel::{
    Block, ChunkPos, World,
    machines::{Cell, Machines, PressureBody},
    shape, wood,
};
const P: Cell = [-16, 118, 16];
const FLOOR: Cell = [0, -1, 0];
const HERE: [f32; 3] = [-15.5, 118., 16.5];

fn put(w: &mut World, m: &mut Machines, pos: Cell, b: Block) {
    w.set(pos[0], pos[1], pos[2], b);
    m.edit(w, pos, [1., 0., 0.], b.support().unwrap_or(FLOOR));
}
fn cues(m: &Machines, t: u64) -> usize {
    m.audible_devices(t, HERE)
        .filter(|e| e.tick == t && e.at == P)
        .count()
}

#[test]
fn portable_species_dont_encode_the_pressed_state_or_attachment() {
    let mut total = 0;
    for &b in Block::ALL {
        let id = b.launch_id();
        if !matches!(id, 72 | 206..=208) {
            continue;
        }
        assert_eq!(Block::from_state_id(b.state_id()), Some(b));
        assert!(shape::at(b, [Block::Air; 4], true).parts().is_empty());
        assert_eq!(shape::at(b, [Block::Air; 4], false).parts().len(), 1);
        let item = Block::from_item(id, b.variant().into()).unwrap();
        assert_eq!(b.wood_kind(), item.wood_kind());
        assert_eq!(b.mining_state().variant(), b.variant());
        assert_eq!(b.mining_state().support(), b.support());
        if matches!(id, 72 | 206) {
            assert_eq!(b.wood_kind(), wood::get(b.variant().into()));
        } else {
            assert_eq!(b.variant(), 0);
        }
        if id == 206 {
            assert!(b.button_turn().is_some_and(|turn| turn < 4));
            assert_eq!(b.plate_signal(), None);
        } else {
            assert_eq!(b.support(), Some(FLOOR));
            assert_eq!(b.mining_state(), item);
            assert_eq!(item.plate_signal(), Some(0));
        }
        assert_eq!(
            b.is_switch_addition(),
            !matches!(b, Block::WoodPlate | Block::DownWoodPlate)
        );
        total += 1
    }
    assert_eq!(total, 370);
    for (id, n) in [(72, 13), (206, 13), (207, 1), (208, 1)] {
        for meta in [n, 16, u64::MAX] {
            assert_eq!(Block::from_item(id, meta), None);
        }
    }
    assert_eq!(Block::WoodPlate.state_id(), 72);
    assert_eq!(Block::DownWoodPlate.state_id(), 132);
    assert_eq!(Block::BrewFull.state_id(), 3692);
    assert_eq!(Block::OakButton.state_id(), 3693);
    assert_eq!(Block::HeavyWeightedPressurePlate15.state_id(), 4060);
    assert_eq!(
        Block::HeavyWeightedPressurePlate15.state_id() - Block::OakButton.state_id(),
        367
    );
}

#[test]
fn every_wood_button_uses_thirty_ticks_and_keeps_its_face() {
    let (mut w, mut m) = (World::new(28), Machines::default());
    let mut poses = std::collections::HashSet::new();
    let mut t = 0;
    for k in wood::ALL {
        let item = Block::from_item(206, k.meta.into()).unwrap();
        for look in [[0., 0., -1.], [1., 0., 0.], [0., 0., 1.], [-1., 0., 0.]] {
            for mount in [
                FLOOR,
                [0, 1, 0],
                [0, 0, 1],
                [1, 0, 0],
                [0, 0, -1],
                [-1, 0, 0],
            ] {
                let b = item.facing(look).attached(mount).unwrap();
                assert_eq!(b.support(), Some(mount));
                if !poses.insert(b) {
                    continue;
                }
                put(&mut w, &mut m, P, b);
                assert!(m.interact(&mut w, P, t));
                m.tick(&mut w, t);
                let down = w.get(P[0], P[1], P[2]);
                assert_ne!(down, b);
                assert_eq!(down.mining_state(), b);
                assert_eq!(m.signal(P), 15);
                assert_eq!(cues(&m, t), 1);
                assert!(m.interact(&mut w, P, t + 19));
                m.tick(&mut w, t + 29);
                assert_eq!(m.signal(P), 15);
                assert_eq!(cues(&m, t + 29), 0);
                m.tick(&mut w, t + 30);
                assert_eq!(m.signal(P), 0);
                assert_eq!(w.get(P[0], P[1], P[2]), b);
                assert_eq!(cues(&m, t + 30), 1);
                t += 32;
            }
        }
    }
    assert_eq!(poses.len(), 156);
}

#[test]
fn weighted_outputs_count_bodies_once_and_click_only_at_zero_edges() {
    for (id, group) in [(207, 1u16), (208, 10)] {
        let (mut w, mut m) = (World::new(5), Machines::default());
        put(&mut w, &mut m, P, Block::from_item(id, 0).unwrap());
        let neighbor = [P[0] - 1, P[1], P[2]];
        put(&mut w, &mut m, neighbor, Block::RedstoneWire);
        let mut prior = 0;
        for (i, n) in (0u16..=300).chain([141, 140, 11, 10, 1, 0]).enumerate() {
            let t = 10 * i as u64;
            for _ in 0..n {
                m.press(&w, HERE, PressureBody::Loose, t);
            }
            m.tick(&mut w, t);
            let target = n.div_ceil(group).min(15) as u8;
            assert_eq!(m.signal(P), target, "ID {id}, bodies {n}");
            assert_eq!(m.signal(neighbor), target);
            let b = w.get(P[0], P[1], P[2]);
            assert_eq!(b.plate_signal(), Some(target), "{b:?}");
            assert_eq!(cues(&m, t), usize::from((target == 0) != (prior == 0)));
            if n != 0 {
                m.press(&w, HERE, PressureBody::Player, t + 9);
                m.tick(&mut w, t + 9);
                assert_eq!(m.signal(P), target);
            }
            prior = target;
        }
    }
}

#[test]
fn steady_weighted_load_does_not_generate_an_evicted_column() {
    for id in [207, 208] {
        let (mut w, mut m) = (World::new(43), Machines::default());
        let pos = ChunkPos::at(P[0], P[2]);
        put(&mut w, &mut m, P, Block::from_item(id, 0).unwrap());
        for t in 0..41 {
            for _ in 0..12 {
                m.press(&w, HERE, PressureBody::Player, t);
            }
            m.tick(&mut w, t);
            assert_eq!(m.signal(P), if id == 207 { 12 } else { 2 });
            if t == 0 {
                w.unload(pos);
            }
            assert!(w.loaded(pos).is_none(), "load at {t}");
        }
        m.tick(&mut w, 50);
        assert_eq!(m.signal(P), 0);
        assert_eq!(w.get(P[0], P[1], P[2]).plate_signal(), Some(0));
    }
}

#[test]
fn wood_pressure_plates_share_twenty_tick_windows_and_drop_stale_deadlines() {
    let (mut w, mut m) = (World::new(43), Machines::default());
    for k in wood::ALL {
        let t = u64::from(k.meta) * 100;
        let plate = Block::from_item(72, k.meta.into()).unwrap();
        put(&mut w, &mut m, P, plate);
        m.press(&w, HERE, PressureBody::Loose, t);
        m.tick(&mut w, t);
        assert_eq!(m.signal(P), 15);
        assert_eq!(w.get(P[0], P[1], P[2]).wood_kind(), Some(k));
        m.tick(&mut w, t + 19);
        assert_eq!(m.signal(P), 15);
        m.tick(&mut w, t + 20);
        assert_eq!(w.get(P[0], P[1], P[2]), plate);
        m.press(&w, HERE, PressureBody::Player, t + 21);
        m.tick(&mut w, t + 21);
        put(&mut w, &mut m, P, Block::Air);
        m.tick(&mut w, t + 41);
        assert_eq!(w.get(P[0], P[1], P[2]), Block::Air);
        assert_eq!(m.signal(P), 0);
        assert_eq!(cues(&m, t + 41), 0);
    }
}

#[test]
fn a_lodged_arrow_must_touch_the_wood_button_on_its_own_face() {
    for mount in [
        FLOOR,
        [0, 1, 0],
        [0, 0, 1],
        [1, 0, 0],
        [0, 0, -1],
        [-1, 0, 0],
    ] {
        for id in [178, 206] {
            let (mut w, mut m) = (World::new(43), Machines::default());
            let b = Block::from_item(id, 0).unwrap().attached(mount).unwrap();
            let support = std::array::from_fn(|i| P[i] + mount[i]);
            put(&mut w, &mut m, support, Block::Stone);
            put(&mut w, &mut m, P, b);
            let impact = std::array::from_fn(|i| P[i] as f32 + 0.5 + 0.5 * mount[i] as f32);
            let mut miss = impact;
            miss[usize::from(mount[0] != 0)] += 0.48;
            m.lodged_arrow(&w, support, miss, 1);
            m.lodged_arrow(&w, P, impact, 1);
            m.tick(&mut w, 1);
            assert_eq!(m.signal(P), 0);
            let pos = ChunkPos::at(P[0], P[2]);
            for t in 2..=62 {
                m.lodged_arrow(&w, support, impact, t);
                m.tick(&mut w, t);
                assert_eq!(
                    m.signal(P),
                    if id == 206 { 15 } else { 0 },
                    "{mount:?} {b:?} at {t}"
                );
                if t == 2 {
                    w.unload(pos);
                }
                assert!(w.loaded(pos).is_none(), "reload at {t}");
            }
            m.tick(&mut w, 91);
            assert_eq!(m.signal(P), if id == 206 { 15 } else { 0 });
            m.tick(&mut w, 92);
            assert_eq!(m.signal(P), 0);
            assert_eq!(w.get(P[0], P[1], P[2]), b);
        }
    }
}

#[test]
fn lodged_arrows_weigh_one_each_but_do_not_trip_stone() {
    for (id, strength, period) in [
        (70, 0, 20),
        (179, 0, 20),
        (72, 15, 20),
        (207, 11, 10),
        (208, 2, 10),
    ] {
        let (mut w, mut m) = (World::new(43), Machines::default());
        let support = [P[0], P[1] - 1, P[2]];
        put(&mut w, &mut m, support, Block::Stone);
        put(&mut w, &mut m, P, Block::from_item(id, 0).unwrap());
        for _ in 0..11 {
            m.lodged_arrow(&w, support, HERE, 1);
        }
        m.tick(&mut w, 1);
        assert_eq!(m.signal(P), strength, "{id}");
        m.tick(&mut w, period);
        assert_eq!(m.signal(P), strength);
        m.tick(&mut w, 1 + period);
        assert_eq!(m.signal(P), 0);
    }
}

#[test]
fn each_activation_and_release_uses_the_placed_material() {
    use rustcraft_voxel::{
        machines::{DeviceSound as Sound, Instrument},
        wood::Sound as Wood,
    };
    for id in [72, 206, 207, 208] {
        for meta in 0..if id < 207 { 13 } else { 1 } {
            let (mut w, mut m) = (World::new(45), Machines::default());
            let b = Block::from_item(id, meta).unwrap();
            put(&mut w, &mut m, P, b);
            assert_eq!(
                Instrument::above(b),
                if id == 72 {
                    Instrument::Bass
                } else {
                    Instrument::Harp
                }
            );
            if id == 206 {
                assert!(m.interact(&mut w, P, 50));
            } else {
                m.press(&w, HERE, PressureBody::Player, 50);
            }
            let group = match meta {
                7 => Wood::Cherry,
                10 | 11 => Wood::Nether,
                12 => Wood::Bamboo,
                _ => Wood::Wood,
            };
            let period = match id {
                72 => 20,
                206 => 30,
                _ => 10,
            };
            for (on, t) in [(true, 50), (false, 50 + period)] {
                m.tick(&mut w, t);
                let sound = m.audible_devices(t, HERE).find(|e| e.tick == t).unwrap();
                let (expected, pitch, old) = match id {
                    206 => (
                        Sound::WoodButton(group, on),
                        if on { 0.6 } else { 0.5 },
                        Sound::Button(on),
                    ),
                    72 => (
                        if group == Wood::Wood {
                            Sound::WoodPlate(on)
                        } else {
                            Sound::SpeciesPlate(group, on)
                        },
                        if on { 0.8 } else { 0.7 },
                        Sound::WoodPlate(on),
                    ),
                    _ => (
                        Sound::WeightedPlate(on),
                        if on { 0.75 } else { 0.65 },
                        Sound::StonePlate(on),
                    ),
                };
                assert_eq!(sound.sound, expected);
                assert_eq!(
                    sound.sound.volume(),
                    if id == 206 && meta == 7 { 0.4 } else { 0.3 }
                );
                assert_eq!(sound.sound.pitch(10), pitch);
                assert_eq!(sound.sound.pitch(u32::MAX), pitch);
                assert_eq!(sound.radius(), 16.);
                assert_eq!(sound.sound.before_switches(), old);
                assert_eq!(sound.sound.legacy(), Some(old));
                assert_eq!(cues(&m, t), 1);
            }
        }
    }
}
