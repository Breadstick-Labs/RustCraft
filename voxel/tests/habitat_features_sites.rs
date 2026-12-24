//! Compare independent world columns against complete, unclipped site projections.
use rustcraft_voxel::{
    Block::*,
    ChestSource, ChunkPos,
    Generator::{self, *},
    World,
    climate::Habitat::*,
    structures::{
        Kind::{self, *},
        preview_at, sites_in,
    },
};

fn replay(g: Generator, seed: u64, kind: Kind, origin: [i32; 3]) -> World {
    let [x, _, z] = origin;
    let site = sites_in(g, seed, ChunkPos::at(x, z))
        .into_iter()
        .find(|s| s.origin == origin && s.kind == kind)
        .unwrap();
    let mut w = World::with_generator(seed, g);
    let p = preview_at(seed, site);
    assert!(!p.blocks.is_empty());
    let mut columns = std::collections::BTreeSet::new();
    for &([dx, dy, dz], expected) in p.blocks.iter().rev() {
        let [a, b, c] = [x + dx, origin[1] + dy, z + dz];
        let pos = ChunkPos::at(a, c);
        if columns.insert((pos.x, pos.z)) {
            assert!(sites_in(g, seed, pos).contains(&site));
            assert!(sites_in(WatershedsWilderness, seed, pos).is_empty());
        }
        assert_eq!(w.get(a, b, c), expected, "{kind:?} {a} {b} {c}");
        if expected.is_chest() {
            assert_eq!(
                w.chest_source([a, b, c]),
                Some(if kind == Mineshaft {
                    ChestSource::Mine
                } else {
                    ChestSource::Landmark(kind)
                })
            );
        }
    }
    w
}

#[test]
fn camps_use_regional_tents_including_both_connector_heights() {
    for (seed, origin, h) in [
        (3905553, [-1064, 68, -232], Forest),
        (64, [-1640, 96, 984], Meadow),
        (3905553, [-3688, 62, 4824], Swamp),
        (64, [-5144, 81, -424], WoodedBadlands),
        (64, [-3512, 64, 3016], SparseJungle),
        (64, [792, 67, 1816], DappledForest),
        (3905553, [3992, 76, -5608], BambooJungle),
    ] {
        let [x, y, z] = origin;
        assert_eq!(
            replay(Watersheds, seed, AbandonedCamp, origin).habitat(x, y, z),
            h
        );
    }
}

#[test]
fn shores_hold_beached_hulls_and_offshore_frames_stay_flooded() {
    for (seed, origin, h) in [
        (3905553, [2728, 62, -3960], Beach),
        (64, [-25192, 62, -24680], SnowyBeach),
    ] {
        let [x, y, z] = origin;
        let w = replay(Watersheds, seed, Shipwreck, origin);
        assert_eq!(w.habitat(x, y, z), h);
        assert!(w.surface(x, z).height >= 62);
        assert!([-14, 0, 14].into_iter().any(|dx| {
            [-14, 0, 14]
                .into_iter()
                .any(|dz| w.surface(x + dx, z + dz).height < 62)
        }));
    }
    // A sloping shelf in the beach biome cannot support a stranded hull.
    let w = World::with_generator(3905553, Watersheds);
    let (x, z) = (-3976, -7528);
    assert_eq!(w.habitat(x, 53, z), Beach);
    assert_eq!(w.surface(x, z).height, 53);
    assert!(
        sites_in(Watersheds, 3905553, ChunkPos::at(x, z))
            .iter()
            .all(|s| s.kind != Shipwreck)
    );
    for (seed, origin, opening) in [
        (3905553, [376, 42, 296], Water),
        (3905553, [-424, 35, -488], Water),
        (3905553, [-312, 62, 232], Air),
        (64, [776, 39, 152], Water),
    ] {
        let [x, y, z] = origin;
        let mut w = replay(Watersheds, seed, RuinedPortal, origin);
        assert_eq!(w.habitat(x, y, z).is_ocean(), opening == Water);
        for rise in 1..=3 {
            assert_eq!(w.get(x, y + rise, z), opening);
        }
    }
}

#[test]
fn below_grade_checks_use_the_cave_at_the_anchor() {
    for (kind, seed, origin) in [
        (Mineshaft, 3905553, [-1534, -14, -1403]),
        (Mineshaft, 3905553, [-1224, -48, -1337]),
        (RuinedPortal, 64, [19416, 18, -17672]),
    ] {
        let [x, y, z] = origin;
        assert_eq!(Watersheds.habitat(seed, x, y, z), DeepDark);
        assert_ne!(Watersheds.habitat(seed, x, 73, z), DeepDark);
        assert!(
            !sites_in(Watersheds, seed, ChunkPos::at(x, z))
                .iter()
                .any(|s| s.origin == origin && s.kind == kind)
        );
    }
}

#[test]
fn mesa_supports_span_both_crossings_without_repainting_legacy_mines() {
    for (g, seed, origin, boards, post) in [
        (Trials, 3905553, [-296, 16, 150], Planks, Fence),
        (Watersheds, 3905553, [-182, 26, -24], Planks, Fence),
        (
            Watersheds,
            64,
            [-2024, 32, 1974],
            DarkOakPlanks,
            DarkOakFence,
        ),
        (
            Watersheds,
            64,
            [-2075, 29, 5670],
            DarkOakPlanks,
            DarkOakFence,
        ),
        (
            Watersheds,
            3905553,
            [-504, -16, 2475],
            DarkOakPlanks,
            DarkOakFence,
        ),
    ] {
        let [x, y, z] = origin;
        let mut w = replay(g, seed, Mineshaft, origin);
        assert_eq!(w.get(x + 1, y - 1, z + 15), boards);
        assert_eq!(w.get(x + 25, y - 1, z), boards);
        assert_eq!(w.get(x + 25, y, z + 1), post);
        assert_eq!(w.get(x, y, z + 15), CaveSpiderSpawner);
    }
}
