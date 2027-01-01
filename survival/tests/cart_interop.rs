//! Follow cart items from the inventory into a saved, ticking world.
use rustcraft_survival::{
    CraftGrid, Slot, Stack, creative,
    life::{Aim, Command, Explorer, Life, OpenChest},
    progress::Mode,
};
use rustcraft_voxel::{Block, Generator, World, player::Player, vehicles::VehicleKind};

fn course(track: Block) -> (World, Life, Player) {
    let mut world = World::with_generator(11, Generator::End);
    world.set(8, 114, 11, Block::Stone);
    world.set(8, 115, 8, Block::Stone);
    world.set(8, 116, 8, track);
    let mut player = Player::new(11);
    player.feet = [8.5, 115., 11.5];
    player.yaw = 0.;
    player.pitch = -0.56_f32.atan2(3.);
    (world, Life::default(), player)
}

fn press(
    world: &mut World,
    life: &mut Life,
    player: &Player,
    actor: &mut Explorer,
    command: Command,
) {
    let hit = player
        .target(world)
        .map(|h| (h.cell.to_array(), h.previous.to_array()));
    assert_eq!(hit.map(|h| h.0), Some([8, 116, 8]));
    let aim = Aim {
        feet: player.feet,
        direction: player.forward().to_array(),
        hit,
        slot: 0,
        can_place: true,
    };
    life.act_from(world, actor, aim, false, Some(command), Some(player));
}

fn saved(world: &World, life: &Life) -> (World, Life) {
    let mut bytes = Vec::new();
    world.snapshot().write_to(&mut bytes).unwrap();
    let life = serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap();
    (World::from_bytes(&bytes).unwrap(), life)
}

fn craft_and_transfer() -> Explorer {
    let (mut w, mut l, p) = course(Block::Rail);
    let mut a = Explorer::default();
    a.owner = 1;
    a.pack.items.belt[0] = Some(Stack::one(342));
    press(&mut w, &mut l, &p, &mut a, Command::Use);
    assert!(a.pack.items.belt[0].is_none());
    let id = l.fleet.views().next().unwrap().id;

    let tnt = Stack::one(407);
    let (index, stack, _) = creative::search("tnt_minecart").next().unwrap();
    assert_eq!(stack, tnt);
    assert_eq!(creative::key(index.into()), Some("tnt_minecart"));
    assert!(!(Stack { meta: 1, ..tnt }).valid());
    assert!(!(Stack { count: 2, ..tnt }).valid());
    let mut grid = CraftGrid::default();
    grid.slots[0] = Some(Stack::one(328));
    grid.slots[1] = Some(Stack::one(46));
    assert_eq!(grid.collect(false, &mut a.pack.items), Some(tnt));
    assert!(grid.slots.iter().all(Option::is_none));
    press(&mut w, &mut l, &p, &mut a, Command::Use);
    assert_eq!(l.open_chest(&a), Some(OpenChest::Vehicle(id)));
    assert_eq!(a.pack.items.belt[0], Some(tnt));
    press(
        &mut w,
        &mut l,
        &p,
        &mut a,
        Command::MoveStack(Slot::Belt(0), Slot::Chest(26)),
    );
    assert!(a.pack.items.belt[0].is_none());
    (w, l) = saved(&w, &l);
    let mut b = Explorer::default();
    b.owner = 2;
    press(&mut w, &mut l, &p, &mut b, Command::Use);
    assert_eq!(l.viewer_storage(&b).unwrap()[26], Some(tnt));
    press(
        &mut w,
        &mut l,
        &p,
        &mut b,
        Command::MoveStack(Slot::Chest(26), Slot::Belt(0)),
    );
    assert_eq!(l.viewer_storage(&a), Some(vec![None; 27]));
    assert_eq!(b.pack.items.belt[0], Some(tnt));
    l.close(&mut b, p.feet);
    b
}

