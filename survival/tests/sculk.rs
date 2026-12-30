use rustcraft_survival::{Stack, creative, placement};
use rustcraft_voxel::{
    Block,
    Block::*,
    World,
    machines::{DeviceSound, Machines},
    shape,
};

const P: [i32; 3] = [15, 116, 0];
const FEET: [f32; 3] = [15.5, 116., 0.5];
fn reload(w: &mut World, m: &mut Machines) {
    let mut bytes = vec![];
    w.snapshot().write_to(&mut bytes).unwrap();
    *w = World::from_bytes(&bytes).unwrap();
    *m = serde_json::from_slice(&serde_json::to_vec(m).unwrap()).unwrap();
}

#[test]
fn tall_sculk_tracks_the_signed_position_through_a_save_and_a_seam() {
    let mut w = World::with_generator(4, rustcraft_voxel::Generator::Tall);
    let mut m = Machines::default();
    let levels = [-48, 80, 208, 319];
    for y in levels {
        w.set(-1, y - 1, -1, Stone);
        w.set(-1, y, -1, SculkSensor);
        w.set(0, y, -1, Air);
    }
    reload(&mut w, &mut m);
    for (i, y) in levels.into_iter().enumerate() {
        let p = [-1, y, -1];
        assert_eq!(w.get(-1, y, -1), SculkSensor);
        assert_eq!(
            w.sculk_near([0, y, -1]).collect::<Vec<_>>(),
            vec![(p, SculkSensor, 1)]
        );
        m.vibrate(&mut w, [0, y, -1], 0, i as u8 + 3, true);
    }
    m.tick(&mut w, 1);
    for (i, y) in levels.into_iter().enumerate() {
        assert_eq!(m.sculk_frequency([-1, y, -1]), i as u8 + 3);
        w.set(-1, y, -1, Air);
        assert_eq!(w.sculk_near([0, y, -1]).count(), 0);
    }
}

#[test]
fn calibrated_sculk_uses_a_sensor_surrounded_by_three_shards() {
    for start in [0, 3] {
        let mut grid = rustcraft_survival::CraftGrid { slots: [None; 9] };
        for (i, id) in [(1, 655), (3, 655), (4, 4332), (5, 655)] {
            grid.slots[start + i] = Some(Stack::one(id));
        }
        assert_eq!(grid.result(true), Some(Stack::one(4329)));
        grid.slots[start + 1] = Some(Stack::one(4234));
        assert_eq!(grid.result(true), None);
    }
}

#[test]
fn sculk_relay_keeps_the_frequency_without_retriggering_its_source() {
    // Only the relay can reach the second sensor. The waterlogged
    // receiver on the far side of the seam must preserve the same event.
    for crystal in [AmethystBlock, BuddingAmethyst, Stone] {
        for frequency in 1..=15 {
            let (mut w, mut m) = (World::new(7), Machines::default());
            let out = [24, 116, 0];
            w.set(15, 116, 0, SculkSensor);
            w.set(16, 116, 0, crystal);
            w.set(24, 116, 0, SculkSensor.with_waterlogged(true));
            m.vibrate(&mut w, [13, 116, 0], 0, frequency, true);
            m.tick(&mut w, 2);
            assert_eq!(m.sculk_frequency(P), frequency);
            assert_eq!(m.sculk_frequency(out), 0);
            if frequency == 7 {
                reload(&mut w, &mut m);
            }
            m.tick(&mut w, 9);
            assert_eq!(m.sculk_frequency(out), 0);
            m.tick(&mut w, 10);
            if crystal == AmethystBlock {
                assert_eq!(m.sculk_frequency(out), frequency);
                assert_eq!(m.signal(out), 1);
            } else {
                assert_eq!(m.sculk_frequency(out), 0);
            }
            for t in 11..=96 {
                m.tick(&mut w, t);
                if t >= 40 {
                    assert_eq!((m.signal(P), m.signal(out)), (0, 0));
                }
            }
            assert_eq!(w.get(15, 116, 0), SculkSensor);
            assert_eq!(w.get(24, 116, 0), SculkSensor.with_waterlogged(true));
        }
    }
}

