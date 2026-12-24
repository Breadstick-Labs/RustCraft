use super::*;
use crate::{Generator, World, climate::Biome};
use Block::*;

fn stone() -> Column {
    let mut column = Column::empty();
    for z in 0..WIDTH {
        for x in 0..WIDTH {
            column.fill_vertical(x, z, HEIGHT, |_| Stone);
        }
    }
    column
}
fn plain(height: i32) -> [[Surface; WIDTH]; WIDTH] {
    [[Surface {
        biome: Biome::Plains,
        height,
    }; WIDTH]; WIDTH]
}

#[test]
fn both_deposits_coexist_at_signed_seams_with_reserved_gaps() {
    let roof = plain(127);
    // Independent counts on an uninterrupted stone bed. Of the 183 cluster
    // cells aimed at x = -1, 29 must yield to the vein, including 22 that
    // looked like uninterrupted stone after its granite and ore were placed.
    for (x, expected) in [
        (-2, [296, 62 + 137, 1]),
        (-1, [418, 96 + 154, 4]),
        (0, [454, 126 + 148, 1]),
        (1, [373, 104 + 132, 1]),
    ] {
        let mut col = stone();
        place(2, &mut col, ChunkPos { x, z: 5 }, &roof, false);
        let mut counts = [0; 3];
        for y in 0..HEIGHT {
            for z in 0..WIDTH {
                for x in 0..WIDTH {
                    match col.get(x, y, z) {
                        Granite => counts[0] += 1,
                        CopperOre => counts[1] += 1,
                        RawCopperBlock => counts[2] += 1,
                        Stone => {}
                        other => panic!("unexpected deposit {other:?}"),
                    }
                }
            }
        }
        assert_eq!(counts, expected);
    }
}

#[test]
fn cluster_sides_use_the_actual_host_and_clip_at_the_floor() {
    let roof = plain(90);
    let rock = Rock {
        seed: 77,
        x0: -32,
        z0: 80,
        surfaces: &roof,
        layered: false,
    };
    for (host, expected) in [
        (Stone, CopperOre),
        (Diorite, CopperOre),
        (Granite, CopperOre),
        (Andesite, CopperOre),
        (Deepslate, DeepslateCopperOre),
        (Tuff, CopperOre),
        (Air, Air),
        (Bedrock, Bedrock),
        (GoldOre, GoldOre),
        (Chest, Chest),
        (Water, Water),
        (Lava, Lava),
        (Calcite, Calcite),
        (StoneBricks, StoneBricks),
    ] {
        let mut col = Column::empty();
        col.set(12, 30, 3, host);
        rock.cluster(&mut col, None, -2, 5, 0);
        assert_eq!(col.get(12, 30, 3), expected);
    }
    let mut floor = stone();
    Rock { seed: 376, ..rock }.cluster(&mut floor, None, -2, 5, 0);
    assert_eq!(
        [0, 1, 2, 3].map(|y| floor.get(4, y, 10)),
        [Stone, CopperOre, CopperOre, Stone]
    );
}

// Spawn, the former route, a copper-rich region and signed borders.
const SAMPLES: [(i32, i32); 12] = [
    (-2, 5),
    (-1, 5),
    (0, 5),
    (1, 5),
    (-1, -1),
    (0, 0),
    (1, 0),
    (3, 0),
    (5, 1),
    (-3, -4),
    (32, -8),
    (-35, 6),
];

#[test]
fn natural_generation_keeps_its_original_state_bytes() {
    use sha2::{Digest, Sha256};
    for (version, expected) in [
        (
            31,
            "040cc05d646d8d3cc25531a40051f359cc6d4d9420d22174a3c7485de4eb19be",
        ),
        (
            32,
            "cc0486c95aec1f30fbbfe30e9219d5b10a1b85d141120cbd7cc6ab2790918430",
        ),
        (
            33,
            "101670736cd0ac432cfce5615f35b7f45cc3ca81eca716e4f476d06431ab1b73",
        ),
        (
            34,
            "78b2d827a3b3502c562f2eaee4d9c41ffe074304216e76d65a5d2eee4d6aaa8d",
        ),
    ] {
        let g = Generator::from_version(version).unwrap();
        let mut digest = Sha256::new();
        for (x, z) in SAMPLES {
            let c = g.column(2, ChunkPos { x, z });
            for lx in 0..WIDTH {
                for lz in 0..WIDTH {
                    for y in 0..HEIGHT {
                        digest.update(c.get(lx, y, lz).state_id().to_le_bytes());
                    }
                }
            }
        }
        assert_eq!(format!("{:x}", digest.finalize()), expected, "{g:?}");
    }
}

#[test]
fn old_world_snapshots_keep_their_generator_and_edited_cells() {
    for version in 1..=40 {
        let old = Generator::from_version(version).unwrap();
        assert!(!old.has_copper_veins());
        let mut w = World::with_generator(2, old);
        w.set(-15, 23, 85, RawCopperBlock);
        let mut bytes = Vec::new();
        w.snapshot().write_to(&mut bytes).unwrap();
        let mut restored = World::from_bytes(&bytes).unwrap();
        assert_eq!(restored.generator(), old);
        assert_eq!(restored.get(-15, 23, 85), RawCopperBlock);
    }
}

