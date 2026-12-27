use super::*;
use crate::World;

#[test]
fn studio_matches_real_starts_in_every_touched_chunk() {
    assert_eq!(catalog().len(), 38);
    let mut total = 0;
    for &k in catalog() {
        let view = preview(k);
        let [a, b, c] = view.origin;
        assert!(!view.blocks.is_empty(), "{k:?}");
        for (point, width, depth) in [(view.interior, 7, 3), (view.focus, 3, 2)] {
            assert!(
                view.blocks
                    .iter()
                    .any(|([x, y, z], _)| (x - point[0]).abs() <= width
                        && (-depth..=0).contains(&(y - point[1]))
                        && (-1..=width).contains(&(z - point[2]))),
                "{k:?} empty cut at {point:?}"
            );
        }
        if k == Kind::EndFountain {
            assert!(view.blocks.contains(&([0, 4, 0], Block::DragonEgg)));
            assert!(view.blocks.iter().any(|(_, b)| *b == Block::EndPortal));
            continue;
        }
        let s = plan::example(k);
        let mut world = World::with_generator(view.seed, k.generator());
        let mut chests = 0;
        let mut chunks = std::collections::HashSet::new();
        // Ask for columns in the opposite order from the Studio pass.
        for &([x, y, z], mat) in view.blocks.iter().rev() {
            let cell = [x + a, y + b, z + c];
            let [u, v, w] = cell;
            let pos = ChunkPos::at(u, w);
            if chunks.insert(pos) {
                assert!(
                    sites_in(k.generator(), view.seed, pos).contains(&s),
                    "{k:?} missing start at {pos:?}"
                );
            }
            assert_eq!(world.get(u, v, w), mat, "{k:?} at {cell:?}");
            if mat.launch_id() == Block::EnderChest.launch_id() {
                assert_eq!(world.chest_source(cell), None);
            } else if mat.is_chest() {
                chests += 1;
                let expected = match k {
                    Kind::Mineshaft => ChestSource::Mine,
                    Kind::Stronghold => ChestSource::Stronghold,
                    Kind::MonsterRoom => ChestSource::Dungeon,
                    _ => ChestSource::Landmark(k),
                };
                assert_eq!(
                    world.chest_source(cell),
                    Some(expected),
                    "{k:?} at {cell:?}"
                );
            }
        }
        total += view.blocks.len();
        println!(
            "{k:?} {:?} {} columns {} blocks {chests} chests",
            view.origin,
            chunks.len(),
            view.blocks.len()
        );
    }
    println!("{total} preview cells verified");
}

#[test]
fn mines_cannot_erase_dungeon_cages_on_new_saves() {
    for (seed, x, y, z) in [
        (9686313552516895981u64, 2037, 31, -2054),
        (11429614278822022938, 1966, 24, 2021),
    ] {
        let mut old = World::with_generator(seed, Generator::Apiaries);
        assert_eq!(old.get(x, y, z), Block::Air);
        let mut prior = World::with_generator(seed, Generator::Cages);
        assert!(prior.get(x, y, z).configured_spawner());
        let mut world = World::with_generator(seed, Generator::Trials);
        let [_, y, _] = sites_in(Generator::Trials, seed, ChunkPos::at(x, z))
            .into_iter()
            .find(|s| s.kind == Kind::MonsterRoom && s.origin[0] == x && s.origin[2] == z)
            .unwrap()
            .origin;
        let y = y + 1;
        assert!(world.get(x, y, z).configured_spawner());
        assert_eq!(
            world.chest_source([x + 3, y, z]),
            Some(ChestSource::Dungeon)
        );
    }
}

#[test]
fn furnished_sites_inherit_natural_layouts_and_keep_their_material_version() {
    for &kind in catalog() {
        let site = plan::legacy_example(kind);
        let current = site.generator;
        let previous = match kind.profile().generator {
            Generator::NaturalNether => Generator::TallNether,
            Generator::NaturalEnd => Generator::TallEnd,
            _ => Generator::Tall,
        };
        assert_eq!(site.generator, current);
        assert!(current.has_furnished_landmarks());
        assert!(!previous.has_furnished_landmarks());
        assert_eq!(current.landmark_layout(), previous.landmark_layout());
        if kind == Kind::EndFountain {
            continue; // Triggered by the fight.
        }
        let [x, _, z] = site.origin;
        let pos = ChunkPos::at(x, z);
        let old = sites_in(previous, view::SEED, pos);
        let new = sites_in(current, view::SEED, pos);
        assert!(new.contains(&site));
        assert_eq!(old.len(), new.len());
        for (a, b) in old.into_iter().zip(new) {
            assert_eq!(a.radius(), b.radius());
            assert_eq!(
                Site {
                    generator: current,
                    ..a
                },
                b
            );
        }
    }
}

