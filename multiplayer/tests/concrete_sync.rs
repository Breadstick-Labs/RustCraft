//! Observe each color in flight and at rest through a real second QUIC connection.
use anyhow::Result;
use rustcraft_net::{
    Edit, Frame, Input,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_survival::{
    Stack, creative,
    life::{Body, Command},
    progress::Mode,
};
use rustcraft_voxel::{Block, ChunkPos, World, player::Player};

fn apply(world: &mut World, frame: Frame) {
    for patch in frame.patches {
        let edits: Vec<_> = patch
            .cells
            .into_iter()
            .map(|(idx, id)| (idx, Block::from_state_id(id).unwrap()))
            .collect();
        assert!(world.apply_edits(
            ChunkPos {
                x: patch.x,
                z: patch.z
            },
            &edits
        ));
    }
}

fn face(player: &Player, [x, y, z]: [i32; 3], height: f32) -> Input {
    let aim = glam::Vec3::new(x as f32 + 0.5, y as f32 + height, z as f32 + 0.5) - player.eye();
    Input {
        yaw: aim.x.atan2(-aim.z),
        pitch: aim.y.atan2(aim.x.hypot(aim.z)),
        ..Default::default()
    }
}

fn room(folder: &std::path::Path, water: bool) -> Result<(Config, i32)> {
    let seed = 64;
    let y = rustcraft_voxel::spawn(seed)[1];
    let mut world = World::new(seed);
    for x in -7..=7 {
        for z in -7..=7 {
            world.set(x, y - 1, z, Block::Grass);
            for h in y..=y + 5 {
                world.set(x, h, z, Block::Air);
            }
        }
    }
    // Backstops leave one clear shaft above turf and one above water.
    world.set(0, y + 3, -3, Block::Stone);
    world.set(3, y + 3, 0, Block::Stone);
    if water {
        world.set(2, y, 0, Block::Water);
    }
    let path = folder.join("room.rcvox");
    world.save(&path)?;
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        name: "Kiln".into(),
        seed: seed.to_string(),
        folder: folder.join("host"),
        import: Some(path),
        capacity: 2,
        code: String::new(),
        lan: false,
    };
    Ok((config, y))
}

