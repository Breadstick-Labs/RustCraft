use super::*;

#[test]
fn all_states_survive_a_sticky_stroke_or_are_explicitly_displaced() {
    use Block::*;
    let mut w = World::new(12);
    for &b in Block::ALL {
        let mut m = Machines::default();
        let switch = [14, 116, 0];
        let head = [16, 116, 0];
        let end = [17, 116, 0];
        // A neighbor edit can adopt the previous case's detector or observer.
        // Clear the stroke before registering the next piston.
        w.set(16, 116, 0, Air);
        w.set(17, 116, 0, Air);
        place(&mut w, &mut m, [15, 116, 0], StickyPiston, EAST);
        place(&mut w, &mut m, switch, Lever, EAST);
        // Test the material independently of any active circuit at that cell.
        w.set(16, 116, 0, b);
        assert!(m.interact(&mut w, switch, 0));
        m.tick(&mut w, 0);
        let (response, front, far, restored) = match b.launch_id() {
            0 | 4392 | 4393 => ("empty", PistonHeadEast, Air, Air),
            // Living growth breaks. A dead specimen moves dry, preserving
            // its facing. Its support is checked by the environment later.
            215 | 217 if b.variant() < 5 => ("displace", PistonHeadEast, Air, Air),
            6
            | 8..=11
            | 18
            | 30
            | 31
            | 32
            | 37..=40
            | 50
            | 51
            | 55
            | 59
            | 65
            | 69..=72
            | 75..=78
            | 81
            | 83
            | 86
            | 91..=94
            | 103..=106
            | 111
            | 115
            | 122
            | 124
            | 158
            | 178
            | 179
            | 64
            | 180
            | 186..=201
            | 203
            | 206..=208
            | 223
            | 228
            | 247..=250
            | 4173..=4176
            | 4179..=4199
            | 4200..=4216
            | 4229
            | 4233
            | 4235..=4239
            | 4249
            | 4252..=4256
            | 4273
            | 4274
            | 4278..=4284
            | 4288
            | 4301
            | 4302
            | 4304
            | 4305
            | 4306
            | 4308
            | 4309..=4316
            | 4320..=4326
            | 4328
            | 4334..=4353
            | 4367..=4371
            | 4374
            | 4376
            | 4379
            | 4385
            | 4387
            | 4388
            | 4390
            | 4391 => ("displace", PistonHeadEast, Air, Air),
            7
            | 23
            | 25
            | 26
            | 34
            | 36
            | 49
            | 52
            | 54
            | 239..=241
            | 4250
            | 61..=63
            | 4294
            | 4295
            | 68
            | 84
            | 90
            | 116
            | 117
            | 119
            | 120
            | 210
            | 212
            | 213
            | 236
            | 237
            | 4223
            | 4226
            | 4246
            | 4247
            | 4248
            | 4257..=4272
            | 4285
            | 4290
            | 4296..=4299
            | 4307
            | 4318
            | 4319
            | 4327
            | 4329
            | 4331..=4333
            | 4354..=4366
            | 4377
            | 4378
            | 4380..=4384
            | 4389
            | 4394..=4400 => ("stop", b, Air, b),
            _ if matches!(b, HallCoffer | TideSeal | SunSeal) => ("stop", b, Air, b),
            _ if b.is_waterlogged() => {
                let dry = b.with_waterlogged(false);
                ("move", PistonHeadEast, dry, dry)
            }
            4286 => {
                // Moving cancels an in-flight observer pulse and preserves its eyes.
                let resting = Block::observer(b.observer_face().unwrap(), false);
                ("move", PistonHeadEast, resting, resting)
            }
            235 => ("push_only", PistonHeadEast, b, Air),
            _ => ("move", PistonHeadEast, b, b),
        };
        assert_eq!(
            (read(&mut w, head), read(&mut w, end)),
            (front, far),
            "{b:?} push"
        );
        let effects = m.take_effects();
        if response == "displace" || b.is_waterlogged() && response == "move" {
            assert_eq!(
                effects,
                [Effect::PistonDisplaced {
                    at: head,
                    site_pot: false,
                    // A fragile wet plant is broken whole. A movable
                    // solid leaves just its water behind.
                    block: if response == "displace" {
                        b
                    } else {
                        b.water_material()
                    },
                    direction: EAST
                }],
                "{b:?}"
            );
        } else {
            assert!(effects.is_empty(), "{b:?}");
        }
        resume(&mut m);
        // This matrix checks a full stroke including the return trip.
        assert!(m.interact(&mut w, switch, 3));
        m.tick(&mut w, 3);
        if let Some((sensor, strength)) = sensor_two_blocks_away(b) {
            // The first lever click reaches a resting sensor during the stroke.
            // It must stay in place through its pulse and cooldown.
            assert_eq!(read(&mut w, head), sensor, "{b:?}");
            assert_eq!(m.signal(head), strength, "{b:?}");
            assert_eq!(m.sculk_frequency(head), 10, "{b:?}");
            assert_eq!(read(&mut w, end), Air, "{b:?}");
            let cooldown = 3 + if b.launch_id() == 4329 { 10 } else { 30 };
            m.tick(&mut w, cooldown);
            assert_eq!(m.signal(head), 0, "{b:?}");
            m.tick(&mut w, cooldown + 10);
        }
        assert_eq!(
            (read(&mut w, head), read(&mut w, end)),
            (restored, if response == "push_only" { b } else { Air }),
            "{b:?} pull"
        );
        assert!(m.take_effects().is_empty(), "{b:?} duplicate harvest");
        record(
            "piston",
            b.state_id(),
            json!({"name":format!("{b:?}"),"material":b.launch_id(),"response":response}),
        );
    }
}

