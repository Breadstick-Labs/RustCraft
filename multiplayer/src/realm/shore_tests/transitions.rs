//! Check the seat before any later simulation step can correct a stale pose.
use super::*;
use rustcraft_survival::life::Creature;

fn launch(r: &mut Realm) -> u64 {
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer
        .life
        .fleet
        .launch(
            &mut layer.world,
            VehicleKind::Boat,
            [0, 115, -10],
            [0., 0., 1.],
        )
        .unwrap()
}

fn two_riders(r: &mut Realm) -> (u64, u64) {
    let boat = launch(r);
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    let life = &mut layer.life;
    let mut board = |id| {
        let (ticket, at) = life
            .fleet
            .board_boat(&mut layer.world, boat, life.time)
            .unwrap();
        r.explorers.get_mut(&id).unwrap().mount = Some(Ride::Craft(ticket));
        r.online.get_mut(&id).unwrap().player.relocate(at);
        ticket
    };
    (board(A), board(B))
}

#[test]
fn leaving_promotes_the_remaining_player_before_a_frame_or_checkpoint() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = dock(dir.path(), Mode::Survival)?;
    let (driver, rear) = two_riders(&mut r);
    let front = r.online[&A].player.feet;
    let before = frame(&r, B, &mut Baseline::default())?;
    assert_ne!(front, before.player.feet);
    input(&mut r, B, Some(Command::Inventory), 0)?;
    r.leave(&A);
    let after = frame(&r, B, &mut Baseline::default())?;
    let fleet = &r.layers[&Dimension::Overworld].life.fleet;
    assert_eq!(fleet.rider_position(driver), None);
    assert_eq!(fleet.rider_position(rear), Some(front));
    assert_ne!(r.offline[&A].feet, front);
    assert_eq!(after.explorer.mount, Some(Ride::Craft(rear)));
    assert_eq!(after.player.feet, front);
    r.checkpoint().write()?;
    // Promotion does not invalidate pending input like a teleport does.
    r.step();
    assert_eq!(r.explorers[&B].station, Station::Pack);
    drop(r);
    let mut r = Realm::open(dir.path(), "61", None)?;
    let (arrival, _) = r.join(B, "Second".into(), 2)?;
    assert_eq!(arrival.player.feet, front);
    assert_eq!(r.explorers[&B].mount, Some(Ride::Craft(rear)));
    Ok(())
}

#[test]
fn rejoining_after_a_saved_driver_lease_expires_does_not_publish_a_ghost_ride() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = dock(dir.path(), Mode::Survival)?;
    let (driver, rear) = two_riders(&mut r);
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(dir.path(), "61", None)?;
    r.join(B, "Second".into(), 2)?;
    for _ in 0..7 {
        r.step();
    }
    let fleet = &r.layers[&Dimension::Overworld].life.fleet;
    assert_eq!(fleet.rider_position(driver), None);
    assert_eq!(fleet.rider_position(rear), Some(r.online[&B].player.feet));
    r.join(A, "First".into(), 2)?;
    let first = frame(&r, A, &mut Baseline::default())?;
    assert!(first.explorer.mount.is_none());
    assert_ne!(first.player.feet, first.peers[0].feet);
    assert_eq!(r.explorers[&B].mount, Some(Ride::Craft(rear)));
    Ok(())
}

fn cow(life: &Life) -> [f32; 3] {
    life.entities
        .iter()
        .find(|e| e.health > 0 && matches!(e.body, Body::Creature(Creature::Cow)))
        .unwrap()
        .at
}

fn driver_with_cow(r: &mut Realm) -> (u64, [f32; 3]) {
    let id = launch(r);
    let life = &mut r.layers.get_mut(&Dimension::Overworld).unwrap().life;
    let at = life.fleet.views().next().unwrap().at;
    life.entity(at, Body::Creature(Creature::Cow), 10);
    r.step();
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    let life = &mut layer.life;
    let view = life.fleet.views().next().unwrap();
    let (ticket, front) = life
        .fleet
        .board_boat(&mut layer.world, id, life.time)
        .unwrap();
    life.sync_passengers();
    assert_eq!(Some(cow(life)), view.seat(1));
    r.explorers.get_mut(&A).unwrap().mount = Some(Ride::Craft(ticket));
    r.online.get_mut(&A).unwrap().player.relocate(front);
    (ticket, front)
}