#[test]
fn sculk_comparator_reads_frequency_and_calibrates_another_receiver() {
    let (mut w, mut m) = (World::new(7), Machines::default());
    let reader = [16, 116, 0];
    let target = [17, 116, 0];
    w.set(15, 116, 0, SculkSensor);
    w.set(16, 115, 0, Stone);
    w.set(16, 116, 0, Comparator);
    m.edit(&mut w, reader, [1., 0., 0.], [0, -1, 0]);
    m.vibrate(&mut w, [14, 116, 0], 0, 6, true);
    for t in 0..=4 {
        m.tick(&mut w, t);
    }
    assert_eq!(m.signal(P), 14);
    assert_eq!(m.signal(reader), 6);
    let tuned = CalibratedSculkSensor.facing([1., 0., 0.]);
    assert_eq!(tuned.sculk_input(), Some([-1, 0, 0]));
    w.set(17, 116, 0, tuned);
    m.vibrate(&mut w, target, 5, 12, false);
    m.tick(&mut w, 6);
    assert_eq!(m.signal(target), 0);
    m.vibrate(&mut w, target, 7, 6, false);
    m.tick(&mut w, 8);
    assert_eq!(m.sculk_frequency(target), 6);
    for t in 9..=40 {
        m.tick(&mut w, t);
    }
    assert_eq!(m.signal(reader), 0);
}

#[test]
fn sculk_inventory_and_all_runtime_poses() {
    for (key, base, count) in [
        ("calibrated_sculk_sensor", CalibratedSculkSensor, 24),
        ("sculk", Sculk, 1),
        ("sculk_catalyst", SculkCatalyst, 2),
        ("sculk_sensor", SculkSensor, 6),
        ("sculk_shrieker", SculkShrieker, 4),
        ("sculk_vein", SculkVein, 126),
    ] {
        let s = Stack::one(base.launch_id());
        assert!(s.valid());
        let mut choices = creative::search(key).filter(|(_, stack, _)| stack.id == s.id);
        let (slot, stack, _) = choices.next().unwrap();
        assert_eq!(creative::key(usize::from(slot)), Some(key));
        assert_eq!(stack.count, 64);
        assert!(choices.next().is_none());
        assert_eq!(placement::block(s), Some(base));
        assert!(!Stack { meta: 1, ..s }.valid());
        let poses = Block::ALL
            .iter()
            .copied()
            .filter(|p| p.launch_id() == s.id)
            .collect::<Vec<_>>();
        assert_eq!(poses.len(), count);
        for b in poses {
            assert_eq!(placement::pick(b), Some(s), "{b:?}");
            assert_eq!(
                b.with_waterlogged(false)
                    .with_waterlogged(b.is_waterlogged()),
                b
            );
            assert!(shape::at(b, [Air; 4], false).bounds().is_some());
            assert_eq!(
                shape::at(b, [Air; 4], true).bounds().is_none(),
                base == SculkVein
            );
            if base == SculkVein {
                assert_eq!(
                    Block::sculk_vein(b.sculk_faces(), b.is_waterlogged()),
                    Some(b)
                );
            }
        }
    }
}
#[test]
fn sculk_range_occlusion_flight_tie_and_signal_survive_reload() {
    let (mut w, mut m) = (World::new(1), Machines::default());
    w.set(15, 116, 0, SculkSensor);
    w.set(14, 116, 0, RedstoneWire);
    m.edit(&mut w, [14, 116, 0], [1., 0., 0.], [0, -1, 0]);
    w.set(17, 116, 0, BlackWool);
    m.vibrate(&mut w, [19, 116, 0], 0, 13, true);
    w.set(17, 116, 0, Air);
    m.vibrate(&mut w, [23, 117, 0], 1, 13, true);
    m.tick(&mut w, 10);
    assert_eq!(m.signal(P), 0);
    m.vibrate(&mut w, [23, 116, 0], 11, 15, true);
    m.vibrate(&mut w, [19, 116, 0], 11, 1, true);
    m.vibrate(&mut w, [19, 116, 0], 11, 12, true);
    reload(&mut w, &mut m);
    m.tick(&mut w, 14);
    assert_eq!(m.signal(P), 0);
    m.tick(&mut w, 15);
    assert_eq!(m.signal(P), 8);
    assert_eq!(m.signal([14, 116, 0]), 8);
    assert_eq!(m.sculk_frequency(P), 12);
    assert!(
        m.audible_devices(15, FEET)
            .any(|e| e.sound == DeviceSound::SculkSensor(true))
    );
    assert!(w.get(15, 116, 0).sculk_active());
    m.tick(&mut w, 45);
    assert_eq!(m.signal([14, 116, 0]), 0);
    assert_eq!(m.sculk_frequency(P), 0);
    assert!(
        m.audible_devices(45, FEET)
            .any(|e| e.sound == DeviceSound::SculkSensor(false))
    );
    reload(&mut w, &mut m);
    m.vibrate(&mut w, [16, 116, 0], 54, 1, true);
    m.tick(&mut w, 55);
    assert_eq!(w.get(15, 116, 0), SculkSensor);
    m.vibrate(&mut w, [23, 116, 0], 56, 1, true);
    m.tick(&mut w, 64);
    assert_eq!(m.signal(P), 1);
}
#[test]
fn calibrated_sculk_stripe_filters_and_wet_sensor_is_silent() {
    let (mut w, mut m) = (World::new(3), Machines::default());
    let b = CalibratedSculkSensor.with_waterlogged(true);
    assert_eq!(b.sculk_input(), Some([0, 0, -1]));
    w.set(15, 116, 0, b);
    w.set(15, 116, -1, Lever);
    m.edit(&mut w, [15, 116, -1], [1., 0., 0.], [0, -1, 0]);
    m.interact(&mut w, [15, 116, -1], 0);
    m.tick(&mut w, 0);
    m.vibrate(&mut w, [16, 116, 0], 1, 12, true);
    m.vibrate(&mut w, [31, 117, 0], 2, 15, true);
    m.tick(&mut w, 20);
    assert_eq!(m.signal(P), 0);
    m.vibrate(&mut w, [31, 116, 0], 21, 15, true);
    m.tick(&mut w, 37);
    assert_eq!(m.signal(P), 1);
    assert_eq!(m.sculk_frequency(P), 15);
    assert!(w.get(15, 116, 0).is_waterlogged());
    m.tick(&mut w, 47);
    assert_eq!(m.signal(P), 0);
    assert!(
        !m.audible_devices(47, FEET)
            .any(|e| matches!(e.sound, DeviceSound::SculkSensor(_)))
    );
    m.tick(&mut w, 57);
    assert_eq!(w.get(15, 116, 0), b);
}
#[test]
fn sculk_shriek_only_for_players_and_wet_direct_step_is_silent() {
    let (mut w, mut m) = (World::new(4), Machines::default());
    w.set(15, 116, 0, SculkShrieker);
    w.set(17, 116, 0, SculkSensor);
    m.vibrate(&mut w, [18, 116, 0], 0, 1, false);
    m.tick(&mut w, 1);
    m.tick(&mut w, 3);
    assert_eq!(w.get(15, 116, 0), SculkShrieker);
    m.tick(&mut w, 31);
    m.tick(&mut w, 41);
    m.vibrate(&mut w, [18, 116, 0], 42, 1, true);
    m.tick(&mut w, 43);
    m.tick(&mut w, 45);
    assert!(w.get(15, 116, 0).sculk_active());
    assert!(
        m.audible_devices(45, FEET)
            .any(|e| e.sound == DeviceSound::SculkShriek)
    );
    reload(&mut w, &mut m);
    m.tick(&mut w, 134);
    assert!(w.get(15, 116, 0).sculk_active());
    m.tick(&mut w, 135);
    assert_eq!(w.get(15, 116, 0), SculkShrieker);
    w.set(15, 116, 0, SculkShrieker.with_waterlogged(true));
    m.sculk_step(&mut w, P, 140);
    assert!(w.get(15, 116, 0).sculk_active());
    assert!(
        !m.audible_devices(140, FEET)
            .any(|e| e.sound == DeviceSound::SculkShriek)
    );
}

