//! Exercise each distinct mounted or weighted state across the power clock.
use super::*;
use rustcraft_voxel::machines::PressureBody;

#[test]
fn all_switch_poses_power_their_support_until_the_saved_deadline() {
    let mut world = World::new(510);
    let p = [15, 116, -16];
    let here = [15.5, 116., -15.5];
    let mut covered = std::collections::BTreeSet::new();
    for &down in Block::ALL {
        let id = down.launch_id();
        if !matches!(id, 72 | 206..=208) || down == down.mining_state() {
            continue;
        }
        let mut m = Machines::default();
        let up = down.mining_state();
        let face = up.support().expect("mounted control");
        let along = |n| std::array::from_fn(|i| p[i] + face[i] * n);
        let base = along(1);
        let gauge = along(2);
        let stack = crate::placement::pick(up).unwrap();
        let target = down.plate_signal().unwrap_or(15);
        let count = match id {
            206 => 0,
            72 => 1,
            207 => target,
            _ => 10 * target,
        };
        let period = match id {
            206 => 30,
            72 => 20,
            _ => 10,
        };
        world.set(base[0], base[1], base[2], Block::Stone);
        place(&mut world, &mut m, gauge, Block::NoteBlock, EAST);
        world.set(p[0], p[1], p[2], up);
        m.edit(&mut world, p, [1., 0., 0.], face);
        if id == 206 {
            assert!(m.interact(&mut world, p, 0));
        }
        for _ in 0..count {
            m.press(&world, here, PressureBody::Loose, 0);
        }
        let mut ticks = Vec::new();
        let mut pitches = Vec::new();
        let mut volumes = Vec::new();
        for t in 0..=period {
            if t == period - 1 {
                resume(&mut m);
            }
            m.tick(&mut world, t);
            let observed = read(&mut world, p);
            covered.insert(observed.state_id());
            let expected = if t < period { target } else { 0 };
            assert_eq!(observed, if t < period { down } else { up });
            assert_eq!(m.signal(p), expected);
            assert_eq!(m.adjacent(&mut world, gauge), expected, "{down:?} @ {t}");
            assert_eq!(m.signal(gauge), if expected > 0 { 15 } else { 0 });
            for event in m
                .audible_devices(t, here)
                .filter(|e| e.at == p && e.tick == t)
            {
                ticks.push(t);
                pitches.push((event.sound.pitch(0) * 100.).round() as u8);
                volumes.push((event.sound.volume() * 100.).round() as u8);
            }
        }
        assert_eq!(ticks, [0, period]);
        record(
            "switch_control",
            down.state_id(),
            json!({
                "material":id, "variant":up.variant(), "released":up.state_id(),
                "anchor":face, "turn":up.button_turn(), "bodies":count, "power":target,
                "clicks":ticks, "pitch":pitches, "volume":volumes, "fuel":stack.fuel_ticks(),
            }),
        );
        world.set(gauge[0], gauge[1], gauge[2], Block::Air);
        world.set(base[0], base[1], base[2], Block::Air);
    }
    assert_eq!(covered.len(), 370);
}