#[test]
fn a_sticky_retraction_leaves_an_extended_crossing_piston_intact() {
    let mut w = World::new(12);
    let mut m = Machines::default();
    let sticky = [15, 116, 0];
    let first = [14, 116, 0];
    let second = [17, 116, -1];
    place(&mut w, &mut m, sticky, Block::StickyPiston, EAST);
    place(&mut w, &mut m, first, Block::Lever, EAST);
    place(&mut w, &mut m, [17, 116, 0], Block::Piston, [0, 0, 1]);
    place(&mut w, &mut m, second, Block::Lever, EAST);
    for (t, switch) in [first, second, first, second].into_iter().enumerate() {
        assert!(m.interact(&mut w, switch, t as u64));
        m.tick(&mut w, t as u64);
        assert_eq!(read(&mut w, [17, 116, 0]), Block::PistonSouth);
        assert_eq!(
            read(&mut w, [17, 116, 1]) == Block::PistonHeadSouth,
            (1..=2).contains(&t)
        );
        assert_eq!(
            read(&mut w, [16, 116, 0]),
            if t < 2 {
                Block::PistonHeadEast
            } else {
                Block::Air
            }
        );
        resume(&mut m);
    }
    record(
        "control",
        "crossed",
        json!({"material":29,"pull_extended":false}),
    );
}

#[test]
fn push_limit_is_atomic_in_six_directions() {
    let mut w = World::new(37);
    for d in [EAST, [-1, 0, 0], DOWN, [0, 1, 0], [0, 0, 1], [0, 0, -1]] {
        let at = |i| [15 + d[0] * i, 110 + d[1] * i, 15 + d[2] * i];
        for count in [1, 12, 13] {
            let mut m = Machines::default();
            for i in 1..=14 {
                let [x, y, z] = at(i);
                w.set(x, y, z, if i <= count { Block::Stone } else { Block::Air });
            }
            place(&mut w, &mut m, at(0), Block::Piston, d);
            place(&mut w, &mut m, at(-1), Block::Lever, d);
            assert!(m.interact(&mut w, at(-1), 0));
            m.tick(&mut w, 0);
            assert_eq!(read(&mut w, at(0)).device_front(), Some(d));
            for i in 1..=14 {
                let expected = if count <= 12 && i == 1 {
                    Block::piston_head(d)
                } else if i <= count + i32::from(count <= 12) {
                    Block::Stone
                } else {
                    Block::Air
                };
                assert_eq!(
                    read(&mut w, at(i)),
                    expected,
                    "{d:?} length {count} index {i}"
                );
            }
            record(
                "stroke",
                format!("{d:?}/{count}"),
                json!({"material":33,"blocks":count,"extended":m.signal(at(0))>0}),
            );
        }
    }
}

