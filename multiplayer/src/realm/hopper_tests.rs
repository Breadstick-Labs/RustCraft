//! Host-owned hopper windows, private cursors and shared cargo.
use super::*;
use crate::{
    Request,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_survival::{Slot, Stack};
use rustcraft_voxel::Block;

const SITE: [i32; 3] = [0, 116, -2];
const FEET: [f32; 3] = [0.5, 116., 0.5];

fn input(cmd: Command) -> Input {
    Input {
        pitch: -0.55,
        command: Some(cmd),
        ..Default::default()
    }
}

fn setup(r: &mut Realm) {
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_monsters = false;
    layer.life.rules.spawn_animals = false;
    for x in -3..=3 {
        for z in -5..=3 {
            for y in 115..=121 {
                layer
                    .world
                    .set(x, y, z, if y == 115 { Block::Stone } else { Block::Air });
            }
        }
    }
    assert!(layer.life.change(&mut layer.world, SITE, Block::Hopper));
    layer.revision += 1;
    for pos in layer.world.edited_positions() {
        layer.revisions.insert(pos, layer.revision);
    }
    for (id, online) in &mut r.online {
        online.relocate(FEET);
        if online.name == "Keeper" {
            r.explorers.get_mut(id).unwrap().pack.items.belt[1] = Some(Stack {
                count: 5,
                ..Stack::one(265)
            });
        }
    }
}

#[test]
fn hopper_cursor_is_private_and_returns_to_owner_on_close() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = Realm::open(dir.path(), "49", None)?;
    let id = [48; 32];
    let observer = [49; 32];
    r.join(id, "Keeper".into(), 2)?;
    r.join(observer, "Guest".into(), 2)?;
    setup(&mut r);
    for command in [
        Command::Use,
        Command::QuickMove(Slot::Belt(1)),
        Command::Click(Slot::Chest(0), false),
    ] {
        r.input(&id, input(command))?;
        r.step();
    }
    let frame = r.frame(&id, &mut Baseline::default())?;
    assert!(matches!(frame.explorer.station, Station::Hopper(SITE)));
    let carried = Some(Stack {
        count: 5,
        ..Stack::one(265)
    });
    assert_eq!(frame.explorer.pack.cursor, carried);
    assert_eq!(frame.chest.as_ref().unwrap().len(), 5);
    let other = r.frame(&observer, &mut Baseline::default())?;
    assert!(other.explorer.pack.cursor.is_none() && other.chest.is_none());
    r.input(&id, input(Command::Close))?;
    r.step();
    let actor = &r.explorers[&id];
    assert!(matches!(actor.station, Station::Closed));
    assert!(actor.pack.cursor.is_none());
    assert_eq!(actor.pack.items.belt[0], carried);
    Ok(())
}

async fn web(peer: &mut browser::Browser, command: Command) -> Result<Frame> {
    browser::exchange(
        peer,
        Request {
            input: input(command),
            chat: None,
        },
    )
    .await
}
fn seen(frame: &Frame) -> Option<u16> {
    frame
        .patches
        .iter()
        .find(|c| c.x == 0 && c.z == -1)
        .and_then(|c| {
            c.cells
                .iter()
                .find_map(|&(i, v)| (i == (116 * 16 + 14) * 16).then_some(v))
        })
}

fn cart_setup(r: &mut Realm) -> u64 {
    cart_with(r, 408)
}
fn cart_with(r: &mut Realm, item: u16) -> u64 {
    setup(r);
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    assert!(
        layer
            .life
            .change(&mut layer.world, SITE, Block::ActivatorRail)
    );
    layer
        .life
        .machines
        .edit(&mut layer.world, SITE, [1., 0., 0.], [0, -1, 0]);
    layer
        .life
        .fleet
        .launch(
            &mut layer.world,
            rustcraft_voxel::vehicles::VehicleKind::from_item(item).unwrap(),
            SITE,
            [1., 0., 0.],
        )
        .unwrap()
}

fn cart_visible(frame: &Frame, id: u64) -> Option<u16> {
    frame.entities.iter().find_map(|e| match e.body {
        rustcraft_survival::life::Body::Vehicle(k, _) if e.id == id => Some(k.item()),
        _ => None,
    })
}

