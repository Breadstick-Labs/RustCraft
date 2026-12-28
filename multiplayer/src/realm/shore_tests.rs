//! Shoreline use through actual input queues, player rays and host frames.
use super::*;
use rustcraft_survival::{Stack, life::Body, progress::Mode};
use rustcraft_voxel::{Block, vehicles::VehicleKind};

mod transitions;

const A: Id = [1; 32];
const B: Id = [2; 32];
const BANK: [f32; 3] = [0.5, 116., 0.5];
const PAD: [i32; 3] = [0, 116, -5];

fn join(r: &mut Realm) -> Result<()> {
    r.join(A, "First".into(), 2)?;
    r.join(B, "Second".into(), 2)?;
    Ok(())
}

fn dock(dir: &std::path::Path, mode: Mode) -> Result<Realm> {
    let mut r = Realm::open(dir, "61", None)?;
    r.mode = mode;
    join(&mut r)?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for z in -22..=2 {
        for x in -3..=3 {
            layer.world.set(x, 114, z, Block::Stone);
            layer.world.set(
                x,
                115,
                z,
                if z < 0 && z > -22 && x.abs() < 3 {
                    Block::Water
                } else {
                    Block::Stone
                },
            );
            for y in 116..=121 {
                layer.world.set(x, y, z, Block::Air);
            }
        }
    }
    layer.life.change(&mut layer.world, PAD, Block::LilyPad);
    for id in [A, B] {
        r.online.get_mut(&id).unwrap().player.relocate(BANK);
        r.explorers.get_mut(&id).unwrap().pack.items.belt[0] = Some(Stack::one(333));
    }
    Ok(r)
}

fn input(r: &mut Realm, id: Id, command: Option<Command>, forward: i8) -> Result<()> {
    let input = Input {
        command,
        pitch: -1.72f32.atan2(2.),
        movement: [0, forward],
        ..Default::default()
    };
    r.input(&id, postcard::from_bytes(&postcard::to_allocvec(&input)?)?)
}

fn frame(r: &Realm, id: Id, baseline: &mut Baseline) -> Result<Frame> {
    let f = r.frame(&id, baseline)?;
    Ok(postcard::from_bytes(&postcard::to_allocvec(&f)?)?)
}

fn boats(f: &Frame) -> Vec<[f32; 3]> {
    f.entities
        .iter()
        .filter_map(|e| matches!(e.body, Body::Vehicle(VehicleKind::Boat, _)).then_some(e.at))
        .collect()
}

