//! Decide once per actual tree, after the terrain gate has accepted it.
//! Leave the older canopy draws and all deposits untouched. Defer committing
//! the nest until sites and vegetation have finished occupying the column.
use super::{Biome, Block, Column, Generator, WIDTH, hash};
use crate::climate::Habitat;

pub(super) struct Colonies {
    origin: [i64; 2],
    seed: u64,
    enabled: bool,
    selected: Vec<Tree>,
}

struct Tree {
    x: usize,
    z: i64,
    stem: usize,
    top: usize,
    east: bool,
}

fn rate(biome: Biome) -> Option<u64> {
    use Biome::*;
    match biome {
        Plains | CherryGrove => Some(20),
        MangroveSwamp => Some(100),
        Forest | BirchGrove => Some(500),
        _ => None,
    }
}

impl Colonies {
    pub(super) fn new(generator: Generator, seed: u64, origin: [i64; 2]) -> Self {
        Self {
            origin,
            seed,
            enabled: generator.has_apiaries(),
            selected: Vec::new(),
        }
    }

    pub(super) fn offer(
        &mut self,
        [ax, az]: [i64; 2],
        biome: Biome,
        habitat: Option<Habitat>,
        stem: i32,
        top: i32,
    ) {
        if !self.enabled {
            return;
        }
        let denominator = match habitat {
            Some(Habitat::Meadow) => 1,
            Some(Habitat::FlowerForest) => 50,
            Some(Habitat::WindsweptForest) => return,
            _ => match rate(biome) {
                Some(n) => n,
                None => return,
            },
        };
        // Only one column can own this tree's nest. A trunk on the very
        // last row contributes its south crown to the next column. Both
        // the nest and its open exit always belong to the same column.
        let x = (ax - self.origin[0]) as usize;
        let z = az - self.origin[1];
        if x >= WIDTH || !(-1..WIDTH as i64 - 1).contains(&z) {
            return;
        }
        let draw = hash(self.seed ^ 0xbee0_c01e, ax, 0, az);
        if !draw.is_multiple_of(denominator) {
            return;
        }
        self.selected.push(Tree {
            x,
            z,
            stem: stem as usize,
            top: top as usize,
            east: draw >> 63 != 0,
        });
    }

    pub(super) fn place(self, column: &mut Column) {
        for tree in self.selected {
            tree.place(column);
        }
    }
}

impl Tree {
    fn place(self, column: &mut Column) {
        let first = if self.east { 1 } else { -1 };
        let corners = if self.z < 0 {
            &[[0, 1]][..]
        } else {
            &[[first, 0], [-first, 0], [0, 1]][..]
        };
        for &[dx, dz] in corners {
            let x = (self.x as i64 + dx) as usize;
            let z = (self.z + dz) as usize;
            if x >= WIDTH || z >= WIDTH - 1 {
                continue;
            }
            for y in (self.stem..self.top).rev() {
                if column.get(x, y, z) != Block::Air
                    || column.get(x, y, z + 1) != Block::Air
                    || !column.get(x, y + 1, z).natural_leaves()
                {
                    continue;
                }
                if self.z >= 0
                    && !matches!(
                        column.get(self.x, y, self.z as usize),
                        Block::Log | Block::BirchLog | Block::MangroveLog | Block::CherryLog
                    )
                {
                    continue;
                }
                column.place_nest(x, y, z);
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn apiary_chances_and_other_plantations() {
        use Biome::*;
        for (biome, n) in [
            (Plains, 20),
            (CherryGrove, 20),
            (MangroveSwamp, 100),
            (Forest, 500),
            (BirchGrove, 500),
        ] {
            assert_eq!(rate(biome), Some(n));
        }
        for biome in [
            DarkForest,
            Swamp,
            Savanna,
            Jungle,
            Taiga,
            Desert,
            IcePlains,
            PaleGarden,
            DappledForest,
        ] {
            assert_eq!(rate(biome), None);
        }
    }

    #[test]
    fn apiary_signed_seams_verify_ownership_exit_and_older_gates() {
        for (ax, az) in [(-1, -17), (0, -1), (16, 15), (-16, 16), (2, 6), (15, 14)] {
            let seed = (0..)
                .find(|&seed| hash(seed ^ 0xbee0_c01e, ax, 0, az).is_multiple_of(20))
                .unwrap();
            let pos = crate::ChunkPos::at(ax as i32, az as i32 + 1);
            let x = ax.rem_euclid(16) as usize;
            let z = az - (i64::from(pos.z) * 16);
            for g in [
                Generator::LushCaves,
                Generator::Apiaries,
                Generator::ApiariesWilderness,
            ] {
                for blocked in [false, true] {
                    let mut c = Column::empty();
                    for row in 0..WIDTH {
                        for column in 0..WIDTH {
                            c.set(column, 81, row, Block::Leaves);
                            if blocked {
                                c.set(column, 80, row, Block::Stone);
                            }
                        }
                    }
                    if z >= 0 {
                        c.set(x, 80, z as usize, Block::Log);
                    }
                    let mut plan =
                        Colonies::new(g, seed, [i64::from(pos.x) * 16, i64::from(pos.z) * 16]);
                    plan.offer([ax, az], Biome::Plains, None, 80, 83);
                    plan.place(&mut c);
                    let homes: Vec<_> = c.bee_nests(pos).collect();
                    assert_eq!(homes.len(), usize::from(!blocked && g.has_apiaries()));
                    if let Some([x, _, z]) = homes.first().copied() {
                        let (x, z) = (x.rem_euclid(16) as usize, z.rem_euclid(16) as usize);
                        assert_eq!(c.get(x, 80, z), Block::BeeNestSouth);
                        assert_eq!(c.get(x, 80, z + 1), Block::Air);
                    }
                }
            }
        }
    }
}
