//! Decorate finished natural trees, after structures, vines and ground cover.
//! Sapling growth shares the tree shape but never runs this pass.
use super::{Block, Column, Habitat, Tree, WIDTH, anchor, giant_jungle, hash, jungle_bush};
use crate::{ChunkPos, climate::watershed};

fn eligible(habitat: Habitat) -> bool {
    matches!(habitat, Habitat::Jungle | Habitat::SparseJungle)
}

pub(crate) fn place(seed: u64, pos: ChunkPos, column: &mut Column) {
    let side = WIDTH as i64;
    let x0 = i64::from(pos.x) * side;
    let z0 = i64::from(pos.z) * side;
    for gz in z0.div_euclid(7)..=(z0 + side - 1).div_euclid(7) {
        for gx in x0.div_euclid(7)..=(x0 + side - 1).div_euclid(7) {
            let (h, [ax, az]) = anchor(seed, gx, gz);
            let (x, z) = ((ax - x0) as usize, (az - z0) as usize);
            if x >= WIDTH || z >= WIDTH || giant_jungle(h) || jungle_bush(h) {
                continue;
            }
            // One in five ordinary trees can bear pods. This draw belongs
            // to the tree, independent of how many sides have space.
            let bits = hash(h ^ 0x636f_636f, ax, 0, az);
            if !bits.is_multiple_of(5) {
                continue;
            }
            let region = watershed(seed, ax, az);
            if !eligible(region.habitat) {
                continue;
            }
            let stem = region.surface.height + 1;
            let tree = Tree::from_sapling(Block::JungleSapling, false, h).unwrap();
            let top = stem + tree.height;
            if column.get_signed(x, top, z) != Block::JungleLeaves
                || !(stem..top).all(|y| column.get_signed(x, y, z) == Block::JungleLog)
            {
                continue;
            }
            // Try each exposed lower face independently. Keep support and
            // pod in one column so a neighboring foundation cannot split them.
            for dy in 0..3 {
                for turn in 0..4 {
                    let draw = hash(bits, turn, dy, 0);
                    if !draw.is_multiple_of(4) {
                        continue;
                    }
                    let pod = Block::cocoa(turn as u8, ((draw >> 32) % 3) as u8);
                    let [dx, _, dz] = pod.support().unwrap();
                    let (u, v) = (ax - i64::from(dx), az - i64::from(dz));
                    let (i, j) = ((u - x0) as usize, (v - z0) as usize);
                    let y = stem + dy as i32;
                    if i < WIDTH
                        && j < WIDTH
                        && column.get_signed(i, y, j) == Block::Air
                        && eligible(watershed(seed, u, v).habitat)
                    {
                        column.set_signed(i, y, j, pod);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Generator;

    #[test]
    fn a_missing_log_or_an_occupied_face_blocks_the_pod() {
        let pos = ChunkPos::at(-956, -885);
        let col = Generator::Watersheds.column(0, pos);
        let (x, z) = (
            (-956_i32).rem_euclid(16) as usize,
            (-885_i32).rem_euclid(16) as usize,
        );
        assert_eq!(col.get_signed(x, 66, z), Block::Air);
        assert_eq!(col.get_signed(x + 1, 66, z), Block::JungleLog);
        let mut clear = col.clone();
        place(0, pos, &mut clear);
        assert_eq!(clear.get_signed(x, 66, z), Block::cocoa(1, 0));

        let mut missing = col.clone();
        missing.set_signed(x + 1, 66, z, Block::Air);
        place(0, pos, &mut missing);
        assert_eq!(missing.get_signed(x, 66, z), Block::Air);

        let mut occupied = col;
        occupied.set_signed(x, 66, z, Block::Vines);
        place(0, pos, &mut occupied);
        assert_eq!(occupied.get_signed(x, 66, z), Block::Vines);
    }
}