pub(super) fn decode(f: &Frame) -> Result<Option<Frame>> {
    Ok(Frame::from_scene(f.decode_scene()?))
}

#[test]
fn selected_vehicle_references_are_verified_on_the_receiving_peer() -> Result<()> {
    use rustcraft_survival::life::Body;
    let dir = tempfile::tempdir()?;
    let mut r = Realm::open(dir.path(), "49", None)?;
    let id = [49; 32];
    r.join(id, "Keeper".into(), 1)?;
    let cart = cart_setup(&mut r);
    r.input(&id, input(Command::Use))?;
    r.step();
    let mut f = r.frame(&id, &mut Baseline::default())?;
    assert_eq!(f.explorer.station, Station::HopperCart(cart));
    assert!(decode(&f)?.is_some());
    f.explorer.station = Station::HopperCart(cart + 1);
    assert!(decode(&f)?.is_none());
    f.explorer.station = Station::HopperCart(cart);
    let i = f
        .entities
        .iter()
        .position(|e| e.id == cart && matches!(e.body, Body::Vehicle(..)))
        .unwrap();
    let real = f.entities[i].clone();
    f.entities.push(real.clone());
    assert!(decode(&f)?.is_none());
    f.entities.pop();
    f.entities[i].at[0] += 7.;
    assert!(decode(&f)?.is_none());
    f.entities[i] = real;
    f.chest.as_mut().unwrap().pop();
    assert!(decode(&f)?.is_none());
    f.chest.as_mut().unwrap().push(Some(Stack {
        id: 408,
        meta: 0,
        count: 2,
    }));
    assert!(decode(&f)?.is_none());
    f.chest.as_mut().unwrap()[4] = None;
    assert!(decode(&f)?.is_some());

    // A chest boat uses the same vehicle window with a different slot count.
    let mut boat = decode(&f)?.unwrap();
    boat.entities[i].body =
        Body::Vehicle(rustcraft_voxel::vehicles::VehicleKind::ChestBoat(621), 0.);
    assert!(decode(&boat)?.is_none());
    boat.chest = Some(vec![None; 27]);
    assert!(decode(&boat)?.is_some());
    boat.entities[i].at[0] += 7.;
    assert!(decode(&boat)?.is_none());
    Ok(())
}

#[tokio::test]
async fn hopper_storage_is_shared_over_quic_and_web_and_survives_restart() -> Result<()> {
    paired_viewers(false).await
}

#[tokio::test]
async fn hopper_cart_is_shared_over_quic_and_web_and_survives_restart() -> Result<()> {
    paired_viewers(true).await
}

async fn paired_viewers(rolling: bool) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        seed: "49".into(),
        folder: dir.path().join("hopper"),
        import: Some(super::coral_tests::previous_landscape(dir.path(), 49)?),
        capacity: 4,
        code: String::new(),
        name: "Freight".into(),
        lan: false,
    };
    let start = |cfg| {
        RunningHost::start_with_web(
            cfg,
            Default::default(),
            true,
            Default::default(),
            Some("127.0.0.1:0".parse().unwrap()),
        )
    };
    let host = start(config.clone()).await?;
    let (mut keeper, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "Keeper",
        dir.path(),
    )
    .await?;
    let mut guest = horse_tests::join(&host, 85, "Guest").await?;
    let (cart, station, current) = if rolling {
        let id = host.with_realm(cart_setup).await;
        (Some(id), Station::HopperCart(id), Block::ActivatorRail)
    } else {
        host.with_realm(setup).await;
        (None, Station::Hopper(SITE), Block::Hopper)
    };
    let open = keeper.exchange(input(Command::Use)).await?;
    assert_eq!(open.explorer.station, station);
    if let Some(id) = cart {
        assert_eq!(cart_visible(&open, id), Some(408));
    }
    assert_eq!(open.chest.unwrap(), vec![None; 5]);
    let deposited = keeper
        .exchange(input(Command::QuickMove(Slot::Belt(1))))
        .await?;
    let five = Some(Stack {
        count: 5,
        ..Stack::one(265)
    });
    assert_eq!(deposited.chest.unwrap(), [five, None, None, None, None]);
    let reader = web(&mut guest, Command::Use).await?;
    assert_eq!(seen(&reader), Some(current.state_id()));
    assert_eq!(reader.explorer.station, station);
    assert_eq!(
        reader.chest.as_ref().unwrap(),
        &[five, None, None, None, None]
    );
    let moved = web(
        &mut guest,
        Command::MoveStack(Slot::Chest(0), Slot::Chest(4)),
    )
    .await?;
    assert_eq!(moved.chest.unwrap(), [None, None, None, None, five]);
    let updated = keeper.exchange(Input::default()).await?;
    assert_eq!(updated.chest.unwrap(), [None, None, None, None, five]);
    drop((keeper, guest));
    host.shutdown().await?;
    let reloaded = start(config).await?;
    reloaded
        .with_realm(|realm| {
            assert_eq!(
                realm.layers[&Dimension::Overworld]
                    .life
                    .storage_view(&station),
                Some(vec![None, None, None, None, five])
            );
        })
        .await;
    reloaded.shutdown().await?;
    Ok(())
}

