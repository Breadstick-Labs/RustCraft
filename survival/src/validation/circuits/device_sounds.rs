//! Sample real committed changes, including manual and powered control paths.
use super::*;
use rustcraft_voxel::machines::{DeviceEvent, DeviceSound};

#[test]
fn a_listener_hears_each_change_at_the_device_once() {
    use Block::*;
    use DeviceSound as Sound;
    for (block, edges, time) in [
        (Lever, Sound::Lever as fn(bool) -> _, 4),
        (StoneButton, Sound::Button, 21),
        (StonePlate, Sound::StonePlate, 21),
        (WoodPlate, Sound::WoodPlate, 21),
        (WoodDoor, Sound::WoodDoor, 4),
        (Trapdoor, Sound::Hatch, 4),
        (FenceGate, Sound::Gate, 4),
    ] {
        let mut world = World::new(73);
        let mut m = Machines::default();
        let p = seam(EAST, 0);
        world.set(15, 115, 0, Stone);
        place(&mut world, &mut m, p, block, EAST);
        let click = if block == WoodDoor { [15, 117, 0] } else { p };
        let mut sounds = Vec::new();
        for t in 1..=26 {
            if matches!(block, StonePlate | WoodPlate) {
                if t <= 4 {
                    m.contact(&mut world, p, false, block == WoodPlate, t);
                }
            } else if matches!(t, 1 | 4) {
                assert!(m.interact(&mut world, click, t));
            }
            m.tick(&mut world, t);
            observe(&m, p, t, &mut sounds);
        }
        assert_eq!(
            sounds,
            [(1, edges(true)), (time, edges(false))],
            "{block:?}"
        );
        sample(format!("hand/{block:?}"), sounds);
    }
}

fn observe(m: &Machines, p: Cell, tick: u64, found: &mut Vec<(u64, DeviceSound)>) {
    let here = p.map(|v| v as f32 + 0.5);
    for e in m
        .audible_devices(tick, here)
        .filter(|e| e.at == p && e.tick == tick)
    {
        assert_eq!(e.gain(here), Some(1.));
        let mut far = here;
        far[0] += e.radius();
        assert_eq!(e.gain(far), None);
        far[0] -= 0.5;
        assert!(e.gain(far).is_some_and(|g| g > 0. && g < 0.1));
        found.push((e.tick, e.sound));
    }
}

fn sample(case: String, sounds: Vec<(u64, DeviceSound)>) {
    let events: Vec<_> = sounds
        .iter()
        .map(|(tick, sound)| {
            let event = DeviceEvent {
                tick: *tick,
                at: [0; 3],
                sound: *sound,
            };
            json!({
                "tick":tick,
                "sound":format!("{sound:?}"),
                "radius":event.radius() as i32,
                "volume_percent":(sound.volume()*100.).round() as i32,
            })
        })
        .collect();
    record("device_sound", case, json!({"events":events}));
}

#[test]
fn powered_changes_cross_seams_and_a_checkpoint_without_echoes() {
    use Block::*;
    use DeviceSound as S;
    for (side, facing) in SIDES {
        for (block, label, sound) in [
            (WoodDoor, "door", Some(S::WoodDoor as fn(bool) -> _)),
            (IronDoor, "iron", Some(S::IronDoor)),
            (FenceGate, "gate", Some(S::Gate)),
            (Trapdoor, "hatch", Some(S::Hatch)),
            (Piston, "piston", Some(S::Piston)),
            (StickyPiston, "sticky", Some(S::Piston)),
            (Piston, "blocked", None),
            (Dispenser, "loaded", None),
            (Dispenser, "empty", None),
        ] {
            let mut world = World::new(73);
            let mut m = Machines::default();
            let source = seam(facing, 0);
            let p = seam(facing, 1);
            let [x, y, z] = seam(facing, 2);
            world.set(x, y, z, if label == "blocked" { Obsidian } else { Air });
            for [x, y, z] in [source, p] {
                world.set(x, y - 1, z, Stone);
            }
            place(&mut world, &mut m, source, Lever, facing);
            place(&mut world, &mut m, p, block, facing);
            if label == "loaded" {
                assert!(m.load_dispenser(&mut world, p, 4, 0, 64));
            }
            let mut sounds = vec![];
            for t in 1..=14 {
                if matches!(t, 1 | 8) {
                    assert!(m.interact(&mut world, source, t));
                }
                m.tick(&mut world, t);
                observe(&m, p, t, &mut sounds);
                if t == 3 {
                    resume(&mut m);
                    assert!(m.audible_devices(t, p.map(|n| n as f32)).next().is_none());
                }
            }
            let expected = match label {
                "empty" => vec![(5, S::Empty)],
                "loaded" => vec![(5, S::Dispense)],
                "blocked" => vec![],
                _ => vec![(1, sound.unwrap()(true)), (8, sound.unwrap()(false))],
            };
            assert_eq!(sounds, expected, "{label}/{side}");
            sample(format!("power/{label}/{side}"), sounds);
        }
    }
}
