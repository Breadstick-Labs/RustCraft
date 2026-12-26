use super::*;
use Habitat::{DripstoneCaves, SulfurCaves};

#[test]
fn cave_spiders_are_single_sulfur_draws_and_exclude_regular_spiders() {
    let pick = |roll| habitat::select(SulfurCaves, Category::Monster, false, roll).unwrap();
    let mut caves = 0;
    for roll in 0..311 {
        let group = pick(roll);
        assert_eq!(group, pick(roll + 311));
        assert_ne!(group.kind, Spider);
        if group.kind == CaveSpider {
            assert_eq!((group.min, group.max), (1, 1));
            caves += 1;
        }
    }
    assert_eq!(caves, 20);
    let group = (0..311).map(pick).find(|g| g.kind == CaveSpider).unwrap();
    for &region in Habitat::ALL {
        assert_eq!(
            habitat::allows(region, Category::Monster, false, group),
            region == SulfurCaves,
            "{region:?}"
        );
    }
}

#[test]
fn cave_spider_admission_needs_both_darkness_and_the_right_cavern() {
    for (seed, x, z, region) in [(38, 19, 21, SulfurCaves), (129, -27, -7, DripstoneCaves)] {
        let mut w = World::new(seed);
        let site = [x, 30, z];
        assert_eq!(w.habitat(x, 30, z), region);
        // Identical bare stone rooms, without a cage.
        for dx in -3i32..=3 {
            for dz in -3i32..=3 {
                for y in 29..=33 {
                    let shell = dx.abs() == 3 || dz.abs() == 3 || matches!(y, 29 | 33);
                    w.set(
                        x + dx,
                        y,
                        z + dz,
                        if shell { Block::Stone } else { Block::Air },
                    );
                }
            }
        }
        let mut life = Life::default();
        let (resident, other) = if region == SulfurCaves {
            (CaveSpider, Spider)
        } else {
            (Spider, CaveSpider)
        };
        w.set(x + 2, 30, z, Block::Glowstone);
        assert!(w.light_at(site, 0) > 0);
        assert!(!life.try_group(&mut w, site, resident, 0));
        w.set(x + 2, 30, z, Block::Air);
        assert_eq!(w.light_at(site, 15), 0);
        life.rules.difficulty = crate::Difficulty::Peaceful;
        assert!(!life.try_group(&mut w, site, resident, 0));
        life.rules.difficulty = crate::Difficulty::Normal;
        assert!(!life.try_group(&mut w, site, other, 0));
        assert!(life.entities.is_empty());
        assert!(life.try_group(&mut w, site, resident, 0));
        let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        let first = &life.entities[0];
        assert!(matches!(first.body,Body::Creature(kind) if kind==resident));
        assert_eq!(first.at, [x as f32 + 0.5, 30., z as f32 + 0.5]);
        assert!(life.wild_since.contains_key(&first.id));
        if resident == CaveSpider {
            assert_eq!(life.entities.len(), 1);
            assert!(!life.try_group(&mut w, site, resident, 0));
        }
    }
}