#[test]
fn versions_preserve_destinations_and_wilderness() {
    for g in (1..=55).filter_map(Generator::from_version) {
        assert_eq!(g.has_fields(), matches!(g as u16, 54 | 55));
        assert_eq!(g.has_watershed_structures(), matches!(g as u16, 47 | 54));
        assert_eq!(
            g.has_copper_veins(),
            matches!(g as u16, 41 | 42 | 46..=48 | 54 | 55)
        );
        assert_eq!(
            g.has_furnished_landmarks(),
            matches!(g as u16, 41 | 43 | 45..=47 | 50 | 52 | 54)
        );
    }
    for (old, new) in [
        (Generator::Watersheds, Generator::Fields),
        (Generator::WatershedsWilderness, Generator::FieldsWilderness),
    ] {
        assert_eq!(new.nether(), old.nether());
        assert_eq!(new.end(), old.end());
        assert_eq!(new.structures(), old.structures());
        assert_eq!(new.spawn(42), old.spawn(42));
        assert!(new.strongholds(42).eq(old.strongholds(42)));
    }
    for g in [
        Generator::Landmarks,
        Generator::NetherLandmarks,
        Generator::EndIslands,
        Generator::NaturalNether,
        Generator::NaturalEnd,
    ] {
        assert_eq!(Some(g), Generator::from_version(g as u16));
    }
    for g in [Generator::Apiaries, Generator::NaturalWilderness] {
        assert_eq!(g.end(), Generator::End);
        assert_eq!(g.nether(), Generator::NetherQuarry);
        assert!(sites_in(g, 42, ChunkPos::at(26, -2)).is_empty());
    }
    assert_eq!(Generator::Landmarks.end(), Generator::EndIslands);
    assert_eq!(Generator::Cages.end(), Generator::NaturalEnd);
    assert_eq!(Generator::Tall.end(), Generator::TallEnd);
    assert_eq!(Generator::Cages.nether(), Generator::CagesNether);
    assert_eq!(Generator::Tall.nether(), Generator::TallNether);
    assert_eq!(Generator::Natural.end(), Generator::NaturalEnd);
    assert_eq!(Generator::CURRENT.end(), Generator::RegionalEnd);
    assert_eq!(
        Generator::WILDERNESS.end(),
        Generator::RegionalEndWilderness
    );
    assert_eq!(Generator::Landmarks.nether(), Generator::NetherLandmarks);
    assert_eq!(Generator::Natural.nether(), Generator::NaturalNether);
    assert_eq!(Generator::CURRENT.nether(), Generator::RegionalNether);
    assert_eq!(
        Generator::WILDERNESS.nether(),
        Generator::RegionalNetherWilderness
    );
    for x in [i32::MIN, i32::MAX] {
        assert!(sites_in(Generator::CURRENT, 42, ChunkPos::at(x, 0)).is_empty());
    }
}

#[test]
fn gateway_arrivals_are_safe_and_never_bounce() {
    for generator in [
        Generator::EndIslands,
        Generator::NaturalEnd,
        Generator::TallEnd,
        Generator::FurnishedEnd,
        Generator::RegionalEnd,
        Generator::RegionalEndWilderness,
    ] {
        let mut w = World::with_generator(123, generator);
        if generator.has_furnished_end() {
            let sites = gateway_sites(&mut w).expect("unmodified pads");
            for [x, y, z] in sites {
                let feet = [x as f32 + 0.5, y as f32, z as f32 + 0.5];
                assert_eq!(gateway_destination(&mut w, feet), None);
                w.set(x, y, z, Block::EndGateway);
            }
        }
        for i in 0..2 {
            let [x, y, z] = terrain::GATES[i];
            let p = [x as f32 + 0.5, y as f32 + 1., z as f32 + 0.5];
            let q = gateway_destination(&mut w, p).unwrap();
            assert_eq!(gateway_destination(&mut w, q), None);
            let [a, b, c] = q.map(|u| u.floor() as i32);
            assert_eq!(a, terrain::GATES[1 - i][0] + 1);
            w.set(a, b + 1, c, Block::Stone);
            assert_eq!(gateway_destination(&mut w, p), None);
            w.set(a, b + 1, c, Block::Air);
        }
    }
}

