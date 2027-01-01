//! Drive a real host through two clients. The host receives movement intent
//! only, and returns both the rider's seat and the cart's entity position.
use anyhow::Result;
use rustcraft_net::{
    Frame, Input,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_survival::{
    creative,
    life::{Body, Command, Station},
    progress::Mode,
};
use rustcraft_voxel::{Block, World, vehicles::VehicleKind};

fn cart(f: &Frame, south: bool) -> [f32; 3] {
    f.entities
        .iter()
        .find(|e| matches!(e.body, Body::Vehicle(VehicleKind::Cart, _)) && (e.at[2] > 0.5) == south)
        .unwrap_or_else(|| {
            panic!(
                "missing cart on south side {south} at tick {}, player at {:?}",
                f.tick, f.player.feet
            )
        })
        .at
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn both_clients_see_stationary_boarding_slow_riding_and_a_faster_push() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let seed = 64;
    let y = rustcraft_voxel::spawn(seed)[1];
    let mut world = World::new(seed);
    for z in -48..=48 {
        world.set(0, y - 1, z, Block::Stone);
        world.set(0, y, z, Block::Rail);
        for h in 1..=3 {
            world.set(0, y + h, z, Block::Air);
        }
    }
    // A horizontal seated ray reaches the table to the rider's right.
    let table = [2, y + 1, -3];
    world.set(1, y + 1, -3, Block::Air);
    world.set(2, y, -3, Block::Stone);
    world.set(2, y + 1, -3, Block::CraftingTable);
    let path = folder.path().join("lane.rcvox");
    world.save(&path)?;
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
        name: "Cart test".into(),
        seed: seed.to_string(),
        folder: folder.path().join("host"),
        import: Some(path),
        capacity: 2,
        code: String::new(),
        lan: false,
    };
    let host = RunningHost::start_with_rules(config, Mode::Creative, true).await?;
    let target = || Target::direct(host.address, String::new());
    let (mut rider, arrival) =
        Client::connect(target(), "Rider", &folder.path().join("rider")).await?;
    let (mut walker, _) =
        Client::connect(target(), "Walker", &folder.path().join("walker")).await?;
    let index = creative::PALETTE
        .iter()
        .position(|&key| key == (328, 0))
        .unwrap() as u16;
    let aim = |south: bool| Input {
        yaw: if south { std::f32::consts::PI } else { 0. },
        pitch: (y as f32 + 0.1 - arrival.player.eye().y).atan2(3.),
        command: Some(Command::Use),
        ..Default::default()
    };
    for south in [true, false] {
        for command in [
            Command::Inventory,
            Command::CreativeSlot(index),
            Command::Close,
        ] {
            rider
                .exchange(Input {
                    command: Some(command),
                    ..Default::default()
                })
                .await?;
        }
        let frame = rider.exchange(aim(south)).await?;
        let expected = if south { 3.5 } else { -2.5 };
        assert_eq!(cart(&frame, south)[2], expected);
    }
    let start = rider.exchange(aim(false)).await?;
    assert!(start.explorer.mount.is_some());
    let rest = cart(&start, false);
    assert_eq!(start.player.feet, [rest[0], rest[1] + 0.45, rest[2]]);
    for _ in 0..6 {
        let idle = rider.exchange(Input::default()).await?;
        assert_eq!(cart(&idle, false), rest);
        assert_eq!(idle.player.feet, [rest[0], rest[1] + 0.45, rest[2]]);
    }
    assert_eq!(cart(&walker.exchange(Input::default()).await?, false), rest);
    for command in [Command::Use, Command::RepeatUse] {
        let stale = rider
            .exchange(Input {
                yaw: std::f32::consts::FRAC_PI_2,
                edit: Some(rustcraft_net::Edit::Place([100, 120, 100])),
                command: Some(command),
                ..Default::default()
            })
            .await?;
        assert_eq!(stale.explorer.station, Station::Closed);
        assert_eq!(stale.explorer.mount, start.explorer.mount);
        assert_eq!(stale.player.feet, start.player.feet);
    }
    // A legacy client can send descend and Use in the same packet.
    // Give priority to the interaction and keep the seat through Close.
    let opened = rider
        .exchange(Input {
            yaw: std::f32::consts::FRAC_PI_2,
            descend: true,
            command: Some(Command::Use),
            ..Default::default()
        })
        .await?;
    assert_eq!(opened.explorer.station, Station::Table(table));
    assert!(opened.explorer.mount.is_some());
    let mut ride = rider
        .exchange(Input {
            command: Some(Command::Close),
            ..Default::default()
        })
        .await?;
    assert_eq!(ride.explorer.station, Station::Closed);
    assert!(ride.explorer.mount.is_some());
    assert_eq!(ride.player.feet, start.player.feet);
    let witness = walker.exchange(Input::default()).await?;
    assert_eq!(witness.peers[0].feet, ride.player.feet);
    assert_eq!(witness.explorer.station, Station::Closed);
    for _ in 0..14 {
        let last = ride.tick;
        let z = cart(&ride, false)[2];
        ride = rider
            .exchange(Input {
                movement: [0, 1],
                ..Default::default()
            })
            .await?;
        let at = cart(&ride, false);
        let distance = z - at[2];
        assert!(distance > 0. && distance <= (ride.tick - last) as f32 * 0.03751);
        assert_eq!(ride.player.feet, [at[0], at[1] + 0.45, at[2]]);
    }
    let mut peer = walker.exchange(Input::default()).await?;
    assert!(cart(&peer, false)[2] <= cart(&ride, false)[2]);
    let before = cart(&peer, true);
    // Keep walking into the cart for at least five contacts before release.
    for _ in 0..16 {
        peer = walker
            .exchange(Input {
                movement: [0, -1],
                ..Default::default()
            })
            .await?;
        assert!(peer.explorer.mount.is_none());
        assert!(cart(&peer, true)[2] - peer.player.feet[2] >= 0.7799);
    }
    let coast = walker.exchange(Input::default()).await?;
    let push_speed =
        (cart(&coast, true)[2] - cart(&peer, true)[2]) / (coast.tick - peer.tick) as f32;
    assert!(push_speed > 0.15 && push_speed < 0.4, "{push_speed}");
    let used = rider
        .exchange(Input {
            command: Some(Command::Use),
            ..Default::default()
        })
        .await?;
    assert!(used.explorer.mount.is_some());
    assert_eq!(used.player.feet[2], cart(&used, false)[2]);
    let end = rider
        .exchange(Input {
            descend: true,
            ..Default::default()
        })
        .await?;
    assert!(end.explorer.mount.is_none());
    assert!(cart(&end, true)[2] >= cart(&coast, true)[2]);
    assert!(cart(&end, false)[2] < cart(&ride, false)[2]);
    println!(
        "HOST idle {:?}, rider {:?}, pushed {:?} -> {:?}, coasting {:.3} blocks/s",
        rest,
        cart(&ride, false),
        before,
        cart(&end, true),
        push_speed * 20.
    );
    drop((rider, walker));
    host.shutdown().await
}

