use super::*;
use crate::{ChestSource, strongholds};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn a_lens_straddling_each_border_matches_a_single_unbounded_feature() {
    let radius = [7, 4, 5];
    // Cover the four quadrants at zero and seams on both sides of it.
    for (x0, z0) in [(-32, -16), (0, 0), (32, 16), (16, -32), (-16, 32)] {
        for (x, z) in [(x0, z0), (x0 - 1, z0 - 1), (x0 - 1, z0), (x0, z0 - 1)] {
            let anchor = ChunkPos::at(x, z);
            let mut observed = BTreeSet::new();
            for i in -1..=0 {
                for j in -1..=0 {
                    let pos = ChunkPos {
                        x: x0 / 16 + i,
                        z: z0 / 16 + j,
                    };
                    sources(pos, |ox, oz, dx, dz| {
                        if (ox, oz) != (i64::from(anchor.x), i64::from(anchor.z)) {
                            return;
                        }
                        let cx = dx + i64::from(x.rem_euclid(16));
                        let cz = dz + i64::from(z.rem_euclid(16));
                        lens([cx, 42, cz], radius, |u, v, w, _| {
                            assert!(observed.insert((
                                pos.x * 16 + u as i32 - x,
                                v as i32 - 42,
                                pos.z * 16 + w as i32 - z
                            )));
                        });
                    });
                }
            }
            let mut expected = BTreeSet::new();
            for a in -7..=7 {
                for b in -4..=4 {
                    for c in -5..=5 {
                        if a * a * 400 + b * b * 1225 + c * c * 784 <= 19600 {
                            expected.insert((a, b, c));
                        }
                    }
                }
            }
            assert_eq!(observed, expected);
        }
    }
}

#[test]
fn new_generators_keep_every_older_id_and_are_selected_explicitly() {
    for (version, expected) in [
        (17, Generator::Quarry),
        (18, Generator::QuarryWilderness),
        (19, Generator::NetherQuarry),
        (20, Generator::Bamboo),
        (21, Generator::BambooWilderness),
        (22, Generator::LushCaves),
        (23, Generator::LushCavesWilderness),
        (24, Generator::Reefs),
        (25, Generator::ReefsWilderness),
        (26, Generator::Apiaries),
        (27, Generator::ApiariesWilderness),
    ] {
        assert_eq!(Generator::from_version(version), Some(expected));
        assert_eq!(expected as u16, version);
    }
    assert_eq!(Generator::CURRENT, Generator::Tall);
    assert_eq!(Generator::WILDERNESS, Generator::TallWilderness);
    for home in [
        Generator::Quarry,
        Generator::QuarryWilderness,
        Generator::Bamboo,
        Generator::BambooWilderness,
        Generator::LushCaves,
        Generator::LushCavesWilderness,
        Generator::Reefs,
        Generator::ReefsWilderness,
        Generator::Apiaries,
        Generator::NaturalWilderness,
    ] {
        assert!(home.is_overworld() && home.has_quarry() && home.has_woodlands());
        assert_eq!(home.nether(), Generator::NetherQuarry);
        assert!(home.nether().is_nether() && !home.nether().is_overworld());
    }
    for v in 1..=16 {
        let g = Generator::from_version(v).expect("old generation ID");
        assert_eq!(g as u16, v);
        if g.is_overworld() {
            assert_eq!(
                g.nether(),
                if v >= 14 {
                    Generator::NetherGroves
                } else {
                    Generator::Nether
                }
            );
        }
        assert!(!g.has_quarry());
        let a = g.column(9472, ChunkPos { x: -1, z: 1 });
        cells(|x, y, z| assert!(!a.get(x, y, z).is_quarry()));
    }
}

fn cells(mut visit: impl FnMut(usize, usize, usize)) {
    for z in 0..WIDTH {
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                visit(x, y, z);
            }
        }
    }
}

#[test]
fn rock_replaces_only_plain_substrate_and_retains_ore_air_and_chest_provenance() {
    let seed = 9472;
    let mut counts = BTreeMap::new();
    let mut chests = 0;
    let mut longest = 0;
    for (previous, quarry) in [
        (Generator::Woodlands, Generator::Quarry),
        (Generator::WoodlandsWilderness, Generator::QuarryWilderness),
    ] {
        let mut positions = vec![ChunkPos { x: 0, z: 0 }, ChunkPos { x: -1, z: -1 }];
        for [x, z] in strongholds(seed) {
            positions.push(ChunkPos::at(x + 9, z + 19));
        }
        // Sample the same dispersed locations on both sides of X/Z.
        positions.extend((-36..36).map(|i| ChunkPos {
            x: 5 * i,
            z: 11 * i - 7,
        }));
        for pos in positions {
            let old = previous.column(seed, pos);
            let new = quarry.column(seed, pos);
            cells(|x, y, z| {
                let a = old.get(x, y, z);
                let b = new.get(x, y, z);
                if a == Chest {
                    let from = old.chest_source(x, y as i32, z);
                    assert_eq!(from, new.chest_source(x, y as i32, z));
                    if from == Some(ChestSource::Stronghold) {
                        chests += 1;
                    }
                }
                if a == b {
                    return;
                }
                assert!(
                    matches!(
                        (a, b),
                        (
                            Stone,
                            Andesite
                                | Granite
                                | Diorite
                                | Deepslate
                                | Tuff
                                | Calcite
                                | SmoothBasalt
                        ) | (Sand, RedSand | RedSandstone | Terracotta)
                    ),
                    "{pos:?} {x},{y},{z}: {a:?} to {b:?}"
                );
                *counts.entry(b.state_id()).or_insert(0) += 1;
                if b == RedSand {
                    assert!(new.get(x, y - 1, z).is_solid());
                    let run = (x..WIDTH)
                        .take_while(|&u| new.get(u, y, z) == RedSand)
                        .count();
                    longest = longest.max(run);
                }
            });
        }
    }
    eprintln!("Surface red sand longest run {longest} across {chests} stronghold chests");
    for rock in [
        Granite,
        Diorite,
        Andesite,
        RedSand,
        Deepslate,
        Tuff,
        Calcite,
        SmoothBasalt,
    ] {
        let n = counts.get(&rock.state_id()).copied().unwrap_or(0);
        eprintln!("{rock:?} {n}");
        assert!(n > 0, "missing {rock:?}");
    }
    assert!(longest >= 5);
    assert_eq!(chests, 3);
}

