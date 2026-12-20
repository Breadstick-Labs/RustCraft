use super::*;
use rustcraft_voxel::trees::Tree;

const SQUARE: [Cell; 4] = [[0, 0, 0], [0, 0, 1], [1, 0, 0], [1, 0, 1]];

/// First matching square wins even when it is obstructed. Don't fall
/// back to a small tree or consume the other three saplings on failure.
fn origin(w: &mut World, p: Cell, b: Block) -> Option<Cell> {
    if !matches!(
        b,
        Block::DarkOakSapling | Block::PaleOakSapling | Block::SpruceSapling | Block::JungleSapling
    ) {
        return None;
    }
    SQUARE
        .into_iter()
        .map(|d| add(p, d.map(|v| -v)))
        .find(|&q| SQUARE.iter().all(|&d| get(w, add(q, d)) == b))
}

/// Lay an arch along each open side. Commit only paths that reach a
/// supporting bank. Ignore floating soil directly below the propagule.
fn roots(w: &mut World, p: Cell, plan: &mut Vec<(Cell, Block)>) -> bool {
    let mut bank = false;
    for [dx, _, dz] in SIDES {
        let mut bridge = Vec::new();
        'side: for span in 1..=4 {
            let head = add(p, [dx * span, 1, dz * span]);
            let old = get(w, head);
            if old != Block::Air && !old.is_water() {
                break;
            }
            bridge.push((
                head,
                Block::MangroveRoots.with_waterlogged(old == Block::Water),
            ));
            let mut path = Vec::new();
            for depth in 0..=11.min(p[1]) {
                let q = add(head, [0, -depth - 1, 0]);
                let b = get(w, q);
                if b == Block::Mud {
                    path.push((q, Block::MuddyMangroveRoots));
                } else if b == Block::Air || b.is_water() {
                    path.push((q, Block::MangroveRoots.with_waterlogged(b == Block::Water)));
                } else if b.is_solid() {
                    if depth <= 5 {
                        bank = true;
                    }
                    plan.append(&mut bridge);
                    plan.append(&mut path);
                    break 'side;
                } else {
                    break;
                }
            }
        }
    }
    bank
}

impl Environment {
    pub(crate) fn grow_tree(
        &mut self,
        w: &mut World,
        t: u64,
        p: Cell,
        sapling: Block,
        occupants: FarmOccupants<'_>,
    ) -> bool {
        if matches!(sapling, Block::Azalea | Block::FloweringAzalea) && get(w, p) == sapling {
            return self.azalea_tree(w, t, p, occupants);
        }
        if matches!(sapling, Block::CrimsonFungus | Block::WarpedFungus) {
            return self.grow_fungus(w, t, p, sapling, occupants);
        }
        if sapling.launch_id() != 6 || !(1..HEIGHT as i32).contains(&p[1]) || get(w, p) != sapling {
            return false;
        }
        if sapling.hanging_propagule().is_some() {
            return false;
        }
        let mangrove = sapling.propagule();
        let sapling = sapling.with_waterlogged(false);
        let square = origin(w, p, sapling);
        let p = square.unwrap_or(p);
        let Some(tree) = Tree::from_sapling(sapling, square.is_some(), roll(w.seed(), t, p)) else {
            return false;
        };
        if p[1] + tree.height.max(tree.clearance) >= HEIGHT as i32 {
            return false;
        }

        let mut edits = Vec::new();
        let bases = if square.is_some() {
            &SQUARE[..]
        } else {
            &SQUARE[..1]
        };
        for &d in bases {
            let base = add(p, d);
            if !plant_supported(w, base, sapling) {
                return false;
            }
            let ground = add(base, DOWN);
            if !mangrove || get(w, ground) == Block::Grass {
                edits.push((ground, Block::Dirt));
            }
        }
        if square.is_some() && matches!(sapling, Block::SpruceSapling | Block::JungleSapling) {
            for dx in -1..=1 {
                for dz in -1..=1 {
                    if dx < 0 || dz < 0 {
                        let b = get(w, add(p, [dx, 0, dz]));
                        if b != Block::Air
                            && !(sapling == Block::JungleSapling
                                && (b.timber_axis().is_some() || b.launch_id() == 18))
                        {
                            return false;
                        }
                    }
                }
            }
        }
        for dy in 1..=tree.clearance {
            for dx in -tree.radius..=tree.radius {
                for dz in -tree.radius..=tree.radius {
                    let old = get(w, add(p, [dx, dy, dz]));
                    if old.is_solid() && !old.natural_leaves() {
                        return false;
                    }
                }
            }
        }

        if mangrove && !roots(w, p, &mut edits) {
            return false;
        }
        let mut blocked = false;
        tree.visit(|d, b| {
            let q = add(p, d);
            let old = get(w, q);
            if d[1] > 0
                && old != Block::Air
                && !old.natural_leaves()
                && !(mangrove && old.is_water())
            {
                blocked = true;
            }
            edits.push((q, b));
        });
        if blocked {
            return false;
        }

        if mangrove {
            for [dx, _, dz] in SIDES {
                let q = add(p, [2 * dx, tree.height - 4, 2 * dz]);
                if get(w, q) == Block::Air && roll(w.seed(), t, q).is_multiple_of(2) {
                    edits.push((q, Block::sprout(4, false)));
                }
            }
        }

        // A grown swamp oak supplies the first vines even in an existing world.
        // Hang from the lowest leaves, stopping at obstacles below the canopy.
        if sapling == Block::Sapling
            && crate::travel::Dimension::of(w) == crate::travel::Dimension::Overworld
            && w.surface(p[0], p[2]).biome == Biome::Swamp
        {
            for [dx, _, dz] in SIDES {
                for dy in (0..=tree.height - 4).rev() {
                    let q = add(p, [dx * 2, dy, dz * 2]);
                    if get(w, q) != Block::Air {
                        break;
                    }
                    edits.push((q, Block::Vines));
                }
            }
        }
        if occupants.blocks_plan(&edits) {
            return false;
        }
        for (q, block) in edits {
            self.set(w, t, q, block);
        }
        if square.is_some() && sapling == Block::SpruceSapling {
            self.podzol(w, t, p);
        }
        true
    }
}