#[test]
fn embedded_host_uses_devices_from_a_moving_seat_and_retains_control_after_reopen() -> Result<()> {
    use rustcraft_net::SlotState;
    use rustcraft_survival::life::{Explorer, Life, Ride};
    use rustcraft_voxel::player::Player;

    for device in [
        Block::Lever,
        Block::StoneButton,
        Block::WoodDoorEast,
        Block::Stone,
        Block::Dirt,
        Block::Chest,
        Block::CraftingTable,
    ] {
        for item in [328, 333].into_iter().chain(621..=641) {
            let kind = VehicleKind::from_item(item).unwrap();
            let mut slot = SlotState {
                player: &mut Player::new(61),
                explorer: &mut Explorer::default(),
                world: &mut World::new(61),
                life: &mut Life::default(),
                parked: &mut Default::default(),
                other_life: &mut Default::default(),
            };
            slot.life.rules.spawn_animals = false;
            slot.life.rules.spawn_monsters = false;
            for z in -12..=2 {
                for x in -3_i32..=3 {
                    slot.world.set(x, 114, z, Block::Stone);
                    for y in 115..=120 {
                        slot.world.set(x, y, z, Block::Air);
                    }
                    if kind.boat() {
                        slot.world.set(
                            x,
                            115,
                            z,
                            if z >= 0 || x.abs() >= 2 {
                                Block::Stone
                            } else {
                                Block::Water
                            },
                        );
                    } else if x == 0 {
                        slot.world.set(x, 115, z, Block::Rail);
                    }
                }
            }
            let [x, y, z] = [2, if kind.boat() { 117 } else { 116 }, -2];
            slot.world.set(x, y - 1, z, Block::Stone);
            slot.world.set(x, y, z, device);
            if device == Block::WoodDoorEast {
                slot.world.set(x, y + 1, z, Block::UpperWoodDoorEast);
            }
            slot.life
                .machines
                .edit(slot.world, [x, y, z], [1., 0., 0.], [0, -1, 0]);
            slot.player
                .relocate([0.5, if kind.boat() { 116. } else { 115. }, 0.5]);
            slot.life
                .fleet
                .launch(slot.world, kind, [0, 115, -2], [0., 0., -1.])
                .unwrap();
            // A plain wall tests a Survival placement (stone backing)
            // and a Creative placement followed by a break (dirt backing).
            let building = matches!(device, Block::Stone | Block::Dirt);
            if building {
                slot.explorer.pack.items.belt[1] = Some(rustcraft_survival::Stack::one(3));
                if device == Block::Dirt {
                    slot.explorer.mode = Mode::Creative;
                } else {
                    use rustcraft_survival::Stack;
                    slot.explorer.pack.items.belt[2] = Some(Stack::one(261));
                    slot.explorer.pack.items.bag[0] = Some(Stack::one(262));
                    slot.explorer.pack.items.belt[3] = Some(Stack::one(260));
                    slot.explorer.vitals.food = 10;
                }
            }
            let mut host = slot.open()?;
            host.submit(Input {
                pitch: -(if kind.boat() { 1.43_f32 } else { 1.18_f32 }).atan2(2.),
                command: Some(Command::Use),
                ..Default::default()
            })?;
            slot.advance(&mut host);
            let Some(Ride::Craft(ticket)) = slot.explorer.mount else {
                panic!("failed to board {kind:?}");
            };
            let start = slot.player.feet[2];
            host.submit(Input {
                movement: [0, 1],
                ..Default::default()
            })?;
            slot.advance(&mut host);
            let moving = slot.player.feet[2];
            assert!(moving < start, "{kind:?} did not start");
            let use_input = Input {
                yaw: 2_f32.atan2(slot.player.feet[2] - z as f32 - 0.5),
                pitch: (y as f32
                    + if matches!(device, Block::Lever | Block::StoneButton) {
                        0.065
                    } else {
                        0.5
                    }
                    - slot.player.feet[1]
                    - rustcraft_voxel::vehicles::SEATED_EYE)
                    .atan2(2.),
                command: Some(Command::Use),
                slot: u8::from(building),
                edit: building.then_some(rustcraft_net::Edit::Place([x - 1, y, z])),
                ..Default::default()
            };
            host.submit(use_input)?;
            slot.advance(&mut host);
            // Switches publish their changed block state on the next mechanism tick.
            slot.advance(&mut host);
            let block = slot.world.get(x, y, z);
            match device {
                Block::Stone | Block::Dirt => {
                    assert_eq!(
                        slot.world.get(x - 1, y, z),
                        Block::Dirt,
                        "{kind:?} {device:?}"
                    );
                    let creative = device == Block::Dirt;
                    assert_eq!(slot.explorer.pack.items.belt[1].is_some(), creative);
                    if creative {
                        host.submit(Input {
                            command: Some(Command::Attack),
                            edit: Some(rustcraft_net::Edit::Mine([x - 1, y, z])),
                            ..use_input
                        })?;
                        slot.advance(&mut host);
                        assert_eq!(slot.world.get(x - 1, y, z), Block::Air);
                        assert_eq!(slot.world.get(x, y, z), device);
                    }
                }
                Block::Lever => assert_eq!(block, Block::OnLever),
                Block::StoneButton => assert_eq!(block, Block::DownButton),
                Block::WoodDoorEast => assert_eq!(block, Block::OpenWoodDoorEast),
                Block::Chest => assert_eq!(slot.explorer.station, Station::Chest([x, y, z])),
                Block::CraftingTable => {
                    assert_eq!(slot.explorer.station, Station::Table([x, y, z]))
                }
                _ => unreachable!(),
            }
            assert_eq!(slot.explorer.mount, Some(Ride::Craft(ticket)));
            assert!(slot.player.feet[2] < moving);
            assert_eq!(
                slot.life.fleet.rider_position(ticket),
                Some(slot.player.feet)
            );
            host.submit(Input {
                command: Some(Command::Close),
                ..Default::default()
            })?;
            slot.advance(&mut host);
            drop(host);
            let mut host = slot.open()?;
            assert_eq!(slot.explorer.mount, Some(Ride::Craft(ticket)));
            if device == Block::Stone {
                fire_and_eat(&mut slot, &mut host)?;
                assert_eq!(slot.explorer.mount, Some(Ride::Craft(ticket)));
            }
            host.submit(Input {
                command: Some(Command::Dismount),
                ..Default::default()
            })?;
            slot.advance(&mut host);
            assert_eq!(slot.explorer.mount, None);
            assert_eq!(slot.life.fleet.rider_position(ticket), None);
        }
    }
    Ok(())
}