#[test]
fn a_late_blast_promotes_the_surviving_mob_before_the_next_frame() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = dock(dir.path(), Mode::Survival)?;
    let (ticket, front) = driver_with_cow(&mut r);
    // A has acted by the time B detonates the anchor. The blast is weak
    // near the boat but lethal to the wounded driver.
    r.explorers.get_mut(&A).unwrap().vitals.health = 1;
    r.explorers.get_mut(&B).unwrap().pack.items.belt[0] = None;
    r.layers
        .get_mut(&Dimension::Overworld)
        .unwrap()
        .world
        .set(0, 117, -2, Block::RespawnAnchor1);
    r.input(
        &B,
        Input {
            command: Some(Command::Use),
            ..Default::default()
        },
    )?;
    r.step();
    let life = &r.layers[&Dimension::Overworld].life;
    assert_eq!(life.blasts().len(), 1);
    assert_eq!(r.explorers[&A].vitals.health, 0);
    assert!(r.explorers[&A].mount.is_none());
    assert_eq!(life.fleet.rider_position(ticket), None);
    assert_eq!(cow(life), front);
    // The body and its drops stay at the death location. Do not also
    // present it to the survivor as a second rider in the cow's seat.
    assert_eq!(r.online[&A].player.feet, front);
    assert_eq!(r.count(), 2);
    assert!(frame(&r, B, &mut Baseline::default())?.peers.is_empty());
    assert!(r.local_peers(&B, &mut Baseline::default()).is_empty());
    input(&mut r, A, Some(Command::Respawn), 0)?;
    r.step();
    assert!(r.explorers[&A].vitals.health > 0);
    Ok(())
}

#[test]
fn changing_dimension_promotes_the_mob_before_the_source_is_parked() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = dock(dir.path(), Mode::Survival)?;
    let (ticket, front) = driver_with_cow(&mut r);
    r.explorers
        .get_mut(&B)
        .unwrap()
        .journey
        .teleported(Dimension::End);
    r.teleport_to(A, B)?;
    assert!(r.explorers[&A].mount.is_none());
    let life = &r.layers[&Dimension::Overworld].life;
    assert_eq!(life.fleet.rider_position(ticket), None);
    assert_eq!(cow(life), front);
    r.checkpoint().write()?;
    drop(r);
    let r = Realm::open(dir.path(), "61", None)?;
    assert_eq!(r.explorers[&A].journey.dimension, Dimension::End);
    assert_eq!(cow(&r.layers[&Dimension::Overworld].life), front);
    Ok(())
}

#[test]
fn a_confirmed_gate_transfer_promotes_the_other_rider_in_the_departure_tick() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = dock(dir.path(), Mode::Survival)?;
    let (driver, rear) = two_riders(&mut r);
    // Build the gate around a stationary boat. Only the driver is due
    // to transfer this tick. The destination is confirmed after both act.
    let front = r.online[&A].player.feet;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    let gate = rustcraft_voxel::portals::build_gate(&mut layer.world, [0, 116, -10]);
    layer.life.gates.push(gate);
    for _ in 0..79 {
        assert!(
            r.explorers
                .get_mut(&A)
                .unwrap()
                .journey
                .contact(&mut layer.world, front)
                .is_none()
        );
    }
    r.step();
    assert_eq!(r.explorers[&A].journey.dimension, Dimension::Nether);
    assert!(r.explorers[&A].mount.is_none());
    assert_eq!(r.explorers[&B].journey.dimension, Dimension::Overworld);
    let fleet = &r.layers[&Dimension::Overworld].life.fleet;
    assert_eq!(fleet.rider_position(driver), None);
    assert_eq!(fleet.rider_position(rear), Some(front));
    assert_eq!(frame(&r, B, &mut Baseline::default())?.player.feet, front);
    Ok(())
}

#[test]
fn rejoining_a_seated_cart_in_a_two_high_tunnel_keeps_the_first_frame_on_track() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = dock(dir.path(), Mode::Survival)?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.world.set(0, 116, 0, Block::Rail);
    layer.world.set(0, 118, 0, Block::Stone);
    let fleet = &mut layer.life.fleet;
    let cart = fleet
        .launch(
            &mut layer.world,
            VehicleKind::Cart,
            [0, 116, 0],
            [1., 0., 0.],
        )
        .unwrap();
    let ticket = fleet
        .board_cart(&mut layer.world, cart, layer.life.time)
        .unwrap();
    let at = fleet.rider_position(ticket).unwrap();
    r.explorers.get_mut(&A).unwrap().mount = Some(Ride::Craft(ticket));
    r.online.get_mut(&A).unwrap().player.relocate(at);
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(dir.path(), "61", None)?;
    let (arrival, _) = r.join(A, "First".into(), 2)?;
    assert_eq!(arrival.player.feet, at);
    assert_eq!(r.explorers[&A].mount, Some(Ride::Craft(ticket)));
    Ok(())
}

