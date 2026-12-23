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
            for depth in 0..=11.min(p[1] - w.min_y()) {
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
        if sapling.launch_id() != 6
            || !(w.min_y() + 1..w.max_y()).contains(&p[1])
            || get(w, p) != sapling
        {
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
        if p[1] + tree.height.max(tree.clearance) >= w.max_y() {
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
        let nest = nest_site(w, t, p, sapling, tree.height, &edits, occupants);
        for (q, block) in edits {
            self.set(w, t, q, block);
        }
        // Try one exposed side of the lower trunk on half of grown poplars.
        // A shelf is optional. A neighbor or player can block it without
        // preventing an otherwise valid sapling from growing.
        if sapling == Block::PoplarSapling {
            let draw = roll(w.seed() ^ 0x0073_6865_6c66, t, p);
            if draw.is_multiple_of(2) {
                let shelf = Block::shelf_mushroom((draw >> 8) as u8 % 4, draw >> 63 != 0);
                let q = add(add(p, UP), shelf.support().unwrap().map(|d| -d));
                if get(w, q) == Block::Air && !occupants.blocks(q, shelf) {
                    self.set(w, t, q, shelf);
                }
            }
        }
        if let Some(q) = nest
            && get(w, q) == Block::Air
            && self.set(w, t, q, Block::BeeNestSouth)
        {
            self.grown_nests.insert(q);
        }
        if square.is_some() && sapling == Block::SpruceSapling {
            self.podzol(w, t, p);
        }
        true
    }
}

/// The flower tag used for tree growth includes waterlogged propagules.
/// Nectar gathering has its own dry-plant requirement.
fn nest_site(
    w: &mut World,
    t: u64,
    p: Cell,
    sapling: Block,
    height: i32,
    edits: &[(Cell, Block)],
    occupants: FarmOccupants<'_>,
) -> Option<Cell> {
    use Block::*;
    let rate = match sapling {
        Sapling | BirchSapling | CherrySapling => 20,
        MangrovePropagule => 100,
        _ => return None,
    };
    let draw = roll(w.seed() ^ 0xf047_ebb5, t, p);
    if !draw.is_multiple_of(rate) {
        return None;
    }
    if sapling != MangrovePropagule
        && !(-2..=2).any(|x| {
            (-2..=2).any(|z| {
                let plant = get(w, add(p, [x, 0, z])).with_waterlogged(false);
                matches!(plant, GoldenDandelion | ClosedEyeblossom) || plant.bee_plant()
            })
        })
    {
        return None;
    }
    let planned = |w: &mut World, cell: Cell| {
        edits
            .iter()
            .rev()
            .find_map(|&(q, b)| (q == cell).then_some(b))
            .unwrap_or_else(|| get(w, cell))
    };
    let first = if draw >> 63 != 0 { 1 } else { -1 };
    for [dx, dz] in [[first, 0], [-first, 0], [0, 1]] {
        for dy in (0..height).rev() {
            let q = add(p, [dx, dy, dz]);
            if planned(w, q) == Air
                && planned(w, add(q, [0, 0, 1])) == Air
                && planned(w, add(q, [0, 1, 0])).natural_leaves()
                && !occupants.blocks(q, BeeNestSouth)
            {
                return Some(q);
            }
        }
    }
    None
}

#[cfg(test)]
mod apiary {
    use super::*;
    use crate::life::Life;
    use Block::*;
    use rustcraft_voxel::Generator;
    const BASE: Cell = [-1, 108, 15];

    fn plot(generator: Generator, sapling: Block, flower: Option<(Block, Cell)>) -> World {
        let mut w = World::with_generator(18, generator);
        for x in -5..=4 {
            for z in 11..=19 {
                for y in 107..=119 {
                    w.set(x, y, z, if y == 107 { Grass } else { Air });
                }
            }
        }
        w.set(BASE[0], BASE[1], BASE[2], sapling);
        if let Some((b, d)) = flower {
            let [x, y, z] = add(BASE, d);
            w.set(x, y, z, b);
        }
        w
    }

    #[test]
    fn apiary_saplings_require_same_height_flower_at_most_two_away_except_mangrove() {
        for (sapling, flower, expected) in [
            (Sapling, Some((Flower, [2, 0, 2])), true),
            (BirchSapling, Some((ClosedEyeblossom, [2, 0, 2])), true),
            (Sapling, Some((OpenEyeblossom, [2, 0, 2])), true),
            (BirchSapling, Some((FloweringAzalea, [-2, 0, 2])), true),
            (CherrySapling, Some((Rose, [2, 0, -2])), true),
            (Sapling, Some((CherryLeaves, [2, 0, 0])), true),
            (Sapling, Some((FloweringAzaleaLeaves, [0, 0, -2])), true),
            (Sapling, Some((SporeBlossom, [-1, 0, 0])), true),
            (
                Sapling,
                Some((MangrovePropagule.with_waterlogged(true), [-2, 0, 1])),
                true,
            ),
            (Sapling, Some((Rose, [3, 0, 0])), false),
            (Sapling, Some((Flower, [2, -1, 2])), false),
            (Sapling, Some((Azalea, [1, 0, 0])), false),
            (Sapling, None, false),
            (BirchSapling, None, false),
            (CherrySapling, None, false),
            (SpruceSapling, Some((Rose, [2, 0, -2])), false),
            (MangrovePropagule, None, true),
        ] {
            let mut w = plot(Generator::LushCaves, sapling, flower);
            let tick = (0..)
                .find(|t| roll(w.seed() ^ 0xf047_ebb5, *t, BASE).is_multiple_of(100))
                .unwrap();
            let mut env = Environment::default();
            assert!(
                env.grow_tree(&mut w, tick, BASE, sapling, Default::default()),
                "{sapling:?} {flower:?}"
            );
            assert_eq!(
                !env.grown_nests.is_empty(),
                expected,
                "{sapling:?} {flower:?}"
            );
            assert!(env.grown_nests.len() <= 1);
        }
    }

    #[test]
    fn apiary_growth_keeps_historical_generators_and_the_pending_colony_through_reload() {
        for g in [
            Generator::Launch,
            Generator::Woodlands,
            Generator::LushCavesWilderness,
            Generator::NetherQuarry,
            Generator::End,
            Generator::Apiaries,
        ] {
            let mut w = plot(g, BirchSapling, Some((Flower, [2, 0, 2])));
            let tick = (0..)
                .find(|t| roll(w.seed() ^ 0xf047_ebb5, *t, BASE).is_multiple_of(20))
                .unwrap();
            let mut l = Life::default();
            assert!(
                l.environment
                    .grow_tree(&mut w, tick, BASE, BirchSapling, Default::default())
            );
            let &nest = l.environment.grown_nests.first().unwrap();
            assert_eq!(get(&mut w, nest), BeeNestSouth);
            let mut buf = Vec::new();
            w.snapshot().write_to(&mut buf).unwrap();
            let mut w = World::from_bytes(&buf).unwrap();
            let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            l.tick(&mut w, &[]);
            assert_eq!(w.generator(), g);
            assert!((2..=3).contains(&l.bee_count(nest)));
            let n = l.bee_count(nest);
            l.tick(&mut w, &[]);
            assert_eq!(l.bee_count(nest), n);
            assert!(l.environment.grown_nests.is_empty());
        }
    }
}
