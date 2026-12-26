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
        (28, Generator::Landmarks),
        (29, Generator::NetherLandmarks),
        (30, Generator::EndIslands),
        (31, Generator::Natural),
        (32, Generator::NaturalWilderness),
        (33, Generator::NaturalNether),
        (34, Generator::NaturalEnd),
        (35, Generator::Cages),
        (36, Generator::CagesNether),
        (37, Generator::Tall),
        (38, Generator::TallWilderness),
        (39, Generator::TallNether),
        (40, Generator::TallEnd),
        (41, Generator::CopperVeins),
        (42, Generator::CopperVeinsWilderness),
        (43, Generator::NetherOres),
        (44, Generator::NetherOresWilderness),
        (45, Generator::FurnishedEnd),
        (46, Generator::Trials),
        (47, Generator::Watersheds),
        (48, Generator::WatershedsWilderness),
        (49, Generator::Void),
        (50, Generator::RegionalNether),
        (51, Generator::RegionalNetherWilderness),
        (52, Generator::RegionalEnd),
        (53, Generator::RegionalEndWilderness),
        (54, Generator::Fields),
        (55, Generator::FieldsWilderness),
    ] {
        assert_eq!(Generator::from_version(version), Some(expected));
        assert_eq!(expected as u16, version);
    }
    assert_eq!(Generator::CURRENT, Generator::Fields);
    assert_eq!(Generator::WILDERNESS, Generator::FieldsWilderness);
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
        Generator::ApiariesWilderness,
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

#[test]
fn ore_seams_keep_their_host_and_one_sided_edits_on_reload() {
    use crate::{World, lighting};
    // Real deposits crossing into adjacent columns on both axes.
    for (ore, [x, y, z], [dx, dz]) in [
        (DeepslateCoalOre, [-61, 14, -16], [0, 1]),
        (DeepslateDiamondOre, [-106, 8, 16], [0, 1]),
        (DeepslateGoldOre, [-116, 5, -64], [0, 1]),
        (DeepslateIronOre, [-160, 9, 6], [1, 0]),
        (DeepslateLapisOre, [-160, 2, -28], [1, 0]),
        (DeepslateRedstoneOre, [-112, 5, -13], [1, 0]),
        (NetherGoldOre, [-160, 102, -13], [1, 0]),
        (AncientDebris, [48, 13, -54], [1, 0]),
    ] {
        let pairs: &[_] = if matches!(ore, NetherGoldOre | AncientDebris) {
            &[
                (Generator::TallNether, Generator::NetherOres),
                (Generator::NetherQuarry, Generator::NetherOresWilderness),
            ]
        } else {
            &[
                (Generator::Tall, Generator::Trials),
                (Generator::TallWilderness, Generator::CopperVeinsWilderness),
                (Generator::Tall, Generator::CURRENT),
                (Generator::TallWilderness, Generator::WILDERNESS),
            ]
        };
        for &(old, new) in pairs {
            // Different height bands and source columns on the fresh
            // profiles. Follow each deposit to an intact crossing.
            let ([x, y, z], [dx, dz]) = if new.has_watersheds() {
                match ore {
                    DeepslateDiamondOre => ([-160, -37, -153], [1, 0]),
                    DeepslateIronOre => ([-160, -21, -151], [1, 0]),
                    DeepslateRedstoneOre => ([-149, -42, -160], [0, 1]),
                    DeepslateGoldOre => ([-160, -23, -121], [1, 0]),
                    DeepslateLapisOre => ([-150, -47, -96], [0, 1]),
                    DeepslateCoalOre => ([-118, -2, -48], [0, 1]),
                    _ => unreachable!(),
                }
            } else {
                ([x, y, z], [dx, dz])
            };
            let mut previous = World::with_generator(2, old);
            let mut world = World::with_generator(2, new);
            assert_ne!(ChunkPos::at(x, z), ChunkPos::at(x - dx, z - dz));
            for (u, v) in [(x, z), (x - dx, z - dz)] {
                let host = previous.get(u, y, v);
                assert!(match ore {
                    NetherGoldOre => host == Netherrack,
                    AncientDebris => matches!(host, Netherrack | Basalt | Blackstone),
                    _ => host == Deepslate,
                });
                assert_eq!(lighting::opacity(ore), lighting::opacity(host));
                assert_eq!(ore.emission(), 0);
                assert_eq!(world.get(u, y, v), ore);
            }
            assert!(world.set(x, y, z, Air));
            world.unload(ChunkPos::at(x, z));
            assert_eq!(world.get(x, y, z), Air);
            let mut bytes = Vec::new();
            world.snapshot().write_to(&mut bytes).unwrap();
            let mut restored = World::from_bytes(&bytes).unwrap();
            assert_eq!(restored.generator(), new);
            assert_eq!(restored.get(x - dx, y, z - dz), ore);
            assert_eq!(restored.get(x, y, z), Air);
        }
    }
}