#[test]
fn natural_pyramid_plate_arms_live_explosives() {
    use crate::machines::{Machines, PressureBody};
    let view = preview(Kind::DesertPyramid);
    let &(relative, _) = view
        .blocks
        .iter()
        .find(|(_, b)| *b == Block::StonePlate)
        .unwrap();
    let [x, y, z] = std::array::from_fn(|i| relative[i] + view.origin[i]);
    let mut w = World::new(view.seed);
    let mut m = Machines::default();
    assert_eq!(w.get(x, y - 1, z), Block::Tnt);
    m.press(
        &w,
        [x as f32 + 0.5, y as f32, z as f32 + 0.5],
        PressureBody::Player,
        1,
    );
    for tick in 1..=5 {
        m.tick(&mut w, tick);
    }
    assert_eq!(w.get(x, y - 1, z), Block::Air);
}

#[test]
fn village_doors_turn_and_open_as_pairs() {
    for &kind in catalog().iter().filter(|k| k.village()) {
        let view = preview(kind);
        let mut w = World::new(view.seed);
        let mut machines = crate::machines::Machines::default();
        let mut doors = 0;
        for &(offset, block) in &view.blocks {
            if block.launch_id() != 64 || block.is_upper_door() {
                continue;
            }
            let [x, y, z] = std::array::from_fn(|i| view.origin[i] + offset[i]);
            // Some templates leave the door ajar. Both halves must
            // start in the authored state and toggle together.
            let open = block.is_open_door();
            assert_eq!(w.get(x, y + 1, z), block.door_state(true, open));
            assert!(machines.interact(&mut w, [x, y + 1, z], 1));
            assert_eq!(w.get(x, y, z), block.door_state(false, !open));
            assert_eq!(w.get(x, y + 1, z), block.door_state(true, !open));
            doors += 1;
        }
        if kind == Kind::AbandonedVillage {
            assert_eq!(doors, 0);
            assert!(view.blocks.iter().all(|(_, b)| *b != Block::Gravel));
        } else {
            let expected = match kind {
                Kind::Village => 9,
                Kind::DesertVillage | Kind::SavannaVillage => 5,
                Kind::SnowyVillage | Kind::TaigaVillage => 4,
                _ => unreachable!(),
            };
            assert_eq!(doors, expected, "{kind:?}");
        }
    }
}

#[test]
fn landmarks_keep_their_own_water_and_supports() {
    for kind in [Kind::DesertWell, Kind::Village, Kind::AncientCity] {
        assert!(preview(kind).blocks.iter().any(|b| b.1 == Block::Water));
    }
    let berg = preview(Kind::Iceberg);
    assert!(!berg.blocks.iter().any(|b| b.0 == [0, 4, 0]));
    assert!(
        berg.blocks
            .iter()
            .any(|b| b.0[0] == 0 && b.0[2] == 0 && b.0[1] >= 5)
    );
    let bones = preview(Kind::NetherFossil);
    let [x, y, z] = bones.origin;
    let mut w = World::with_generator(bones.seed, Kind::NetherFossil.generator());
    assert_eq!(w.get(x + 7, y, z + 7), Block::SoulSand);
    for turn in 0..4 {
        let site = Site {
            generator: crate::Generator::Landmarks,
            kind: Kind::Fossil,
            origin: [8, 18, 8],
            variant: turn,
        };
        let mut column = Column::empty();
        brush::draw(1, site, ChunkPos::at(8, 8), &mut column);
        if turn % 2 == 0 {
            assert_eq!(column.get(9, 20, 8), Block::CalcitePillarX);
        } else {
            assert_eq!(column.get(8, 20, 9), Block::CalcitePillarZ);
        }
    }
}

#[test]
fn mansion_preview_includes_a_hidden_spider_room() {
    let mansion = preview(Kind::WoodlandMansion);
    let mut cages = mansion
        .blocks
        .iter()
        .filter(|(_, b)| b.configured_spawner());
    let &([dx, dy, dz], block) = cages.next().expect("hidden room");
    assert_eq!(block, Block::SpiderSpawner);
    assert!(cages.next().is_none());
    let [x, y, z] = mansion.origin;
    let mut world = World::with_generator(mansion.seed, Kind::WoodlandMansion.generator());
    assert_eq!(world.get(x + dx, y + dy, z + dz), block);
}

