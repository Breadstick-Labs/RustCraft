//! Host-owned hopper windows across current, stale and projected sessions.
use super::*;
use crate::{
    GARDEN_PROTOCOL, HOPPER_PROTOCOL, Request,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_survival::{ItemSet, Slot, Stack};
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
fn old_session_rejects_private_slots_mining_and_powered_states() -> Result<()> {
    assert_eq!(HOPPER_PROTOCOL, GARDEN_PROTOCOL | (1 << 14));
    assert_eq!(
        crate::previous_protocol(HOPPER_PROTOCOL),
        Some(GARDEN_PROTOCOL)
    );
    let dir = tempfile::tempdir()?;
    let mut r = Realm::open(dir.path(), "49", None)?;
    let id = [48; 32];
    r.join(id, "Keeper".into(), 1)?;
    setup(&mut r);
    for command in [
        Command::Use,
        Command::QuickMove(Slot::Belt(1)),
        Command::Click(Slot::Chest(0), false),
    ] {
        r.input(&id, input(command))?;
        r.step();
    }
    let mut frame = r.frame(&id, &mut Baseline::default())?;
    assert!(matches!(frame.explorer.station, Station::Hopper(SITE)));
    let carried = Some(Stack {
        count: 5,
        ..Stack::one(265)
    });
    assert_eq!(frame.explorer.pack.cursor, carried);
    assert_eq!(frame.chest.as_ref().unwrap().len(), 5);
    let earlier = crate::wire::item_set(GARDEN_PROTOCOL);
    frame.legacy_view(earlier, &mut false);
    assert!(matches!(frame.explorer.station, Station::Closed));
    assert!(frame.chest.is_none());
    let aim = Aim {
        feet: FEET,
        hit: Some((SITE, [0, 116, -1])),
        slot: 0,
        direction: [0., -0.5, -0.85],
        can_place: false,
    };
    r.explorers.get_mut(&id).unwrap().item_set = earlier;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    for enabled in [true, false] {
        for dir in [[0, -1, 0], [0, 0, -1], [0, 0, 1], [-1, 0, 0], [1, 0, 0]] {
            layer
                .world
                .set(SITE[0], SITE[1], SITE[2], Block::hopper(dir, enabled));
            for cmd in [
                Command::QuickMove(Slot::Chest(0)),
                Command::Click(Slot::Chest(4), false),
                Command::MoveStack(Slot::Chest(1), Slot::Belt(2)),
                Command::SwapBelt(Slot::Chest(2), 1),
                Command::Use,
                Command::RepeatUse,
                Command::PickBlock,
                Command::Attack,
            ] {
                let (mine, edit) = legacy::action(
                    &layer.life,
                    &r.explorers[&id],
                    &layer.world,
                    &aim,
                    true,
                    Some(cmd),
                );
                assert!(!mine && edit.is_none(), "{cmd:?}");
            }
        }
    }
    r.set_item_set(id, earlier);
    let actor = &r.explorers[&id];
    assert!(matches!(actor.station, Station::Closed));
    assert!(actor.pack.cursor.is_none());
    assert_eq!(actor.pack.items.belt[0], carried);
    Ok(())
}

async fn web(peer: &mut browser::Browser, command: Command, version: u32) -> Result<Frame> {
    browser::exchange_version(
        peer,
        Request {
            input: input(command),
            chat: None,
        },
        version,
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
    let village = (f, &f.collections, &f.leads, &f.village);
    let horses = ((village, f.explorer.journey.home_emeralds), &f.horses);
    let scene = ((horses, &f.fish), &f.village.orders);
    let stand = ((scene, &f.elixirs), &f.brewing);
    if f.explorer.item_set.supports_glow_squid() {
        let boards = (stand, f.furnishings.signs.inscriptions(&f.explorer));
        let bytes = postcard::to_allocvec(&(boards, f.furnishings.signs.glowing_faces()))?;
        let (view, rest) = postcard::take_from_bytes(&bytes)?;
        assert!(rest.is_empty());
        Ok(Frame::with_glow_ink(view))
    } else if f.explorer.item_set.supports_inscriptions() {
        let signs = f.furnishings.signs.inscriptions(&f.explorer);
        let bytes = postcard::to_allocvec(&(stand, signs))?;
        let (view, rest) = postcard::take_from_bytes(&bytes)?;
        assert!(rest.is_empty());
        Ok(Frame::with_inscriptions(view))
    } else {
        let bytes = postcard::to_allocvec(&stand)?;
        let (view, rest) = postcard::take_from_bytes(&bytes)?;
        assert!(rest.is_empty());
        Ok(Frame::with_stand(view))
    }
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
    f.legacy_view(crate::wire::item_set(GARDEN_PROTOCOL), &mut false);
    assert_eq!(cart_visible(&f, cart), Some(342));
    assert_eq!(f.explorer.station, Station::Closed);
    assert!(f.chest.is_none());
    assert!(decode(&f)?.is_some());
    Ok(())
}

#[tokio::test]
async fn shared_five_slot_storage_is_opaque_to_the_previous_quic_and_web_versions() -> Result<()> {
    paired_viewers(false).await
}

#[tokio::test]
async fn freight_visitors_cannot_open_or_destroy_the_projected_cart_via_either_transport()
-> Result<()> {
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
    let mut guest = horse_tests::join(&host, 85, "Guest", HOPPER_PROTOCOL).await?;
    let mut old = horse_tests::join(&host, 86, "Previous", GARDEN_PROTOCOL).await?;
    let (mut previous, _) = Client::connect_version(
        Target::direct(host.address, String::new()),
        &dir.path().join("previous"),
        GARDEN_PROTOCOL,
    )
    .await?;
    let (cart, station, current, projected) = if rolling {
        let id = host.with_realm(cart_setup).await;
        (
            Some(id),
            Station::HopperCart(id),
            Block::ActivatorRail,
            Block::Rail,
        )
    } else {
        host.with_realm(setup).await;
        (None, Station::Hopper(SITE), Block::Hopper, Block::Cauldron)
    };
    let open = keeper.exchange(input(Command::Use)).await?;
    assert_eq!(open.explorer.item_set, ItemSet::Current);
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
    let reader = web(&mut guest, Command::Use, HOPPER_PROTOCOL).await?;
    assert_eq!(reader.explorer.item_set, ItemSet::Hoppers);
    assert_eq!(seen(&reader), Some(current.state_id()));
    assert_eq!(reader.explorer.station, station);
    assert_eq!(reader.chest.unwrap(), [five, None, None, None, None]);
    let stale = web(&mut old, Command::Use, GARDEN_PROTOCOL).await?;
    let old_frame = previous.exchange(input(Command::Use)).await?;
    for earlier in [&stale, &old_frame] {
        assert_eq!(earlier.explorer.item_set, ItemSet::Garden);
        assert!(matches!(earlier.explorer.station, Station::Closed));
        assert_eq!(seen(earlier), Some(projected.state_id()));
        if let Some(id) = cart {
            assert_eq!(cart_visible(earlier, id), Some(342));
        }
        assert!(earlier.chest.is_none());
    }
    if let Some(id) = cart {
        for earlier in [
            web(&mut old, Command::Attack, GARDEN_PROTOCOL).await?,
            previous.exchange(input(Command::Attack)).await?,
        ] {
            assert_eq!(cart_visible(&earlier, id), Some(342));
        }
    }
    let grab = Command::QuickMove(Slot::Chest(0));
    for earlier in [
        web(&mut old, grab, GARDEN_PROTOCOL).await?,
        previous.exchange(input(grab)).await?,
    ] {
        assert!(earlier.explorer.pack.items.belt.iter().all(Option::is_none));
        assert!(earlier.chest.is_none());
    }
    let moved = web(
        &mut guest,
        Command::MoveStack(Slot::Chest(0), Slot::Chest(4)),
        HOPPER_PROTOCOL,
    )
    .await?;
    assert_eq!(moved.chest.unwrap(), [None, None, None, None, five]);
    drop((keeper, previous, guest, old));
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
fn a_pour_through_a_projected_activator_keeps_the_rail_and_bucket() {
    use rustcraft_survival::{fish::Fish, placement};
    let mut world = World::with_generator(21, rustcraft_voxel::Generator::Bamboo);
    // The ray passes over the two-pixel track and reaches the wall behind it.
    // A previous reader sees an ordinary rail in that cell.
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
    let mut neighbor = player;
    neighbor.feet = [0.5, 116., -1.5];
    let water = Stack::one(326);
    let cod = Fish::Cod.bucket(3).unwrap();
    for (tier, cell, held, crowded, allowed) in [
        (ItemSet::Garden, Block::ActivatorRail, water, false, false),
        (ItemSet::Garden, Block::ActivatorRail, water, true, false),
        (ItemSet::Garden, Block::ActivatorRail, cod, false, false),
        (ItemSet::Current, Block::ActivatorRail, water, false, true),
        (ItemSet::Current, Block::ActivatorRail, cod, false, true),
        (ItemSet::Garden, Block::Air, water, false, true),
        (ItemSet::Garden, Block::Air, cod, false, true),
    ] {
        world.set(SITE[0], SITE[1], SITE[2], cell);
        let mut life = Life::default();
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(held);
        actor.item_set = tier;
        assert!(tier.allows(held) && held.valid());
        let target = placement::target(&mut world, &player, Some(held)).unwrap();
        assert_eq!(target.hit, (wall, SITE));
        let aim = Aim {
            feet: player.feet,
            direction: player.forward().to_array(),
            slot: 0,
            hit: Some(target.hit),
            can_place: target.clear_of(&player) && (!crowded || target.clear_of(&neighbor)),
        };
        assert_eq!(aim.can_place, !crowded);
        let (mine, cmd) = legacy::action(&life, &actor, &world, &aim, false, Some(Command::Use));
        let effect = life.act_from(&mut world, &mut actor, aim, mine, cmd, Some(&player));
        let expected = if !allowed {
            cell
        } else if cell == Block::Air {
            Block::Water
        } else {
            cell.with_waterlogged(true)
        };
        assert_eq!(
            world.loaded_block(SITE),
            Some(expected),
            "{tier:?} {cell:?} {held:?} crowded={crowded}"
        );
        assert_eq!(effect.changed, allowed.then_some(SITE));
        assert_eq!(
            actor.pack.items.belt[0],
            Some(if allowed { Stack::one(325) } else { held })
        );
        assert_eq!(life.entities.len(), usize::from(allowed && held == cod));
    }
}

#[test]
fn a_projected_activator_does_not_hide_the_clicked_face_or_swallow_unrelated_uses() {
    use rustcraft_survival::fish::{COD_BUCKET, PUFFER_BUCKET, REEF_BUCKET, SALMON_BUCKET};
    let mut world = World::with_generator(21, rustcraft_voxel::Generator::Bamboo);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    actor.item_set = ItemSet::Garden;
    let wall = [0, 116, -3];
    let aim = Aim {
        feet: FEET,
        hit: Some((wall, SITE)),
        can_place: true,
        direction: [0., -0.4, -0.9],
        slot: 0,
    };
    world.set(0, 116, -3, Block::Stone);
    let mut tested = 0;
    for &rail in Block::ALL.iter().filter(|b| b.launch_id() == 211) {
        world.set(SITE[0], SITE[1], SITE[2], rail);
        for id in [
            326,
            REEF_BUCKET,
            COD_BUCKET,
            SALMON_BUCKET,
            PUFFER_BUCKET,
            325,
            4,
        ] {
            actor.pack.items.belt[0] = Some(Stack::one(id));
            let (_, cmd) = legacy::action(&life, &actor, &world, &aim, false, Some(Command::Use));
            assert_eq!(cmd.is_some(), matches!(id, 325 | 4), "{rail:?} item {id}");
        }
        tested += 1;
    }
    assert_eq!(tested, 24);
    world.set(0, 116, -3, Block::UpperSlab);
    world.set(SITE[0], SITE[1], SITE[2], Block::ActivatorRail);
    actor.pack.items.belt[0] = Some(Stack::one(326));
    let (mine, cmd) = legacy::action(&life, &actor, &world, &aim, false, Some(Command::Use));
    assert_eq!(
        life.act(&mut world, &mut actor, aim, mine, cmd).changed,
        Some(wall)
    );
    assert_eq!(world.loaded_block(wall), Some(Block::WetUpperSlab));
    assert_eq!(world.loaded_block(SITE), Some(Block::ActivatorRail));
}

fn hidden_cargo() -> [(ItemSet, Stack); 12] {
    let ink = Stack::one(602);
    let egg = Stack {
        meta: 125,
        ..Stack::one(383)
    };
    [
        (ItemSet::Hoppers, Stack::one(601)),
        (ItemSet::Hoppers, ink),
        (ItemSet::Hoppers, egg),
        (ItemSet::Inscriptions, ink),
        (ItemSet::Inscriptions, egg),
        (ItemSet::GlowSquid, Stack::one(215)),
        (
            ItemSet::GlowSquid,
            Stack {
                meta: 6,
                ..Stack::one(216)
            },
        ),
        (
            ItemSet::GlowSquid,
            Stack {
                meta: 9,
                ..Stack::one(217)
            },
        ),
        (ItemSet::GlowSquid, Stack::one(606)),
        (
            ItemSet::GlowSquid,
            Stack {
                meta: 7,
                ..Stack::one(219)
            },
        ),
        (ItemSet::Coral, Stack::one(606)),
        (
            ItemSet::Coral,
            Stack {
                meta: 7,
                ..Stack::one(219)
            },
        ),
    ]
}

#[test]
fn live_hopper_contents_lock_old_windows_only_until_a_new_player_removes_the_hidden_stack()
-> Result<()> {
    for (items, hidden) in hidden_cargo() {
        assert!(hidden.valid() && ItemSet::Current.allows(hidden));
        assert!(!items.allows(hidden));
        check_window(items, hidden)?;
    }
    Ok(())
}

fn check_window(items: ItemSet, hidden: Stack) -> Result<()> {
    for cart in [false, true] {
        let dir = tempfile::tempdir()?;
        let mut r = Realm::open(dir.path(), "49", None)?;
        let owner = [31; 32];
        let prior = [32; 32];
        r.join(owner, "Keeper".into(), 2)?;
        r.join(prior, "Guest".into(), 2)?;
        r.set_item_set(prior, items);
        let window = if cart {
            Station::HopperCart(cart_setup(&mut r))
        } else {
            setup(&mut r);
            Station::Hopper(SITE)
        };
        for who in [&owner, &prior] {
            r.input(who, input(Command::Use))?;
            r.step();
            assert_eq!(r.explorers[who].station, window);
        }
        let covered = Some(hidden);
        let iron = r.explorers[&owner].pack.items.belt[1];
        r.explorers.get_mut(&owner).unwrap().pack.items.belt[2] = covered;
        for (belt, slot) in [(1, 0), (2, 4)] {
            r.input(
                &owner,
                input(Command::MoveStack(Slot::Belt(belt), Slot::Chest(slot))),
            )?;
            r.step();
        }
        let full = [iron, None, None, None, covered];
        let live = || {
            r.layers[&Dimension::Overworld]
                .life
                .storage_view(&window)
                .unwrap()
        };
        assert_eq!(live(), full);
        let mut frame = r.frame(&prior, &mut Baseline::default())?;
        let mut warned = false;
        frame.legacy_view(items, &mut warned);
        assert!(warned);
        assert_eq!(frame.explorer.item_set, items);
        let packet = match items {
            ItemSet::Coral => crate::CORAL_PROTOCOL,
            ItemSet::GlowSquid => crate::GLOW_SQUID_PROTOCOL,
            ItemSet::Inscriptions => crate::INSCRIPTION_PROTOCOL,
            ItemSet::Hoppers => HOPPER_PROTOCOL,
            _ => unreachable!(),
        };
        let projected = decode(&frame)?.unwrap().with_protocol(packet);
        assert_eq!(projected.explorer.item_set, items);
        assert_eq!(projected.explorer.station, window);
        assert_eq!(projected.chest.unwrap(), [iron, None, None, None, None]);
        assert_eq!(live(), full);
        assert_eq!(
            r.frame(&owner, &mut Baseline::default())?.chest.unwrap(),
            full
        );
        if !cart {
            let layer = &r.layers[&Dimension::Overworld];
            let aim = Aim {
                feet: FEET,
                direction: [0., -0.5, -0.85],
                hit: Some((SITE, [0, 116, -1])),
                slot: 0,
                can_place: false,
            };
            let (mine, pick) = legacy::action(
                &layer.life,
                &r.explorers[&prior],
                &layer.world,
                &aim,
                true,
                Some(Command::PickBlock),
            );
            assert!(!mine && pick.is_none());
        }
        for command in [
            Command::Click(Slot::Chest(4), false),
            Command::QuickMove(Slot::Chest(4)),
            Command::MoveStack(Slot::Chest(4), Slot::Chest(3)),
            Command::SwapBelt(Slot::Chest(4), 0),
            Command::Click(Slot::Chest(0), false),
        ] {
            r.input(&prior, input(command))?;
            r.step();
            let actor = &r.explorers[&prior];
            assert!(
                actor.pack.cursor.is_none() && actor.pack.items.belt.iter().all(Option::is_none)
            );
            assert_eq!(
                r.layers[&Dimension::Overworld]
                    .life
                    .storage_view(&window)
                    .unwrap(),
                full
            );
        }
        r.input(&owner, input(Command::Click(Slot::Chest(4), false)))?;
        r.step();
        assert_eq!(r.explorers[&owner].pack.cursor, covered);
        r.input(&prior, input(Command::Click(Slot::Chest(0), false)))?;
        r.step();
        assert_eq!(r.explorers[&prior].pack.cursor, iron);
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
fn older_cart_attacks_preserve_hidden_cargo_but_supported_top_stacks_still_transfer() -> Result<()>
{
    for (items, hidden) in hidden_cargo() {
        check_cart(items, hidden)?;
    }
    Ok(())
}

fn check_cart(items: ItemSet, hidden: Stack) -> Result<()> {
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
        assert!(life.fleet.store(cart, hidden.id, hidden.meta, 64));
        actor.item_set = items;
        actor.mode = Mode::Creative;
        press(life, actor, Command::Attack);
        assert_eq!(
            life.fleet.stored_stacks().collect::<Vec<_>>(),
            [(hidden.id, hidden.meta, hidden.count)]
        );
        actor.mode = Mode::Survival;
        if item == 342 {
            actor.pack.items.belt[0] = Some(Stack::one(265));
            press(life, actor, Command::Use);
            assert_eq!(actor.pack.items.belt[0], None);
            press(life, actor, Command::Use);
            assert_eq!(actor.pack.items.belt[0].take(), Some(Stack::one(265)));
            press(life, actor, Command::Use);
            assert_eq!(actor.pack.items.belt[0], None);
            assert_eq!(
                life.fleet.stored_stacks().collect::<Vec<_>>(),
                [(hidden.id, hidden.meta, hidden.count)]
            );
        }
        actor.item_set = ItemSet::Current;
        press(life, actor, Command::Use);
        if item == 408 {
            assert_eq!(actor.station, Station::HopperCart(cart));
            press(
                life,
                actor,
                Command::MoveStack(Slot::Chest(0), Slot::Belt(0)),
            );
            press(life, actor, Command::Close);
        }
        assert_eq!(actor.pack.items.belt[0].take(), Some(hidden));
        assert!(life.fleet.store(cart, 265, 0, 64));
        actor.item_set = items;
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
        assert_eq!(drops, [Stack::one(265), Stack::one(item)]);
    }
    Ok(())
}
