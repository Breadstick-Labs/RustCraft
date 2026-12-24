use super::Kind::{self, *};
use crate::{
    Block, Generator, World, portals,
    structures::{plan::example, preview},
};
use std::collections::{HashMap, HashSet};

fn rotated(k: Kind, mut x: i32, mut z: i32) -> [i32; 2] {
    for _ in 0..example(k).variant % 4 {
        (x, z) = (-z, x);
    }
    [x, z]
}

#[test]
fn legacy_ruined_frames_can_be_repaired_and_ignited() {
    for k in [RuinedPortal, NetherRuinedPortal] {
        let site = crate::structures::plan::legacy_example(k);
        let p = crate::structures::view::isolated(site);
        let [x, y, z] = p.origin;
        let cell = |dx, dy| {
            let (mut u, mut v) = (dx, 0);
            for _ in 0..site.variant % 4 {
                (u, v) = (-v, u);
            }
            [x + u, y + dy, z + v]
        };
        let mut w = World::with_generator(
            p.seed,
            if k == RuinedPortal {
                Generator::Landmarks
            } else {
                Generator::NetherLandmarks
            },
        );
        assert_eq!(portals::ignite(&mut w, cell(0, 1)), None);
        for (dx, dy) in [(1, 4), (2, 3), (2, 2)] {
            let [u, v, t] = cell(dx, dy);
            w.set(u, v, t, Block::Obsidian);
        }
        let active = portals::ignite(&mut w, cell(0, 1)).expect("repaired gate");
        assert!(portals::active_field(&mut w, active).is_some());
    }
}

#[test]
fn vault_has_eight_gold_blocks_and_gateway_has_landing_clearance() {
    let p = preview(OceanMonument);
    assert_eq!(
        p.blocks
            .iter()
            .filter(|(_, b)| *b == Block::GoldBlock)
            .count(),
        8
    );
    let p = preview(EndGateway);
    let cells: HashMap<_, _> = p.blocks.into_iter().collect();
    for x in -1..=1 {
        for z in -1..=1 {
            assert!(cells[&[x, 0, z]].is_solid());
            for y in 1..=3 {
                assert!(!cells.contains_key(&[x, y, z]));
            }
        }
    }
}

// Measure the stair route in half blocks. Require the two cells overhead
// to be clear and never assume the player can jump a gap or mine a wall.
#[test]
fn legacy_upper_chests_can_be_reached_on_foot() {
    for (k, x, z) in [(EndCity, -3, -7), (BastionRemnant, 0, -15)] {
        let [x, z] = rotated(k, x, z);
        let mut site = example(k);
        site.generator = if k == EndCity {
            Generator::EndIslands
        } else {
            Generator::NetherLandmarks
        };
        let cells: HashMap<_, _> = crate::structures::view::isolated(site)
            .blocks
            .into_iter()
            .collect();
        let at = |p| cells.get(&p).copied().unwrap_or(Block::Air);
        let mut seen = HashSet::new();
        let mut todo = vec![[x, 2, z]];
        while let Some(p @ [x, y, z]) = todo.pop() {
            if !seen.insert(p) {
                continue;
            }
            for (u, w) in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
                for v in y - 1..=y + 1 {
                    let floor = at([u, (v - 1).div_euclid(2), w]);
                    if floor.is_solid()
                        && floor.is_lower_slab() == (v % 2 != 0)
                        && ((v + 1).div_euclid(2)..=(v + 3).div_euclid(2))
                            .all(|h| at([u, h, w]) == Block::Air)
                    {
                        todo.push([u, v, w]);
                    }
                }
            }
        }
        let mut chests = 0;
        for ([x, y, z], b) in cells {
            if b == Block::Chest {
                chests += 1;
                assert!(
                    seen.iter()
                        .any(|&[u, v, w]| (u - x).abs() + (w - z).abs() == 1
                            && (v - y * 2).abs() <= 2),
                    "unreachable {k:?} chest at {x}, {y}, {z}"
                );
            }
        }
        assert!(chests >= 2);
    }
}

#[test]
fn template_portals_retain_a_repairable_opening() {
    for k in [RuinedPortal, NetherRuinedPortal] {
        let p = preview(k);
        let [x, y, z] = p.origin;
        let cell = |dx, dy| {
            let [u, v] = rotated(k, dx, 0);
            [x + u, y + dy, z + v]
        };
        let mut w = World::with_generator(p.seed, k.generator());
        assert_eq!(portals::ignite(&mut w, cell(0, 1)), None);
        let mut original = 0;
        for dy in 0..=4 {
            for dx in -1..=2 {
                let [a, b, c] = cell(dx, dy);
                if (1..=3).contains(&dy) && (0..=1).contains(&dx) {
                    assert_eq!(w.get(a, b, c), Block::Air);
                } else if w.get(a, b, c) == Block::Obsidian {
                    original += 1;
                } else {
                    w.set(a, b, c, Block::Obsidian);
                }
            }
        }
        assert!(original > 0, "{k:?} has no original obsidian");
        let field = portals::ignite(&mut w, cell(0, 1)).expect("repaired");
        assert!(portals::active_field(&mut w, field).is_some());
    }
}

#[test]
fn new_destinations_use_the_treasure_chamber_and_city_templates() {
    for k in [BastionRemnant, EndCity] {
        let p = preview(k);
        let loot = p
            .blocks
            .iter()
            .filter(|(_, b)| b.launch_id() == Block::Chest.launch_id())
            .count();
        assert!(loot >= 1, "{k:?} missing loot");
        if k == BastionRemnant {
            assert!(p.blocks.iter().any(|(_, b)| *b == Block::GoldBlock));
            assert!(p.blocks.iter().any(|(_, b)| *b == Block::MagmaCubeSpawner));
        } else {
            let [x, z] = rotated(k, -7, -5);
            assert!(
                p.blocks
                    .iter()
                    .any(|(pos, b)| *pos == [x, 9, z] && b.is_chest())
            );
        }
    }
}
