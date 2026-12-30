//! The new palette and its compact transport include book and chest views.
use super::*;

#[tokio::test]
async fn natural_saves_keep_their_generator_on_both_transports() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let world = World::with_generator(64, Generator::Natural);
    let host = start(root, Some(world), Mode::Survival).await?;
    let (mut web, welcome) = join(&host, PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(a) if a.generator == Generator::Natural));
    let (mut native, arrival) =
        Client::connect(Target::direct(host.address, String::new()), "Keeper", root).await?;
    assert_eq!(arrival.generator, Generator::Natural);
    let request = Request {
        input: Input::default(),
        chat: None,
    };
    assert_eq!(
        browser::exchange(&mut web, request).await?.generator,
        Generator::Natural
    );
    assert_eq!(
        native.exchange(Input::default()).await?.generator,
        Generator::Natural
    );
    drop((native, web));
    host.shutdown().await
}

#[test]
fn incomplete_trial_terrain_is_refused_before_start_or_publication() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let path = root.join("bare.rcvox");
    for trial in [
        Block::EmptySpawner.trial_pose(true, 1),
        Block::TrialSlowSkeletonSpawner.trial_pose(false, 2),
    ] {
        let mut world = World::with_generator(51, Generator::EmeraldHighlands);
        world.set(9, 108, 13, trial);
        world.save(&path)?;
        let bytes = std::fs::read(&path)?;
        let error = Realm::open(&root.join("world"), "51", Some(&path))
            .err()
            .unwrap();
        assert!(error.to_string().contains("[9, 108, 13]"), "{error}");
        assert!(!root.join("world/level.rcnet").exists());
        assert_eq!(std::fs::read(&path)?, bytes);
    }
    Ok(())
}

