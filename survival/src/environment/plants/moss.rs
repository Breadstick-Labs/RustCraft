//! Fertilized moss selects one exposed cell per column. Start each scan at
//! the original ground height plus one and stop at the first surface.
use super::*;
use Block::*;

fn converts(block: Block) -> bool {
    matches!(
        block,
        Andesite
            | CoarseDirt
            | Deepslate
            | DeepslateX
            | DeepslateZ
            | Diorite
            | Dirt
            | Granite
            | Grass
            | Mud
            | Mycelium
            | Podzol
            | RootedDirt
            | Stone
            | Tuff
            | MossBlock
            | PaleMossBlock
    ) || block.root_axis().is_some()
}

fn surface(w: &mut World, start: Cell) -> Option<Cell> {
    let empty = get(w, start) == Air;
    let (step, limit) = if empty { (DOWN, 6) } else { (UP, 4) };
    let mut p = start;
    // Include the starting block on an upward search. A blocked surface
    // stops the search even if it cannot turn into moss.
    for height in 0..=limit {
        if height != 0 {
            p = add(p, step);
        }
        if p[1] < w.min_y() || p[1] + 1 >= w.max_y() {
            break;
        }
        let here = get(w, p);
        if here != Air && get(w, add(p, UP)) == Air {
            return converts(here).then_some(p);
        }
    }
    None
}

fn cover(pale: bool, bits: u64) -> Block {
    // The two moss types share their grass and carpet weights.
    match bits % if pale { 85 } else { 96 } {
        0..=49 => GrassTuft,
        50..=74 if pale => PaleMossCarpet,
        50..=74 => MossCarpet,
        75..=84 => DoubleTallGrass,
        85..=91 => Azalea,
        _ => FloweringAzalea,
    }
}

fn soil(block: Block) -> bool {
    matches!(
        block,
        Grass | Dirt | Mycelium | CoarseDirt | RootedDirt | MossBlock | PaleMossBlock | Mud
    ) || block.root_axis().is_some()
}

impl Environment {
    pub(in crate::environment) fn spread_moss(
        &mut self,
        w: &mut World,
        t: u64,
        p: Cell,
        moss: Block,
        occupants: FarmOccupants<'_>,
        items: crate::ItemSet,
    ) -> bool {
        if p[1] + 1 >= w.max_y() || get(w, add(p, UP)) != Air {
            return false;
        }
        let r = roll(w.seed(), t, p);
        let rx = 2 + (r & 1) as i32;
        let rz = 2 + ((r >> 1) & 1) as i32;
        for x in -rx..=rx {
            for z in -rz..=rz {
                let col = add(p, [x, 1, z]);
                let bits = roll(w.seed(), t, col);
                let edge = u8::from(x.abs() == rx) + u8::from(z.abs() == rz);
                if edge == 2 || edge == 1 && bits.is_multiple_of(4) {
                    continue;
                }
                let Some(base) = surface(w, col) else {
                    continue;
                };
                if !get(w, base).is_solid() || occupants.blocks(base, moss) {
                    continue;
                }
                if get(w, base) != moss {
                    self.set(w, t, base, moss);
                }
                if mix(bits) % 5 < 3 {
                    let top = add(base, UP);
                    let foliage = match cover(moss == PaleMossBlock, mix(bits.rotate_left(37))) {
                        // Older players cannot break the projected two-cell plant.
                        DoubleTallGrass if items != crate::ItemSet::Current => TallGrass,
                        other => other,
                    };
                    if foliage == DoubleTallGrass {
                        self.grow_double(w, t, top, foliage);
                    } else if !foliage.is_solid() || !occupants.blocks(top, foliage) {
                        self.set(w, t, top, foliage);
                    }
                }
            }
        }
        true
    }

    pub(super) fn podzol(&mut self, w: &mut World, t: u64, p: Cell) {
        let mut bits = roll(w.seed(), t, p);
        let mut patch = |x: i32, z: i32| {
            for dx in -2i32..=2 {
                for dz in -2i32..=2 {
                    if dx.abs() == 2 && dz.abs() == 2 {
                        continue;
                    }
                    for dy in (-3..=2).rev() {
                        let q = add(p, [x + dx, dy, z + dz]);
                        let b = get(w, q);
                        if soil(b) {
                            self.set(w, t, q, Podzol);
                            break;
                        }
                        if b == Podzol || b != Air && dy < 0 {
                            break;
                        }
                    }
                }
            }
        };
        for [x, z] in [[-1, -1], [-1, 2], [2, -1], [2, 2]] {
            patch(x, z);
        }
        for _ in 0..5 {
            bits = mix(bits);
            let (x, z) = ((bits % 8) as i32, (bits / 8 % 8) as i32);
            if matches!(x, 0 | 7) || matches!(z, 0 | 7) {
                patch(x - 3, z - 3);
            }
        }
    }