#[test]
fn nether_retains_fortress_air_lava_and_living_surfaces() {
    let seed = 9472;
    let mut counts = BTreeMap::new();
    let mut preserved = 0;
    let mut air = 0;
    let mut spawners = 0;
    let mut growth = 0;
    let mut vines = 0;
    let mut positions = BTreeSet::new();
    // Include a spawner, both directions of the raised bridge and the central room.
    for grid in -1..=1 {
        let h = hash(seed ^ 890, grid, 0, grid);
        let x = grid * 240 + 80 + (h % 61) as i64;
        let z = grid * 240 + 80 + ((h >> 8) % 61) as i64;
        for k in (-40..=40).step_by(8).chain([39]) {
            positions.insert(ChunkPos::at((x + k) as i32, z as i32));
            positions.insert(ChunkPos::at(x as i32, (z + k) as i32));
        }
    }
    positions.extend((-104..104).map(|i| ChunkPos {
        x: 3 * i,
        z: 7 * i - 4,
    }));
    for pos in positions {
        let old = Generator::NetherGroves.column(seed, pos);
        let new = Generator::NetherQuarry.column(seed, pos);
        cells(|x, y, z| {
            let a = old.get(x, y, z);
            let b = new.get(x, y, z);
            let wx = i64::from(pos.x) * 16 + x as i64;
            let wz = i64::from(pos.z) * 16 + z as i64;
            if crate::realms::protected(seed, wx, wz) {
                assert_eq!(a, b, "fortress envelope {wx} {y} {wz}");
            }
            if matches!(a.launch_id(), 157 | 158) || matches!(a, CrimsonStem | WarpedStem) {
                assert_eq!(a, b, "living Nether surface {wx} {y} {wz}");
                growth += 1;
                if a.nether_vine() != 0 {
                    vines += 1;
                }
            }
            if a == Spawner {
                spawners += 1;
            }
            if a == Lava {
                preserved += 1;
            }
            if a == Air && (61..69).contains(&y) && crate::realms::protected(seed, wx, wz) {
                assert_eq!(b, Air);
                air += 1;
            }
            if a == b {
                return;
            }
            *counts.entry(b.state_id()).or_insert(0) += 1;
            match a {
                Netherrack => {
                    assert!(matches!(b, Basalt | Blackstone | NetherQuartzOre));
                    if b == NetherQuartzOre {
                        assert!((10..=117).contains(&y));
                    }
                }
                Air => {
                    assert!(!crate::realms::protected(seed, wx, wz));
                    assert!((33..=63).contains(&y));
                    assert!(matches!(
                        b,
                        Blackstone
                            | PolishedBlackstoneBricks
                            | ChiseledPolishedBlackstone
                            | GildedBlackstone
                            | CrackedPolishedBlackstoneBricks
                    ));
                }
                _ => panic!("Unexpected {pos:?} {x} {y} {z} {a:?} to {b:?}"),
            }
        });
    }
    eprintln!("Preserved {air} protected air cells, {spawners} spawners, {preserved} lava");
    eprintln!("Preserved {growth} grove blocks including {vines} Nether vines");
    assert!(air > 0 && preserved > 0 && growth > 0 && vines > 0);
    assert!(spawners >= 3);
    for rock in [Blackstone, Basalt, NetherQuartzOre, GildedBlackstone] {
        let n = counts.get(&rock.state_id()).copied().unwrap_or(0);
        eprintln!("{rock:?} {n}");
        assert!(n > 0, "missing {rock:?}");
    }
}

#[test]
fn delta_spans_match_the_lens_with_protection_overlap_and_clipping() {
    // The earlier pointwise algorithm is a reference for the masked rows.
    let allowed: [u16; WIDTH] = std::array::from_fn(|z| u16::MAX ^ (1 << z));
    let mut open = vec![allowed; HEIGHT];
    let mut pointwise = vec![allowed; HEIGHT];
    let mut expected = Vec::new();
    let mut actual = Vec::new();
    for r in 3..=7 {
        for cy in [0, 1, 15, 16, 63, 64, 112, 126, 127] {
            for [cx, cz] in [
                [-r, 0],
                [0, -r],
                [0, 0],
                [3, 4],
                [6, 7],
                [8, 6],
                [14, 14],
                [16, 14],
                [14, 16],
                [15 + r, 15 + r],
                [-r - 1, 0],
                [0, 16 + r],
            ] {
                let center = [cx, cy, cz];
                expected.clear();
                actual.clear();
                lens(center, [r; 3], |x, y, z, _| {
                    let bit = 1u16 << x;
                    if pointwise[y][z] & bit != 0 {
                        pointwise[y][z] &= !bit;
                        expected.push((x, y, z));
                    }
                });
                sphere(center, r, &mut open, |x, y, z| actual.push((x, y, z)));
                expected.sort_unstable();
                actual.sort_unstable();
                assert_eq!(expected, actual, "center {center:?} radius {r}");
            }
        }
        assert_eq!(open, pointwise);
        open.fill(allowed);
        pointwise.fill(allowed);
    }
}