#[tokio::test]
async fn added_blocks_cross_chunk_seams_on_native_and_browser_after_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let cells: Vec<_> = Block::ALL
        .iter()
        .copied()
        .filter(|b| b.state_id() >= Block::PackedMud.state_id())
        .enumerate()
        .map(|(i, b)| {
            (
                [
                    1 + (i % 30) as i32,
                    99 + 3 * (i / 720) as i32,
                    8 + ((i / 30) % 24) as i32,
                ],
                b,
            )
        })
        .collect();
    assert_eq!(
        cells.len(),
        25 + 16
            + 24
            + 26
            + 11
            + 48
            + 9
            + 69
            + 146
            + 31
            + 51
            + 32
            + 8
            + 19
            + 32
            + 4
            + 49
            + 204
            + 34
            + 26
            + 12
            + 6
            + 50
            + 8
            + 48
            + 25
            + 12
            + 22
            + 24
            + 12
            + 320
            + 75
            + 164
            + 76
            + 57
            + 6
            + 16
            + 25
            + 79
            + 148
            + 256
            + 186
            + 280
            + 272
            + 163
            + 27
            + 102
            + 520
            + 17
            + 48
            + 60
            + 32
            + 18
            + 7
            + 40
            + 37
            + 52
            + 9
            + 19 // warm ruin sand
            + 1 // six cake servings
            + 19 // cold ruin gravel
            + 68 // directional rails, including waterlogged states
            + 14 // young pumpkin and melon stems
            + 7 // lava flow levels 2–7 and falling lava
            + 7 // snow depths 2–8
            + 4 // oriented portal frames
            + 31 // climbing vine faces
            + 57 // common and rare trail gravel, pyramid sand
            + 16 // iron doors with a left hinge
            + 3 // carved lantern headings
            + 48 // mounted levers and buttons
            + 126 // joined mushroom caps
            + 14 // partial upper pale moss fringes
            + 2 // isolated redstone dots
            + 1 // unstable TNT
            + 15 // fire ages after the initial flame
            + 4 // repeater output directions
            + 4 // powered repeater output directions
    );
    let mut world = World::with_generator(51, Generator::EmeraldHighlands);
    for &([x, y, z], b) in &cells {
        world.set(
            x,
            y - 1,
            z,
            if b.is_campfire() && b.campfire_signal() {
                Block::HayBlock
            } else if b.launch_id() == 250 || b.is_meadow() {
                Block::Grass
            } else {
                Block::Stone
            },
        );
        world.set(x, y, z, b);
    }
    let banner = cells
        .iter()
        .find(|(_, b)| *b == Block::WhiteBanner)
        .unwrap()
        .0;
    let ominous = cells
        .iter()
        .find(|(_, b)| *b == Block::WhiteWallBannerW)
        .unwrap()
        .0;
    let mount = cells.iter().find(|(_, b)| *b == Block::OakShelf).unwrap().0;
    let display = rustcraft_survival::furnishings::Shelf {
        id: 4354,
        slots: [Some(Stack::one(264)), None, Some(Stack::one(278))],
    };
    let mut design = Stack::one(4257);
    for i in 1..=6 {
        design = rustcraft_survival::stations::preview([design, Stack::one(351)], i).unwrap();
    }
    // This palette includes every encounter phase. Unlike a bare terrain
    // import, the fixture must own the players, clocks and selected eggs.
    {
        use serde_json::json;
        let mut cages = Vec::new();
        let mut waves = Vec::new();
        let mut issued = 0;
        for &(p, block) in &cells {
            let Some((selector, ominous, phase)) = block.trial_state() else {
                continue;
            };
            if selector == Block::EmptySpawner {
                cages.push(json!([p, {"Trial": {"occupant": {"Adult": "Skeleton"}}}]));
            }
            if phase >= 2 {
                let players = if phase == 5 { vec![] } else { vec![1] };
                // Active cages are waiting for their first birth. Every
                // payout and cooldown must account for a whole solo wave.
                use Block::*;
                let spawned = match selector {
                    _ if phase == 2 => 0,
                    TrialBreezeSpawner => 2,
                    TrialSpiderSpawner
                    | TrialCaveSpiderSpawner
                    | TrialSilverfishSpawner
                    | TrialSlimeSpawner
                        if ominous =>
                    {
                        12
                    }
                    _ => 6,
                };
                issued += spawned;
                waves.push(json!([p, {
                    "players": players, "living": [], "spawned": spawned, "next": 40,
                    "reward": 40, "cooldown": 36000, "potato_rewards": true
                }]));
            }
        }
        assert_eq!((cages.len(), waves.len()), (10, 120));
        assert_eq!(issued, 588);
        let mut life = serde_json::to_value(Life::default())?;
        life["next_id"] = json!(issued);
        life["cages"] = json!(cages);
        life["relics"] = json!({"waves": waves, "claims": [], "vaults": [], "omens": {}});
        let terrain = root.join("uplands.rcvox");
        World::with_generator(51, Generator::EmeraldHighlands).save(&terrain)?;
        let mut realm = Realm::open_with_rules(
            &root.join("world"),
            "51",
            Some(&terrain),
            Mode::Creative,
            true,
        )?;
        crate::identity::HostKey::open(&root.join("world"))?;
        realm.layers.insert(
            Dimension::Overworld,
            Layer::new(world, serde_json::from_value(life)?),
        );
        realm.checkpoint().write()?;
    }
    for first in [true, false] {
        let host = start(root, None, Mode::Creative).await?;
        // Paired with the live support test below. Read the saved IDs before
        // neighbors, gravity, power, or water can change the fixture.
        host.with_realm(|r| r.palette_snapshot = true).await;
        let (mut web, welcome) = join(&host, PROTOCOL).await?;
        assert!(matches!(welcome, Welcome::Ready(_)));
        let (mut native, _) =
            Client::connect(Target::direct(host.address, String::new()), "Mason", root).await?;
        host.with_realm(|r| {
            let decor = &mut r
                .layers
                .get_mut(&Dimension::Overworld)
                .unwrap()
                .life
                .furnishings;
            if first {
                decor.banners.insert(banner, design);
                decor.banners.insert(ominous, Stack::ominous_banner());
                decor.shelves.insert(mount, display);
            } else {
                assert_eq!(decor.banners.get(&banner), Some(&design));
            }
            for peer in r.online.values_mut() {
                peer.relocate([15.5, 117., 6.5]);
            }
        })
        .await;
        let mut browser = browser::exchange(
            &mut web,
            Request {
                input: Input::default(),
                chat: None,
            },
        )
        .await?;
        let mut current = native.exchange(Input::default()).await?;
        // Four fixture columns can cross the dense-reply cutoff. Each
        // exchange covers at least two columns, so collect both replies.
        let rest = browser::exchange(
            &mut web,
            Request {
                input: Input::default(),
                chat: None,
            },
        )
        .await?;
        browser.patches.extend(rest.patches);
        current
            .patches
            .extend(native.exchange(Input::default()).await?.patches);
        for frame in [&current, &browser] {
            assert_eq!(frame.furnishings.banners.get(&banner), Some(&design));
            assert_eq!(
                frame.furnishings.banners.get(&ominous),
                Some(&Stack::ominous_banner())
            );
            assert_eq!(frame.furnishings.shelves.get(&mount), Some(&display));
            for &(p, b) in &cells {
                assert_eq!(patch(frame, p), Some(b.state_id()), "{b:?}");
            }
        }
        drop((web, native));
        host.shutdown().await?;
    }
    Ok(())
}