    pub(super) fn azalea_tree(
        &mut self,
        w: &mut World,
        t: u64,
        p: Cell,
        occupants: FarmOccupants<'_>,
    ) -> bool {
        let seed = w.seed();
        let plant = get(w, p);
        if !(w.min_y() + 1..w.max_y() - 5).contains(&p[1]) || !plant_supported(w, p, plant) {
            return false;
        }
        let bits = roll(seed, t, p);
        if bits % 100 >= 45 {
            return true;
        }
        for y in 1..=5 {
            for x in -1..=1 {
                for z in -1..=1 {
                    let b = get(w, add(p, [x, y, z]));
                    if b != Air && !b.is_leaves() && b.timber_axis().is_none() {
                        return true;
                    }
                }
            }
        }
        let mut plan = vec![(add(p, DOWN), RootedDirt)];
        rustcraft_voxel::trees::azalea(bits, |d, part| {
            let q = add(p, d);
            let old = get(w, q);
            if part == Log {
                plan.push((q, part));
            } else if old == Air || old.natural_leaves() {
                plan.push((q, part.with_waterlogged(old.is_waterlogged())));
            }
        });

        if occupants.blocks_plan(&plan) {
            return false;
        }
        for (q, next) in plan {
            self.set(w, t, q, next);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::Generator;

    const P: Cell = [15, 92, -16];

    fn terrain() -> World {
        World::with_generator(3, Generator::End)
    }

    #[test]
    fn moss_scans_stop_at_the_first_surface_even_when_not_convertible() {
        let mut w = terrain();
        let start = add(P, UP);
        for dy in -6..=4 {
            for y in -7..=6 {
                w.set(15, start[1] + y, -16, if y <= dy { Stone } else { Air });
            }
            let expected = add(start, [0, dy, 0]);
            assert_eq!(surface(&mut w, start), Some(expected));
            w.set(15, expected[1], -16, Glass);
            assert_eq!(surface(&mut w, start), None);
        }
        for depth in [-7, 5] {
            for y in -8..=6 {
                w.set(15, start[1] + y, -16, if y <= depth { Stone } else { Air });
            }
            assert_eq!(surface(&mut w, start), None);
        }
        for (pale, n) in [(true, 85), (false, 96)] {
            let grass = (0..n).filter(|&k| cover(pale, k) == GrassTuft).count();
            let tall = (0..n)
                .filter(|&k| cover(pale, k) == DoubleTallGrass)
                .count();
            let carpet = (0..n)
                .filter(|&k| matches!(cover(pale, k), MossCarpet | PaleMossCarpet))
                .count();
            let blooming = (0..n)
                .filter(|&k| cover(pale, k) == FloweringAzalea)
                .count();
            assert_eq!(
                (grass, tall, carpet, blooming),
                (50, 10, 25, if pale { 0 } else { 4 })
            );
        }
    }

    #[test]
    fn moss_works_across_both_seams_excludes_corners_and_respects_occupied_space() {
        for moss in [MossBlock, PaleMossBlock] {
            let mut w = terrain();
            let mut e = Environment::default();
            for x in -4..=4 {
                for z in -4..=4 {
                    w.set(P[0] + x, P[1], P[2] + z, Stone);
                }
            }
            w.set(P[0], P[1], P[2], moss);
            w.set(P[0], P[1] + 1, P[2], Glass);
            assert!(!e.fertilize(&mut w, P));
            assert!(e.take_changes().is_empty());
            w.set(P[0], P[1] + 1, P[2], Air);
            assert!(e.fertilize(&mut w, P));
            for x in -4i32..=4 {
                for z in -4i32..=4 {
                    let p = add(P, [x, 0, z]);
                    if x.abs() <= 1 && z.abs() <= 1 {
                        assert_eq!(get(&mut w, p), moss);
                    }
                    if x.abs() == 4 || z.abs() == 4 || x.abs() + z.abs() == 6 {
                        assert_eq!(get(&mut w, p), Stone);
                    }
                }
            }
            let person = FarmOccupants {
                user: Some([16.5, 93., -15.5]),
                ..Default::default()
            };
            for t in 0..96 {
                w.set(16, 93, -16, Air);
                w.set(15, 93, -16, Air);
                assert!(e.feed_near(&mut w, t, P, person));
                assert!(!get(&mut w, [16, 93, -16]).is_solid());
            }
        }
    }

    #[test]
    fn azalea_clearance_body_and_single_root_are_checked_before_growth() {
        for plant in [Azalea, FloweringAzalea] {
            let mut w = terrain();
            let mut e = Environment::default();
            let ok = (0..100).find(|&t| roll(w.seed(), t, P) % 100 < 45).unwrap();
            let miss = (0..100)
                .find(|&t| roll(w.seed(), t, P) % 100 >= 45)
                .unwrap();
            w.set(15, 91, -16, Clay);
            w.set(15, 92, -16, plant);
            assert!(e.grow_tree(&mut w, miss, P, plant, Default::default()));
            assert!(e.take_changes().is_empty());
            w.set(16, 97, -15, Glass);
            assert!(e.grow_tree(&mut w, ok, P, plant, Default::default()));
            assert!(e.take_changes().is_empty());
            w.set(16, 97, -15, Air);
            let person = FarmOccupants {
                user: Some([15.5, 93., -15.5]),
                ..Default::default()
            };
            assert!(!e.grow_tree(&mut w, ok, P, plant, person));
            assert!(e.take_changes().is_empty());
            assert!(e.grow_tree(&mut w, ok, P, plant, Default::default()));
            let mut root = 0;
            let mut leaves = 0;
            for p in e.take_changes() {
                let b = get(&mut w, p);
                if b == RootedDirt {
                    root += 1;
                }
                if b.natural_leaves() {
                    leaves += 1;
                    assert!(supported_leaf(&mut w, p));
                }
                assert_ne!(b, HangingRoots);
            }
            assert_eq!(root, 1);
            assert!(leaves > 20);
            assert_eq!(get(&mut w, P), Log);
            assert_eq!(get(&mut w, add(P, DOWN)), RootedDirt);
        }
    }
}