#[test]
fn an_offline_passenger_rejoins_at_the_promoted_seat() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = dock(dir.path(), Mode::Survival)?;
    let (_, rear) = two_riders(&mut r);
    let front = r.online[&A].player.feet;
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(dir.path(), "61", None)?;
    r.join(A, "First".into(), 2)?;
    r.leave(&A);
    let (arrival, _) = r.join(B, "Second".into(), 2)?;
    assert_eq!(arrival.player.feet, front);
    assert_eq!(r.explorers[&B].mount, Some(Ride::Craft(rear)));
    Ok(())
}

#[test]
fn submersion_releases_both_players_in_the_sixtieth_frame() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = dock(dir.path(), Mode::Survival)?;
    let (driver, rear) = two_riders(&mut r);
    // Pin the hull below water. In an open column it would float back up.
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.world.set(0, 116, -10, Block::Water);
    layer.world.set(0, 117, -10, Block::Stone);
    for _ in 0..59 {
        r.step();
    }
    assert_eq!(r.explorers[&A].mount, Some(Ride::Craft(driver)));
    assert_eq!(r.explorers[&B].mount, Some(Ride::Craft(rear)));
    r.step();
    for (id, ticket) in [(A, driver), (B, rear)] {
        assert_eq!(
            r.layers[&Dimension::Overworld]
                .life
                .fleet
                .rider_position(ticket),
            None
        );
        let view = frame(&r, id, &mut Baseline::default())?;
        assert!(view.explorer.mount.is_none());
        assert!(view.explorer.vitals.health > 0);
        assert!(
            !view
                .player
                .obstructed_by_edit(&r.layers[&Dimension::Overworld].world)
        );
    }
    assert_ne!(r.online[&A].player.feet, r.online[&B].player.feet);
    Ok(())
}

#[test]
fn a_returning_rider_clears_a_submerged_seat_lost_while_offline() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = dock(dir.path(), Mode::Survival)?;
    two_riders(&mut r);
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.world.set(0, 116, -10, Block::Water);
    layer.world.set(0, 117, -10, Block::Stone);
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(dir.path(), "61", None)?;
    r.join(B, "Second".into(), 2)?;
    for _ in 0..7 {
        r.step();
    }
    let (arrival, _) = r.join(A, "First".into(), 2)?;
    assert!(r.explorers[&A].mount.is_none());
    let w = &r.layers[&Dimension::Overworld].world;
    assert!(!arrival.player.obstructed_by_edit(w));
    assert!(r.explorers[&B].mount.is_some());
    // A clean disconnect drops the ticket before saving the pose.
    r.leave(&B);
    let (back, _) = r.join(B, "Second".into(), 2)?;
    assert!(r.explorers[&B].mount.is_none());
    assert!(
        !back
            .player
            .obstructed_by_edit(&r.layers[&Dimension::Overworld].world)
    );
    Ok(())
}

#[test]
fn an_unmounted_arrival_does_not_share_the_promoted_drivers_seat() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = dock(dir.path(), Mode::Survival)?;
    let (_, rear) = two_riders(&mut r);
    let front = r.online[&A].player.feet;
    r.leave(&A);
    let (arrival, _) = r.join(A, "First".into(), 2)?;
    let view = frame(&r, B, &mut Baseline::default())?;
    assert_eq!(view.player.feet, front);
    assert_eq!(view.peers[0].feet, arrival.player.feet);
    assert_ne!(view.peers[0].feet, front);
    assert!(r.explorers[&A].mount.is_none());

    // A save made before the exit was corrected can still contain
    // the exact coordinates of the driver, without a ticket.
    r.leave(&A);
    r.offline.get_mut(&A).unwrap().relocate(front);
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.world.set(1, 115, -10, Block::Stone);
    let (arrival, _) = r.join(A, "First".into(), 2)?;
    assert_eq!(arrival.player.feet, [1.5, 116., -9.5]);
    assert_eq!(r.explorers[&B].mount, Some(Ride::Craft(rear)));
    assert_eq!(
        r.local_peers(&B, &mut Baseline::default())[0].feet,
        arrival.player.feet
    );
    Ok(())
}

#[test]
fn teleporting_to_a_driver_uses_adjacent_water_and_preserves_their_ticket() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = dock(dir.path(), Mode::Creative)?;
    let (driver, rear) = two_riders(&mut r);
    let front = r.online[&A].player.feet;
    r.teleport_to(B, A)?;
    let f = frame(&r, B, &mut Baseline::default())?;
    assert!(f.explorer.mount.is_none());
    assert!((f.player.feet[0] - front[0]).hypot(f.player.feet[2] - front[2]) >= 0.6);
    assert_eq!(f.peers[0].feet, front);
    let layer = &r.layers[&Dimension::Overworld];
    assert!(!f.player.obstructed_by_edit(&layer.world));
    assert_eq!(layer.life.fleet.rider_position(driver), Some(front));
    assert_eq!(layer.life.fleet.rider_position(rear), None);
    Ok(())
}