#[tokio::test]
async fn pot_designs_survive_restart_on_current_browser_and_compact_clients() -> Result<()> {
    const SITE: [i32; 3] = [0, 116, -2];
    let dir = tempfile::tempdir()?;
    let mut world = World::with_generator(51, Generator::EmeraldHighlands);
    for z in -2..=0 {
        world.set(0, 115, z, Block::Stone);
        for y in 116..=119 {
            world.set(0, y, z, Block::Air);
        }
    }
    let pot = Stack {
        meta: 4097,
        ..Stack::one(4328)
    };
    let view = std::collections::BTreeMap::from([(SITE, pot)]);
    for (first, import) in [(true, Some(world)), (false, None)] {
        let host = start(dir.path(), import, Mode::Creative).await?;
        let (mut web, _) = join(&host, PROTOCOL).await?;
        let (mut native, _) = Client::connect(
            Target::direct(host.address, String::new()),
            "Potter",
            dir.path(),
        )
        .await?;
        host.with_realm(|r| {
            for (id, peer) in &mut r.online {
                peer.relocate([0.5, 116., 0.5]);
                if first && peer.name == "Potter" {
                    r.explorers.get_mut(id).unwrap().pack.items.belt[0] = Some(pot);
                }
            }
        })
        .await;
        let input = if first {
            Input {
                pitch: -0.68,
                ..command(Command::Use)
            }
        } else {
            Input::default()
        };
        let now = native.exchange(input).await?;
        assert_eq!(now.furnishings.pots, view);
        let observed = browser::exchange(
            &mut web,
            Request {
                input: Input::default(),
                chat: None,
            },
        )
        .await?;
        assert_eq!(observed.furnishings.pots, view);
        drop((web, native));
        host.shutdown().await?;
    }
    Ok(())
}

#[tokio::test]
async fn cooking_racks_show_on_both_clients_and_survive_a_restart() -> Result<()> {
    const SITE: [i32; 3] = [0, 116, -2];
    let dir = tempfile::tempdir()?;
    let mut world = World::with_generator(51, Generator::EmeraldHighlands);
    for z in -2..=0 {
        world.set(0, 115, z, Block::Stone);
        for y in 116..=119 {
            world.set(0, y, z, Block::Air);
        }
    }
    world.set(0, 116, -2, Block::Campfire);
    let raw = Stack::one(319);
    let view = vec![(SITE, [Some(raw), None, None, None])];
    for (first, import) in [(true, Some(world)), (false, None)] {
        let host = start(dir.path(), import, Mode::Creative).await?;
        let (mut web, _) = join(&host, PROTOCOL).await?;
        let (mut native, _) = Client::connect(
            Target::direct(host.address, String::new()),
            "Cook",
            dir.path(),
        )
        .await?;
        host.with_realm(|r| {
            for (id, peer) in &mut r.online {
                peer.relocate([0.5, 116., 0.5]);
                if peer.name == "Cook" {
                    r.explorers.get_mut(id).unwrap().pack.items.belt[0] = Some(raw);
                }
            }
        })
        .await;
        let input = if first {
            Input {
                pitch: -0.65,
                ..command(Command::Use)
            }
        } else {
            Input::default()
        };
        let now = native.exchange(input).await?;
        assert_eq!(now.campfires, view);
        let observed = browser::exchange(
            &mut web,
            Request {
                input: Input::default(),
                chat: None,
            },
        )
        .await?;
        assert_eq!(observed.campfires, view);
        drop((web, native));
        host.shutdown().await?;
    }
    Ok(())
}