#[test]
fn pouring_against_a_wall_waterlogs_a_rail_or_fills_the_empty_cell() {
    use rustcraft_survival::{fish::Fish, placement};
    let mut world = World::with_generator(21, rustcraft_voxel::Generator::Bamboo);
    // The ray passes over the two-pixel track and reaches the wall behind it.
    for z in -3..=1 {
        world.set(0, 115, z, Block::Stone);
        for y in 116..=119 {
            world.set(0, y, z, Block::Air);
        }
    }
    let wall = [0, 116, -3];
    world.set(0, 116, -3, Block::Stone);
    let mut player = Player::new(21);
    player.feet = FEET;
    player.yaw = 0.;
    player.pitch = -0.4;
    let water = Stack::one(326);
    let cod = Fish::Cod.bucket(3).unwrap();
    for cell in [Block::ActivatorRail, Block::Air] {
        for held in [water, cod] {
            world.set(SITE[0], SITE[1], SITE[2], cell);
            let mut life = Life::default();
            let mut actor = Explorer::default();
            actor.pack.items.belt[0] = Some(held);
            let target = placement::target(&mut world, &player, Some(held)).unwrap();
            assert_eq!(target.hit, (wall, SITE));
            let aim = Aim {
                feet: player.feet,
                direction: player.forward().to_array(),
                slot: 0,
                hit: Some(target.hit),
                can_place: target.clear_of(&player),
            };
            assert!(aim.can_place);
            let effect = life.act_from(
                &mut world,
                &mut actor,
                aim,
                false,
                Some(Command::Use),
                Some(&player),
            );
            let expected = if cell == Block::Air {
                Block::Water
            } else {
                cell.with_waterlogged(true)
            };
            assert_eq!(
                world.loaded_block(SITE),
                Some(expected),
                "{cell:?} {held:?}"
            );
            assert_eq!(effect.changed, Some(SITE));
            assert_eq!(actor.pack.items.belt[0], Some(Stack::one(325)));
            assert_eq!(life.entities.len(), usize::from(held == cod));
        }
    }
}

#[test]
fn waterlogging_a_clicked_slab_leaves_the_adjacent_rail_dry() {
    let mut world = World::with_generator(21, rustcraft_voxel::Generator::Bamboo);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let wall = [0, 116, -3];
    let aim = Aim {
        feet: FEET,
        hit: Some((wall, SITE)),
        can_place: true,
        direction: [0., -0.4, -0.9],
        slot: 0,
    };
    world.set(0, 116, -3, Block::UpperSlab);
    world.set(SITE[0], SITE[1], SITE[2], Block::ActivatorRail);
    actor.pack.items.belt[0] = Some(Stack::one(326));
    assert_eq!(
        life.act(&mut world, &mut actor, aim, false, Some(Command::Use))
            .changed,
        Some(wall)
    );
    assert_eq!(world.loaded_block(wall), Some(Block::WetUpperSlab));
    assert_eq!(world.loaded_block(SITE), Some(Block::ActivatorRail));
}

