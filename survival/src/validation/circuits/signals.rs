use super::*;
use crate::{
    Stack,
    life::{Body, Creature, Life},
};

#[test]
fn pressure_plates_distinguish_living_feet_from_loose_objects() {
    let mut w = World::new(44);
    for plate in [Block::StonePlate, Block::WoodPlate, Block::DetectorRail] {
        for (name, body) in [
            ("player", None),
            ("sheep", Some(Body::Creature(Creature::Sheep))),
            ("calf", Some(Body::Young(Creature::Cow))),
            ("pickup", Some(Body::Drop(Stack::one(4)))),
            (
                "egg",
                Some(Body::Thrown {
                    velocity: [0.; 3],
                    item: 344,
                }),
            ),
        ] {
            let p = [15, 116, 0];
            let feet = [15.5, 116., 0.5];
            let mut life = Life::default();
            life.rules.spawn_monsters = false;
            life.rules.spawn_animals = false;
            w.set(15, 115, 0, Block::Stone);
            place(&mut w, &mut life.machines, p, plate, EAST);
            if let Some(b) = body {
                life.entity(feet, b, 10);
                life.tick(&mut w, &[[17.5, 116., 0.5]]);
            } else {
                life.tick(&mut w, &[feet]);
            }
            let active = life.machines.signal(p) > 0;
            let living = matches!(name, "player" | "sheep" | "calf");
            assert_eq!(
                active,
                plate == Block::WoodPlate || (plate == Block::StonePlate && living),
                "{plate:?}/{name}"
            );
            record(
                "contact",
                format!("{plate:?}/{name}"),
                json!({"material":plate.launch_id(),"active":active}),
            );
        }
    }
}

#[test]
fn parked_carts_hold_a_detector_over_a_save_and_release_it_on_removal() {
    use rustcraft_voxel::vehicles::VehicleKind::{Cart, ChestCart, FurnaceCart};
    let mut w = World::new(30);
    for kind in [Cart, ChestCart, FurnaceCart] {
        let mut life = Life::default();
        life.rules.spawn_monsters = false;
        life.rules.spawn_animals = false;
        let p = [-17, 116, 0];
        let gauge = [-16, 116, 0];
        w.set(-17, 115, 0, Block::Stone);
        place(&mut w, &mut life.machines, p, Block::DetectorRail, EAST);
        place(&mut w, &mut life.machines, gauge, Block::NoteBlock, EAST);
        let id = life.fleet.launch(&mut w, kind, p, [1., 0., 0.]).unwrap();
        let mut held = 0;
        for tick in 1..=42 {
            if tick == 20 {
                life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            }
            if tick == 22 {
                assert!(!life.fleet.break_vehicle(id).is_empty());
            }
            // Keep the cart's chunk simulated without stepping on the detector.
            life.tick(&mut w, &[[-14.5, 116., 0.5]]);
            let on = read(&mut w, p) == Block::ActiveDetectorRail;
            assert_eq!(on, tick < 41, "{kind:?} at tick {tick}");
            assert_eq!(life.machines.signal(gauge), if on { 15 } else { 0 });
            held += u32::from(on);
        }
        record(
            "detector",
            format!("{kind:?}"),
            json!({
                "material":Block::DetectorRail.launch_id(), "held_ticks":held,
                "last_contact":21, "released":life.machines.signal(p)==0,
            }),
        );
    }
}

