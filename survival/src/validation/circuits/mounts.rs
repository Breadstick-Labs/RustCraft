mod surfaces;

use super::*;
use crate::{
    Stack,
    life::{Aim, Body, Command, Explorer, Life},
};
use rustcraft_voxel::vehicles::VehicleKind;

fn put(life: &mut Life, world: &mut World, item: u16, support: Cell, part: Cell) -> Option<Stack> {
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(Stack::one(item));
    life.act(
        world,
        &mut actor,
        Aim {
            feet: [16.5, 115., 3.5],
            direction: [1., 0., 0.],
            slot: 0,
            hit: Some((support, part)),
            can_place: true,
        },
        false,
        Some(Command::Use),
    );
    actor.pack.items.belt[0]
}

#[test]
fn a_lost_support_returns_a_single_portable_item_and_releases_its_load() {
    use Block::*;
    let mut w = World::new(451);
    let part = [16, 115, 0];
    let gauge = [17, 115, 0];
    let back = [15, 115, 0];
    let floor = [16, 114, 0];
    for (block, item, mounted) in [
        (RedstoneWire, 331, false),
        (Repeater, 356, false),
        (StonePlate, 70, false),
        (WoodPlate, 72, false),
        (PoweredRail, 27, false),
        (DetectorRail, 28, false),
        (Rail, 66, false),
        (WoodDoor, 324, false),
        (IronDoor, 330, false),
        (Lever, 69, true),
        (StoneButton, 77, true),
        (RedstoneTorch, 76, true),
    ] {
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        for x in 15..=17 {
            w.set(x, 114, 0, Stone);
            w.set(x, 115, 0, Air);
        }
        let support = if mounted {
            w.set(15, 115, 0, Stone);
            back
        } else {
            floor
        };
        place(&mut w, &mut life.machines, gauge, NoteBlock, EAST);
        assert_eq!(
            put(&mut life, &mut w, item, support, part),
            None,
            "{block:?} placement"
        );
        assert_eq!(
            read(&mut w, part).launch_id(),
            block.launch_id(),
            "{block:?}"
        );
        match block {
            RedstoneWire | Repeater | PoweredRail | WoodDoor | IronDoor => {
                place(&mut w, &mut life.machines, back, Lever, EAST);
                assert!(life.machines.interact(&mut w, back, 0));
            }
            Lever | StoneButton => assert!(life.machines.interact(&mut w, part, 0)),
            DetectorRail => {
                life.fleet
                    .launch(&mut w, VehicleKind::Cart, part, [1., 0., 0.])
                    .unwrap();
            }
            _ => (),
        }
        for _ in 0..4 {
            life.tick(&mut w, &[[16.5, 115., 0.5]]);
            life.take_changes();
        }
        let before = life.machines.adjacent(&mut w, gauge);
        assert_eq!(life.machines.signal(gauge), before);
        if matches!(block, WoodDoor | IronDoor) {
            assert!(read(&mut w, part).is_open_door());
            assert!(w.get(16, 116, 0).is_upper_door());
        }
        let output = !matches!(block, Rail | PoweredRail | WoodDoor | IronDoor);
        assert_eq!(before, if output { 15 } else { 0 }, "{block:?} before");
        assert!(life.change(&mut w, support, Air));
        life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        for _ in 0..23 {
            life.tick(&mut w, &[[18.5, 115., 0.5]]);
            life.take_changes();
        }
        assert_eq!(w.get(16, 116, 0), Air, "{block:?} left an upper half");
        assert_eq!(read(&mut w, part), Air, "{block:?} still in air");
        let after = life.machines.adjacent(&mut w, gauge);
        assert_eq!(life.machines.signal(gauge), after);
        assert_eq!(after, 0, "{block:?} stayed on");
        let drops = life
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(stack) => Some(stack),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(drops, [Stack::one(item)], "{block:?}");
        record(
            "mount",
            format!("{block:?}"),
            json!({"material":block.launch_id(),
            "side":mounted,"drops":drops,"before":before,"after":after}),
        );
    }
}

