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