#[test]
fn displaced_controls_drop_once_without_resetting_the_device_at_the_outlet() {
    use crate::{
        Stack,
        life::{Aim, Body, Command, Explorer, Life},
    };
    use Block::*;
    let mut w = World::new(53);
    let switches = Block::ALL.iter().filter_map(|&b| {
        let id = b.launch_id();
        (b.is_switch_addition() && Block::from_item(id, b.variant().into()) == Some(b))
            .then_some((b, id))
    });
    for (block, item) in [
        (RedstoneWire, 331),
        (RedstoneTorch, 76),
        (Repeater, 356),
        (Lever, 69),
        (StoneButton, 77),
        (StonePlate, 70),
        (WoodPlate, 72),
        (Torch, 50),
        (CopperTorch, 223),
        (Ladder, 65),
        (Pumpkin, 86),
        (JackOLantern, 91),
        (Melon, 360),
        (Cobweb, 287),
        (DragonEgg, 122),
        (Cake, 0),
        (LitPinkCandleCake, 4207),
        (CandleCake, 4200),
        (SnowLayer, 0),
        (Fire, 0),
    ]
    .into_iter()
    .chain(switches)
    {
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        let switch = [14, 116, 0];
        let head = [16, 116, 0];
        let outlet = [17, 116, 0];
        for x in 14..=18 {
            w.set(x, 115, 0, Stone);
            w.set(x, 116, 0, Air);
        }
        place(&mut w, &mut life.machines, switch, Lever, EAST);
        place(&mut w, &mut life.machines, [15, 116, 0], StickyPiston, EAST);
        place(&mut w, &mut life.machines, outlet, Lever, EAST);
        if matches!(block, Torch | CopperTorch) {
            let mut player = Explorer::default();
            player.pack.items.belt[0] = Some(Stack::one(item));
            let aim = Aim {
                feet: [16.5, 116., 2.5],
                direction: [0., -0.6, -0.8],
                slot: 0,
                hit: Some(([16, 115, 0], head)),
                can_place: true,
            };
            assert_eq!(
                life.act(&mut w, &mut player, aim, false, Some(Command::Use))
                    .changed,
                Some(head)
            );
            assert_eq!(life.nearest_light(aim.feet), Some(head));
        } else {
            place(&mut w, &mut life.machines, head, block, EAST);
        }
        assert!(life.machines.interact(&mut w, outlet, 0));
        assert!(life.machines.interact(&mut w, switch, 0));
        life.tick(&mut w, &[]);
        assert_eq!(read(&mut w, head), PistonHeadEast, "{block:?}");
        assert_eq!(life.machines.signal(head), 0, "{block:?}");
        assert_eq!(life.nearest_light([16., 116., 0.]), None, "{block:?}");
        life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        assert!(life.machines.interact(&mut w, switch, life.time));
        for _ in 0..25 {
            life.tick(&mut w, &[]);
            life.take_changes();
        }
        assert_eq!(read(&mut w, head), Air, "{block:?}");
        assert_eq!(read(&mut w, outlet), OnLever, "{block:?}");
        assert_eq!(life.machines.signal(outlet), 15, "{block:?}");
        let drops: Vec<_> = life
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(stack) => Some(stack),
                _ => None,
            })
            .collect();
        if item == 0 {
            assert!(drops.is_empty(), "{block:?}: {drops:?}");
        } else {
            assert_eq!(drops.len(), 1, "{block:?}");
            assert_eq!(drops[0].id, item, "{block:?}");
            assert!(drops[0].valid());
            if matches!(item, 72 | 206..=208) {
                assert_eq!(drops[0], crate::placement::pick(block).unwrap());
            }
            if block == Melon {
                assert!((3..=7).contains(&drops[0].count));
            } else {
                assert_eq!(drops[0].count, 1);
            }
        }
        record(
            "displaced",
            format!("{block:?}"),
            json!({"material":block.launch_id(),
            "drops":drops,"outlet_power":life.machines.signal(outlet)}),
        );
    }
}