#[test]
fn floor_parts_cannot_be_placed_over_air_by_clicking_a_side() {
    let mut w = World::new(7);
    w.set(15, 115, 0, Block::Stone);
    for id in [331, 356, 70, 72, 27, 28, 66, 324, 330] {
        let mut life = Life::default();
        assert_eq!(
            put(&mut life, &mut w, id, [15, 115, 0], [16, 115, 0]),
            Some(Stack::one(id)),
            "item {id}"
        );
        assert_eq!(w.get(16, 115, 0), Block::Air);
    }
}

#[test]
fn moving_a_support_releases_a_live_wall_control_across_the_chunk_seam() {
    use Block::*;
    let part = [16, 115, 0];
    let gauge = [17, 115, 0];
    let support = [15, 115, 0];
    let floor = [15, 114, 0];
    let switch = [15, 115, -2];
    for mover in [Piston, StickyPiston, Sand, Gravel] {
        for (control, item) in [(Lever, 69), (StoneButton, 77), (RedstoneTorch, 76)] {
            let key = format!("{mover:?}/{control:?}");
            let mut w = World::new(451);
            let mut life = Life::default();
            life.rules.spawn_animals = false;
            life.rules.spawn_monsters = false;
            for z in -2..=1 {
                w.set(15, 114, z, Stone);
                w.set(15, 115, z, Air);
            }
            w.set(15, 113, 0, Stone);
            w.set(16, 115, 0, Air);
            let falls = matches!(mover, Sand | Gravel);
            w.set(15, 115, 0, if falls { mover } else { Stone });
            if !falls {
                place(&mut w, &mut life.machines, [15, 115, -1], mover, [0, 0, 1]);
                place(&mut w, &mut life.machines, switch, Lever, EAST);
            }
            place(&mut w, &mut life.machines, gauge, NoteBlock, EAST);
            assert_eq!(put(&mut life, &mut w, item, support, part), None, "{key}");
            if control != RedstoneTorch {
                assert!(life.machines.interact(&mut w, part, 0));
            }
            for _ in 0..4 {
                life.tick(&mut w, &[[16.5, 115., 3.5]]);
                life.take_changes();
            }
            let before = life.machines.adjacent(&mut w, gauge);
            assert_eq!(life.machines.signal(gauge), before);
            assert_eq!(before, 15, "{key} initial power");
            if falls {
                assert!(life.change(&mut w, floor, Air));
            } else {
                assert!(life.machines.interact(&mut w, switch, life.time));
            }
            life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            for _ in 0..24 {
                life.tick(&mut w, &[[16.5, 115., 3.5]]);
                life.take_changes();
            }
            if falls {
                assert_eq!(read(&mut w, floor), mover, "{key} landing");
                assert_eq!(read(&mut w, support), Air);
            } else {
                assert_eq!(read(&mut w, support), PistonHeadSouth, "{key} extension");
                assert_eq!(w.get(15, 115, 1), Stone);
            }
            assert_eq!(read(&mut w, part), Air, "{key} orphan control");
            let after = life.machines.adjacent(&mut w, gauge);
            assert_eq!(life.machines.signal(gauge), after);
            assert_eq!(after, 0, "{key} stuck output");
            assert_eq!(life.machines.signal(part), 0, "{key}");
            let drops: Vec<_> = life
                .entities
                .iter()
                .filter_map(|e| {
                    if let Body::Drop(s) = e.body {
                        Some(s)
                    } else {
                        None
                    }
                })
                .collect();
            assert_eq!(drops, [Stack::one(item)], "{key}");
            record(
                "moving_mount",
                key,
                json!({"material":control.launch_id(),"mover":mover.launch_id(),"before":before,"after":after,"drops":drops}),
            );
        }
    }
}

