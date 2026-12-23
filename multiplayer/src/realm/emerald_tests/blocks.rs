//! The new palette and its compact transport share the chest scene layout.
//! A client with an earlier palette must receive its own geometry on each tick.
use super::*;
use crate::{BLOCK_PROTOCOL, CHEST_PROTOCOL};
use rustcraft_survival::ItemSet;

#[tokio::test]
async fn added_blocks_cross_chunk_seams_on_native_and_five_browser_protocols() -> Result<()> {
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
                    116 + 3 * (i / 720) as i32,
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
    // Reconnect to the same world on each negotiated palette.
    let mut import = Some(world);
    for protocol in [
        CHEST_PROTOCOL,
        crate::NATURAL_PROTOCOL,
        crate::CAGE_PROTOCOL,
        crate::HEIGHT_PROTOCOL,
        BLOCK_PROTOCOL,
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
            for peer in r.online.values_mut() {
                peer.relocate([15.5, 117., 6.5]);
            }
        })
        .await;
        let browser = browser::exchange_version(
            &mut web,
            Request {
                input: Input::default(),
                chat: None,
            },
            protocol,
        )
        .await?;
        let current = native.exchange(Input::default()).await?;
        assert_eq!(current.explorer.item_set, ItemSet::Current);
        let latest = protocol == BLOCK_PROTOCOL;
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
                assert_eq!(shown.is_waterlogged(), b.is_waterlogged());
                assert_eq!(shown.is_wall(), b.is_wall());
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
                    4249 => Some(Block::chain(1, b.is_waterlogged())),
                    4234 | 4236 => Some(Block::PurpleTerracotta),
                    4235 | 4237..=4239 => {
                        let dir = b.amethyst_facing().unwrap();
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