async fn select(client: &mut Client, id: u16, meta: u16) -> Result<Stack> {
    let i = creative::PALETTE
        .iter()
        .position(|&key| key == (id, meta))
        .unwrap();
    for command in [
        Command::Inventory,
        Command::CreativeSlot(i as u16),
        Command::Close,
    ] {
        client
            .exchange(Input {
                command: Some(command),
                ..Default::default()
            })
            .await?;
    }
    Ok(creative::stack(i).unwrap())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pigments_survive_host_flight_placement_water_and_restart() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let (config, y) = room(folder.path(), true)?;
    let host = RunningHost::start_with_rules(config.clone(), Mode::Creative, true).await?;
    let target = || Target::direct(host.address, String::new());
    let owner = folder.path().join("owner");
    let (mut builder, arrival) = Client::connect(target(), "Builder", &owner).await?;
    let (mut peer, observer) =
        Client::connect(target(), "Observer", &folder.path().join("observer")).await?;
    let mut local = World::with_generator(arrival.seed, arrival.generator);
    apply(&mut local, peer.exchange(Input::default()).await?);
    let mut last = None;
    for (x, z, meta, id) in (0..16)
        .flat_map(|m| [(0, -2, m, 252), (0, -2, m, 251)])
        .chain([(2, 0, 11, 252)])
    {
        let landing = [x, y, z];
        let falling = id == 252;
        let launched = if falling { [x, y + 3, z] } else { landing };
        let aim = if falling {
            face(&arrival.player, [x * 3 / 2, y + 3, z * 3 / 2], 0.5)
        } else {
            face(&arrival.player, landing, 0.)
        };
        let chosen = select(&mut builder, id, meta).await?;
        let placed = builder
            .exchange(Input {
                edit: Some(Edit::Place(launched)),
                ..aim
            })
            .await?;
        assert_eq!(placed.explorer.pack.items.belt[0], Some(chosen));
        let initial = Block::from_item(id, meta.into()).unwrap();
        assert_eq!(placed.placement.map(|(_, id)| id), Some(initial.state_id()));
        let result = if x == 2 {
            initial.hardened().unwrap()
        } else {
            initial
        };
        let mut seen = false;
        for _ in 0..40 {
            let view = peer.exchange(Input::default()).await?;
            assert_eq!(view.peers[0].held, Some(chosen));
            for e in &view.entities {
                if matches!(e.body, Body::FallingBlock { id: 252, .. }) {
                    assert_eq!(u16::from(e.fleece), meta);
                    seen = true;
                }
            }
            apply(&mut local, view);
            if local.get(x, y, z) == result {
                break;
            }
        }
        assert_eq!(seen, falling);
        assert_eq!(local.get(x, y, z), result);
        let view = peer
            .exchange(Input {
                command: Some(Command::PickBlock),
                ..face(&observer.player, landing, 0.5)
            })
            .await?;
        assert_eq!(
            view.explorer.pack.items.belt[0],
            rustcraft_survival::placement::pick(result)
        );
        apply(&mut local, view);
        last = Some(chosen);
        if (meta == 15 && id == 251) || x == 2 {
            continue;
        }
        builder
            .exchange(Input {
                edit: Some(Edit::Mine(landing)),
                ..face(&arrival.player, landing, 0.5)
            })
            .await?;
        apply(&mut local, peer.exchange(Input::default()).await?);
        assert_eq!(local.get(x, y, z), Block::Air);
    }
    drop((builder, peer));
    host.shutdown().await?;
    let host = RunningHost::start(config).await?;
    let (mut builder, welcome) = Client::connect(
        Target::direct(host.address, String::new()),
        "Builder",
        &owner,
    )
    .await?;
    let mut restored = World::with_generator(welcome.seed, welcome.generator);
    let view = builder.exchange(Input::default()).await?;
    assert_eq!(view.explorer.pack.items.belt[0], last);
    apply(&mut restored, view);
    assert_eq!(restored.get(0, y, -2), Block::BlackConcrete);
    assert_eq!(restored.get(2, y, 0), Block::BlueConcrete);
    drop(builder);
    host.shutdown().await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn waterlogged_panes_sync_both_materials_and_keep_the_source_across_a_restart() -> Result<()>
{
    let folder = tempfile::tempdir()?;
    let (config, y) = room(folder.path(), true)?;
    let path = config.import.as_ref().unwrap();
    let mut chamber = World::load(path)?;
    // Collect the flow in a shallow trench so the player can see the
    // source and keep standing on dry ground throughout the edits.
    for x in 1..=2 {
        for z in [-1, 1] {
            chamber.set(x, y, z, Block::Stone);
        }
    }
    chamber.set(3, y, 0, Block::Stone);
    chamber.set(1, y - 1, 0, Block::Air);
    chamber.set(1, y - 2, 0, Block::Stone);
    chamber.save(path)?;
    let host = RunningHost::start_with_rules(config.clone(), Mode::Creative, true).await?;
    let target = || Target::direct(host.address, String::new());
    let owner = folder.path().join("glazier");
    let (mut builder, arrival) = Client::connect(target(), "Glazier", &owner).await?;
    let (mut peer, observer) =
        Client::connect(target(), "Peer", &folder.path().join("peer")).await?;
    let mut local = World::with_generator(arrival.seed, arrival.generator);
    apply(&mut local, peer.exchange(Input::default()).await?);
    let p = [2, y, 0];
    for meta in 0..16 {
        let dry = Block::from_item(160, u64::from(meta)).unwrap();
        let wet = dry.with_pane_water(true);
        let stack = select(&mut builder, 160, meta).await?;
        let view = builder
            .exchange(Input {
                edit: Some(Edit::Place(p)),
                ..face(&arrival.player, p, 0.)
            })
            .await?;
        assert_eq!(view.placement.map(|(_, sid)| sid), Some(wet.state_id()));
        let view = peer
            .exchange(Input {
                command: Some(Command::PickBlock),
                ..face(&observer.player, p, 0.5)
            })
            .await?;
        assert_eq!(view.peers[0].held, Some(stack));
        assert_eq!(
            view.explorer.pack.items.belt[0],
            rustcraft_survival::placement::pick(dry)
        );
        apply(&mut local, view);
        assert_eq!(local.get(2, y, 0), wet);
        if meta == 15 {
            for (bucket, expected) in [(325, dry), (326, wet)] {
                select(&mut builder, bucket, 0).await?;
                builder
                    .exchange(Input {
                        command: Some(Command::Use),
                        ..face(&arrival.player, p, 0.85)
                    })
                    .await?;
                apply(&mut local, peer.exchange(Input::default()).await?);
                assert_eq!(local.get(2, y, 0), expected, "bucket {bucket}");
            }
        } else {
            builder
                .exchange(Input {
                    edit: Some(Edit::Mine(p)),
                    ..face(&arrival.player, p, 0.5)
                })
                .await?;
            apply(&mut local, peer.exchange(Input::default()).await?);
            assert_eq!(local.get(2, y, 0), Block::Water);
        }
    }
    drop((builder, peer));
    host.shutdown().await?;
    let host = RunningHost::start(config).await?;
    let (mut builder, welcome) = Client::connect(
        Target::direct(host.address, String::new()),
        "Glazier",
        &owner,
    )
    .await?;
    let mut restored = World::with_generator(welcome.seed, welcome.generator);
    apply(&mut restored, builder.exchange(Input::default()).await?);
    assert_eq!(
        restored.get(2, y, 0),
        Block::BlackStainedGlassPaneWaterlogged
    );
    drop(builder);
    host.shutdown().await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn decorative_stacks_arrive_with_color_orientation_and_remote_pick_intact() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let (config, y) = room(folder.path(), false)?;
    let host = RunningHost::start_with_rules(config.clone(), Mode::Creative, true).await?;
    let target = || Target::direct(host.address, String::new());
    let owner = folder.path().join("potter");
    let (mut builder, arrival) = Client::connect(target(), "Potter", &owner).await?;
    let (mut peer, observer) =
        Client::connect(target(), "Visitor", &folder.path().join("visitor")).await?;
    let mut local = World::with_generator(arrival.seed, arrival.generator);
    apply(&mut local, peer.exchange(Input::default()).await?);
    let mut saved = Vec::new();
    let mut held = None;
    for (id, colors) in [
        (172, 1),
        (159, 16),
        (253, 16),
        (160, 16),
        (235, 16),
        (171, 16),
    ] {
        for meta in 0..colors {
            let chosen = select(&mut builder, id, meta).await?;
            held = Some(chosen);
            let turns = if id == 235 { 4 } else { 1 };
            for (turn, [x, z]) in [[0, 2], [-2, 0], [0, -2], [2, 0]]
                .into_iter()
                .take(turns)
                .enumerate()
            {
                // Keep one pane and one cube for the restart, clear of the
                // four cardinal cells used for glazed placements.
                let x = match (id, meta) {
                    (253, 15) => -2,
                    (160, 15) => 2,
                    _ => x,
                };
                // Keep the carpet off the four saved glaze cells.
                let (x, z) = if id == 171 { (2, -2) } else { (x, z) };
                let height = if id == 171 { 1. / 32. } else { 0.5 };
                let p = [x, y, z];
                let base = Block::from_item(id, u64::from(meta)).unwrap();
                let block = base.facing([x as f32, 0., z as f32]);
                if id == 235 {
                    assert_eq!(block.glaze_turn(), Some(turn as u8));
                }
                let view = builder
                    .exchange(Input {
                        edit: Some(Edit::Place(p)),
                        ..face(&arrival.player, p, 0.)
                    })
                    .await?;
                assert_eq!(view.explorer.pack.items.belt[0], Some(chosen));
                assert_eq!(
                    view.placement.map(|(_, sid)| sid),
                    Some(block.state_id()),
                    "{block:?}"
                );
                let view = peer
                    .exchange(Input {
                        command: Some(Command::PickBlock),
                        ..face(&observer.player, p, height)
                    })
                    .await?;
                assert_eq!(view.peers[0].held, Some(chosen));
                assert_eq!(
                    view.explorer.pack.items.belt[0],
                    rustcraft_survival::placement::pick(block)
                );
                apply(&mut local, view);
                assert_eq!(local.get(x, y, z), block);
                if matches!(id, 160 | 171 | 235 | 253) && meta == 15 {
                    saved.push((p, block));
                    continue;
                }
                builder
                    .exchange(Input {
                        edit: Some(Edit::Mine(p)),
                        ..face(&arrival.player, p, height)
                    })
                    .await?;
                apply(&mut local, peer.exchange(Input::default()).await?);
                assert_eq!(local.get(x, y, z), Block::Air);
            }
        }
    }
    drop((builder, peer));
    host.shutdown().await?;
    let host = RunningHost::start(config).await?;
    let (mut builder, welcome) = Client::connect(
        Target::direct(host.address, String::new()),
        "Potter",
        &owner,
    )
    .await?;
    let mut restored = World::with_generator(welcome.seed, welcome.generator);
    let view = builder.exchange(Input::default()).await?;
    assert_eq!(view.explorer.pack.items.belt[0], held);
    apply(&mut restored, view);
    assert_eq!(saved.len(), 7);
    for ([x, y, z], block) in saved {
        assert_eq!(restored.get(x, y, z), block);
    }
    drop(builder);
    host.shutdown().await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn masonry_picks_across_a_seam_and_loose_bricks_survive_restart() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let (config, y) = room(folder.path(), false)?;
    let host = RunningHost::start_with_rules(config.clone(), Mode::Creative, true).await?;
    let target = || Target::direct(host.address, String::new());
    let owner = folder.path().join("builder");
    let (mut builder, arrival) = Client::connect(target(), "Builder", &owner).await?;
    let (mut peer, observer) =
        Client::connect(target(), "Visitor", &folder.path().join("visitor")).await?;
    let mut local = World::with_generator(arrival.seed, arrival.generator);
    apply(&mut local, peer.exchange(Input::default()).await?);
    let mut saved = Vec::new();
    for (id, [x, z]) in (128..=135).zip([
        [-2, -2],
        [2, -2],
        [-2, 2],
        [2, 2],
        [0, 2],
        [0, -2],
        [2, 0],
        [-2, 0],
    ]) {
        let p = [x, y, z];
        let chosen = select(&mut builder, id, 0).await?;
        let block = Block::from_item(id, 0).unwrap();
        let placed = builder
            .exchange(Input {
                edit: Some(Edit::Place(p)),
                ..face(&arrival.player, p, 0.)
            })
            .await?;
        assert_eq!(placed.placement.map(|(_, id)| id), Some(block.state_id()));
        let view = peer
            .exchange(Input {
                command: Some(Command::PickBlock),
                ..face(&observer.player, p, 0.5)
            })
            .await?;
        assert_eq!(view.peers[0].held, Some(chosen));
        assert_eq!(view.explorer.pack.items.belt[0], Some(Stack::one(id)));
        apply(&mut local, view);
        assert_eq!(local.get(x, y, z), block);
        saved.push((p, block));
    }
    let brick = select(&mut builder, 405, 0).await?;
    let view = peer.exchange(Input::default()).await?;
    assert_eq!(view.peers[0].held, Some(brick));
    drop((builder, peer));
    host.shutdown().await?;
    let host = RunningHost::start(config).await?;
    let (mut builder, welcome) = Client::connect(
        Target::direct(host.address, String::new()),
        "Builder",
        &owner,
    )
    .await?;
    let mut restored = World::with_generator(welcome.seed, welcome.generator);
    let view = builder.exchange(Input::default()).await?;
    assert_eq!(view.explorer.pack.items.belt[0], Some(brick));
    apply(&mut restored, view);
    for ([x, y, z], block) in saved {
        assert_eq!(restored.get(x, y, z), block);
    }
    drop(builder);
    host.shutdown().await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn swamp_oak_supplies_vines_to_an_observer_and_a_restarting_host() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let (mut config, _) = room(folder.path(), false)?;
    // The unedited current generator has swamp grass eight cells from spawn.
    config.seed = "344".into();
    config.import = None;
    let host = RunningHost::start_with_rules(config.clone(), Mode::Creative, true).await?;
    let target = || Target::direct(host.address, String::new());
    let observer = folder.path().join("observer");
    let (mut gardener, arrival) =
        Client::connect(target(), "Gardener", &folder.path().join("gardener")).await?;
    let (mut peer, _) = Client::connect(target(), "Observer", &observer).await?;
    let mut local = World::with_generator(arrival.seed, arrival.generator);
    let root = [0, 77, -8];
    apply(&mut local, peer.exchange(Input::default()).await?);
    assert_eq!(
        local.surface(0, -8).biome,
        rustcraft_voxel::climate::Biome::Swamp
    );
    assert_eq!(local.get(0, 76, -8), Block::Grass);
    select(&mut gardener, 6, 0).await?;
    for _ in 0..42 {
        let view = gardener
            .exchange(Input {
                movement: [0, 1],
                ..Default::default()
            })
            .await?;
        // Leave the near curtain of vines unoccupied.
        if view.player.feet[2] < -4.0 {
            break;
        }
    }
    let player = gardener.exchange(Input::default()).await?.player;
    let plant = gardener
        .exchange(Input {
            edit: Some(Edit::Place(root)),
            ..face(&player, root, 0.)
        })
        .await?;
    assert_eq!(
        plant.placement.map(|(_, id)| id),
        Some(Block::Sapling.state_id()),
        "{:?}",
        plant.player.feet
    );
    apply(&mut local, peer.exchange(Input::default()).await?);
    assert_eq!(local.get(0, 77, -8), Block::Sapling);
    select(&mut gardener, 351, 15).await?;
    gardener
        .exchange(Input {
            command: Some(Command::Use),
            ..face(&plant.player, root, 0.4)
        })
        .await?;
    apply(&mut local, peer.exchange(Input::default()).await?);
    let check = |w: &mut World| {
        assert_eq!(w.get(0, 77, -8), Block::Log);
        for (x, z) in [(0, -10), (0, -6), (-2, -8), (2, -8)] {
            assert_eq!(w.get(x, 77, z), Block::Vines);
            let y = if w.get(x, 78, z) == Block::Vines {
                79
            } else {
                78
            };
            assert_eq!(w.get(x, y, z), Block::Leaves);
        }
    };
    check(&mut local);
    drop((gardener, peer));
    host.shutdown().await?;
    let host = RunningHost::start(config).await?;
    let (mut peer, welcome) = Client::connect(
        Target::direct(host.address, String::new()),
        "Observer",
        &observer,
    )
    .await?;
    let mut restored = World::with_generator(welcome.seed, welcome.generator);
    apply(&mut restored, peer.exchange(Input::default()).await?);
    check(&mut restored);
    drop(peer);
    host.shutdown().await
}

// Stack complete layers inside the four columns shared by both clients at spawn.
fn samples(world: &mut World, y: i32, include: impl Fn(Block) -> bool) -> Vec<([i32; 3], Block)> {
    Block::ALL
        .iter()
        .copied()
        .filter(|&b| include(b))
        .enumerate()
        .map(|(index, b)| {
            let i = index as i32;
            let [x, h, z] = [i % 32 - 16, y + 5 + i / 1024, (i / 32) % 32 - 16];
            world.set(x, h, z, b);
            ([x, h, z], b)
        })
        .collect()
}

fn check_samples(world: &mut World, samples: &[([i32; 3], Block)]) {
    for &([x, h, z], b) in samples {
        assert_eq!(world.get(x, h, z), b, "sample at {x}, {h}, {z}");
    }
}

// Slab stack, stair stack and full block. Check the identity of each
// new shape as well as the shared placement and restart behavior below.
const MATERIAL_PROFILES: &[(u16, u16, Block)] = &[
    (4115, 4118, Block::Prismarine),
    (4116, 4119, Block::PrismarineBricks),
    (4117, 4120, Block::DarkPrismarine),
    (4126, 4129, Block::Cinnabar),
    (4127, 4130, Block::PolishedCinnabar),
    (4128, 4131, Block::CinnabarBricks),
    (4139, 4142, Block::Sulfur),
    (4140, 4143, Block::PolishedSulfur),
    (4141, 4144, Block::SulfurBricks),
    (4150, 4151, Block::PurpurBlock),
    (4156, 4157, Block::PackedIceBricks),
    (4160, 4161, Block::SnowBricks),
    (4219, 4220, Block::ResinBricks),
];

fn palette() -> impl Iterator<Item = (u16, u16, Block)> {
    creative::PALETTE
        .iter()
        .filter_map(|&(id, meta)| Some((id, meta, Block::from_item(id, u64::from(meta))?)))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn slab_halves_merges_and_water_are_host_authoritative_across_a_restart() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let (config, y) = room(folder.path(), false)?;
    let path = config.import.as_ref().unwrap();
    let mut chamber = World::load(path)?;
    chamber.set(3, y + 1, 0, Block::Stone);
    let slabs: Vec<_> = palette()
        .filter_map(|(id, meta, b)| Some((id, meta, b.slab()?)))
        .collect();
    assert_eq!(slabs.len(), 84 + 8 + 1 + MATERIAL_PROFILES.len());
    for &(stack, _, source) in MATERIAL_PROFILES {
        assert!(
            slabs
                .iter()
                .any(|&(id, meta, slab)| { (id, meta) == (stack, 0) && slab.source == source }),
            "{source:?}"
        );
    }
    assert!(
        slabs
            .iter()
            .any(|&(id, meta, slab)| { (id, meta) == (244, 0) && slab.source == Block::MudBricks })
    );
    for variant in 0_u16..8 {
        let source = Block::from_item(220, u64::from(variant)).unwrap();
        assert!(
            slabs.iter().any(|&(id, meta, block)| {
                (id, meta) == (224, variant) && block.source == source
            })
        );
    }
    for (variant, source) in [(12, Block::BambooPlanks), (13, Block::BambooMosaic)] {
        assert!(
            slabs.iter().any(|&(id, meta, block)| {
                (id, meta) == (138, variant) && block.source == source
            })
        );
    }
    let vault = samples(&mut chamber, y, |b| b.slab().is_some());
    // Petrified oak has the five world forms but no Creative slot.
    assert!(slabs.iter().all(|&(id, _, _)| id != 4153));
    assert_eq!(
        vault.iter().filter(|(_, b)| b.launch_id() == 4153).count(),
        5
    );
    assert_eq!(vault.len(), (slabs.len() + 1) * 5);
    chamber.save(path)?;
    let host = RunningHost::start_with_rules(config.clone(), Mode::Creative, true).await?;
    let target = || Target::direct(host.address, String::new());
    let owner = folder.path().join("builder");
    let (mut builder, arrival) = Client::connect(target(), "Builder", &owner).await?;
    let (mut peer, observer) =
        Client::connect(target(), "Peer", &folder.path().join("peer")).await?;
    let mut local = World::with_generator(arrival.seed, arrival.generator);
    apply(&mut local, peer.exchange(Input::default()).await?);

    // A forged placement hint above the real target must not count.
    let floor = [-2, y, -1];
    select(&mut builder, 138, 2).await?;
    let rejected = builder
        .exchange(Input {
            edit: Some(Edit::Place([-2, y + 1, -1])),
            ..face(&arrival.player, floor, 0.)
        })
        .await?;
    assert_eq!(rejected.placement, None);
    apply(&mut local, peer.exchange(Input::default()).await?);
    assert_eq!(local.get(-2, y, -1), Block::Air);

    for (id, meta, slab) in slabs {
        let held = select(&mut builder, id, meta).await?;
        for (height, expected) in [(0., slab.lower), (0.5, slab.double)] {
            let frame = builder
                .exchange(Input {
                    edit: Some(Edit::Place(floor)),
                    ..face(&arrival.player, floor, height)
                })
                .await?;
            assert_eq!(
                frame.placement.map(|(_, id)| id),
                Some(expected.state_id()),
                "{expected:?}"
            );
            let view = peer
                .exchange(Input {
                    command: Some(Command::PickBlock),
                    ..face(&observer.player, floor, height + 0.25)
                })
                .await?;
            assert_eq!(view.peers[0].held, Some(held));
            assert_eq!(
                view.explorer.pack.items.belt[0],
                rustcraft_survival::placement::pick(expected)
            );
            apply(&mut local, view);
            assert_eq!(local.get(-2, y, -1), expected);
        }
        builder
            .exchange(Input {
                edit: Some(Edit::Mine(floor)),
                ..face(&arrival.player, floor, 0.5)
            })
            .await?;
        apply(&mut local, peer.exchange(Input::default()).await?);
        assert_eq!(local.get(-2, y, -1), Block::Air);
    }

    let ceiling = [0, y + 2, -3];
    let upper = [2, y + 1, 0];
    let lower = [-2, y, 1];
    for (id, meta, destination, anchor, height, expected) in [
        (
            137,
            4,
            ceiling,
            [0, y + 3, -3],
            0.,
            Block::UpperNetherBrickSlab,
        ),
        (137, 4, ceiling, ceiling, 0.5, Block::DoubleNetherBrickSlab),
        (138, 1, upper, [3, y + 1, 0], 0.8, Block::UpperSpruceSlab),
        (137, 7, lower, lower, 0., Block::CutSandstoneSlab),
        (136, 0, floor, floor, 0., Block::ChiseledNetherBricks),
    ] {
        let stack = select(&mut builder, id, meta).await?;
        let frame = builder
            .exchange(Input {
                edit: Some(Edit::Place(destination)),
                ..face(&arrival.player, anchor, height)
            })
            .await?;
        assert_eq!(
            frame.placement.map(|(_, id)| id),
            Some(expected.state_id()),
            "{expected:?}"
        );
        let view = peer.exchange(Input::default()).await?;
        assert_eq!(view.peers[0].held, Some(stack));
        apply(&mut local, view);
        let [x, h, z] = destination;
        assert_eq!(local.get(x, h, z), expected);
    }
    for (at, height, expected) in [
        (upper, 0.75, Block::WetUpperSpruceSlab),
        (lower, 0.25, Block::WetCutSandstoneSlab),
    ] {
        select(&mut builder, 326, 0).await?;
        builder
            .exchange(Input {
                command: Some(Command::Use),
                ..face(&arrival.player, at, height)
            })
            .await?;
        let view = peer
            .exchange(Input {
                command: Some(Command::PickBlock),
                ..face(&observer.player, at, height)
            })
            .await?;
        assert_eq!(
            view.explorer.pack.items.belt[0],
            rustcraft_survival::placement::pick(expected)
        );
        apply(&mut local, view);
        let [x, h, z] = at;
        assert_eq!(local.get(x, h, z), expected);
    }
    check_samples(&mut local, &vault);
    drop((builder, peer));
    host.shutdown().await?;
    let host = RunningHost::start(config).await?;
    let (mut builder, welcome) = Client::connect(
        Target::direct(host.address, String::new()),
        "Builder",
        &owner,
    )
    .await?;
    let mut restored = World::with_generator(welcome.seed, welcome.generator);
    apply(&mut restored, builder.exchange(Input::default()).await?);
    for ([x, h, z], expected) in [
        (floor, Block::ChiseledNetherBricks),
        (ceiling, Block::DoubleNetherBrickSlab),
        (upper, Block::WetUpperSpruceSlab),
        (lower, Block::WetCutSandstoneSlab),
    ] {
        assert_eq!(restored.get(x, h, z), expected);
    }
    check_samples(&mut restored, &vault);
    drop(builder);
    host.shutdown().await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stair_turns_halves_and_water_are_host_authoritative_across_a_restart() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let (config, y) = room(folder.path(), false)?;
    let path = config.import.as_ref().unwrap();
    let mut chamber = World::load(path)?;
    chamber.set(3, y + 1, 0, Block::Stone);
    chamber.set(-3, y, -1, Block::SpruceStairsNorth);
    let stairs: Vec<_> = palette().filter(|(_, _, b)| b.stair().is_some()).collect();
    assert_eq!(stairs.len(), 81 + 8 + 1 + MATERIAL_PROFILES.len());
    for &(_, stack, source) in MATERIAL_PROFILES {
        assert!(
            stairs.iter().any(|&(id, meta, block)| {
                (id, meta) == (stack, 0) && block.stair().unwrap().source() == source
            }),
            "{source:?}"
        );
    }
    assert!(stairs.iter().any(|&(id, meta, block)| {
        (id, meta) == (245, 0) && block.stair().unwrap().source() == Block::MudBricks
    }));
    for variant in 0_u16..8 {
        let source = Block::from_item(220, u64::from(variant)).unwrap();
        assert!(stairs.iter().any(|&(id, meta, block)| {
            (id, meta) == (225, variant) && block.stair().unwrap().source() == source
        }));
    }
    for (variant, source) in [(12, Block::BambooPlanks), (13, Block::BambooMosaic)] {
        assert!(stairs.iter().any(|&(id, meta, block)| {
            (id, meta) == (141, variant) && block.stair().unwrap().source() == source
        }));
    }
    let vault = samples(&mut chamber, y, |b| b.stair().is_some());
    assert_eq!(vault.len(), stairs.len() * 16);
    chamber.save(path)?;
    let host = RunningHost::start_with_rules(config.clone(), Mode::Creative, true).await?;
    let target = || Target::direct(host.address, String::new());
    let owner = folder.path().join("builder");
    let (mut builder, arrival) = Client::connect(target(), "Builder", &owner).await?;
    let (mut peer, observer) =
        Client::connect(target(), "Peer", &folder.path().join("peer")).await?;
    let mut local = World::with_generator(arrival.seed, arrival.generator);
    apply(&mut local, peer.exchange(Input::default()).await?);

    // A forged placement hint above the real target must not count.
    let floor = [-2, y, -1];
    select(&mut builder, 141, 2).await?;
    let rejected = builder
        .exchange(Input {
            edit: Some(Edit::Place([-2, y + 1, -1])),
            ..face(&arrival.player, floor, 0.)
        })
        .await?;
    assert_eq!(rejected.placement, None);
    apply(&mut local, peer.exchange(Input::default()).await?);
    assert_eq!(local.get(-2, y, -1), Block::Air);

    for (id, meta, b) in stairs {
        let expected = b.facing([-1., 0., 0.]);
        let held = select(&mut builder, id, meta).await?;
        let frame = builder
            .exchange(Input {
                edit: Some(Edit::Place(floor)),
                ..face(&arrival.player, floor, 0.)
            })
            .await?;
        assert_eq!(
            frame.placement.map(|(_, id)| id),
            Some(expected.state_id()),
            "{expected:?}"
        );
        let view = peer
            .exchange(Input {
                command: Some(Command::PickBlock),
                ..face(&observer.player, floor, 0.25)
            })
            .await?;
        assert_eq!(view.peers[0].held, Some(held));
        assert_eq!(
            view.explorer.pack.items.belt[0],
            rustcraft_survival::placement::pick(expected)
        );
        apply(&mut local, view);
        assert_eq!(local.get(-2, y, -1), expected);
        let sides = rustcraft_voxel::shape::horizontal(floor, |[x, h, z]| local.get(x, h, z));
        assert_eq!(expected.stair().unwrap().quadrants(sides), 1);
        builder
            .exchange(Input {
                edit: Some(Edit::Mine(floor)),
                ..face(&arrival.player, floor, 0.25)
            })
            .await?;
        apply(&mut local, peer.exchange(Input::default()).await?);
        assert_eq!(local.get(-2, y, -1), Block::Air);
    }
    check_samples(&mut local, &vault);
    let upper = [2, y + 1, 0];
    for (id, meta, destination, anchor, height, expected) in [
        (
            141,
            1,
            upper,
            [3, y + 1, 0],
            0.8,
            Block::UpperSpruceStairsEast,
        ),
        (140, 6, floor, floor, 0., Block::RedNetherBrickStairsWest),
    ] {
        let stack = select(&mut builder, id, meta).await?;
        let frame = builder
            .exchange(Input {
                edit: Some(Edit::Place(destination)),
                ..face(&arrival.player, anchor, height)
            })
            .await?;
        assert_eq!(
            frame.placement.map(|(_, id)| id),
            Some(expected.state_id()),
            "{expected:?}"
        );
        let view = peer.exchange(Input::default()).await?;
        assert_eq!(view.peers[0].held, Some(stack));
        apply(&mut local, view);
        let [x, h, z] = destination;
        assert_eq!(local.get(x, h, z), expected);
    }
    for (at, height, expected) in [
        (upper, 0.75, Block::WetUpperSpruceStairsEast),
        (floor, 0.25, Block::WetRedNetherBrickStairsWest),
    ] {
        select(&mut builder, 326, 0).await?;
        builder
            .exchange(Input {
                command: Some(Command::Use),
                ..face(&arrival.player, at, height)
            })
            .await?;
        let view = peer
            .exchange(Input {
                command: Some(Command::PickBlock),
                ..face(&observer.player, at, height)
            })
            .await?;
        assert_eq!(
            view.explorer.pack.items.belt[0],
            rustcraft_survival::placement::pick(expected)
        );
        apply(&mut local, view);
        let [x, h, z] = at;
        assert_eq!(local.get(x, h, z), expected);
    }
    drop((builder, peer));
    host.shutdown().await?;
    let host = RunningHost::start(config).await?;
    let (mut builder, welcome) = Client::connect(
        Target::direct(host.address, String::new()),
        "Builder",
        &owner,
    )
    .await?;
    let mut restored = World::with_generator(welcome.seed, welcome.generator);
    apply(&mut restored, builder.exchange(Input::default()).await?);
    check_samples(&mut restored, &vault);
    assert_eq!(restored.get(2, y + 1, 0), Block::WetUpperSpruceStairsEast);
    assert_eq!(restored.get(-2, y, -1), Block::WetRedNetherBrickStairsWest);
    assert_eq!(restored.get(-3, y, -1), Block::SpruceStairsNorth);
    drop(builder);
    host.shutdown().await
}
