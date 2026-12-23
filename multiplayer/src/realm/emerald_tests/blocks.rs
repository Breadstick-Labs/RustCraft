//! The new palette and its compact transport include book and chest views.
//! A client with an earlier palette must receive its own geometry on each tick.
use super::*;
use crate::{BLOCK_PROTOCOL, CHEST_PROTOCOL};
use rustcraft_survival::ItemSet;

#[tokio::test]
async fn added_blocks_cross_chunk_seams_on_native_and_seven_browser_protocols() -> Result<()> {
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
    // Reconnect to the same world on each negotiated palette.
    let mut import = Some(world);
    for protocol in [
        CHEST_PROTOCOL,
        crate::NATURAL_PROTOCOL,
        crate::CAGE_PROTOCOL,
        crate::HEIGHT_PROTOCOL,
        BLOCK_PROTOCOL,
        crate::VEIN_PROTOCOL,
        crate::TRIAL_PROTOCOL,
    ] {
        let host = start(root, import.take(), Mode::Creative).await?;
        // Paired with the live support test below. Read the saved IDs before
        // neighbors, gravity, power, or water can change the fixture.
        host.with_realm(|r| r.palette_snapshot = true).await;
        let (mut web, welcome) = join(&host, protocol).await?;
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
            if protocol == CHEST_PROTOCOL {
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
        let mut browser = browser::exchange_version(
            &mut web,
            Request {
                input: Input::default(),
                chat: None,
            },
            protocol,
        )
        .await?;
        let mut current = native.exchange(Input::default()).await?;
        // Four fixture columns can cross the dense-reply cutoff. Each
        // exchange covers at least two columns, so collect both replies.
        let rest = browser::exchange_version(
            &mut web,
            Request {
                input: Input::default(),
                chat: None,
            },
            protocol,
        )
        .await?;
        browser.patches.extend(rest.patches);
        current
            .patches
            .extend(native.exchange(Input::default()).await?.patches);
        assert_eq!(current.explorer.item_set, ItemSet::Current);
        let latest = matches!(
            protocol,
            BLOCK_PROTOCOL | crate::VEIN_PROTOCOL | crate::TRIAL_PROTOCOL
        );
        assert_eq!(current.furnishings.banners.get(&banner), Some(&design));
        assert_eq!(
            current.furnishings.banners.get(&ominous),
            Some(&Stack::ominous_banner())
        );
        assert_eq!(
            browser.furnishings.banners.get(&ominous).copied(),
            latest.then_some(Stack::ominous_banner())
        );
        assert_eq!(current.furnishings.shelves.get(&mount), Some(&display));
        assert_eq!(
            browser.furnishings.shelves.get(&mount),
            latest.then_some(&display)
        );
        assert_eq!(
            browser.furnishings.banners.get(&banner),
            latest.then_some(&design)
        );
        assert_eq!(
            browser.explorer.item_set,
            if latest {
                ItemSet::Current
            } else {
                ItemSet::Chest
            }
        );
        for &(p, b) in &cells {
            assert_eq!(patch(&current, p), Some(b.state_id()), "native {b:?}");
            let shown = Block::from_state_id(patch(&browser, p).context("missing edit")?).unwrap();
            if latest {
                assert_eq!(shown, b);
            } else {
                assert!(shown.state_id() < Block::PackedMud.state_id(), "{shown:?}");
                if matches!(b.launch_id(), 4389..=4393) {
                    let expected = if b.launch_id() == 4389 {
                        Block::Glass
                    } else if b.is_waterlogged() {
                        Block::Water
                    } else {
                        Block::Air
                    };
                    assert_eq!(shown, expected, "{b:?}");
                } else if b.scaffolding().is_some() {
                    assert_eq!(
                        shown,
                        if b.is_waterlogged() {
                            Block::Water
                        } else {
                            Block::Ladder
                        }
                    );
                } else if b.launch_id() == 4380 {
                    assert_eq!(shown, Block::Glass, "{b:?}");
                } else if b.launch_id() == 4381 {
                    let proxy = if b.is_waterlogged() {
                        Block::Water
                    } else {
                        Block::Torch
                    };
                    assert_eq!(shown, proxy, "{b:?}");
                } else if b.launch_id() == 4373 {
                    let proxy = if b.is_waterlogged() {
                        Block::Water
                    } else {
                        Block::Snow
                    };
                    assert_eq!(shown, proxy, "{b:?}");
                } else if b.is_aquatic_plant() || b.launch_id() == 4334 {
                    let proxy = if b.is_waterlogged() {
                        Block::Water
                    } else if b.lichen_faces().is_some() || b.launch_id() == 4334 {
                        Block::Vines
                    } else {
                        Block::BrownMushroom
                    };
                    assert_eq!(shown, proxy, "{b:?}");
                } else {
                    assert_eq!(
                        shown.is_waterlogged(),
                        b.is_waterlogged(),
                        "{b:?} shown as {shown:?}"
                    );
                }
                assert_eq!(shown.is_wall(), b.is_wall());
                if matches!(b.launch_id(), 4294 | 4295) {
                    assert!(matches!(shown.launch_id(), 61 | 62));
                    assert_eq!(shown.furnace_front(), b.furnace_front());
                    assert_eq!(shown.emission(), b.emission());
                }
                match b.launch_id() {
                    4288 => assert_eq!(shown, Block::GoldBlock),
                    4289 => assert_eq!(shown, Block::Cauldron),
                    4290 => assert_eq!(shown, Block::Bookshelf),
                    _ => {}
                }
                if b == Block::CakeSix {
                    assert_eq!(shown, Block::CakeFive);
                }
                if b.cake_candle().is_some() {
                    assert_eq!(shown, Block::Cake);
                }
                if let Some((_, lit)) = b.candle() {
                    assert_eq!(shown.emission() > 0, lit);
                    assert_eq!(shown.is_waterlogged(), b.is_waterlogged());
                }
                if matches!(b.launch_id(), 4223 | 4226) {
                    assert_eq!(shown, Block::Obsidian);
                }
                if let Some(expected) = match b.launch_id() {
                    4229 => Some(Block::Water),
                    4230 => Some(Block::Netherrack),
                    4231 => Some(Block::Dirt),
                    4232 => Some(Block::Sponge),
                    4233 => Some(Block::Fire),
                    4240..=4245 => b.infested_host(),
                    4246 | 4247 => Some(Block::Slab.with_waterlogged(b.is_waterlogged())),
                    4248 => Some(Block::YellowTerracotta),
                    4250 => Some(Block::Planks),
                    4251 => Some(Block::Granite),
                    4305 => Some(Block::Flower),
                    4306 => Some(Block::Rose),
                    4307 => Some(Block::Log),
                    4308 => Some(Block::FireCoralFan.with_waterlogged(b.is_waterlogged())),
                    118 if b == Block::LavaCauldron => Some(Block::Cauldron),
                    4385 | 4386 => Some(Block::Ice),
                    4249 | 4252 | 4388 => Some(Block::chain(1, b.is_waterlogged())),
                    4234 | 4236 => Some(Block::PurpleTerracotta),
                    4235 | 4237..=4239 | 4387 => {
                        let dir = b
                            .amethyst_facing()
                            .or_else(|| b.ice_crystal_facing())
                            .unwrap();
                        Some(Block::chain(
                            dir.iter().position(|&d| d != 0).unwrap(),
                            b.is_waterlogged(),
                        ))
                    }
                    _ => None,
                } {
                    assert_eq!(shown, expected);
                }
                if b == Block::TintedGlass {
                    assert_eq!(shown, Block::Glass);
                }
                if b == Block::SeaLantern || matches!(b.launch_id(), 4224 | 4225 | 4228) {
                    assert_eq!(shown, Block::Glowstone);
                }
                if let Some(dir) = b.end_rod_facing() {
                    assert_eq!(shown.chain_axis(), dir.iter().position(|&v| v != 0));
                }
                if let Some(hanging) = b.lantern_hanging() {
                    let expected = if hanging || b.is_waterlogged() {
                        Block::chain(1, b.is_waterlogged())
                    } else {
                        Block::Torch
                    };
                    assert_eq!(shown, expected, "{b:?}");
                }
                if matches!(b.launch_id(), 247 | 4176) {
                    assert_eq!(shown.support(), b.support());
                }
                if b.launch_id() == 248 {
                    assert_eq!(shown, Block::RedstoneWire);
                }
                if b.launch_id() == 250 {
                    assert!(matches!(shown, Block::Flower | Block::Rose));
                }
                if b.launch_id() == 4109 {
                    assert_eq!(shown.is_lit_redstone_ore(), b.is_lit_redstone_ore());
                }
                if let Some(banner) = b.banner() {
                    let sign = shown.sign().unwrap();
                    assert_eq!(sign.mount.side(), banner.wall);
                    assert_eq!(sign.rotation, banner.rotation);
                }
                if b.is_head() {
                    assert_eq!(shown, Block::Slab);
                }
                if b.is_meadow() {
                    if let Some(n) = b.flower_count() {
                        assert_eq!(shown.litter_count(), Some(n));
                        assert_eq!(shown.plant_turn(), b.plant_turn());
                    } else {
                        assert!(matches!(
                            shown,
                            Block::TallGrass
                                | Block::Fern
                                | Block::DeadBush
                                | Block::Rose
                                | Block::Flower
                        ));
                    }
                }
                if b == Block::PowderSnow {
                    assert_eq!(shown, Block::Snow);
                }
                if b.powder_level().is_some() {
                    assert_eq!(shown, Block::Cauldron);
                }
                if b.is_straw_bed() {
                    assert_eq!(shown, Block::Bed);
                }
                if let Some(bulb) = b.copper_bulb() {
                    assert_eq!(shown == Block::Glowstone, bulb.lit);
                    assert_eq!(shown.emission() != 0, bulb.lit);
                }
                if b.copper_statue().is_some() {
                    assert_eq!(shown, Block::chain(1, b.is_waterlogged()));
                }
                if b.is_copper_chain() {
                    assert_eq!(
                        shown,
                        Block::chain(b.chain_axis().unwrap(), b.is_waterlogged())
                    );
                }
                if b.is_flower_pot() {
                    assert_eq!(
                        shown,
                        if b == Block::FlowerPot {
                            Block::BrownMushroom
                        } else {
                            Block::Flower
                        }
                    );
                }
                assert_eq!(shown.is_upper_slab(), b.is_upper_slab());
                assert_eq!(shown.is_double_slab(), b.is_double_slab());
                assert_eq!(
                    shown.stair().map(|s| (s.facing, s.upper)),
                    b.stair().map(|s| (s.facing, s.upper))
                );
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
        let (mut web, _) = join(&host, crate::TRIAL_PROTOCOL).await?;
        let (mut native, _) = Client::connect(
            Target::direct(host.address, String::new()),
            "Potter",
            dir.path(),
        )
        .await?;
        let (mut old, _) = Client::connect_version(
            Target::direct(host.address, String::new()),
            &dir.path().join("old"),
            crate::VEIN_PROTOCOL,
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
        let observed = browser::exchange_version(
            &mut web,
            Request {
                input: Input::default(),
                chat: None,
            },
            crate::TRIAL_PROTOCOL,
        )
        .await?;
        assert_eq!(observed.furnishings.pots, view);
        assert!(
            old.exchange(Input::default())
                .await?
                .furnishings
                .pots
                .is_empty()
        );
        drop((web, native, old));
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
        let (mut web, _) = join(&host, BLOCK_PROTOCOL).await?;
        let (mut native, _) = Client::connect(
            Target::direct(host.address, String::new()),
            "Cook",
            dir.path(),
        )
        .await?;
        let (mut old, _) = Client::connect_version(
            Target::direct(host.address, String::new()),
            &dir.path().join("old"),
            crate::HEIGHT_PROTOCOL,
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
        let observed = browser::exchange_version(
            &mut web,
            Request {
                input: Input::default(),
                chat: None,
            },
            BLOCK_PROTOCOL,
        )
        .await?;
        assert_eq!(observed.campfires, view);
        assert!(old.exchange(Input::default()).await?.campfires.is_empty());
        drop((web, native, old));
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
    let (mut web, welcome) = join(&host, BLOCK_PROTOCOL).await?;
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
    let f = browser::exchange_version(
        &mut web,
        Request {
            input: aimed(turn),
            chat: None,
        },
        BLOCK_PROTOCOL,
    )
    .await?;
    assert!(f.explorer.books.held.is_none());
    assert_eq!(f.explorer.books.visible[0].text, "B");
    drop((native, web));
    host.shutdown().await?;

    let host = start(root, None, Mode::Survival).await?;
    let (mut web, welcome) = join(&host, crate::HEIGHT_PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    let (mut native, _) =
        Client::connect(Target::direct(host.address, String::new()), "Writer", root).await?;
    let steal = Command::TakeBook {
        at: pos,
        expected: reading.ticket,
    };
    let f = browser::exchange_version(
        &mut web,
        Request {
            input: aimed(steal),
            chat: None,
        },
        crate::HEIGHT_PROTOCOL,
    )
    .await?;
    assert!(f.explorer.books.visible.is_empty());
    assert_eq!(patch(&f, pos), Some(Block::Bookshelf.state_id()));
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
        let (mut web, welcome) = join(&host, BLOCK_PROTOCOL).await?;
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
        let browser = browser::exchange_version(
            &mut web,
            Request {
                input: Input::default(),
                chat: None,
            },
            BLOCK_PROTOCOL,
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
async fn covered_barrel_is_shared_until_broken_and_read_only_for_older_clients() -> Result<()> {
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
    let (mut guest, _) = join(&host, BLOCK_PROTOCOL).await?;
    let (mut native, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "Keeper",
        dir.path(),
    )
    .await?;
    let (mut old, _) = Client::connect_version(
        Target::direct(host.address, String::new()),
        &dir.path().join("old"),
        crate::HEIGHT_PROTOCOL,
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
    let previous = old.exchange(press(Command::Use)).await?;
    assert_eq!(patch(&previous, SITE), Some(Block::Planks.state_id()));
    assert!(previous.chest.is_none());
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
    let second = browser::exchange_version(&mut guest, see(Command::Use), BLOCK_PROTOCOL).await?;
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
    let after = browser::exchange_version(
        &mut guest,
        see(Command::QuickMove(Slot::Chest(0))),
        BLOCK_PROTOCOL,
    )
    .await?;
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
    drop((native, guest, old));
    host.shutdown().await
}

#[tokio::test]
async fn ominous_creative_selection_requires_current_browser_and_survives_reopen() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut import = Some(World::with_generator(32, Generator::EmeraldHighlands));
    let flag = Stack {
        count: 16,
        ..Stack::ominous_banner()
    };
    let mut saved = None;
    for protocol in [
        crate::HEIGHT_PROTOCOL,
        BLOCK_PROTOCOL,
        crate::VEIN_PROTOCOL,
        crate::TRIAL_PROTOCOL,
    ] {
        let host = start(dir.path(), import.take(), Mode::Creative).await?;
        let (mut web, welcome) = join(&host, protocol).await?;
        assert!(matches!(welcome, Welcome::Ready(_)));
        for cmd in [
            Command::Inventory,
            Command::CreativeSlot(1639),
            Command::Close,
        ] {
            let frame = browser::exchange_version(
                &mut web,
                Request {
                    input: command(cmd),
                    chat: None,
                },
                protocol,
            )
            .await?;
            if matches!(cmd, Command::CreativeSlot(_)) && protocol != crate::HEIGHT_PROTOCOL {
                saved = Some(flag);
            }
            assert_eq!(
                frame.explorer.pack.items.belt[0], saved,
                "{protocol} {cmd:?}"
            );
        }
        drop(web);
        host.shutdown().await?;
    }
    Ok(())
}
