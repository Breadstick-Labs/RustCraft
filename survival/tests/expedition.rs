use rustcraft_survival::{
    Slot, Stack,
    life::{Aim, Command, Explorer, Life, Station},
};
use rustcraft_voxel::{Block, World};

fn aim(cell: [i32; 3]) -> Aim {
    Aim {
        feet: [0.5, 90., 0.5],
        direction: [1., 0., 0.],
        slot: 0,
        hit: Some((cell, [cell[0] - 1, cell[1], cell[2]])),
        can_place: true,
    }
}
#[test]
fn field_harvest_enters_real_pack_and_grid() {
    let mut world = World::new(3);
    world.set(1, 90, 0, Block::Log);
    world.set(1, 89, 0, Block::Stone);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let aim = aim([1, 90, 0]);
    for _ in 0..59 {
        assert!(
            life.act(&mut world, &mut actor, aim, true, None)
                .changed
                .is_none()
        )
    }
    assert_eq!(
        life.act(&mut world, &mut actor, aim, true, None).changed,
        Some([1, 90, 0])
    );
    assert_eq!(actor.pack.items.belt[0], None);
    for _ in 0..12 {
        life.tick(&mut world, &[aim.feet]);
        life.tick_actor(&mut world, &mut actor, aim.feet, false);
    }
    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(17)));
    for cmd in [
        Command::Inventory,
        Command::Click(Slot::Belt(0), false),
        Command::Click(Slot::Grid(0), false),
        Command::Click(Slot::CraftResult, false),
    ] {
        life.act(&mut world, &mut actor, aim, false, Some(cmd));
    }
    assert_eq!(
        actor.pack.items.belt[0],
        Some(Stack {
            id: 5,
            meta: 0,
            count: 4
        })
    );
}
#[test]
fn station_requires_reach_and_bed_advances_the_clock() {
    let mut world = World::new(8);
    let mut actor = Explorer::default();
    let mut life = Life::default();
    world.set(1, 90, 0, Block::from_launch_id(58).unwrap());
    let mut a = aim([1, 90, 0]);
    life.act(&mut world, &mut actor, a, false, Some(Command::Use));
    assert!(matches!(actor.station, Station::Table(_)));
    a.feet = [20., 90., 0.];
    life.act(
        &mut world,
        &mut actor,
        a,
        false,
        Some(Command::Click(Slot::Grid(8), false)),
    );
    assert!(matches!(actor.station, Station::Closed));
    a.feet = [0.5, 90., 0.5];
    world.set(1, 90, 0, Block::from_launch_id(26).unwrap());
    life.time = 14000;
    life.act(&mut world, &mut actor, a, false, Some(Command::Use));
    assert_eq!(life.world_time(), 24000);
    assert_eq!(life.time, 14000);
    assert_eq!(actor.bed, Some([1, 90, 0]));
}