#[test]
fn nether_ores_only_replace_eligible_rock_and_debris_stays_buried() {
    use crate::World;
    for (old, new) in [
        (Generator::TallNether, Generator::NetherOres),
        (Generator::NetherQuarry, Generator::NetherOresWilderness),
    ] {
        assert!(new.is_nether() && new.has_quarry() && !new.is_overworld());
        let mut world = World::with_generator(2, new);
        let mut counts = [0; 2];
        for (cx, cz) in [
            (-2, 5),
            (-1, 5),
            (-3, -1),
            (-3, -2),
            (0, 0),
            (5, 1),
            (6, 7),
            (8, 5),
        ] {
            let pos = ChunkPos { x: cx, z: cz };
            let before = old.column(2, pos);
            // The new Nether also grows low magma and exposed soul soil.
            // Only exempt those exact cells and retain the original ore host.
            let mut currents = before.clone();
            currents.configure_currents(2, pos, true);
            let after = new.column(2, pos);
            cells(|x, y, z| {
                let (a, b) = (before.get(x, y, z), after.get(x, y, z));
                if a == b || currents.get(x, y, z) == b {
                    return;
                }
                let (u, v) = (16 * cx + x as i32, 16 * cz + z as i32);
                if new == Generator::NetherOresWilderness && (u, y, v) == (143, 63, 86) {
                    assert_eq!((a, b), (Spawner, BlazeSpawner));
                    return;
                }
                assert!(!crate::realms::protected(2, u.into(), v.into()));
                match (a, b) {
                    (Netherrack, NetherGoldOre) if (10..=117).contains(&y) => counts[0] += 1,
                    (Netherrack | Basalt | Blackstone, AncientDebris) if (8..=119).contains(&y) => {
                        counts[1] += 1;
                        for [dx, dy, dz] in [
                            [1, 0, 0],
                            [-1, 0, 0],
                            [0, 1, 0],
                            [0, -1, 0],
                            [0, 0, -1],
                            [0, 0, 1],
                        ] {
                            assert_ne!(world.get(u + dx, y as i32 + dy, v + dz), Air);
                        }
                    }
                    _ => panic!("unexpected {a:?} -> {b:?} at {u}/{y}/{v}"),
                }
            });
        }
        assert!(counts.iter().all(|&n| n > 0));
    }
}

#[test]
fn legacy_wilderness_fortress_keeps_its_blaze_without_adding_landmarks() {
    let seed = 2;
    let [x, y, z] = [143, 63, 86];
    let g = Generator::CopperVeinsWilderness.nether();
    assert_eq!(g, Generator::NetherOresWilderness);
    let mut old = crate::World::with_generator(seed, Generator::NetherQuarry);
    let mut new = crate::World::with_generator(seed, g);
    assert!(crate::structures::sites_in(g, seed, ChunkPos::at(x, z)).is_empty());
    assert_eq!(old.get(x, y, z), Spawner);
    assert_eq!(new.get(x, y, z), BlazeSpawner);
    assert!(g.has_configured_cages());
    assert!(
        new.spawners_near([x, y, z].map(|p| p as f32))
            .any(|cage| cage == ([x, y, z], BlazeSpawner))
    );
}

#[test]
fn tall_shafts_expose_transition_ores_even_below_y_ten() {
    for g in [Generator::Trials, Generator::CopperVeinsWilderness] {
        let mut w = crate::World::with_generator(2, g);
        // Only the buried lapis batch reaches this gallery wall.
        assert_eq!(w.get(152, 1, -41), Air);
        assert_eq!(w.get(152, 1, -42), Deepslate);
        // The adjacent column supplies an open face at x=64.
        assert_eq!(w.get(63, 9, -54), Deepslate);
        assert_eq!(w.get(64, 9, -54), Air);
        // Two exposed gold cells roll 42 and 75 against a 50% discard.
        for y in [6, 7] {
            assert_eq!(w.get(9, y, 84), Air);
        }
        assert_eq!(w.get(10, 6, 84), Deepslate);
        assert_eq!(w.get(10, 7, 84), DeepslateGoldOre);
    }
}

#[test]
fn old_transition_ores_and_fresh_rock_border_the_neighboring_gallery() {
    let mut old = crate::World::with_generator(2, Generator::Trials);
    // Keep the previous profile’s gallery samples as well as the new pairs.
    assert_eq!(old.get(-206, 3, -17), DeepslateLapisOre);
    assert_eq!(old.get(-211, 1, -32), DeepslateGoldOre);
    // The early profile keeps its veins. The same locations in the fresh
    // region expose both rock types along the new gallery.
    for (ore, [x, y, z], [dx, dz], expected) in [
        (DeepslateLapisOre, [21, 4, 304], [0, -1], Deepslate),
        (DeepslateCoalOre, [162, 6, -129], [0, 1], Stone),
        (DeepslateGoldOre, [-135, 1, -544], [0, -1], Deepslate),
        (DeepslateGoldOre, [141, 8, -123], [1, 0], Stone),
    ] {
        assert_eq!(old.get(x, y, z), ore);
        if dz != 0 {
            assert_ne!(ChunkPos::at(x, z), ChunkPos::at(x, z + dz));
        }
        for g in [Generator::Watersheds, Generator::WatershedsWilderness] {
            let mut w = crate::World::with_generator(2, g);
            assert_eq!(w.get(x, y, z), expected);
            assert_eq!(w.get(x + dx, y, z + dz), Air);
        }
    }
}

#[test]
fn fresh_dunes_keep_their_color_and_cement_only_the_overhang() {
    use crate::climate::Habitat;
    for g in [Generator::Watersheds, Generator::WatershedsWilderness] {
        let mut w = crate::World::with_generator(64, g);
        assert_eq!(w.habitat(-4440, 75, 3736), Habitat::Desert);
        for y in 72..=75 {
            assert_eq!(w.get(-4440, y, 3736), Sand);
        }
        assert_eq!(w.get(-4904, 65, 4488), Sandstone);
        assert_eq!(w.get(-4904, 64, 4488), Air);
        assert_eq!(w.habitat(-976, 105, -693), Habitat::Badlands);
        assert_eq!(w.get(-976, 105, -693), RedSand);
        assert_eq!(w.get(-976, 104, -693), YellowTerracotta);
    }
}