#[test]
fn a_busy_dock_has_one_boat_two_seats_and_one_displaced_pad() -> Result<()> {
    for mode in [Mode::Survival, Mode::Creative] {
        let dir = tempfile::tempdir()?;
        let mut r = dock(dir.path(), mode)?;
        for id in [B, A] {
            input(&mut r, id, Some(Command::Use), 0)?;
            input(&mut r, id, Some(Command::RepeatUse), 0)?;
        }
        for _ in 0..12 {
            r.step();
        }
        let a = frame(&r, A, &mut Baseline::default())?;
        let b = frame(&r, B, &mut Baseline::default())?;
        assert_eq!(boats(&a).len(), 1);
        assert_eq!(boats(&a), boats(&b));
        assert!((b.player.feet[2] + 1.72).abs() < 0.001);
        assert_eq!(a.peers[0].feet, b.player.feet);
        assert!(a.explorer.mount.is_none());
        assert!(b.explorer.mount.is_some());
        assert_eq!(
            a.explorer.pack.items.belt[0],
            (mode == Mode::Creative).then_some(Stack::one(333))
        );
        assert_eq!(b.explorer.pack.items.belt[0], Some(Stack::one(333)));

        input(&mut r, A, Some(Command::Use), 0)?;
        r.step();
        let a_ticket = r.explorers[&A].mount.unwrap();
        let b_ticket = r.explorers[&B].mount.unwrap();
        assert_ne!(a_ticket, b_ticket);
        assert_ne!(r.online[&A].player.feet, r.online[&B].player.feet);
        r.checkpoint().write()?;
        drop(r);
        let mut r = Realm::open(dir.path(), "61", None)?;
        join(&mut r)?;
        r.step();
        assert_eq!(r.explorers[&B].mount, Some(b_ticket));
        assert_eq!(r.explorers[&A].mount, Some(a_ticket));
        // The remaining passenger takes over without a second boarding press.
        r.leave(&B);
        r.step();
        assert_eq!(r.explorers[&A].mount, Some(a_ticket));
        r.join(B, "Second".into(), 2)?;
        assert!(r.explorers[&B].mount.is_none());
        r.online.get_mut(&B).unwrap().player.relocate(BANK);

        let mut sent = Baseline::default();
        let initial = frame(&r, B, &mut sent)?;
        assert!(!initial.patches.is_empty());
        for _ in 0..26 {
            input(&mut r, A, None, 1)?;
            r.step();
        }
        let rider = frame(&r, A, &mut Baseline::default())?;
        let watcher = frame(&r, B, &mut sent)?;
        assert_eq!(watcher.peers[0].feet, rider.player.feet);
        assert!(rider.player.feet[2] < -6.);
        assert_eq!(boats(&rider), boats(&watcher));
        assert_eq!(boats(&rider).len(), 1);
        assert!(watcher.patches.iter().any(|p| p.x == 0 && p.z == -1));
        assert_eq!(
            r.layers
                .get_mut(&Dimension::Overworld)
                .unwrap()
                .world
                .get(PAD[0], PAD[1], PAD[2]),
            Block::Air
        );
        let carried = |f: &Frame| {
            let bag = &f.explorer.pack.items;
            bag.belt
                .iter()
                .chain(&bag.bag)
                .flatten()
                .filter(|s| s.id == 111)
                .map(|s| s.count)
                .sum::<u8>()
        };
        let on_water = watcher
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) if s.id == 111 => Some(s.count),
                _ => None,
            })
            .sum::<u8>();
        assert_eq!(carried(&rider) + carried(&watcher) + on_water, 1);
        assert_eq!(
            rider.explorer.pack.items.belt[0],
            a.explorer.pack.items.belt[0]
        );
        assert_eq!(
            watcher.explorer.pack.items.belt[0],
            b.explorer.pack.items.belt[0]
        );
    }
    Ok(())
}

#[test]
fn rowing_across_a_chunk_seam_then_turning_and_stepping_ashore_keeps_one_boat() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = dock(dir.path(), Mode::Survival)?;
    r.online
        .get_mut(&B)
        .unwrap()
        .player
        .relocate([3.5, 116., -16.5]);
    input(&mut r, A, Some(Command::Use), 0)?;
    r.step();
    assert!(r.explorers[&A].pack.items.belt[0].is_none());
    input(&mut r, A, Some(Command::Use), 0)?;
    r.step();
    let ticket = r.explorers[&A].mount.unwrap();
    let mut rider = Baseline::default();
    let mut watcher = Baseline::default();
    let start = boats(&frame(&r, A, &mut rider)?)[0];
    assert!(start[2] > -16.);
    let mut previous = start;
    let mut before_turn = None;
    let heading = |frame: &Frame| {
        frame
            .entities
            .iter()
            .find_map(|e| match e.body {
                Body::Vehicle(VehicleKind::Boat, yaw) => Some(yaw),
                _ => None,
            })
            .unwrap()
    };
    for tick in 1..=85 {
        let movement = match tick {
            1..=65 => [0, 1],
            66..=75 => [0, 0],
            _ => [1, 0],
        };
        r.input(
            &A,
            Input {
                movement,
                ..Default::default()
            },
        )?;
        r.step();
        let a = frame(&r, A, &mut rider)?;
        let b = frame(&r, B, &mut watcher)?;
        assert_eq!(a.explorer.mount, Some(ticket));
        assert_eq!(a.player.feet, b.peers[0].feet);
        let craft = boats(&a);
        assert_eq!(craft.len(), 1);
        assert_eq!(craft, boats(&b));
        assert_eq!(heading(&a), heading(&b));
        let at = craft[0];
        let surface = r
            .layers
            .get_mut(&Dimension::Overworld)
            .unwrap()
            .world
            .water_surface(at);
        assert!((at[1] + 0.04 - surface).abs() < 0.001);
        assert!(
            (at[1] - previous[1]).abs() < 0.01,
            "tick={tick} {previous:?} -> {at:?}"
        );
        assert!(a.player.feet[1] > surface);
        if tick == 75 {
            assert_eq!(at, previous);
            assert!(at[2] < -20.);
            before_turn = Some(heading(&a));
        }
        if tick == 85 {
            assert!((heading(&a) - before_turn.unwrap()).cos() < 0.98);
        }
        previous = at;
    }
    input(&mut r, A, Some(Command::Dismount), 0)?;
    r.step();
    let ashore = frame(&r, A, &mut rider)?;
    assert!(ashore.explorer.mount.is_none());
    assert_eq!(ashore.player.feet[1..], [116., -21.5]);
    let moored = boats(&ashore);
    assert_eq!(moored.len(), 1);
    assert_eq!(moored, boats(&frame(&r, B, &mut watcher)?));
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(dir.path(), "ignored", None)?;
    join(&mut r)?;
    for id in [A, B] {
        let view = frame(&r, id, &mut Baseline::default())?;
        assert_eq!(boats(&view), moored);
        assert!(view.explorer.mount.is_none());
    }
    Ok(())
}