fn fire_and_eat(
    slot: &mut rustcraft_net::SlotState<'_>,
    host: &mut rustcraft_net::Embedded,
) -> Result<()> {
    // The bow and apple each consume one item, independently of
    // station closure, vehicle motion and the prior placement.
    host.submit(Input {
        slot: 2,
        command: Some(Command::Use),
        ..Default::default()
    })?;
    slot.advance(host);
    for _ in 0..20 {
        host.submit(Input {
            slot: 2,
            ..Default::default()
        })?;
        slot.advance(host);
    }
    host.submit(Input {
        slot: 2,
        command: Some(Command::ReleaseWeapon),
        ..Default::default()
    })?;
    slot.advance(host);
    let arrows: Vec<_> = slot
        .life
        .entities
        .iter()
        .filter(|e| matches!(e.body, Body::Thrown { item: 262, .. }))
        .collect();
    assert_eq!(arrows.len(), 1);
    assert!((arrows[0].at[1] - slot.explorer.aiming_player(slot.player).eye().y).abs() < 0.001);
    assert!(slot.explorer.pack.items.bag[0].is_none());
    host.submit(Input {
        slot: 3,
        command: Some(Command::Eat),
        ..Default::default()
    })?;
    slot.advance(host);
    // A silent client releases held controls after five ticks.
    for _ in 0..rustcraft_survival::life::meal_ticks(260) {
        host.submit(Input {
            slot: 3,
            ..Default::default()
        })?;
        slot.advance(host);
    }
    assert!(slot.explorer.vitals.food > 10);
    assert!(slot.explorer.pack.items.belt[3].is_none());
    Ok(())
}