#[test]
fn a_blocked_cart_destination_does_not_discard_a_ride_or_queued_input() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = dock(dir.path(), Mode::Survival)?;
    let boat = launch(&mut r);
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    let fleet = &mut layer.life.fleet;
    let (driver, front) = fleet
        .board_boat(&mut layer.world, boat, layer.life.time)
        .unwrap();
    r.explorers.get_mut(&A).unwrap().mount = Some(Ride::Craft(driver));
    r.online.get_mut(&A).unwrap().player.relocate(front);
    for x in -1..=1 {
        for z in -1..=1 {
            for y in 115..=118 {
                layer.world.set(x, y, z, Block::Stone);
            }
        }
    }
    layer.world.set(0, 116, 0, Block::Rail);
    layer.world.set(0, 117, 0, Block::Air);
    let cart = fleet
        .launch(
            &mut layer.world,
            VehicleKind::Cart,
            [0, 116, 0],
            [1., 0., 0.],
        )
        .unwrap();
    let ticket = fleet
        .board_cart(&mut layer.world, cart, layer.life.time)
        .unwrap();
    let at = fleet.rider_position(ticket).unwrap();
    r.explorers.get_mut(&B).unwrap().mount = Some(Ride::Craft(ticket));
    r.online.get_mut(&B).unwrap().player.relocate(at);
    input(&mut r, A, Some(Command::Inventory), 0)?;
    assert!(r.teleport_to(A, B).is_err());
    assert_eq!(r.explorers[&A].mount, Some(Ride::Craft(driver)));
    assert_eq!(r.online[&A].player.feet, front);
    input(&mut r, B, Some(Command::Dismount), 0)?;
    r.step();
    assert_eq!(r.explorers[&A].station, Station::Pack);
    assert_eq!(r.explorers[&B].mount, Some(Ride::Craft(ticket)));

    // A returning visitor has no ticket to retain. The only safe floor
    // in this sealed tunnel is beneath the cart.
    let guest = [3; 32];
    r.join(guest, "Third".into(), 3)?;
    r.leave(&guest);
    r.offline.get_mut(&guest).unwrap().relocate(at);
    let (arrival, _) = r.join(guest, "Third".into(), 3)?;
    assert_eq!(arrival.player.feet, BANK);
    assert_eq!(r.online[&B].player.feet, at);

    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.world.set(1, 116, 0, Block::Air);
    layer.world.set(1, 117, 0, Block::Air);
    r.teleport_to(A, B)?;
    assert_eq!(r.online[&A].player.feet, [1.5, 116., 0.5]);
    assert!(r.explorers[&A].mount.is_none());
    assert_eq!(r.explorers[&B].mount, Some(Ride::Craft(ticket)));
    Ok(())
}

#[test]
fn a_dead_driver_does_not_take_a_visible_peer_slot_from_a_crowded_dock() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = dock(dir.path(), Mode::Survival)?;
    let (_, rear) = two_riders(&mut r);
    let front = r.online[&A].player.feet;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    let actor = r.explorers.get_mut(&A).unwrap();
    assert!(layer.life.hit_player(actor, front, 40, false));
    assert_eq!(actor.vitals.health, 0);
    r.sync_promotions(Dimension::Overworld);
    assert_eq!(r.explorers[&B].mount, Some(Ride::Craft(rear)));
    assert_eq!(r.online[&B].player.feet, front);

    for i in 0..crate::MAX_PEERS {
        let key = [i as u8 + 3; 32];
        r.join(key, format!("Guest{i}"), crate::MAX_PLAYERS)?;
        r.online.get_mut(&key).unwrap().player.relocate(BANK);
    }
    let f = frame(&r, B, &mut Baseline::default())?;
    assert_eq!(f.peers.len(), crate::MAX_PEERS);
    assert!(f.peers.iter().all(|peer| peer.name != "First"));
    assert_eq!(r.count(), crate::MAX_PEERS as u32 + 2);

    // As soon as the seat is empty, other death-screen behavior is unchanged.
    let guest = [3; 32];
    r.teleport_to(B, guest)?;
    r.leave(&guest);
    let f = frame(&r, B, &mut Baseline::default())?;
    assert_eq!(f.peers[0].name, "First");
    assert_eq!(f.peers[0].feet, front);
    Ok(())
}
