use super::*;
use crate::{ChunkPos, Column};

fn field() -> World {
    let mut world = World::new(17);
    world.install(ChunkPos::at(0, 0), Column::empty());
    // The far wall is beyond the cache even for rays through the middle.
    for y in 180..=182 {
        world.set(9, y, 4, Block::Glass);
    }
    world
}

#[test]
fn body_batch_matches_individual_damage_impulse_and_generated_columns() {
    for loaded_only in [false, true] {
        let blast = Blast {
            at: [0, 180, 4],
            center: [0.25, 180.5, 4.5],
            power: 6.,
            loaded_only,
            // A destroyed block still covers the bottom of some rays.
            broken: [([0, 180, 6], Block::Dirt)].into(),
            ..Default::default()
        };
        let mut direct = field();
        let mut batch = field();
        let mut targets = vec![
            [0.25, 180., 8.5],
            [10.5, 180., 4.5],
            [-2., 180., 4.5],
            [0.25, 180.5, 16.5],
        ];
        for x in -8..=8 {
            for z in 1..=11 {
                targets.push([x as f32 + 0.875, 180.25, z as f32 + 0.375]);
            }
        }
        let mut hits = Vec::new();
        {
            let mut sample = blast.impact_sampler(&mut batch);
            // Revisit every path in reverse order with a warm cache.
            for &feet in targets.iter().chain(targets.iter().rev()) {
                let (damage, pressure) = blast.impact(&mut direct, feet);
                let (actual, impulse) = sample(feet);
                assert_eq!(actual, damage, "{feet:?}");
                assert_eq!(impulse.to_bits(), pressure.to_bits(), "{feet:?}");
                hits.push(actual);
            }
        }
        assert_ne!(hits[0], 0);
        assert_eq!(hits[1], 0);
        assert_eq!(hits[2] == 0, loaded_only);
        assert_eq!(hits[3], 0);
        assert_eq!(
            batch.loaded_positions().collect::<BTreeSet<_>>(),
            direct.loaded_positions().collect()
        );
        assert_eq!(batch.loaded_count(), if loaded_only { 1 } else { 2 });
    }
}

#[test]
fn cover_is_lazy_and_never_shared_with_the_next_burst() {
    let mut world = field();
    let blast = Blast {
        at: [14, 180, 4],
        center: [14.5, 180.5, 4.5],
        power: 4.,
        ..Default::default()
    };
    let feet = [17.5, 180., 4.5];
    let beyond = ChunkPos::at(16, 4);
    for y in 180..=181 {
        world.set(15, y, 4, Block::Obsidian);
    }
    assert_eq!(blast.impact_sampler(&mut world)(feet), (0, 0.));
    assert!(world.loaded(beyond).is_none());
    for y in 180..=181 {
        world.set(15, y, 4, Block::Air);
    }
    assert!(blast.impact_sampler(&mut world)(feet).0 > 0);
    assert!(world.loaded(beyond).is_some());
}

#[test]
fn unknown_exposure_never_assumes_residency() {
    let mut world = field();
    let mut blast = Blast {
        at: [-1, 180, -2],
        center: [-0.75, 180.5, -1.25],
        power: 4.,
        ..Default::default()
    };
    for x in -1..=0 {
        for z in -1..=0 {
            world.install(ChunkPos { x, z }, Column::empty());
        }
    }
    assert!(!blast.body_rays_may_generate(&world));
    blast.power = 6.;
    assert!(blast.body_rays_may_generate(&world));
    blast.power = 4.;
    world.unload(ChunkPos::at(-8, -8));
    assert!(blast.body_rays_may_generate(&world));
    blast.center[0] = f32::MAX;
    assert!(blast.body_rays_may_generate(&world));
    blast.loaded_only = true;
    assert!(!blast.body_rays_may_generate(&world));
}