#[test]
fn signed_galleries_preserve_tall_caves_and_match_each_ore_to_its_host() {
    let mut counts = [0u32; 6];
    for (x, z) in SAMPLES {
        let pos = ChunkPos { x, z };
        let old = Generator::TallWilderness.column(2, pos);
        let current = Generator::CopperVeinsWilderness.column(2, pos);
        for y in -64..0 {
            for z in 0..WIDTH {
                for x in 0..WIDTH {
                    let a = old.get_signed(x, y, z);
                    let b = current.get_signed(x, y, z);
                    match (a, b) {
                        (DiamondOre, DeepslateDiamondOre) => counts[0] += 1,
                        (RedstoneOre, DeepslateRedstoneOre) => counts[1] += 1,
                        (LapisOre, DeepslateLapisOre) => counts[2] += 1,
                        (GoldOre, DeepslateGoldOre) => counts[3] += 1,
                        (IronOre, DeepslateIronOre) => counts[4] += 1,
                        (Tuff | Deepslate, DeepslateCopperOre) if y >= -16 => counts[5] += 1,
                        _ => assert_eq!(a, b, "{pos:?} at {x}/{y}/{z}"),
                    }
                }
            }
        }
    }
    assert!(counts.iter().all(|&n| n > 0), "{counts:?}");
}

#[test]
fn trials_keep_the_veins_below_the_new_cave_decorations() {
    let mut kinds = [0; 3];
    for (x, z) in SAMPLES {
        let pos = ChunkPos { x, z };
        let old = Generator::CopperVeins.column(2, pos);
        let next = Generator::Trials.column(2, pos);
        for z in 0..WIDTH {
            for x in 0..WIDTH {
                for y in Generator::Trials.min_y()..HEIGHT as i32 {
                    let block = old.get_signed(x, y, z);
                    let index = match block {
                        CopperOre => 0,
                        DeepslateCopperOre => 1,
                        RawCopperBlock => 2,
                        _ => continue,
                    };
                    assert_eq!(next.get_signed(x, y, z), block, "{pos:?} {x}/{y}/{z}");
                    kinds[index] += 1;
                }
            }
        }
    }
    assert!(kinds.into_iter().all(|count| count > 0));
}

#[test]
fn new_columns_change_only_eligible_rock_and_edits_survive_regeneration() {
    for (old, new) in [
        (Generator::Tall, Generator::CopperVeins),
        (Generator::TallWilderness, Generator::CopperVeinsWilderness),
    ] {
        let mut kinds = [0; 4];
        let mut mined = None;
        let mut world = World::with_generator(2, new);
        assert_eq!(old.spawn(2), new.spawn(2));
        assert_eq!(old.nether().spawn(2), new.nether().spawn(2));
        assert_eq!(old.end().spawn(2), new.end().spawn(2));
        assert_eq!(old.structures(), new.structures());
        for (cx, cz) in SAMPLES {
            let pos = ChunkPos { x: cx, z: cz };
            let before = old.column(2, pos);
            let after = world.column(pos);
            assert!(before.bee_nests(pos).eq(after.bee_nests(pos)));
            for z in 0..WIDTH {
                for x in 0..WIDTH {
                    let wx = cx * 16 + x as i32;
                    let wz = cz * 16 + z as i32;
                    let base = old.base_surface(2, wx.into(), wz.into());
                    let next = new.base_surface(2, wx.into(), wz.into());
                    assert_eq!((base.height, base.biome), (next.height, next.biome));
                    let roof = base.height;
                    for y in 0..HEIGHT {
                        let a = before.get(x, y, z);
                        let b = after.get(x, y, z);
                        assert_eq!(
                            before.chest_source(x, y as i32, z),
                            after.chest_source(x, y as i32, z)
                        );
                        if a == b {
                            continue;
                        }
                        assert!((0..=roof - 4).contains(&(y as i32)));
                        assert!(wx.abs().max(wz.abs()) > 16);
                        match (a, b) {
                            (Stone | Diorite | Andesite | Granite | Tuff, CopperOre) => {
                                kinds[0] += 1;
                                mined = Some((wx, y as i32, wz));
                            }
                            (Deepslate, DeepslateCopperOre) => kinds[1] += 1,
                            (
                                Deepslate,
                                DeepslateCoalOre | DeepslateDiamondOre | DeepslateGoldOre
                                | DeepslateIronOre | DeepslateLapisOre | DeepslateRedstoneOre,
                            ) if y <= 15 => {}
                            (Stone | Diorite | Andesite, Granite) if y <= VEIN_TOP => kinds[2] += 1,
                            (Stone | Diorite | Andesite | Granite, RawCopperBlock)
                                if y <= VEIN_TOP =>
                            {
                                kinds[3] += 1
                            }
                            other => panic!("unexpected replacement {other:?} at {wx}/{y}/{wz}"),
                        }
                    }
                }
            }
        }
        assert!(kinds.iter().all(|&n| n > 0), "{new:?} {kinds:?}");
        let (x, y, z) = mined.unwrap();
        assert!(world.set(x, y, z, Air));
        world.unload(ChunkPos::at(x, z));
        assert_eq!(world.get(x, y, z), Air);
        let mut bytes = Vec::new();
        world.snapshot().write_to(&mut bytes).unwrap();
        let mut after = World::from_bytes(&bytes).unwrap();
        assert_eq!(after.generator(), new);
        assert_eq!(after.get(x, y, z), Air);
        assert_eq!(World::with_generator(2, new).get(x, y, z), CopperOre);
    }
}