#[test]
fn crafted_explosive_cart_survives_shared_storage_and_a_mid_fuse_save() {
    let mut b = craft_and_transfer();
    let tnt = Stack::one(407);

    let (mut w, mut l, p) = course(Block::Stone);
    press(&mut w, &mut l, &p, &mut b, Command::Use);
    assert_eq!(b.pack.items.belt[0], Some(tnt));
    assert!(l.fleet.views().next().is_none());
    w.set(8, 116, 8, Block::ActivatorRail);
    l.machines
        .edit(&mut w, [8, 116, 8], [0., 0., -1.], [0, -1, 0]);
    press(&mut w, &mut l, &p, &mut b, Command::Use);
    assert!(b.pack.items.belt[0].is_none());
    let (cart, ride) = l.fleet.occupied_views().next().unwrap();
    assert_eq!(cart.kind, VehicleKind::TntCart);
    assert_eq!(ride, Default::default());
    press(&mut w, &mut l, &p, &mut b, Command::Use);
    assert!(b.mount.is_none());
    assert!(l.viewer_storage(&b).is_none());

    let lever = [9, 116, 8];
    w.set(9, 115, 8, Block::Stone);
    w.set(9, 116, 8, Block::Lever);
    l.machines.edit(&mut w, lever, [1., 0., 0.], [0, -1, 0]);
    assert!(l.machines.interact(&mut w, lever, l.time));
    l.tick(&mut w, &[p.feet]);
    assert_eq!(w.get(8, 116, 8), Block::ActiveActivatorRail);
    assert_eq!(l.fleet.occupied_views().next().unwrap().1.flashes(), 16);
    for _ in 0..37 {
        l.tick(&mut w, &[p.feet]);
    }
    (w, l) = saved(&w, &l);
    assert_eq!(l.fleet.occupied_views().next().unwrap().1.flashes(), 9);
    for _ in 37..79 {
        l.tick(&mut w, &[p.feet]);
    }
    assert_eq!(l.fleet.occupied_views().next().unwrap().1.flashes(), 1);
    assert!(l.blasts().is_empty());
    l.tick(&mut w, &[p.feet]);
    assert!(l.fleet.views().next().is_none());
    assert_eq!(l.blasts().len(), 1);
    assert_eq!(w.get(8, 116, 8).launch_id(), 211);
    assert_eq!(w.get(8, 115, 8), Block::Stone);
}

#[test]
fn fuel_charges_respect_hand_capacity_and_survive_reload() {
    for mode in [Mode::Survival, Mode::Creative] {
        let (mut w, mut l, p) = course(Block::Rail);
        for z in 1..8 {
            w.set(8, 115, z, Block::Stone);
            w.set(8, 116, z, Block::Rail);
        }
        let mut actor = Explorer::default();
        actor.mode = mode;
        let furnace = Some(Stack::one(343));
        actor.pack.items.belt[0] = furnace;
        press(&mut w, &mut l, &p, &mut actor, Command::Use);
        assert_eq!(
            actor.pack.items.belt[0],
            if mode == Mode::Creative {
                furnace
            } else {
                None
            }
        );
        let (cart, ride) = l.fleet.occupied_views().next().unwrap();
        assert_eq!(cart.kind, VehicleKind::FurnaceCart);
        assert_eq!(ride, Default::default());
        // Eight whole charges fit. The ninth must stay in the hand.
        for (meta, count, remaining) in [(1, 1, 0), (0, 8, 1)] {
            let fuel = Stack {
                id: 263,
                meta,
                count,
            };
            assert!(fuel.valid());
            actor.pack.items.belt[0] = Some(fuel);
            for _ in 0..count {
                press(&mut w, &mut l, &p, &mut actor, Command::Use);
            }
            let left = actor.pack.items.belt[0].map_or(0, |s| s.count);
            assert_eq!(
                left,
                if mode == Mode::Creative {
                    count
                } else {
                    remaining
                }
            );
        }
        (w, l) = saved(&w, &l);
        assert!(l.fleet.occupied_views().next().unwrap().1.powered());
        for _ in 0..10 {
            l.tick(&mut w, &[p.feet]);
        }
        let moved = l.fleet.views().next().unwrap();
        assert_eq!(moved.id, cart.id);
        assert!((cart.at[2] - moved.at[2] - 2.).abs() < 0.01, "{moved:?}");
    }
}

#[test]
fn invalid_tnt_cart_metadata_neither_launches_nor_consumes() {
    let (mut w, mut l, p) = course(Block::Rail);
    let mut a = Explorer::default();
    a.owner = 1;
    let invalid = Some(Stack {
        id: 407,
        meta: 1,
        count: 1,
    });
    a.pack.items.belt[0] = invalid;
    press(&mut w, &mut l, &p, &mut a, Command::Use);
    assert!(l.fleet.views().next().is_none());
    assert_eq!(a.pack.items.belt[0], invalid);
    assert_eq!(w.loaded_block([8, 116, 8]), Some(Block::Rail));
}