#[test]
fn repeater_settings_retime_short_inputs_and_ignore_the_sides() {
    let mut w = World::new(55);
    let p = [15, 116, 15];
    for d in [EAST, [-1, 0, 0], [0, 0, 1], [0, 0, -1]] {
        let back = [15 - d[0], 116, 15 - d[2]];
        let front = [15 + d[0], 116, 15 + d[2]];
        let side = [15 + d[2], 116, 15 + d[0]];
        for setting in 0..4 {
            let delay = 2 * (setting + 1);
            let mut m = Machines::default();
            place(&mut w, &mut m, p, Block::Repeater, d);
            place(&mut w, &mut m, front, Block::NoteBlock, d);
            for lever in [side, back] {
                place(&mut w, &mut m, lever, Block::Lever, d);
                assert!(m.interact(&mut w, lever, 0));
            }
            for _ in 0..setting {
                assert!(m.interact(&mut w, p, 0));
            }
            let mut ticks = Vec::new();
            for t in 0..=delay * 2 + 1 {
                if t == 1 {
                    assert!(m.interact(&mut w, back, 1));
                }
                m.tick(&mut w, t);
                if t == 1 || t == delay {
                    resume(&mut m);
                }
                assert_eq!(m.signal(side), 15);
                let expected = if (delay..delay * 2).contains(&t) {
                    15
                } else {
                    0
                };
                assert_eq!(m.signal(front), expected, "{d:?} delay {delay} tick {t}");
                if m.signal(p) > 0 {
                    ticks.push(t);
                }
            }
            assert_eq!(ticks, (delay..2 * delay).collect::<Vec<_>>());
            record(
                "repeater",
                format!("{d:?}/{}", setting + 1),
                json!({"material":93,"delay_ticks":ticks[0],"pulse_ticks":ticks.len()}),
            );
        }
    }
}

#[test]
fn each_wire_reports_its_strength_and_traction_expires_after_eight_links() {
    let mut w = World::new(42);
    for material in [Block::RedstoneWire, Block::PoweredRail] {
        let mut m = Machines::default();
        let at = |i| [-18 + i, 116, 0];
        for i in 1..=17 {
            place(&mut w, &mut m, at(i), material, EAST);
        }
        place(&mut w, &mut m, at(0), Block::Lever, EAST);
        let mut levels = vec![];
        for tick in 0..=1 {
            assert!(m.interact(&mut w, at(0), tick));
            m.tick(&mut w, tick);
            for i in 1..=17 {
                let level = if tick == 1 || (material == Block::PoweredRail && i > 9) {
                    0
                } else {
                    16u8.saturating_sub(i as u8)
                };
                assert_eq!(m.signal(at(i)), level, "{material:?} cell {i} tick {tick}");
                if material == Block::RedstoneWire {
                    assert_eq!(
                        read(&mut w, at(i)),
                        if level > 0 {
                            Block::LitWire
                        } else {
                            Block::RedstoneWire
                        }
                    );
                }
                if tick == 0 {
                    levels.push(m.signal(at(i)));
                }
            }
            resume(&mut m);
        }
        record(
            "line",
            format!("{material:?}"),
            json!({"material":material.launch_id(),"levels":levels,
                "reach":levels.iter().take_while(|&&s| s > 0).count()}),
        );
    }
}

#[test]
fn removing_an_attached_switch_releases_its_load_through_an_opaque_support() {
    let mut w = World::new(42);
    for (support, conducts) in [
        (Block::Stone, true),
        (Block::Planks, true),
        (Block::Glass, false),
        (Block::Slab, false),
        (Block::Leaves, false),
        (Block::Fence, false),
        (Block::Air, false),
    ] {
        let mut m = Machines::default();
        // Keep the switch level with the piston to exclude quasi-power.
        let lever = [14, 116, 0];
        let p = [16, 116, 0];
        let head = [17, 116, 0];
        place(&mut w, &mut m, [15, 116, 0], support, EAST);
        place(&mut w, &mut m, p, Block::Piston, EAST);
        w.set(14, 116, 0, Block::Lever);
        m.edit(&mut w, lever, [0., 0., 1.], EAST);
        m.tick(&mut w, 0);
        assert!(m.interact(&mut w, lever, 1));
        m.tick(&mut w, 1);
        let extended = read(&mut w, head) == Block::PistonHeadEast;
        assert_eq!(extended, conducts, "{support:?} active");
        place(&mut w, &mut m, lever, Block::Air, EAST);
        m.tick(&mut w, 2);
        assert_eq!(read(&mut w, head), Block::Air, "{support:?} removed");
        record(
            "support",
            format!("{support:?}"),
            json!({"material":support.launch_id(),"conducts":extended}),
        );
    }
}