#[test]
fn layered_ore_uses_the_local_stone_and_keeps_the_quarry_edges() {
    let surfaces = plain(90);
    let rock = Rock {
        seed: 64,
        x0: -80,
        z0: 60,
        surfaces: &surfaces,
        layered: true,
    };
    let mut c = Column::empty_for(Generator::Watersheds);
    for (y, host, expect) in [
        (-17, Deepslate, Deepslate),
        (-16, Deepslate, DeepslateCopperOre),
        (0, Tuff, DeepslateCopperOre),
        (3, Tuff, DeepslateCopperOre),
        (4, Tuff, CopperOre),
        (5, Granite, CopperOre),
        (6, Water, Water),
        (7, GoldOre, GoldOre),
        (86, Stone, CopperOre),
        (87, Stone, Stone),
    ] {
        c.set_signed(5, y, 3, host);
        rock.deposit(&mut c, None, [5, i64::from(y), 3]);
        assert_eq!(c.get_signed(5, y, 3), expect);
    }
    c.set_signed(5, 0, 3, Tuff);
    Rock {
        layered: false,
        ..rock
    }
    .deposit(&mut c, None, [5, 0, 3]);
    assert_eq!(c.get_signed(5, 0, 3), CopperOre);
}

#[test]
fn layered_deposits_taper_within_the_neighbor_search_radius() {
    let mut cells = [0, 0];
    for i in 0..512 {
        for (j, large) in [false, true].into_iter().enumerate() {
            let mut seen = std::collections::BTreeSet::new();
            nodule(
                [0, 0, 0],
                large,
                |lane| hash(64 ^ lane, -1, i, 0),
                |p| {
                    let [x, y, z] = p;
                    assert!(x.abs().max(z.abs()) <= 3 && y.abs() <= 2);
                    assert!(seen.insert(p));
                },
            );
            assert!(!seen.is_empty());
            cells[j] += seen.len();
        }
    }
    assert!((8 * 512..9 * 512).contains(&cells[0]));
    assert!((32 * 512..34 * 512).contains(&cells[1]));
}

#[test]
fn fresh_dripstone_deposit_crosses_a_signed_border_and_preserves_a_mined_cell() {
    for g in [Generator::Watersheds, Generator::WatershedsWilderness] {
        let mut w = World::with_generator(64, g);
        let (x, y, z) = (-7856, 58, -8046);
        for a in [x, x - 1] {
            assert_eq!(w.habitat(a, y, z), Habitat::DripstoneCaves);
            assert_eq!(w.get(a, y, z), CopperOre);
        }
        assert!(w.set(x, y, z, Air));
        let mut bytes = Vec::new();
        w.snapshot().write_to(&mut bytes).unwrap();
        let mut restored = World::from_bytes(&bytes).unwrap();
        assert_eq!(restored.get(x - 1, y, z), CopperOre);
        assert_eq!(restored.get(x, y, z), Air);
    }
}

#[test]
fn fresh_lodes_leave_both_metal_and_gangue_around_raw_blocks() {
    for (raw, [x, y, z], host, ore) in [
        (RawCopperBlock, [929, 9, -4108], Granite, CopperOre),
        (RawIronBlock, [3512, -49, -3668], Tuff, DeepslateIronOre),
    ] {
        for g in [Generator::Watersheds, Generator::WatershedsWilderness] {
            let mut w = World::with_generator(3905553, g);
            assert_eq!(w.get(x, y, z), raw);
            let (mut host_cells, mut ore_cells) = (0, 0);
            for i in x - 3..=x + 3 {
                for j in y - 3..=y + 3 {
                    for k in z - 3..=z + 3 {
                        let b = w.get(i, j, k);
                        host_cells += usize::from(b == host);
                        ore_cells += usize::from(b == ore);
                    }
                }
            }
            assert!(
                host_cells >= 4 && ore_cells >= 2,
                "{raw:?}: {host_cells} host, {ore_cells} ore"
            );
            assert!(w.set(x, y, z, Air));
            w.unload(ChunkPos::at(x, z));
            let mut bytes = vec![];
            w.snapshot().write_to(&mut bytes).unwrap();
            assert_eq!(World::from_bytes(&bytes).unwrap().get(x, y, z), Air);
        }
    }
}