#[test]
fn configured_cages_are_scoped_to_new_worlds_and_their_canonical_sites() {
    use Block::*;
    use Kind::*;
    assert_eq!(
        [0, 1, 2, 3].map(room_cage),
        [ZombieSpawner, ZombieSpawner, SkeletonSpawner, SpiderSpawner]
    );
    for &kind in catalog() {
        let sample = view::isolated(plan::legacy_example(kind));
        let cages: Vec<_> = sample
            .blocks
            .iter()
            .filter(|(_, b)| matches!(b.launch_id(), 52 | 4318))
            .collect();
        let count = match kind {
            MonsterRoom | Mineshaft | Stronghold | WoodlandMansion | NetherFortress
            | BastionRemnant => 1,
            TrialChambers => 5,
            _ => 0,
        };
        assert_eq!(cages.len(), count, "{kind:?}");
        for &(local, block) in cages {
            if kind == TrialChambers {
                let (selector, ominous, phase) = block.trial_state().unwrap();
                assert!(selector.trial_spawner());
                assert_eq!((ominous, phase), (false, 1));
            } else {
                assert!(block.configured_spawner(), "{kind:?} {block:?}");
            }
            let old = if kind.generator().is_nether() {
                Generator::NaturalNether
            } else {
                Generator::Natural
            };
            let mut saved = World::with_generator(sample.seed, old);
            let [x, y, z] = std::array::from_fn(|i| sample.origin[i] + local[i]);
            let original = saved.get(x, y, z);
            assert_eq!(
                original.indexed_device(),
                original == Spawner,
                "{kind:?} {original:?}"
            );
            if let Some((selector, _, _)) = block.trial_state() {
                let mut tall = World::with_generator(sample.seed, Generator::Tall);
                assert_eq!(tall.get(x, y, z), selector);
            }
            if !matches!(kind, WoodlandMansion | TrialChambers) {
                assert_eq!(original, Spawner, "{kind:?}");
            }
        }
    }
}

#[test]
fn every_template_cage_keeps_its_position_and_mob_through_rotations() {
    use Block::*;
    let mut profiles = std::collections::HashSet::new();
    let mut total = 0;
    for piece in crate::templates::catalog() {
        for variant in 0..piece.variants() as u64 {
            let mut positions = vec![];
            piece.source(variant, |p, key, _| {
                if matches!(
                    key.split('[')
                        .next()
                        .unwrap()
                        .trim_start_matches("rustcraft:"),
                    "spawner" | "trial_spawner"
                ) {
                    positions.push(p);
                }
            });
            let mut baseline = vec![];
            for turn in 0..4 {
                let mut cells = vec![];
                piece.visit(variant, turn, |p, b| {
                    let b = if let Some((configured, ominous, phase)) = b.trial_state() {
                        assert_eq!((ominous, phase), (false, 1));
                        assert!(configured.trial_spawner(), "{}", piece.name());
                        configured
                    } else {
                        b
                    };
                    if b.launch_id() == 52 {
                        assert!(b.configured_spawner(), "{}", piece.name());
                        cells.push((p, b));
                    }
                });
                if turn == 0 {
                    assert_eq!(
                        positions,
                        cells.iter().map(|c| c.0).collect::<Vec<_>>(),
                        "{}",
                        piece.name()
                    );
                    for &(p, b) in &cells {
                        match piece.name() {
                            "woodland_mansion/1x1_as2" => {
                                assert_eq!((p, b), ([4, 1, 3], SpiderSpawner))
                            }
                            "bastion/treasure/bases/lava_basin" => {
                                assert_eq!((p, b), ([11, 7, 19], MagmaCubeSpawner))
                            }
                            _ => {
                                assert_eq!(p, [1; 3]);
                                assert!(b.trial_spawner());
                                assert!(profiles.insert(b));
                            }
                        }
                    }
                    total += cells.len();
                    baseline = cells;
                } else {
                    assert_eq!(cells, baseline, "{}", piece.name());
                }
            }
        }
    }
    assert_eq!((total, profiles.len()), (16, 14));
}