#[tokio::test]
async fn village_books_share_pages_on_compact_and_browser_and_survive_reconnect() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let pos = [15, 116, 0];
    let mut world = World::with_generator(51, Generator::EmeraldHighlands);
    world.set(15, 116, 0, Block::Lectern);
    for x in 14..=16 {
        for z in 0..=4 {
            world.set(x, 115, z, Block::Stone);
        }
    }
    let host = start(root, Some(world), Mode::Survival).await?;
    let (mut web, welcome) = join(&host, PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    let (mut native, _) =
        Client::connect(Target::direct(host.address, String::new()), "Writer", root).await?;
    let guest = SigningKey::from_bytes(&[61; 32]).verifying_key().to_bytes();
    host.with_realm(|r| {
        for (&id, peer) in &mut r.online {
            let actor = r.explorers.get_mut(&id).unwrap();
            actor.reset_fall();
            peer.relocate([15.5, 116., if id == guest { 2.5 } else { 3.5 }]);
            if id != guest {
                actor.pack.items.belt[0] = Some(Stack::one(386));
            }
        }
    })
    .await;
    let mut expected = 0;
    for (page, ch) in [(0, 'A'), (1, 'B')] {
        let mut text = ['\0'; 32];
        text[0] = ch;
        let f = native
            .exchange(command(Command::WriteBook {
                slot: 0,
                expected,
                revision: page as u32,
                page,
                text,
            }))
            .await?;
        let draft = f.explorer.books.held.context("Missing manuscript")?;
        expected = draft.ticket;
        assert_eq!(draft.pages.len(), usize::from(page) + 1);
    }
    let aimed = |c| Input {
        pitch: -0.33,
        ..command(c)
    };
    let f = native.exchange(aimed(Command::Use)).await?;
    let reading = f
        .explorer
        .books
        .visible
        .first()
        .context("Missing placed book")?;
    assert_eq!(reading.text, "A");
    let turn = Command::TurnPage {
        at: pos,
        expected: reading.ticket,
        from: 0,
        to: 1,
    };
    let f = browser::exchange(
        &mut web,
        Request {
            input: aimed(turn),
            chat: None,
        },
    )
    .await?;
    assert!(f.explorer.books.held.is_none());
    assert_eq!(f.explorer.books.visible[0].text, "B");
    drop((native, web));
    host.shutdown().await?;

    let host = start(root, None, Mode::Survival).await?;
    let (mut web, welcome) = join(&host, PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    let (mut native, _) =
        Client::connect(Target::direct(host.address, String::new()), "Writer", root).await?;
    let stale = Command::TakeBook {
        at: pos,
        expected: 0,
    };
    let f = browser::exchange(
        &mut web,
        Request {
            input: aimed(stale),
            chat: None,
        },
    )
    .await?;
    assert_eq!(f.explorer.books.visible[0].text, "B");
    assert!(f.explorer.books.held.is_none());
    let lectern = Block::from_state_id(patch(&f, pos).context("missing lectern")?).unwrap();
    assert!(matches!(lectern.lectern_state(), Some((_, true, _))));
    let f = native.exchange(Input::default()).await?;
    assert_eq!(f.explorer.books.visible[0].text, "B");
    drop((native, web));
    host.shutdown().await?;
    Ok(())
}

#[tokio::test]
async fn active_supports_keep_their_fixtures_across_a_chunk_boundary_and_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut world = World::with_generator(51, Generator::EmeraldHighlands);
    let fire = Block::Campfire.campfire_pose(1, false, true, false);
    let spike = Block::spike(true, 0, false);
    let cells = [
        ([15, 115, 8], Block::HayBlock),
        ([15, 116, 8], fire),
        ([16, 116, 8], spike),
        ([16, 117, 8], Block::Stone),
        ([15, 115, 6], Block::Stone),
    ];
    for ([x, y, z], b) in cells {
        world.set(x, y, z, b);
    }
    for import in [Some(world), None] {
        let host = start(root, import, Mode::Creative).await?;
        let (mut web, welcome) = join(&host, PROTOCOL).await?;
        assert!(matches!(welcome, Welcome::Ready(_)));
        let (mut native, _) =
            Client::connect(Target::direct(host.address, String::new()), "Mason", root).await?;
        let before = host
            .with_realm(|r| {
                for peer in r.online.values_mut() {
                    peer.relocate([15.5, 116., 6.5]);
                }
                r.tick
            })
            .await;
        let browser = browser::exchange(
            &mut web,
            Request {
                input: Input::default(),
                chat: None,
            },
        )
        .await?;
        let current = native.exchange(Input::default()).await?;
        for frame in [&browser, &current] {
            assert!(frame.tick > before, "expected live world steps");
            for (p, b) in cells {
                assert_eq!(patch(frame, p), Some(b.state_id()), "live {b:?}");
            }
        }
        drop((web, native));
        host.shutdown().await?;
    }
    Ok(())
}

