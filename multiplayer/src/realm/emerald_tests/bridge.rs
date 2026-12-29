//! One browser player and one native player at the corner of a new column.
use super::*;

const SITE: [i32; 3] = [15, 119, -1];

fn bridge() -> World {
    let mut world = World::with_generator(79, Generator::EmeraldHighlands);
    for x in 13..=17 {
        for z in -3..=3 {
            for y in 116..=123 {
                let floor = y == 116 || (y == 119 && z >= 0);
                world.set(x, y, z, if floor { Block::Stone } else { Block::Air });
            }
        }
    }
    // Make air an explicit prior edit even on a tall, empty seed.
    let [x, y, z] = SITE;
    world.set(x, y, z, Block::Stone);
    world.set(x, y, z, Block::Air);
    world
}

async fn pair(host: &RunningHost, root: &Path) -> Result<(browser::Browser, Client)> {
    let (web, welcome) = join(host, PROTOCOL).await?;
    welcome.into_arrival()?;
    let (native, _) =
        Client::connect(Target::direct(host.address, String::new()), "Guest", root).await?;
    Ok((web, native))
}

fn place(dx: f32) -> Input {
    // Aim at the exposed north face of the last support. Both players can
    // see it over the edge while standing on the final 0.09 of a block.
    Input {
        yaw: dx.atan2(-0.20),
        pitch: -2.12_f32.atan2(dx.hypot(0.20)),
        edit: Some(Edit::Place(SITE)),
        command: Some(Command::Use),
        ..Default::default()
    }
}

#[test]
fn the_placement_receipt_and_the_final_terrain_can_disagree() -> Result<()> {
    // Simulate both users before collecting the builder's first view.
    // A guest can remove the block later in the same tick. A slow
    // recipient can also miss a whole Survival mining operation.
    let builder = session::OWNER;
    let miner = [2; 32];
    let dim = Dimension::Overworld;
    for (mode, remove) in [
        (Mode::Creative, true),
        (Mode::Survival, true),
        (Mode::Survival, false),
    ] {
        let mut sim = Simulation::new(79, Generator::EmeraldHighlands, mode)?;
        let mut world = bridge();
        world.set(13, 119, -1, Block::Stone);
        sim.layers.insert(dim, Layer::new(world, Life::default()));
        let (_, mut baseline) = sim.join(builder, "Builder".into(), 2)?;
        sim.join(miner, "Miner".into(), 2)?;
        for (id, feet) in [(builder, [15.5, 120., -0.2]), (miner, [13.5, 120., -0.8])] {
            sim.online.get_mut(&id).unwrap().player.relocate(feet);
            let actor = sim.explorers.get_mut(&id).unwrap();
            actor.reset_fall();
            actor.pack.items.belt[0] = (id == builder).then_some(Stack::one(3));
            sim.input(&id, Input::default())?;
        }
        sim.step();
        let base = sim.frame(&builder, &mut baseline)?;
        let empty = Block::Air.state_id();
        assert_eq!(patch(&base, SITE), Some(empty));
        let strike = Input {
            yaw: std::f32::consts::FRAC_PI_2,
            pitch: -2.12_f32.atan2(2.),
            edit: Some(Edit::Mine(SITE)),
            ..Default::default()
        };
        sim.input(&builder, place(0.))?;
        if mode == Mode::Creative {
            sim.input(&miner, strike)?;
        }
        let tick = sim.advance_with_stream(Some(dim));
        let placed = tick.effects.owner_placement.unwrap();
        assert_eq!(
            (placed.cell, placed.sequence, placed.state),
            (SITE, 2, Block::Dirt.state_id())
        );
        if mode == Mode::Creative {
            let mined = sim.online[&miner].mined.unwrap();
            assert_eq!((mined.cell, mined.tick), (SITE, placed.tick));
        } else if remove {
            for _ in 0..30 {
                sim.input(&miner, strike)?;
                sim.step();
                if sim.online[&miner].mined.is_some() {
                    break;
                }
            }
            assert!(sim.online[&miner].mined.unwrap().tick > placed.tick);
        }
        let expected = if remove { Block::Air } else { Block::Dirt };
        assert_eq!(sim.layers[&dim].world.loaded_cell(SITE), Some(expected));
        let view = sim.frame(&builder, &mut baseline)?;
        assert_eq!(view.placed(), Some(placed));
        assert_eq!(patch(&view, SITE).unwrap_or(empty), expected.state_id());
        assert_eq!(
            view.explorer.pack.items.belt[0],
            (mode == Mode::Creative).then_some(Stack::one(3))
        );
    }
    Ok(())
}

