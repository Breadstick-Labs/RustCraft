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
    assert!(actor.interaction.resting());
    assert_eq!(life.world_time(), 14000);
    for _ in 0..101 {
        life.tick(&mut world, &[]);
        life.act(&mut world, &mut actor, a, false, None);
    }
    assert_eq!(life.world_time(), 24000);
    assert_eq!(life.time, 14101);
    assert_eq!(actor.bed, Some([1, 90, 0]));
}

#[test]
fn mining_tracks_the_selected_cell_and_resets_when_the_target_changes() {
    let mut world = World::new(3);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let first = [1, 90, 0];
    let second = [2, 90, 0];
    world.set(1, 90, 0, Block::Log);
    world.set(2, 90, 0, Block::Log);

    life.act(&mut world, &mut actor, aim(first), true, None);
    let first_tick = actor.progress;
    assert!(first_tick > 0.);
    life.act(&mut world, &mut actor, aim(first), true, None);
    assert!(actor.progress > first_tick);
    life.act(&mut world, &mut actor, aim(second), true, None);
    assert_eq!(actor.mining_cell(), Some(second));
    assert_eq!(actor.progress, first_tick);

    world.set(2, 90, 0, Block::Air);
    life.act(&mut world, &mut actor, aim(second), true, None);
    assert_eq!(actor.mining_cell(), None);
    assert_eq!(actor.progress, 0.);
}

#[test]
fn matching_slabs_merge_once_and_retain_their_variant_when_mined() {
    let mut world = World::new(3);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let slab = Stack {
        id: 44,
        meta: 2,
        count: 2,
    };
    actor.pack.items.belt[0] = Some(slab);
    let base = [1, 90, 0];
    let stack = Aim {
        hit: Some((base, [1, 91, 0])),
        ..aim(base)
    };
    world.set(1, 90, 0, Block::from_item(44, slab.meta).unwrap());
    let blocked = Aim {
        can_place: false,
        ..stack
    };
    life.act(&mut world, &mut actor, blocked, false, Some(Command::Use));
    assert_eq!(actor.pack.items.belt[0], Some(slab));

    let placed = life.act(&mut world, &mut actor, stack, false, Some(Command::Use));
    assert_eq!(placed.changed, Some(base));
    assert_eq!(
        world.get(1, 90, 0),
        Block::from_item(43, slab.meta).unwrap()
    );
    assert_eq!(actor.pack.items.belt[0], Some(Stack { count: 1, ..slab }));

    actor.pack.items.belt[0] = Some(Stack::one(278));
    for _ in 0..100 {
        if life.act(&mut world, &mut actor, stack, true, None).changed == Some(base) {
            break;
        }
    }
    assert_eq!(world.get(1, 90, 0), Block::Air);
    assert!(life.entities.iter().any(|entity| {
        matches!(entity.body, rustcraft_survival::life::Body::Drop(drop) if drop == slab)
    }));
    assert_eq!(actor.mining_cell(), None);
}