#[tokio::test]
async fn covered_barrel_is_shared_until_broken() -> Result<()> {
    use rustcraft_survival::life::OpenChest;
    const SITE: [i32; 3] = [0, 116, -2];
    let dir = tempfile::tempdir()?;
    let mut world = World::with_generator(51, Generator::EmeraldHighlands);
    for z in -2..=0 {
        world.set(0, 115, z, Block::Stone);
        for y in 116..=119 {
            world.set(0, y, z, Block::Air);
        }
    }
    world.set(0, 116, -2, Block::BarrelUp);
    world.set(0, 117, -2, Block::Stone);
    let host = start(dir.path(), Some(world), Mode::Creative).await?;
    let (mut guest, _) = join(&host, PROTOCOL).await?;
    let (mut native, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "Keeper",
        dir.path(),
    )
    .await?;
    host.with_realm(|r| {
        for (id, peer) in &mut r.online {
            peer.relocate([0.5, 116., 0.5]);
            if peer.name == "Keeper" {
                r.explorers.get_mut(id).unwrap().pack.items.belt[1] = Some(Stack::one(265));
            }
        }
    })
    .await;
    let press = |c| Input {
        pitch: -0.55,
        ..command(c)
    };
    let first = native.exchange(press(Command::Use)).await?;
    assert_eq!(first.chest.unwrap(), vec![None; 27]);
    let placed = native
        .exchange(press(Command::QuickMove(Slot::Belt(1))))
        .await?;
    assert_eq!(placed.chest.unwrap()[0], Some(Stack::one(265)));
    let see = |c| Request {
        input: press(c),
        chat: None,
    };
    let second = browser::exchange(&mut guest, see(Command::Use)).await?;
    assert_eq!(second.chest.unwrap()[0], Some(Stack::one(265)));
    assert_eq!(second.open_chests, [OpenChest::Block(SITE)]);
    let one = native.exchange(press(Command::Close)).await?;
    assert_eq!(one.open_chests, [OpenChest::Block(SITE)]);
    assert!(one.chest.is_none());
    native
        .exchange(Input {
            pitch: -0.55,
            edit: Some(Edit::Mine(SITE)),
            ..Default::default()
        })
        .await?;
    let after = browser::exchange(&mut guest, see(Command::QuickMove(Slot::Chest(0)))).await?;
    assert_eq!(after.explorer.station, Station::Closed);
    assert!(after.chest.is_none() && after.open_chests.is_empty());
    assert_eq!(
        after
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Drop(s) if s.id == 265))
            .count(),
        1
    );
    drop((native, guest));
    host.shutdown().await
}

#[tokio::test]
async fn ominous_creative_selection_survives_reopen() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let world = World::with_generator(32, Generator::EmeraldHighlands);
    let flag = Stack {
        count: 16,
        ..Stack::ominous_banner()
    };
    let mut saved = None;
    for import in [Some(world), None] {
        let host = start(dir.path(), import, Mode::Creative).await?;
        let (mut web, welcome) = join(&host, PROTOCOL).await?;
        assert!(matches!(welcome, Welcome::Ready(_)));
        for cmd in [
            Command::Inventory,
            Command::CreativeSlot(1639),
            Command::Close,
        ] {
            let frame = browser::exchange(
                &mut web,
                Request {
                    input: command(cmd),
                    chat: None,
                },
            )
            .await?;
            if matches!(cmd, Command::CreativeSlot(_)) {
                saved = Some(flag);
            }
            assert_eq!(frame.explorer.pack.items.belt[0], saved, "{cmd:?}");
        }
        drop(web);
        host.shutdown().await?;
    }
    Ok(())
}