#[tokio::test]
async fn last_block_support_and_ownership_survive_a_contest_and_rejoin() -> Result<()> {
    for native_first in [false, true] {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let host = start(root, Some(bridge()), Mode::Survival).await?;
        let (mut web, mut native) = pair(&host, root).await?;
        let browser_id = SigningKey::from_bytes(&[61; 32]).verifying_key().to_bytes();
        let one = Some(Stack::one(3));
        host.with_realm(|realm| {
            for (&id, player) in &mut realm.online {
                player.relocate([if id == browser_id { 15.5 } else { 14.5 }, 120., -0.2]);
                let actor = realm.explorers.get_mut(&id).unwrap();
                actor.reset_fall();
                actor.pack.items.belt[0] = one;
            }
        })
        .await;
        let idle = Input::default();
        let browser_base = reply(&mut web, idle).await?;
        let native_base = native.exchange(idle).await?;
        for view in [&browser_base, &native_base] {
            assert_eq!(view.peers.len(), 1);
            assert_ne!(view.peers[0].session, 0);
            assert_eq!(view.peers[0].name, "Guest");
            assert_eq!(view.peers[0].held, one);
            assert_eq!(patch(view, SITE), Some(Block::Air.state_id()));
        }
        // Deliberately order the two sends. This mirrors opposite arrivals
        // on a high-latency path without relying on scheduler races.
        let (builder, guest) = if native_first {
            let winner = native.exchange(place(1.)).await?;
            (reply(&mut web, place(0.)).await?, winner)
        } else {
            let winner = reply(&mut web, place(0.)).await?;
            (winner, native.exchange(place(1.)).await?)
        };
        for (view, won) in [(&builder, !native_first), (&guest, native_first)] {
            assert_eq!(patch(view, SITE), Some(Block::Dirt.state_id()));
            assert_eq!(
                view.explorer.pack.items.belt[0],
                if won { None } else { one }
            );
            assert_eq!(view.resolved.through, 2);
            assert!((1..=view.tick).contains(&view.resolved.sampled_at));
            assert_eq!(view.placed().map(|p| p.cell), won.then_some(SITE));
        }
        let step = reply(
            &mut web,
            Input {
                movement: [0, 1],
                sprint: true,
                ..idle
            },
        )
        .await?;
        assert!(step.player.feet[2] < -0.40);
        assert!(step.player.grounded());
        assert_eq!(step.player.feet[1], 120.);
        // A second stale click has no patch. Never retarget it to the new face.
        let retry = reply(&mut web, place(0.)).await?;
        assert!(patch(&retry, SITE).is_none());
        assert_eq!(retry.resolved.through, 4);
        assert_eq!(
            retry.placed(),
            None,
            "the old receipt cannot confirm a new click"
        );
        assert_eq!(
            retry.explorer.pack.items.belt[0],
            native_first.then_some(Stack::one(3))
        );
        let observer = native.exchange(idle).await?;
        assert_eq!(observer.peers[0].session, native_base.peers[0].session);
        assert_eq!(observer.peers[0].feet, retry.player.feet);
        assert_eq!(observer.peers[0].held, retry.explorer.pack.items.belt[0]);
        // A previously sampled press arrives after a short same-world warp.
        // Even at the identical feet, it belongs to the old scene.
        host.with_realm(|realm| {
            let player = realm.online.get_mut(&browser_id).unwrap();
            player.relocate(player.player.feet);
        })
        .await;
        let stale = reply(
            &mut web,
            Input {
                epoch: Some(retry.resolved.epoch),
                command: Some(Command::Inventory),
                movement: [0, 1],
                ..idle
            },
        )
        .await?;
        assert!(stale.resolved.epoch > retry.resolved.epoch);
        assert_eq!(stale.resolved.through, 5);
        assert_eq!(stale.player.feet, retry.player.feet);
        assert!(matches!(stale.explorer.station, Station::Closed));
        assert!(stale.placement.is_none());
        let fresh = reply(
            &mut web,
            Input {
                epoch: Some(stale.resolved.epoch),
                command: Some(Command::Inventory),
                ..idle
            },
        )
        .await?;
        assert!(matches!(fresh.explorer.station, Station::Pack));
        drop((native, web));
        host.shutdown().await?;
        let host = start(root, None, Mode::Survival).await?;
        let (mut web, mut native) = pair(&host, root).await?;
        let builder = reply(&mut web, idle).await?;
        let guest = native.exchange(idle).await?;
        assert_ne!(guest.peers[0].session, native_base.peers[0].session);
        assert_ne!(builder.peers[0].session, browser_base.peers[0].session);
        for (view, won) in [(&builder, !native_first), (&guest, native_first)] {
            assert_eq!(patch(view, SITE), Some(Block::Dirt.state_id()));
            assert_eq!(
                view.explorer.pack.items.belt[0],
                if won { None } else { one }
            );
            assert_eq!(view.peers[0].held, if won { one } else { None });
            assert_eq!(view.placement, None);
        }
        drop((native, web));
        host.shutdown().await?;
    }
    Ok(())
}