#[test]
fn a_swimmer_at_the_surface_prevents_a_launch_and_a_pad() -> Result<()> {
    for id in [111, 333] {
        let dir = tempfile::tempdir()?;
        let mut r = dock(dir.path(), Mode::Survival)?;
        r.online
            .get_mut(&B)
            .unwrap()
            .player
            .relocate([0.5, 116.02, -1.5]);
        r.explorers.get_mut(&A).unwrap().pack.items.belt[0] = Some(Stack::one(id));
        input(&mut r, A, Some(Command::Use), 0)?;
        r.step();
        let first = frame(&r, A, &mut Baseline::default())?;
        assert_eq!(first.explorer.pack.items.belt[0], Some(Stack::one(id)));
        assert!(boats(&first).is_empty());
        r.online
            .get_mut(&B)
            .unwrap()
            .player
            .relocate([1.5, 116., 0.5]);
        input(&mut r, A, Some(Command::Use), 0)?;
        r.step();
        let next = frame(&r, A, &mut Baseline::default())?;
        assert!(next.explorer.pack.items.belt[0].is_none());
        assert_eq!(boats(&next).len(), usize::from(id == 333));
    }
    Ok(())
}

#[test]
fn removing_an_occupied_boat_releases_the_other_player_in_the_same_frame() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = dock(dir.path(), Mode::Survival)?;
    r.layers
        .get_mut(&Dimension::Overworld)
        .unwrap()
        .life
        .rules
        .pvp = false;
    for _ in 0..2 {
        input(&mut r, A, Some(Command::Use), 0)?;
        r.step();
    }
    assert!(r.explorers[&A].mount.is_some());
    // A seated head clears this bridge. A standing player would clip it.
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.world.set(0, 118, -2, Block::Stone);
    assert!(r.online[&A].player.obstructed_by_edit(&layer.world));
    r.explorers.get_mut(&B).unwrap().pack.items.belt[0] = None;
    input(&mut r, B, Some(Command::Attack), 0)?;
    r.step();
    for id in [A, B] {
        let f = frame(&r, id, &mut Baseline::default())?;
        assert!(f.explorer.mount.is_none());
        assert!(boats(&f).is_empty());
        assert!(
            !f.player
                .obstructed_by_edit(&r.layers[&Dimension::Overworld].world)
        );
        assert_eq!(
            f.entities
                .iter()
                .filter(|e| matches!(e.body,Body::Drop(s) if s == Stack::one(333)))
                .count(),
            1
        );
    }
    Ok(())
}

#[test]
fn strokes_block_melee_before_the_fleet_step_but_coasting_permits_it() -> Result<()> {
    for forward in [1, -1] {
        let dir = tempfile::tempdir()?;
        let mut r = dock(dir.path(), Mode::Survival)?;
        r.layers
            .get_mut(&Dimension::Overworld)
            .unwrap()
            .life
            .rules
            .pvp = true;
        for _ in 0..2 {
            input(&mut r, A, Some(Command::Use), 0)?;
            r.step();
        }
        assert!(r.explorers[&A].mount.is_some());
        let [x, y, z] = r.online[&A].player.feet;
        r.online
            .get_mut(&B)
            .unwrap()
            .player
            .relocate([x, y, z - 2.]);
        let health = r.explorers[&B].vitals.health;
        for movement in [[0, forward], [0, 0]] {
            r.input(
                &A,
                Input {
                    command: Some(Command::Attack),
                    movement,
                    ..Default::default()
                },
            )?;
            r.step();
            assert_eq!(r.explorers[&B].vitals.health < health, movement == [0, 0]);
            assert!(r.explorers[&A].mount.is_some());
        }
    }
    Ok(())
}