#[test]
fn moving_a_floor_frees_its_part_even_with_a_solid_replacement() {
    use Block::*;
    let part = [16, 115, 0];
    let support = [16, 114, 0];
    for (block, item) in [
        (RedstoneWire, 331),
        (Repeater, 356),
        (StonePlate, 70),
        (WoodPlate, 72),
        (PoweredRail, 27),
        (DetectorRail, 28),
        (Rail, 66),
        (WoodDoor, 324),
        (IronDoor, 330),
        (Torch, 50),
        (CopperTorch, 223),
    ] {
        for length in [1, 2] {
            let key = format!("{block:?}/{length}");
            let (mut w, mut life) = (World::new(310), Life::default());
            life.rules.spawn_animals = false;
            life.rules.spawn_monsters = false;
            for z in -3..=1 {
                w.set(16, 113, z, Stone);
                w.set(16, 114, z, if z > -length && z <= 0 { Stone } else { Air });
                w.set(16, 115, z, Air);
                w.set(16, 116, z, Air);
            }
            let switch = [16, 114, -length - 1];
            place(
                &mut w,
                &mut life.machines,
                [16, 114, -length],
                Piston,
                [0, 0, 1],
            );
            place(&mut w, &mut life.machines, switch, Lever, EAST);
            assert_eq!(put(&mut life, &mut w, item, support, part), None, "{key}");
            assert_eq!(read(&mut w, part).launch_id(), block.launch_id());
            assert!(life.machines.interact(&mut w, switch, 0));
            for _ in 0..5 {
                life.tick(&mut w, &[]);
                life.take_changes();
            }
            assert_eq!(w.get(16, 114, 1), Stone, "{key} stroke");
            assert_eq!(
                read(&mut w, support),
                if length == 1 { PistonHeadSouth } else { Stone }
            );
            assert_eq!(read(&mut w, part), Air, "{key} still attached");
            assert_eq!(w.get(16, 116, 0), Air, "{key} orphan top");
            assert_eq!(
                life.nearest_light([16., 115., 0.]),
                None,
                "{key} orphan light"
            );
            let drops: Vec<_> = life
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(stack) => Some(stack),
                    _ => None,
                })
                .collect();
            assert_eq!(drops, [Stack::one(item)], "{key}");
            record(
                "moving_floor",
                key,
                json!({"material":block.launch_id(),"length":length,"drops":drops}),
            );
        }
    }
}

