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
        place(&mut w, &mut life.machines, gauge, Tideglass, EAST);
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
        let before = read(&mut w, gauge).emission();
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
        assert_eq!(read(&mut w, gauge).emission(), 0, "{block:?} stayed on");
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
            "side":mounted,"drops":drops,"before":before,"after":read(&mut w,gauge).emission()}),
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
