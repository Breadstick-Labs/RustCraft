//! Realm profiles pin both placement policy and historical, non-planner terrain.
use rustcraft_voxel::{
    BannerDesign,
    Block::*,
    ChestSource, ChunkPos,
    Generator::{self, *},
    World,
    climate::Habitat::*,
    structures::{self, Kind, Site, sites_in},
};

fn start(g: Generator, seed: u64, k: Kind, origin: [i32; 3]) -> Option<Site> {
    sites_in(g, seed, ChunkPos::at(origin[0], origin[2]))
        .into_iter()
        .find(|s| s.kind == k && s.origin == origin)
}

#[test]
fn saved_home_routes_both_portals_even_after_a_first_visit() {
    for (ids, nether, end) in [
        (&[41, 43, 45, 46][..], NetherOres, FurnishedEnd),
        (&[42, 44], NetherOresWilderness, TallEnd),
        (&[47, 50, 52], RegionalNether, RegionalEnd),
        (
            &[48, 49, 51, 53],
            RegionalNetherWilderness,
            RegionalEndWilderness,
        ),
    ] {
        for &id in ids {
            let g = Generator::from_version(id).unwrap();
            assert_eq!((g.nether(), g.end()), (nether, end));
            assert!(nether.is_nether() && !nether.is_overworld());
            assert!(end.is_end() && !end.is_overworld());
            assert_eq!((nether.logical_max_y(), end.logical_max_y()), (128, 256));
            let mut w = World::with_generator(u64::MAX, g);
            assert!(w.set(-17, 255, 16, Clay));
            let mut bytes = Vec::new();
            w.snapshot().write_to(&mut bytes).unwrap();
            let mut reloaded = World::from_bytes(&bytes).unwrap();
            assert_eq!(reloaded.generator(), g);
            assert_eq!(reloaded.get(-17, 255, 16), Clay);
        }
    }
    assert_eq!(Generator::from_version(u16::MAX), None);
}

#[test]
fn signed_edges_roofs_and_parallel_loads_preserve_dimension_bounds() {
    let seed = u64::MAX;
    for (g, alt) in [
        (RegionalNether, RegionalNetherWilderness),
        (RegionalEnd, RegionalEndWilderness),
    ] {
        for (x, z) in [
            (i32::MAX, i32::MIN),
            (i32::MIN, i32::MAX),
            (-17, 16),
            (16, -17),
        ] {
            let pos = ChunkPos::at(x, z);
            let alternate = std::thread::spawn(move || alt.column(seed, pos));
            let mut w = World::with_generator(seed, g);
            for y in [i32::MIN, 0, 127, 255, i32::MAX] {
                assert_eq!(w.habitat(x, y, z), alt.habitat(seed, x, y, z));
            }
            if x.unsigned_abs() > 1000 {
                for profile in [g, alt] {
                    assert!(sites_in(profile, seed, pos).is_empty());
                }
            }
            let u = x.rem_euclid(16) as usize;
            let v = z.rem_euclid(16) as usize;
            let column = alternate.join().unwrap();
            assert_eq!((column.min_y(), column.max_y()), (0, 256));
            for y in [0, 127, 128, 191, 255] {
                let expected = if g.is_nether() && y <= 127 {
                    Bedrock
                } else {
                    Air
                };
                assert_eq!(w.get(x, y, z), expected);
                assert_eq!(column.get_signed(u, y, v), expected);
            }
            assert!(!w.set(x, -1, z, Stone));
            assert!(!w.set(x, 256, z, Stone));
        }
    }
}

#[test]
fn disabled_nether_removes_the_inherited_fortress_and_its_cage() {
    let seed = 2;
    let p = [143, 63, 86];
    let [x, y, z] = p;
    for (g, planned, cage) in [
        (NetherOres, true, true),
        (NetherOresWilderness, false, true),
        (RegionalNether, true, true),
        (RegionalNetherWilderness, false, false),
    ] {
        let mut w = World::with_generator(seed, g);
        assert_eq!(w.get(x, y, z) == BlazeSpawner, cage);
        assert_eq!(w.light_at([x, 255, z], 0), 0);
        assert_eq!(w.get(x, y - 1, z) == NetherBricks, cage);
        assert_eq!(g.has_fortresses(), cage);
        assert_eq!(g.has_configured_cages(), cage);
        assert_eq!(
            w.spawners_near(p.map(|n| n as f32))
                .filter(|s| *s == (p, BlazeSpawner))
                .count(),
            usize::from(cage)
        );
        let sites = sites_in(g, seed, ChunkPos::at(x, z));
        assert_eq!(
            sites
                .iter()
                .filter(|s| s.kind == Kind::NetherFortress && s.origin == [104, 62, 86])
                .count(),
            usize::from(planned)
        );
    }
    for seed in [0, 2, 64, 3905553, u64::MAX] {
        let g = RegionalNetherWilderness;
        let mut w = World::with_generator(seed, g);
        let [x, y, z] = g.spawn(seed);
        assert!((33..127).contains(&y));
        assert!(w.get(x, y - 1, z).is_solid());
        assert_ne!(w.get(x, y - 1, z), MagmaBlock);
        for h in y..=y + 2 {
            assert_eq!(w.get(x, h, z), Air);
        }
    }
}