#[test]
fn contacts_resample_at_the_first_deadline_even_across_reload() {
    let mut w = World::new(13);
    let plate = [15, 116, 0];
    for block in [Block::StonePlate, Block::WoodPlate, Block::DetectorRail] {
        for last in [0, 19, 20, 21, 39, 40] {
            let mut m = Machines::default();
            place(&mut w, &mut m, plate, block, EAST);
            let expected = 20 * (last / 20 + 1);
            let mut released = None;
            for t in 0..=expected {
                if t <= last {
                    m.contact(
                        &mut w,
                        plate,
                        block == Block::DetectorRail,
                        block == Block::WoodPlate,
                        t,
                    );
                }
                m.tick(&mut w, t);
                if m.signal(plate) == 0 {
                    released.get_or_insert(t);
                }
                if matches!(t, 1 | 19 | 20 | 39) {
                    resume(&mut m);
                }
            }
            assert_eq!(released, Some(expected), "{block:?}, last contact {last}");
            record(
                "release",
                format!("{block:?}/{last}"),
                json!({"material":block.launch_id(),"last_contact":last,"released":released}),
            );
        }
    }
}

#[test]
fn each_input_can_invert_a_torch_but_dust_cannot_relay_into_more_dust_via_stone() {
    use Block::*;
    let mut world = World::new(64);
    let stone = [15, 116, 0];
    let inverter = [16, 116, 0];
    let output = [17, 116, 0];
    let wire = [15, 116, 1];
    for input in [
        Lever,
        StoneButton,
        StonePlate,
        WoodPlate,
        DetectorRail,
        RedstoneWire,
        Repeater,
        RedstoneTorch,
    ] {
        let mut m = Machines::default();
        for x in 12..=17 {
            for y in 115..=117 {
                for z in 0..=1 {
                    world.set(x, y, z, Air);
                }
            }
        }
        place(&mut world, &mut m, stone, Stone, EAST);
        world.set(16, 116, 0, RedstoneTorch);
        m.edit(&mut world, inverter, [0., 0., 1.], [-1, 0, 0]);
        place(&mut world, &mut m, output, NoteBlock, EAST);
        m.tick(&mut world, 0);
        m.tick(&mut world, 2);
        assert_eq!(m.signal(output), 15);
        let source = match input {
            RedstoneTorch => [15, 115, 0],
            Repeater => [14, 116, 0],
            _ => [15, 117, 0],
        };
        place(&mut world, &mut m, source, input, EAST);
        let switch = [source[0] - 1, source[1], 0];
        match input {
            StonePlate | WoodPlate | DetectorRail => m.contact(
                &mut world,
                source,
                input == DetectorRail,
                input == WoodPlate,
                3,
            ),
            Lever | StoneButton => assert!(m.interact(&mut world, source, 3)),
            RedstoneTorch => (),
            _ => {
                place(&mut world, &mut m, switch, Lever, EAST);
                assert!(m.interact(&mut world, switch, 3));
                if input == RedstoneWire {
                    // Block the valid diagonal connection over the step.
                    world.set(15, 117, 1, Stone);
                    place(&mut world, &mut m, wire, RedstoneWire, EAST);
                }
            }
        }
        let mut off = None;
        for t in 3..=9 {
            m.tick(&mut world, t);
            if m.signal(output) == 0 {
                off.get_or_insert(t);
            }
            assert_eq!(m.signal(wire), 0, "weak power must not feed dust");
            if t == 4 {
                resume(&mut m);
            }
        }
        assert_eq!(
            off,
            Some(if matches!(input, RedstoneTorch | Repeater) {
                7
            } else {
                5
            }),
            "{input:?}"
        );
        place(&mut world, &mut m, source, Air, EAST);
        let mut restored = None;
        for t in 10..=12 {
            m.tick(&mut world, t);
            if m.signal(output) > 0 {
                restored.get_or_insert(t);
            }
        }
        assert_eq!(restored, Some(12), "{input:?}");
        assert_eq!(m.signal(output), 15, "{input:?}");
        record(
            "inverter",
            format!("{input:?}"),
            json!({"source":input.launch_id(),"receiver":76,"disabled":off,"restored":restored}),
        );
    }
}