#[test]
fn an_idle_host_blocks_a_train_until_stepping_off_the_track() -> Result<()> {
    use rustcraft_net::SlotState;
    use rustcraft_survival::life::{Explorer, Life};
    use rustcraft_voxel::player::Player;

    let mut slot = SlotState {
        player: &mut Player::new(61),
        explorer: &mut Explorer::default(),
        world: &mut World::new(61),
        life: &mut Life::default(),
        parked: &mut Default::default(),
        other_life: &mut Default::default(),
    };
    slot.life.rules.spawn_animals = false;
    slot.life.rules.spawn_monsters = false;
    for x in -4..=12 {
        for z in -2..=2 {
            slot.world.set(x, 114, z, Block::Stone);
            slot.world
                .set(x, 115, z, if z == 0 { Block::Rail } else { Block::Air });
            slot.world.set(x, 116, z, Block::Air);
        }
    }
    let east = [1., 0., 0.];
    let engine = slot
        .life
        .fleet
        .launch(slot.world, VehicleKind::FurnaceCart, [-2, 115, 0], east)
        .unwrap();
    assert!(slot.life.fleet.fuel(engine, east));
    slot.life
        .fleet
        .launch(slot.world, VehicleKind::Cart, [0, 115, 0], east)
        .unwrap();
    slot.player.relocate([3.5, 115., 0.5]);
    let mut host = slot.open()?;
    for _ in 0..42 {
        slot.advance(&mut host);
        let mut views = slot.life.fleet.views();
        let back = views.next().unwrap().at[0];
        let front = views.next().unwrap().at[0];
        assert!(front - back >= 0.979);
        assert!(slot.player.feet[0] - front >= 0.779);
    }
    assert!((slot.life.fleet.views().last().unwrap().at[0] - 2.72).abs() < 0.001);
    drop(host);
    let mut host = slot.open()?;
    for t in 0..24 {
        host.submit(Input {
            movement: [0, i8::from(t < 6)],
            ..Default::default()
        })?;
        slot.advance(&mut host);
    }
    assert!(slot.life.fleet.views().last().unwrap().at[0] > 4.);
    Ok(())
}