#[test]
fn calibrated_sculk_stripe_does_not_output_and_support_is_strong() {
    for d in [[1, 0, 0], [0, 0, 1], [-1, 0, 0], [0, 0, -1]] {
        let mut w = World::new(9);
        let mut m = Machines::default();
        let b = CalibratedSculkSensor.facing(d.map(|v| -v as f32));
        assert_eq!(b.sculk_input(), Some(d));
        w.set(15, 116, 0, b);
        w.set(15, 115, 0, Stone);
        m.vibrate(&mut w, P, 0, 6, true);
        m.tick(&mut w, 1);
        assert_eq!(m.signal(P), 15);
        assert_eq!(m.adjacent(&mut w, [15 + d[0], 116, d[2]]), 0);
        assert_eq!(m.adjacent(&mut w, [15 - d[0], 116, -d[2]]), 15);
        assert_eq!(m.adjacent(&mut w, [15, 114, 0]), 15);
    }
}

#[test]
fn sculk_game_loop_places_arms_triggers_and_clears_sensor() {
    use rustcraft_survival::life::{Aim, Command, Explorer, Life};
    let (mut w, mut life, mut a) = (World::new(42), Life::default(), Explorer::default());
    let aim = |x| Aim {
        feet: [15.5, 116., -3.5],
        direction: [0., -0.3, 1.],
        slot: 0,
        hit: Some(([x, 115, 0], [x, 116, 0])),
        can_place: true,
    };
    for x in 15..=17 {
        w.set(x, 115, 0, Stone);
    }
    a.pack.items.belt[0] = Some(Stack::one(4332));
    assert_eq!(
        life.act(&mut w, &mut a, aim(15), false, Some(Command::Use))
            .changed,
        Some(P)
    );
    assert!(a.pack.items.belt[0].is_none());
    life.machines.vibrate(&mut w, [16, 116, 0], 0, 1, true);
    for _ in 0..10 {
        life.tick(&mut w, &[]);
    }
    assert_eq!(w.get(15, 116, 0), SculkSensor);
    a.pack.items.belt[0] = Some(Stack::one(1));
    assert_eq!(
        life.act(&mut w, &mut a, aim(17), false, Some(Command::Use))
            .changed,
        Some([17, 116, 0])
    );
    for _ in 0..2 {
        life.tick(&mut w, &[]);
    }
    assert_eq!(life.machines.sculk_frequency(P), 13);
    assert!(life.change(&mut w, P, Air));
    assert_eq!(life.machines.signal(P), 0);
    life.change(&mut w, P, SculkShrieker);
    life.tick_actor(&mut w, &mut a, [15.5, 116.5, 0.5], false);
    assert!(w.get(15, 116, 0).sculk_active());
}