fn cargo() -> [Stack; 8] {
    [
        Stack::one(601),
        Stack::one(602),
        Stack {
            meta: 125,
            ..Stack::one(383)
        },
        Stack::one(215),
        Stack {
            meta: 6,
            ..Stack::one(216)
        },
        Stack {
            meta: 9,
            ..Stack::one(217)
        },
        Stack::one(606),
        Stack {
            meta: 7,
            ..Stack::one(219)
        },
    ]
}

#[test]
fn concurrent_hopper_viewers_cannot_take_the_same_stack_twice() -> Result<()> {
    for stack in cargo() {
        assert!(stack.valid());
        check_window(stack)?;
    }
    Ok(())
}

fn check_window(stack: Stack) -> Result<()> {
    for cart in [false, true] {
        let dir = tempfile::tempdir()?;
        let mut r = Realm::open(dir.path(), "49", None)?;
        let owner = [31; 32];
        let guest = [32; 32];
        r.join(owner, "Keeper".into(), 2)?;
        r.join(guest, "Guest".into(), 2)?;
        let window = if cart {
            Station::HopperCart(cart_setup(&mut r))
        } else {
            setup(&mut r);
            Station::Hopper(SITE)
        };
        for who in [&owner, &guest] {
            r.input(who, input(Command::Use))?;
            r.step();
            assert_eq!(r.explorers[who].station, window);
        }
        let cargo = Some(stack);
        let iron = r.explorers[&owner].pack.items.belt[1];
        r.explorers.get_mut(&owner).unwrap().pack.items.belt[2] = cargo;
        for (belt, slot) in [(1, 0), (2, 4)] {
            r.input(
                &owner,
                input(Command::MoveStack(Slot::Belt(belt), Slot::Chest(slot))),
            )?;
            r.step();
        }
        let full = [iron, None, None, None, cargo];
        assert_eq!(
            r.layers[&Dimension::Overworld]
                .life
                .storage_view(&window)
                .unwrap(),
            full
        );
        for who in [&owner, &guest] {
            let frame = decode(&r.frame(who, &mut Baseline::default())?)?.unwrap();
            assert_eq!(frame.explorer.station, window);
            assert_eq!(frame.chest.unwrap(), full);
        }
        // Both viewers last saw the same full slot. Only the first click can take it.
        for who in [&owner, &guest] {
            r.input(who, input(Command::Click(Slot::Chest(4), false)))?;
            r.step();
        }
        assert_eq!(r.explorers[&owner].pack.cursor, Some(stack));
        assert!(r.explorers[&guest].pack.cursor.is_none());
        r.input(&guest, input(Command::Click(Slot::Chest(0), false)))?;
        r.step();
        assert_eq!(r.explorers[&guest].pack.cursor, iron);
        assert_eq!(r.explorers[&owner].pack.cursor, Some(stack));
        assert_eq!(
            r.layers[&Dimension::Overworld]
                .life
                .storage_view(&window)
                .unwrap(),
            [None; 5]
        );
    }
    Ok(())
}

#[test]
fn cart_cargo_transfers_and_breaking_drops_the_remaining_stack_once() -> Result<()> {
    for stack in cargo() {
        check_cart(stack)?;
    }
    Ok(())
}