#[test]
fn desert_wells_bear_on_sand_across_signed_chunk_corners() {
    use Generator::{Watersheds, WatershedsWilderness};
    let kind = Kind::DesertWell;
    assert_eq!(preview(kind).origin, [1208, 75, 1191]);
    for (seed, [x, y, z]) in [
        (3905553, [1208, 75, 1191]),
        (172932, [-994, 66, -6449]),
        (8675309, [-3234, 67, -7056]),
    ] {
        let mut raw = World::with_generator(seed, WatershedsWilderness);
        let mut w = World::with_generator(seed, Watersheds);
        assert_eq!(raw.get(x, y, z), Block::Sand);
        for dx in [-3, 3] {
            for dz in [3, -3] {
                let (a, b) = (x + dx, z + dz);
                let sites = sites_in(Watersheds, seed, ChunkPos::at(a, b));
                assert!(
                    sites
                        .iter()
                        .any(|s| s.kind == kind && s.origin == [x, y, z])
                );
                assert!(w.get(a, y, b).is_solid());
                assert!(w.get(a, y - 1, b).is_solid());
                assert!(w.get(a, y - 2, b).is_solid());
            }
        }
        for dx in -3i32..=3 {
            for dz in -3i32..=3 {
                let supports = [1, 2].map(|n| raw.get(x + dx, y - n, z + dz).is_solid());
                assert!(supports.contains(&true));
                if dx.abs().max(dz.abs()) <= 2 {
                    assert_eq!(supports, [true, true]);
                }
            }
        }
        let mut layers = [0, 0];
        for (dx, dz) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (a, b) = (x + dx, z + dz);
            assert_eq!(w.get(a, y, b), Block::Water);
            for (n, count) in layers.iter_mut().enumerate() {
                let level = y - 1 - n as i32;
                *count += i32::from(w.get(a, level, b) == Block::DesertWellSand);
                assert_ne!(raw.get(a, level, b), Block::DesertWellSand);
            }
            assert!(raw.get(a, y - 3, b).is_solid());
            assert!(w.get(a, y - 3, b).is_solid());
        }
        assert_eq!(layers, [1, 1]);
    }
    // This winning chunk has sand on a solid five-by-five core, but
    // the larger apron would hang over two unsupported corners.
    let (x, y, z) = (-1382, 66, 5538);
    let mut raw = World::with_generator(3905553, WatershedsWilderness);
    assert_eq!(raw.get(x, y, z), Block::Sand);
    let mut gaps = 0;
    for dx in [-3, 3] {
        for dz in [-3, 3] {
            if [1, 2]
                .into_iter()
                .all(|n| !raw.get(x + dx, y - n, z + dz).is_solid())
            {
                gaps += 1;
            }
        }
    }
    assert_eq!(gaps, 2);
    assert!(
        !sites_in(Watersheds, 3905553, ChunkPos::at(x, z))
            .iter()
            .any(|s| s.kind == kind)
    );
    // A single missing block in the upper or lower course also vetoes
    // the start, even when every column has some rock beneath it.
    let (x, y, z) = (-6136, 65, 1257);
    let mut raw = World::with_generator(u64::MAX, WatershedsWilderness);
    assert_eq!(raw.get(x, y, z), Block::Sand);
    let mut holes = 0;
    for dx in -2..=2 {
        for dz in -2..=2 {
            let supports = [1, 2].map(|n| raw.get(x + dx, y - n, z + dz).is_solid());
            assert!(supports.contains(&true));
            holes += i32::from(supports.contains(&false));
        }
    }
    assert_eq!(holes, 1);
    assert!(
        !sites_in(Watersheds, u64::MAX, ChunkPos::at(x, z))
            .iter()
            .any(|s| s.kind == kind)
    );
    let old = plan::legacy_example(kind);
    assert_eq!([old.origin[0], old.origin[2]], [808, -696]);
    let [a, b, c] = old.origin;
    let mut w = World::with_generator(view::SEED, Generator::Trials);
    assert_eq!(w.get(a, b - 1, c), Block::DesertWellSand);
    assert_ne!(w.get(a, b - 2, c), Block::DesertWellSand);
}

#[test]
fn level_landmarks_span_small_archways_but_skip_open_shafts() {
    use Generator::{Watersheds, WatershedsWilderness};
    // A flat, snow-covered site can hide a cavity under almost the whole
    // platform. The village has good corners but very little in the middle.
    for (seed, kind, [a, y, b], r, accepted) in [
        (-666628951i64, Kind::Igloo, [632, 70, -1496], 8, false),
        (-1, Kind::Village, [-3800, 67, -2968], 23, false),
        (8675309, Kind::Igloo, [-680, 70, 760], 8, true),
    ] {
        let seed = seed as u64;
        let mut raw = World::with_generator(seed, WatershedsWilderness);
        let mut firm = 0;
        for x in a - r..=a + r {
            for z in b - r..=b + r {
                let base = raw.surface(x, z).height.min(y);
                firm += i32::from(raw.get(x, base - 3, z).is_solid());
            }
        }
        let area = (2 * r + 1) * (2 * r + 1);
        assert!(firm > 0 && firm < area);
        assert_eq!(firm * 2 > area, accepted);
        for x in [a - r, a + r] {
            for z in [b - r, b + r] {
                let starts = sites_in(Watersheds, seed, ChunkPos::at(x, z));
                assert_eq!(
                    starts
                        .iter()
                        .any(|s| s.kind == kind && s.origin == [a, y, b]),
                    accepted
                );
            }
        }
    }
}