// Drive the material through a repeater and read the far side with a
// note block. The middle cell starts without a registered device. A
// neighboring repeater adopts generated copper bulbs, which react to
// the edge but must never carry the signal through to the far side.
#[test]
fn every_passive_material_relays_the_same_signal_from_each_side() {
    use Block::*;
    let mut w = World::new(42);
    for &block in Block::ALL {
        let mut signals = std::collections::BTreeMap::new();
        for (direction, d) in SIDES {
            let mut m = Machines::default();
            let [switch, repeater, middle, gauge] = [-2, -1, 0, 1].map(|i| seam(d, i));
            for [x, y, z] in [switch, repeater, middle, gauge] {
                w.set(x, y - 1, z, Stone);
                w.set(x, y, z, Air);
            }
            w.set(middle[0], middle[1], middle[2], block);
            place(&mut w, &mut m, switch, Lever, d);
            place(&mut w, &mut m, repeater, Repeater, d);
            place(&mut w, &mut m, gauge, NoteBlock, d);
            assert!(m.interact(&mut w, switch, 0));
            for tick in 0..=5 {
                if tick == 3 {
                    resume(&mut m);
                    assert!(m.interact(&mut w, switch, tick));
                }
                m.tick(&mut w, tick);
                let level = m.signal(gauge);
                let high = (2..5).contains(&tick);
                assert_eq!(m.signal(repeater), if high { 15 } else { 0 });
                let input = m.adjacent(&mut w, gauge);
                // A note block converts analog input into an on/off signal.
                assert_eq!(if input > 0 { 15 } else { 0 }, level);
                let mut expected_block = block;
                // A receiver can be adopted from terrain by the edit beside it.
                // Its own output is distinct from passive conduction.
                // The lever is two cells from the sensor. Its first click arrives
                // at tick two and the return click falls inside the active period.
                let receiving = match block.with_waterlogged(false) {
                    SculkSensor => Some((SculkSensorActive, 12)),
                    CalibratedSculkSensor => Some((CalibratedSculkSensorActive, 14)),
                    CalibratedSculkSensorEast => Some((CalibratedSculkSensorEastActive, 14)),
                    CalibratedSculkSensorSouth => Some((CalibratedSculkSensorSouthActive, 14)),
                    CalibratedSculkSensorWest => Some((CalibratedSculkSensorWestActive, 14)),
                    _ => None,
                };
                let active = if let Some((sensor, strength)) = receiving {
                    if tick >= 2 {
                        expected_block = sensor.with_waterlogged(block.is_waterlogged());
                        assert_eq!(m.sculk_frequency(middle), 10);
                    }
                    Some(if tick >= 2 && block.sculk_input() != Some(d) {
                        strength
                    } else {
                        0
                    })
                } else if let Some(face) = block.comparator_output_face() {
                    let on = if block.sensor_power() > 0 {
                        tick < 2 || face == d
                    } else {
                        tick >= 4 && face == d
                    };
                    expected_block = Block::comparator(face, block.comparator_subtracts(), on);
                    Some(if on && face == d { 15 } else { 0 })
                } else if block.launch_id() == 4285 {
                    let light = if block.daylight_inverted() { 0 } else { 7 };
                    expected_block = Block::daylight_detector(block.daylight_inverted(), light);
                    Some(light)
                } else if let Some(face) = block.observer_face() {
                    let watches_input = face == d.map(|n| -n);
                    if watches_input || face == d {
                        let on = if block.sensor_power() > 0 {
                            tick < 2 || (watches_input && tick >= 4)
                        } else {
                            (2..4).contains(&tick)
                        };
                        expected_block = Block::observer(face, on);
                    }
                    Some(if watches_input {
                        expected_block.sensor_power()
                    } else {
                        0
                    })
                } else {
                    None
                };
                if let Some(head) = block.head() {
                    expected_block = block.head_pose(head.rotation, head.wall, high).unwrap();
                    assert_eq!(level, 0, "{block:?} {direction} tick {tick}");
                }
                if let Some((turn, mount, _)) = block.bell_state() {
                    expected_block = Block::bell(turn, mount, high);
                    assert_eq!(level, 0, "{block:?} {direction} tick {tick}");
                }
                // Generated iron hatches now register on the neighboring edit.
                // Preserve an initially open, unpowered hatch until its first edge.
                if block.launch_id() == 4275 {
                    if tick >= 2 || block.iron_hatch_powered() {
                        expected_block = Block::iron_hatch(
                            match block.hatch_side().unwrap() {
                                [0, 0, -1] => 0,
                                [1, 0, 0] => 1,
                                [0, 0, 1] => 2,
                                [-1, 0, 0] => 3,
                                other => panic!("invalid hatch side {other:?}"),
                            },
                            block.is_upper_hatch(),
                            high,
                            high,
                            block.is_waterlogged(),
                        );
                    }
                    assert_eq!(level, 0, "{block:?} {direction} tick {tick}");
                }
                // The lamp relays strong input through the cube. Its four-tick
                // afterglow does not extend the signal to the far side.
                if matches!(block, RedstoneLamp | LitRedstoneLamp) {
                    if tick >= 2 {
                        expected_block = LitRedstoneLamp;
                    }
                    assert_eq!(
                        level,
                        if high { 15 } else { 0 },
                        "{block:?} {direction} tick {tick}"
                    );
                }
                if let Some(mut bulb) = block.copper_bulb() {
                    bulb.lit ^= tick >= 2;
                    bulb.powered = high;
                    expected_block = bulb.block().unwrap();
                    assert_eq!(level, 0, "{block:?} {direction} tick {tick}");
                }
                assert_eq!(
                    w.loaded_cell(middle),
                    Some(expected_block),
                    "{block:?} {direction} tick {tick}"
                );
                if let Some(output) = active {
                    assert_eq!(input, output, "{block:?} {direction} tick {tick}");
                    if tick == 2 {
                        signals.insert(direction, 0);
                    }
                    continue;
                }
                if tick == 2 {
                    assert!(matches!(level, 0 | 15));
                    signals.insert(direction, level);
                }
                // A redstone block supplies its own weak signal even before registration.
                let expected = if block == RedstoneBlock {
                    15
                } else if high {
                    signals[direction]
                } else {
                    0
                };
                assert_eq!(level, expected, "{block:?} {direction} tick {tick}");
            }
        }
        let conducts = signals["east"] == 15 && block != RedstoneBlock;
        assert!(
            signals.values().all(|&level| level == signals["east"]),
            "{block:?}: {signals:?}"
        );
        match block {
            Stone | Planks | Dirt | Wool | Cobblestone | NoteBlock | Barrier | WetBarrier => {
                assert!(conducts, "{block:?}")
            }
            _ if block.launch_id() == 23 => assert!(conducts, "{block:?}"),
            Glass | Air | CaveAir | VoidAir | Slab | Fence | Leaves | Water | Lava
            | RedstoneBlock => {
                assert!(!conducts, "{block:?}")
            }
            _ => {}
        }
        record(
            "transmission",
            block.state_id(),
            json!({"material":block.launch_id(),
            "name":format!("{block:?}"),"conducts":conducts,"signals":signals}),
        );
    }
}