fn check_cart(stack: Stack) -> Result<()> {
    use rustcraft_survival::{life::Body, progress::Mode};
    for item in [342, 408] {
        let dir = tempfile::tempdir()?;
        let mut r = Realm::open(dir.path(), "49", None)?;
        let id = [53; 32];
        r.join(id, "Guest".into(), 1)?;
        let cart = cart_with(&mut r, item);
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        let actor = r.explorers.get_mut(&id).unwrap();
        let life = &mut layer.life;
        let aim = Aim {
            feet: FEET,
            direction: [0., -0.55_f32.sin(), -0.55_f32.cos()],
            hit: None,
            slot: 0,
            can_place: true,
        };
        let mut press = |life: &mut Life, actor: &mut Explorer, cmd| {
            life.act(&mut layer.world, actor, aim, false, Some(cmd));
        };
        assert!(life.fleet.store(cart, stack.id, stack.meta, 64));
        actor.mode = Mode::Survival;
        let ingot = Stack::one(265);
        actor.pack.items.belt[0] = Some(ingot);
        press(life, actor, Command::Use);
        let (window, last) = match item {
            342 => (Station::ChestCart(cart), 26),
            408 => (Station::HopperCart(cart), 4),
            _ => unreachable!(),
        };
        assert_eq!(actor.station, window);
        assert_eq!(actor.pack.items.belt[0], Some(ingot));
        press(
            life,
            actor,
            Command::MoveStack(Slot::Belt(0), Slot::Chest(last)),
        );
        assert_eq!(actor.pack.items.belt[0], None);
        press(life, actor, Command::Close);
        press(life, actor, Command::Use);
        assert_eq!(actor.station, window);
        press(
            life,
            actor,
            Command::MoveStack(Slot::Chest(last), Slot::Belt(0)),
        );
        assert_eq!(actor.pack.items.belt[0].take(), Some(ingot));
        assert_eq!(
            life.fleet.stored_stacks().collect::<Vec<_>>(),
            [(stack.id, stack.meta, stack.count)]
        );
        press(
            life,
            actor,
            Command::MoveStack(Slot::Chest(0), Slot::Belt(0)),
        );
        press(life, actor, Command::Close);
        assert_eq!(actor.pack.items.belt[0].take(), Some(stack));
        assert!(life.fleet.store(cart, stack.id, stack.meta, 64));
        actor.mode = Mode::Creative;
        press(life, actor, Command::Attack);
        assert!(!life.fleet.views().any(|v| v.id == cart));
        let drops = life
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) => Some(s),
                _ => None,
            })
            .collect::<Vec<_>>();
        // Creative removes the vehicle and releases only its cargo.
        assert_eq!(drops, [stack]);
    }
    Ok(())
}

#[test]
fn chest_cart_has_a_private_window_and_one_shared_inventory() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "49", None)?;
    let a = [44; 32];
    let b = [45; 32];
    realm.join(a, "Keeper".into(), 2)?;
    realm.join(b, "Guest".into(), 2)?;
    let cart = cart_with(&mut realm, 342);
    let stack = Some(Stack {
        count: 5,
        ..Stack::one(265)
    });
    for command in [
        Command::Use,
        Command::MoveStack(Slot::Belt(1), Slot::Chest(26)),
    ] {
        realm.input(&a, input(command))?;
        realm.step();
    }
    let mut f = realm.frame(&a, &mut Baseline::default())?;
    assert_eq!(f.explorer.station, Station::ChestCart(cart));
    assert_eq!(f.chest.as_ref().unwrap()[26], stack);
    assert!(decode(&f)?.is_some());
    f.explorer.station = Station::HopperCart(cart);
    assert!(decode(&f)?.is_none());
    f.explorer.station = Station::ChestCart(cart);
    f.chest.as_mut().unwrap().pop();
    assert!(decode(&f)?.is_none());
    let guest = realm.frame(&b, &mut Baseline::default())?;
    assert!(guest.chest.is_none());
    assert_eq!(cart_visible(&guest, cart), Some(342));
    realm.input(&b, input(Command::Use))?;
    realm.step();
    for id in [a, b] {
        realm.input(&id, input(Command::Click(Slot::Chest(26), false)))?;
    }
    realm.step();
    let mut received = 0;
    for id in [a, b] {
        let frame = realm.frame(&id, &mut Baseline::default())?;
        assert_eq!(frame.chest.as_ref().unwrap()[26], None);
        received += usize::from(frame.explorer.pack.cursor == stack);
    }
    assert_eq!(received, 1);
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    assert_eq!(layer.life.fleet.break_vehicle(cart), vec![(342, 0, 1)]);
    realm.step();
    for id in [a, b] {
        assert_eq!(realm.explorers[&id].station, Station::Closed);
        assert!(realm.explorers[&id].pack.cursor.is_none());
    }
    assert_eq!(
        [a, b]
            .iter()
            .flat_map(|id| realm.explorers[id].pack.items.belt)
            .filter(|s| *s == stack)
            .count(),
        1
    );
    Ok(())
}
