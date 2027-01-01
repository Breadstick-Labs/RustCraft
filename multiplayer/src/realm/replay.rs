//! Host trace from d15dd80, updated from tick 5 for the 4.317 blocks/s walk speed.
use super::*;
use rustcraft_survival::{Stack, life::Body};
use rustcraft_voxel::Block;
use sha2::{Digest, Sha256};

#[test]
fn seeded_host_trace() -> Result<()> {
    let dir = tempfile::tempdir()?;
    replay(rest_tests::setup(dir.path())?, false)?;
    replay(
        rest_tests::prepare(Simulation::new(
            rustcraft_voxel::seed_from_text("BedTest"),
            rustcraft_voxel::Generator::CURRENT,
            Default::default(),
        )?)?,
        true,
    )
}

fn replay<S>(mut r: Simulation<S>, portable: bool) -> Result<()> {
    let [a, b] = [[1; 32], [2; 32]];
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    for z in [-2, -3] {
        layer.world.set(0, 116, z, Block::Air);
    }
    layer.life.drop_stack([0.5, 116.2, 0.5], Stack::one(45));
    for id in [a, b] {
        r.explorers.get_mut(&id).unwrap().pack.items.belt[0] = Some(Stack::one(355));
    }
    let mut trace = String::new();
    let mut elapsed = std::time::Duration::ZERO;
    for tick in 1..=16 {
        if tick == 14 {
            let w = &mut r.layers.get_mut(&Dimension::Overworld).unwrap().world;
            w.set(0, 119, 0, Block::EndPortal);
            w.set(0, 118, 0, Block::Stone);
            r.online
                .get_mut(&a)
                .unwrap()
                .player
                .relocate([0.5, 119., 0.5]);
        }
        // Queue in reverse order. The lower key wins a contested placement.
        for id in [b, a] {
            r.input(
                &id,
                Input {
                    pitch: if tick == 1 { -0.78 } else { -0.55 },
                    command: (tick <= 2).then_some(Command::Use),
                    movement: if (5..9).contains(&tick) {
                        [0, -1]
                    } else {
                        [0, 0]
                    },
                    ..Default::default()
                },
            )?;
        }
        let start = std::time::Instant::now();
        if portable {
            let report = r.advance();
            assert_eq!(report.tick, tick);
            assert_eq!(report.players.len(), 2);
            for view in &report.players {
                assert_eq!(view.dimension, r.explorers[&view.id].journey.dimension);
                assert_eq!(view.player.feet, r.online[&view.id].player.feet);
            }
            if tick == 1 {
                assert_eq!(report.actions[0].id, a);
                assert!(report.actions[0].changed.is_some());
                assert_eq!(report.actions[0].dimension, Dimension::Overworld);
                assert!(
                    report
                        .changes
                        .iter()
                        .any(|c| c.dimension == Dimension::Overworld
                            && c.chunk == ChunkPos::at(0, -2))
                );
            }
        } else {
            r.step();
        }
        elapsed += start.elapsed();
        let mut digest = Sha256::new();
        for id in [a, b] {
            let f = r.frame(&id, &mut Baseline::default())?;
            // Normalize the public drop into the original trace layout. Its
            // lifetime still advances on the host and is now private.
            let residents = &r.layers[&f.explorer.journey.dimension].life.entities;
            let drops: Vec<_> = f
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::Drop(_)))
                .map(|drop| {
                    let resident = residents.iter().find(|e| e.id == drop.id).unwrap();
                    let age = serde_json::to_value(resident).unwrap()["age"]
                        .as_u64()
                        .unwrap() as u32;
                    (
                        drop.kit,
                        0_u8,
                        drop.id,
                        drop.at,
                        drop.body,
                        drop.health,
                        age,
                    )
                })
                .collect();
            digest.update(postcard::to_allocvec(&(
                f.tick,
                f.player.feet.map(|x| (x * 1000.).round() as i32),
                &f.explorer.pack,
                f.explorer.journey.dimension,
                f.interaction.resting(),
                f.explorer.bed,
                f.clock,
                f.simulation_clock,
                drops,
            ))?);
        }
        for (dim, l) in &r.layers {
            digest.update(postcard::to_allocvec(&(dim, l.life.time))?);
            let mut columns = l.world.edited_positions().collect::<Vec<_>>();
            columns.sort();
            for pos in columns {
                // The original trace used absolute Y for these edits. Normalize
                // the stored row so the same trace still checks gameplay.
                let origin = l.world.min_y() * 256;
                digest.update(postcard::to_allocvec(&(
                    pos.x,
                    pos.z,
                    l.world
                        .column_edits(pos)
                        .map(|(i, b)| ((i as i32 + origin) as u32, b.state_id()))
                        .collect::<Vec<_>>(),
                ))?);
            }
        }
        trace.push_str(&format!("{tick:02} {}\n", hex::encode(digest.finalize())));
        if tick == 1 {
            assert_eq!(r.explorers[&a].pack.items.belt[0], None);
        }
        if tick == 2 {
            assert!(r.explorers[&a].interaction.resting());
        }
    }
    assert_eq!(r.explorers[&a].journey.dimension, Dimension::End);
    eprintln!("16 host steps {elapsed:?}");
    assert_eq!(trace, include_str!("host-trace.txt"));
    Ok(())
}
