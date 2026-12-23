use super::Kind::{self, *};
use crate::{
    Block, World, portals,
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
fn both_ruined_frames_can_be_repaired_and_ignited() {
    for k in [RuinedPortal, NetherRuinedPortal] {
        let p = preview(k);
        let [x, y, z] = p.origin;
        let cell = |dx, dy| {
            let [u, v] = rotated(k, dx, 0);
            [x + u, y + dy, z + v]
        };
        let mut w = World::with_generator(p.seed, k.generator());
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
fn upper_chests_can_be_reached_on_foot() {
    for (k, x, z) in [(EndCity, -3, -7), (BastionRemnant, 0, -15)] {
        let [x, z] = rotated(k, x, z);
        let cells: HashMap<_, _> = preview(k).blocks.into_iter().collect();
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