// Some worlds contain a device block before its controller is created.
// A dormant receiver must not turn into a signal path in the meantime.
#[test]
fn a_full_size_receiver_cannot_bridge_a_gap_before_registration() {
    use Block::*;
    for device in [Tideglass, Piston, StickyPiston, NoteBlock, Dispenser, Tnt] {
        for registered in [true, false] {
            let mut w = World::new(64);
            let mut m = Machines::default();
            let [switch, middle, gauge] = [-1, 0, 1].map(|i| seam(EAST, i));
            w.set(middle[0], middle[1] + 1, middle[2], Air);
            w.set(middle[0], middle[1], middle[2], device);
            if registered {
                m.edit(&mut w, middle, [0., 1., 0.], DOWN);
            }
            place(&mut w, &mut m, gauge, NoteBlock, EAST);
            w.set(switch[0], switch[1], switch[2], Lever);
            m.edit(&mut w, switch, [0., 0., 1.], EAST);
            assert!(m.interact(&mut w, switch, 0));
            m.tick(&mut w, 0);
            assert_eq!(m.signal(switch), 15);
            if device == Tideglass {
                assert_eq!(m.signal(middle), if registered { 15 } else { 0 });
            }
            assert_eq!(m.signal(gauge), 0, "{device:?} registered={registered}");
        }
    }
}