#[test]
fn a_powered_stroke_breaks_a_wooden_door_or_retries_after_the_other_pair_is_removed() {
    use Block::*;
    let first = [15, 115, 0];
    let floor = [15, 114, 0];
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("pair.rcv");
    for (block, item) in [(WoodDoor, 324), (IronDoor, 330), (Bed, 355)] {
        for piston in [Piston, StickyPiston] {
            for half in 0..2 {
                let key = format!("{piston:?}/{block:?}/{half}");
                let (mut w, mut life) = (World::new(311), Life::default());
                life.rules.spawn_animals = false;
                life.rules.spawn_monsters = false;
                for x in 14..=17 {
                    for z in -2..=1 {
                        w.set(x, 114, z, Stone);
                        w.set(x, 115, z, Air);
                        w.set(x, 116, z, Air);
                    }
                }
                assert_eq!(put(&mut life, &mut w, item, floor, first), None, "{key}");
                let second = if block == Bed {
                    [16, 115, 0]
                } else {
                    [15, 116, 0]
                };
                let pair = [first, second];
                let original = pair.map(|p| read(&mut w, p));
                assert_eq!(
                    original.map(Block::launch_id),
                    [block.launch_id(); 2],
                    "{key}"
                );
                let [x, y, z] = pair[half];
                let switch = [x, y, z - 2];
                w.set(x, y - 1, z - 2, Stone);
                place(&mut w, &mut life.machines, [x, y, z - 1], piston, [0, 0, 1]);
                place(&mut w, &mut life.machines, switch, Lever, EAST);
                assert!(life.machines.interact(&mut w, switch, 0));
                let step = |w: &mut World, life: &mut Life| {
                    for _ in 0..6 {
                        // A nearby observer keeps the support and pickup simulation active.
                        life.tick(w, &[[18.5, 115., 0.5]]);
                        life.take_changes();
                    }
                };
                step(&mut w, &mut life);
                let intact = pair.map(|p| read(&mut w, p)) == original;
                assert_eq!(intact, block != WoodDoor, "{key} on contact");
                let expected = if block == WoodDoor {
                    let mut removed = [Air; 2];
                    removed[half] = PistonHeadSouth;
                    removed
                } else {
                    original
                };
                assert_eq!(
                    pair.map(|p| read(&mut w, p)),
                    expected,
                    "{key} paired state"
                );
                assert_eq!(
                    life.entities.len(),
                    usize::from(block == WoodDoor),
                    "{key} pickup"
                );
                w.save(&path).unwrap();
                let mut w = World::load(&path).unwrap();
                let mut life: Life =
                    serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
                step(&mut w, &mut life);
                assert_eq!(
                    pair.map(|p| read(&mut w, p)),
                    expected,
                    "{key} after reload"
                );
                // Take the support away with the circuit still powered.
                let support = if block == Bed && half == 1 {
                    [16, 114, 0]
                } else {
                    floor
                };
                assert!(life.change(&mut w, support, Air));
                step(&mut w, &mut life);
                let extended = read(&mut w, pair[half]) == PistonHeadSouth;
                assert!(
                    extended,
                    "{key} never retried. Pair {:?}, source {:?} {} piston {:?} {}",
                    pair.map(|p| read(&mut w, p)),
                    read(&mut w, switch),
                    life.machines.signal(switch),
                    w.get(x, y, z - 1),
                    life.machines.signal([x, y, z - 1])
                );
                assert_eq!(read(&mut w, pair[1 - half]), Air, "{key} orphan");
                assert!(life.machines.interact(&mut w, switch, life.time));
                step(&mut w, &mut life);
                assert_eq!(pair.map(|p| read(&mut w, p)), [Air; 2], "{key} release");
                let drops: Vec<_> = life
                    .entities
                    .iter()
                    .filter_map(|entity| match entity.body {
                        Body::Drop(stack) => Some(stack),
                        _ => None,
                    })
                    .collect();
                assert_eq!(drops, [Stack::one(item)], "{key} expected one item");
                record(
                    "pair",
                    key,
                    json!({"material":block.launch_id(), "source":piston.launch_id(),
                    "half":half, "intact_on_contact":intact, "extended_after_removal":extended, "drops":drops}),
                );
            }
        }
    }
}

#[test]
fn dust_needs_a_supported_top_face_even_when_clicking_a_neighbor() {
    use Block::*;
    let mut w = World::new(7);
    let part = [16, 116, 0];
    let floor = [16, 115, 0];
    let wall = [15, 116, 0];
    w.set(15, 116, 0, Stone);
    for (base, allowed) in [
        (Stone, true),
        (DoubleSlab, true),
        (Glass, true),
        (Glowstone, true),
        (SoulSand, true),
        (PistonHeadUp, true),
        (Leaves, false),
        (PlacedBirchLeaves, false),
        (Slab, false),
        (WoodenSlab, false),
        (Fence, false),
        (GlassPane, false),
        (LilyPad, false),
        (Cauldron, false),
        (CauldronFull, false),
        (PistonHeadEast, false),
    ] {
        let mut outcomes = Vec::new();
        for hit in [floor, wall] {
            let mut life = Life::default();
            w.set(16, 115, 0, base);
            w.set(16, 116, 0, Air);
            let left = put(&mut life, &mut w, 331, hit, part);
            let placed = read(&mut w, part) == RedstoneWire;
            assert_eq!(placed, allowed, "{base:?} {hit:?}");
            assert_eq!(left, (!allowed).then(|| Stack::one(331)));
            outcomes.push(placed);
        }
        record(
            "wire_floor",
            format!("{base:?}"),
            json!({"placed":outcomes}),
        );
    }
}