#[test]
fn removing_an_extended_piston_frees_the_cell_for_a_waiting_piston() {
    use Block::*;
    let shared = [16, 116, 0];
    let first = [16, 116, -1];
    let second = [15, 116, 0];
    let a = [16, 116, -2];
    let b = [14, 116, 0];
    for owner in [Piston, StickyPiston] {
        for waiting in [Piston, StickyPiston] {
            let key = format!("{owner:?}/{waiting:?}");
            let mut w = World::new(12);
            let mut m = Machines::default();
            place(&mut w, &mut m, first, owner, [0, 0, 1]);
            place(&mut w, &mut m, second, waiting, EAST);
            place(&mut w, &mut m, a, Lever, EAST);
            place(&mut w, &mut m, b, Lever, EAST);
            assert!(m.interact(&mut w, a, 0));
            m.tick(&mut w, 0);
            assert!(m.interact(&mut w, b, 1));
            m.tick(&mut w, 1);
            assert_eq!([m.signal(first), m.signal(second)], [15, 0], "{key}");
            assert_eq!(read(&mut w, shared), PistonHeadSouth);
            resume(&mut m);
            place(&mut w, &mut m, first, Air, EAST);
            assert_eq!(read(&mut w, shared), Air);
            m.tick(&mut w, 2);
            let retry = m.signal(second);
            assert_eq!(retry, 15, "{key} stayed blocked");
            assert_eq!(read(&mut w, shared), PistonHeadEast);
            assert!(m.interact(&mut w, b, 3));
            m.tick(&mut w, 3);
            assert_eq!(read(&mut w, shared), Air);
            assert!(m.take_effects().is_empty(), "{key}");
            record(
                "crossing",
                key,
                json!({"material":owner.launch_id(),"receiver":waiting.launch_id(),
                                      "signal_after_removal":retry}),
            );
        }
    }
}

#[test]
fn moving_a_banner_anchor_drops_the_original_pose_exactly_once() {
    let mut world = World::new(12);
    for &block in Block::ALL.iter().filter(|b| b.is_banner()) {
        let mut circuits = Machines::default();
        let [dx, dy, dz] = block.support().unwrap();
        // Move perpendicular to the mount, so the piston never touches the fabric.
        let direction = if dx == 0 { EAST } else { [0, 0, 1] };
        let cell = |i| [15 + direction[0] * i, 116, 15 + direction[2] * i];
        let at = [15 - dx, 116 - dy, 15 - dz];
        place(
            &mut world,
            &mut circuits,
            cell(-1),
            Block::StickyPiston,
            direction,
        );
        place(&mut world, &mut circuits, cell(-2), Block::Lever, direction);
        world.set(15, 116, 15, Block::Stone);
        world.set(at[0], at[1], at[2], block);
        assert!(circuits.interact(&mut world, cell(-2), 0));
        circuits.tick(&mut world, 0);
        assert_eq!(read(&mut world, cell(1)), Block::Stone);
        assert_eq!(read(&mut world, at), Block::Air);
        assert_eq!(
            circuits.take_effects(),
            [Effect::Unmounted {
                at,
                block,
                banner: None
            }]
        );
        assert!(circuits.interact(&mut world, cell(-2), 3));
        circuits.tick(&mut world, 3);
        assert_eq!(read(&mut world, cell(0)), Block::Stone);
        assert!(circuits.take_effects().is_empty());
        for i in [-2, -1] {
            let [x, y, z] = cell(i);
            world.set(x, y, z, Block::Air);
        }
    }
}