#[test]
fn hosted_cart_keeps_a_mob_pushed_in_by_player_input() -> Result<()> {
    use rustcraft_net::SlotState;
    use rustcraft_survival::life::{Creature, Explorer, Life};
    use rustcraft_voxel::player::Player;

    let mut slot = SlotState {
        player: &mut Player::new(61),
        explorer: &mut Explorer::default(),
        world: &mut World::new(61),
        life: &mut Life::default(),
        parked: &mut Default::default(),
        other_life: &mut Default::default(),
    };
    slot.life.rules.spawn_animals = false;
    slot.life.rules.spawn_monsters = false;
    for x in 3..=7 {
        for z in -4..=4 {
            slot.world.set(x, 114, z, Block::Stone);
            slot.world
                .set(x, 115, z, if x == 5 { Block::Rail } else { Block::Air });
            slot.world.set(x, 116, z, Block::Air);
        }
    }
    slot.life
        .fleet
        .launch(slot.world, VehicleKind::Cart, [5, 115, 0], [0., 0., 1.])
        .unwrap();
    slot.player.relocate([5.5, 115., -1.18]);
    slot.life
        .entity([5.5, 115., -0.46], Body::Creature(Creature::Cow), 8);
    let mut host = slot.open()?;
    for t in 0..5 {
        host.submit(Input {
            yaw: std::f32::consts::PI,
            movement: [0, i8::from(t > 0)],
            ..Default::default()
        })?;
        slot.advance(&mut host);
        let (_, count) = slot.life.fleet.occupied_views().next().unwrap();
        if t == 0 {
            assert_eq!(count.seats.count(), 0);
        }
        if count.seats.count() == 1 {
            break;
        }
    }
    let (cart, count) = slot.life.fleet.occupied_views().next().unwrap();
    assert_eq!(count.seats.count(), 1);
    assert_eq!(cart.at[2], 0.5);
    assert_eq!(Some(slot.life.entities[0].at), cart.seat(0));
    drop(host);
    let mut host = slot.open()?;
    for _ in 0..16 {
        slot.advance(&mut host);
        let (cart, count) = slot.life.fleet.occupied_views().next().unwrap();
        assert_eq!(count.seats.count(), 1);
        assert_eq!(Some(slot.life.entities[0].at), cart.seat(0));
    }
    Ok(())
}

#[test]
fn interrupted_sprint_cannot_replay_a_cart_push_after_reopening() -> Result<()> {
    use rustcraft_net::SlotState;
    use rustcraft_survival::life::{Explorer, Life};
    use rustcraft_voxel::player::Player;
    let mut slot = SlotState {
        player: &mut Player::new(61),
        explorer: &mut Explorer::default(),
        world: &mut World::new(61),
        life: &mut Life::default(),
        parked: &mut Default::default(),
        other_life: &mut Default::default(),
    };
    slot.life.rules.spawn_animals = false;
    slot.life.rules.spawn_monsters = false;
    for x in -4..=22 {
        slot.world.set(x, 114, 0, Block::Stone);
        slot.world.set(x, 115, 0, Block::Rail);
        slot.world.set(x, 116, 0, Block::Air);
    }
    let id = slot
        .life
        .fleet
        .launch(slot.world, VehicleKind::Cart, [0, 115, 0], [1., 0., 0.])
        .unwrap();
    slot.player.relocate([-1.5, 115., 0.5]);
    let run = Input {
        movement: [0, 1],
        yaw: std::f32::consts::FRAC_PI_2,
        sprint: true,
        ..Default::default()
    };
    let mut host = slot.open()?;
    for _ in 0..12 {
        host.submit(run)?;
        slot.advance(&mut host);
        assert!(slot.life.fleet.views().next().unwrap().at[0] - slot.player.feet[0] >= 0.7799);
    }
    assert!(slot.life.fleet.cart_motion(id).unwrap().0 > 0.25);
    host.submit(run)?;
    drop(host);
    let mut host = slot.open()?;
    let feet = slot.player.feet;
    let x = slot.life.fleet.views().next().unwrap().at[0];
    let speed = slot.life.fleet.cart_motion(id).unwrap().0;
    assert!(
        host.submit(Input {
            movement: [2, 0],
            ..run
        })
        .is_err()
    );
    slot.advance(&mut host);
    assert_eq!(feet, slot.player.feet);
    assert!((slot.life.fleet.views().next().unwrap().at[0] - x - speed).abs() < 0.0001);
    assert!((slot.life.fleet.cart_motion(id).unwrap().0 - 0.96 * speed).abs() < 0.0001);
    Ok(())
}