#[test]
fn a_repeater_drives_one_cell_through_a_dispenser_or_note_block() {
    use Block::*;
    let mut w = World::new(42);
    for (_, d) in SIDES {
        let [switch, input, middle, receiver, beyond] = [-2, -1, 0, 1, 2].map(|i| seam(d, i));
        for &b in Block::ALL
            .iter()
            .filter(|b| matches!(b.launch_id(), 23 | 25))
        {
            for registered in [false, true] {
                let mut m = Machines::default();
                for [x, y, z] in [switch, input, middle, receiver, beyond] {
                    w.set(x, y - 1, z, Stone);
                }
                place(&mut w, &mut m, switch, Lever, d);
                place(&mut w, &mut m, input, Repeater, d);
                if registered {
                    place(&mut w, &mut m, middle, b, b.device_front().unwrap_or(d));
                    if b.launch_id() == 23 {
                        for item in [4, 5] {
                            assert!(m.load_dispenser(&mut w, middle, item, 0, 64));
                        }
                    }
                } else {
                    w.set(middle[0], middle[1], middle[2], b);
                }
                place(&mut w, &mut m, receiver, NoteBlock, d);
                place(&mut w, &mut m, beyond, NoteBlock, d);
                let mut notes = Vec::new();
                let mut actions = Vec::new();
                for t in 0..=14 {
                    if t == 0 || t == 7 {
                        assert!(m.interact(&mut w, switch, t));
                    }
                    if t == 4 || t == 8 {
                        resume(&mut m);
                    }
                    m.tick(&mut w, t);
                    let high = (2..9).contains(&t);
                    assert_eq!(m.signal(input) > 0, high);
                    assert_eq!(m.signal(middle) > 0, registered && high);
                    assert_eq!(
                        m.signal(receiver) > 0,
                        high,
                        "{b:?} {d:?} registered={registered} t={t}"
                    );
                    assert_eq!(m.signal(beyond), 0);
                    for event in m.take_effects() {
                        match event {
                            Effect::Note { at, .. } => notes.push((t, at)),
                            Effect::Dispense {
                                item, direction, ..
                            } => actions.push((t, item, direction)),
                            _ => panic!("{event:?}"),
                        }
                    }
                }
                let mut expected = vec![(2, receiver)];
                if registered && b == NoteBlock {
                    expected.push((2, middle));
                }
                notes.sort_unstable();
                expected.sort_unstable();
                assert_eq!(notes, expected);
                if registered && b.launch_id() == 23 {
                    assert_eq!(actions, [(6, 4, b.device_front().unwrap_or(d))]);
                } else {
                    assert!(actions.is_empty());
                }
            }
        }
    }
}

#[test]
fn a_relay_releases_dust_on_driver_removal_and_rejects_a_side_facing_driver() {
    use Block::*;
    for b in [Dispenser, NoteBlock] {
        let mut w = World::new(42);
        let mut m = Machines::default();
        let [switch, input, load, wire, end] = [-2, -1, 0, 1, 2].map(|i| seam(EAST, i));
        for [x, y, z] in [switch, input, load, wire, end] {
            w.set(x, y - 1, z, Stone);
        }
        place(&mut w, &mut m, switch, Lever, EAST);
        place(&mut w, &mut m, input, Repeater, EAST);
        place(&mut w, &mut m, load, b, EAST);
        place(&mut w, &mut m, wire, RedstoneWire, EAST);
        place(&mut w, &mut m, end, RedstoneWire, EAST);
        assert!(m.interact(&mut w, switch, 0));
        for t in 0..=12 {
            if t == 5 {
                place(&mut w, &mut m, input, Air, EAST);
                resume(&mut m);
            }
            if t == 7 {
                let side = [0, 0, 1];
                place(&mut w, &mut m, input, Repeater, side);
                let driver = [input[0], input[1], input[2] - 1];
                w.set(driver[0], driver[1] - 1, driver[2], Stone);
                place(&mut w, &mut m, driver, Lever, side);
                assert!(m.interact(&mut w, driver, t));
            }
            m.tick(&mut w, t);
            let on = (2..5).contains(&t);
            assert_eq!(m.signal(input) > 0, on || t >= 9);
            assert_eq!(m.signal(load) > 0, on);
            assert_eq!(
                [m.signal(wire), m.signal(end)],
                if on { [15, 14] } else { [0, 0] }
            );
        }
    }
}