#[test]
fn wild_growth_piston_releases_a_large_shelf_and_exposes_new_stem_contacts() {
    use crate::{
        Stack,
        life::{Body, Life},
    };
    use Block::*;
    for fresh in [
        MushroomStem,
        BrownMushroomBlock.placed(),
        RedMushroomBlock.placed(),
    ] {
        let mut w = World::new(53);
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        let switch = [14, 116, 0];
        w.set(14, 115, 0, Stone);
        place(&mut w, &mut life.machines, switch, Lever, EAST);
        place(&mut w, &mut life.machines, [15, 116, 0], StickyPiston, EAST);
        w.set(16, 116, 0, fresh);
        w.set(16, 116, 1, Block::shelf_mushroom(2, true));
        w.set(17, 116, 1, fresh);
        assert!(life.machines.interact(&mut w, switch, 0));
        for _ in 0..3 {
            life.tick(&mut w, &[[15.5, 116., -3.5]]);
        }
        assert_eq!(w.get(16, 116, 1), Air);
        assert_eq!(w.get(17, 116, 0).mushroom_pores(), Some(32));
        assert_eq!(w.get(17, 116, 1).mushroom_pores(), Some(16));
        let drops: Vec<_> = life
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) => Some(s),
                _ => None,
            })
            .collect();
        assert_eq!(
            drops,
            [Stack {
                count: 2,
                ..Stack::one(4304)
            }]
        );
    }
}

#[test]
fn sticky_payloads_stay_forward_for_one_or_two_ticks_then_pull_after_settling() {
    use Block::*;
    let mut w = World::new(37);
    for d in [EAST, [-1, 0, 0], DOWN, [0, 1, 0], [0, 0, 1], [0, 0, -1]] {
        let at = |i| [15 + d[0] * i, 110 + d[1] * i, 15 + d[2] * i];
        for motor in [Piston, StickyPiston] {
            for width in [1, 2, 3, 80] {
                let mut m = Machines::default();
                place(&mut w, &mut m, at(2), Air, d);
                place(&mut w, &mut m, at(1), Stone, d);
                place(&mut w, &mut m, at(0), motor, d);
                place(&mut w, &mut m, at(-1), Lever, d);
                assert!(m.interact(&mut w, at(-1), 41));
                m.tick(&mut w, 41);
                assert_eq!(read(&mut w, at(1)), Block::piston_head(d));
                assert_eq!(read(&mut w, at(2)), Stone);
                resume(&mut m);
                let end = 41 + width;
                assert!(m.interact(&mut w, at(-1), end));
                m.tick(&mut w, end);
                let pull = motor == StickyPiston && width >= 3;
                let expected = if pull { [Stone, Air] } else { [Air, Stone] };
                assert_eq!(
                    [read(&mut w, at(1)), read(&mut w, at(2))],
                    expected,
                    "{motor:?} {d:?} width {width}"
                );
                assert_eq!(m.signal(at(0)), 0);
                assert!(m.take_effects().is_empty());
                resume(&mut m);
                m.tick(&mut w, end + 5);
                assert_eq!([read(&mut w, at(1)), read(&mut w, at(2))], expected);
            }
        }
    }
}

#[test]
fn early_release_requires_a_matching_push_and_older_saves_are_settled() {
    use Block::*;
    let mut w = World::new(38);
    let [lever, base, head, end] = [13, 14, 15, 16].map(|x| [x, 110, 8]);
    for (start, replacement, legacy, expected) in [
        (Air, Some(Dirt), false, Dirt),
        (Stone, Some(Dirt), false, Dirt),
        (Stone, None, true, Stone),
    ] {
        let mut m = Machines::default();
        for (at, block) in [
            (end, Air),
            (head, start),
            (base, StickyPiston),
            (lever, Lever),
        ] {
            place(&mut w, &mut m, at, block, EAST);
        }
        assert!(m.interact(&mut w, lever, 7));
        m.tick(&mut w, 7);
        assert_eq!(read(&mut w, head), PistonHeadEast);
        if let Some(block) = replacement {
            place(&mut w, &mut m, end, block, EAST);
        }
        if legacy {
            // An older checkpoint contains the extended node and head, but
            // no record of a recently pushed payload.
            let mut saved = serde_json::to_value(&m).unwrap();
            assert!(
                saved["nodes"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .any(|entry| { entry[1].as_object_mut().unwrap().remove("pushed").is_some() })
            );
            m = serde_json::from_value(saved).unwrap();
        }
        assert!(m.interact(&mut w, lever, 8));
        m.tick(&mut w, 8);
        assert_eq!(read(&mut w, head), expected);
        assert_eq!(read(&mut w, end), Air);
    }
}