#[test]
fn all_wool_shapes_are_quiet_but_only_full_wool_blocks_a_passing_signal() {
    use rustcraft_survival::{
        life::{Aim, Command, Explorer, Life},
        progress::Mode,
    };
    let site = [17, 116, 0];
    let mut aim = Aim {
        feet: [17.5, 116., -3.5],
        direction: [0., -0.3, 1.],
        slot: 0,
        hit: None,
        can_place: true,
    };
    for block in [BlackWool, WhiteCarpet, BlackWoolSlab, WhiteWoolStairs] {
        let (mut w, mut life, mut a) = (World::new(42), Life::default(), Explorer::default());
        a.mode = Mode::Creative;
        a.pack.items.belt[0] = placement::pick(block);
        w.set(15, 115, 0, Stone);
        w.set(15, 116, 0, SculkSensor);
        w.set(17, 115, 0, Stone);
        aim.hit = Some(([17, 115, 0], site));
        let placed = life.act(&mut w, &mut a, aim, false, Some(Command::Use));
        assert_eq!(placed.changed, Some(site), "{block:?}");
        let state = w.get(17, 116, 0);
        for _ in 0..3 {
            life.tick(&mut w, &[]);
        }
        assert_eq!(life.machines.sculk_frequency(P), 0, "placed {block:?}");
        aim.hit = Some((site, [17, 116, -1]));
        let mined = life.act(&mut w, &mut a, aim, true, None);
        assert_eq!(mined.changed, Some(site), "{block:?}");
        for _ in 0..3 {
            life.tick(&mut w, &[]);
        }
        assert_eq!(life.machines.sculk_frequency(P), 0, "mined {block:?}");
        w.set(17, 116, 0, state);
        life.machines
            .vibrate(&mut w, [19, 116, 0], life.time, 7, false);
        for _ in 0..4 {
            life.tick(&mut w, &[]);
        }
        let expected = if block == BlackWool { 0 } else { 7 };
        assert_eq!(life.machines.sculk_frequency(P), expected, "{block:?}");
    }
}

#[test]
fn a_terrain_sensor_wakes_unregistered_receivers_on_its_first_vibration() {
    let (mut w, mut m) = (World::new(9), Machines::default());
    w.set(15, 116, 0, SculkSensor);
    w.set(16, 116, 0, Block::comparator([1, 0, 0], false, false));
    w.set(17, 116, 0, RedstoneLamp);
    let eyes = [0, 0, 1];
    w.set(15, 116, -1, Block::observer(eyes, false));
    m.vibrate(&mut w, [14, 116, 0], 0, 6, true);
    m.tick(&mut w, 1);
    assert_eq!(m.sculk_frequency(P), 6);
    reload(&mut w, &mut m);
    m.tick(&mut w, 2);
    assert_eq!(m.signal([16, 116, 0]), 0);
    assert_eq!(w.get(15, 116, -1), Block::observer(eyes, false));
    m.tick(&mut w, 3);
    assert_eq!(m.signal([16, 116, 0]), 6);
    assert_eq!(w.get(17, 116, 0), LitRedstoneLamp);
    assert_eq!(w.get(15, 116, -1), Block::observer(eyes, true));
    m.tick(&mut w, 5);
    assert_eq!(w.get(15, 116, -1), Block::observer(eyes, false));
    m.tick(&mut w, 31);
    m.tick(&mut w, 33);
    assert_eq!(m.signal([16, 116, 0]), 0);
    m.tick(&mut w, 37);
    assert_eq!(w.get(17, 116, 0), RedstoneLamp);
}