#[test]
fn regional_cages_can_cross_a_habitat_boundary_from_an_eligible_start() {
    let g = RegionalNether;
    let off = RegionalNetherWilderness;
    for (seed, origin, habitat, cage, edge, kind, block) in [
        (
            3905553,
            [488, 34, -1112],
            CrimsonForest,
            [489, 36, -1119],
            BasaltDeltas,
            Kind::BastionRemnant,
            MagmaCubeSpawner,
        ),
        (
            64,
            [-296, 34, -984],
            SoulSandValley,
            [-289, 36, -983],
            BasaltDeltas,
            Kind::BastionRemnant,
            MagmaCubeSpawner,
        ),
        (
            3905553,
            [-611, 62, -1114],
            BasaltDeltas,
            [-572, 63, -1114],
            WarpedForest,
            Kind::NetherFortress,
            BlazeSpawner,
        ),
    ] {
        let [a, b, c] = origin;
        let [x, y, z] = cage;
        for profile in [g, off] {
            assert_eq!(profile.habitat(seed, a, b, c), habitat);
            assert_eq!(profile.habitat(seed, x, y, z), edge);
        }
        assert!(start(g, seed, kind, origin).is_some());
        assert!(start(off, seed, kind, origin).is_none());
        assert_eq!(World::with_generator(seed, g).get(x, y, z), block);
        assert_ne!(World::with_generator(seed, off).get(x, y, z), block);
    }
}

#[test]
fn wilderness_end_retains_chorus_and_open_gateway_landings() {
    for g in [FurnishedEnd, RegionalEnd, RegionalEndWilderness] {
        let mut w = World::with_generator(64, g);
        assert_eq!(w.get(1151, 69, -1210), ChorusPlant);
        assert_eq!(w.get(1152, 64, -1210), ChorusPlant);
        assert_eq!(w.get(1153, 65, 0), Air);
        // The dragon fight activates these empty cells later.
        assert_eq!(w.get(1152, 65, 0), Air);
        assert_eq!(w.get(1152, 64, 0), Glowstone);
        assert_eq!(
            structures::gateway_sites(&mut w),
            Some(structures::gateway_cells())
        );
        assert_eq!(w.light_at([1153, 255, 0], 15), 15);
    }
}

#[test]
fn delta_bastions_and_barrens_cities_are_historical_only() {
    for (seed, origin, kind, old, current, habitat) in [
        (
            3905553,
            [-232, 34, -824],
            Kind::BastionRemnant,
            NetherOres,
            RegionalNether,
            BasaltDeltas,
        ),
        (
            64,
            [-568, 64, 1064],
            Kind::EndCity,
            FurnishedEnd,
            RegionalEnd,
            EndBarrens,
        ),
    ] {
        let [x, y, z] = origin;
        assert!(start(old, seed, kind, origin).is_some());
        assert_eq!(current.habitat(seed, x, y, z), habitat);
        assert!(start(current, seed, kind, origin).is_none());
    }
}

#[test]
fn allowed_starts_keep_caches_sentries_and_real_banner_mounts() {
    let mut banners = 0;
    for (seed, origin, kind, g, off, habitat) in [
        (
            3905553,
            [-72, 43, -200],
            Kind::BastionRemnant,
            RegionalNether,
            RegionalNetherWilderness,
            SoulSandValley,
        ),
        (
            64,
            [376, 64, -2824],
            Kind::EndCity,
            RegionalEnd,
            RegionalEndWilderness,
            EndMidlands,
        ),
        (
            3905553,
            [-936, 64, -1192],
            Kind::EndCity,
            RegionalEnd,
            RegionalEndWilderness,
            EndHighlands,
        ),
    ] {
        let [x, y, z] = origin;
        assert_eq!(g.habitat(seed, x, y, z), habitat);
        assert!(start(off, seed, kind, origin).is_none());
        let site = start(g, seed, kind, origin).unwrap();
        assert_eq!(!site.sentries().is_empty(), g.is_end());
        let mut w = World::with_generator(seed, g);
        let mut wilderness = World::with_generator(seed, off);
        let mut chests = 0;
        for &([dx, dy, dz], block) in structures::preview_at(seed, site).blocks.iter().rev() {
            let p = [x + dx, y + dy, z + dz];
            assert_eq!(w.get(p[0], p[1], p[2]), block);
            if block.is_chest() && block.launch_id() != EnderChest.launch_id() {
                assert_eq!(w.chest_source(p), Some(ChestSource::Landmark(kind)));
                assert!(!wilderness.get(p[0], p[1], p[2]).is_chest());
                assert_eq!(wilderness.chest_source(p), None);
                chests += 1;
            }
            if block.launch_id() == 4259 {
                assert_eq!(w.site_banner(p), Some(BannerDesign::EndCity));
                assert_eq!(wilderness.site_banner(p), None);
                banners += 1;
            }
        }
        assert!(chests > 0);
    }
    assert!(banners > 0);
}
