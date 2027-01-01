//! Natural strikes need only inspect existing rods in active columns. There
//! are no generated rods. A distant saved structure must not load for a storm.
use super::{ADJ, Block, Cell, Environment, World, add, mix};
#[cfg(test)]
use rustcraft_voxel::HEIGHT;
use rustcraft_voxel::{ChunkPos, WIDTH, shape};

pub(super) fn divert(w: &World, [x, y, z]: Cell) -> Option<Cell> {
    const RADIUS: u32 = 128;
    let mut best = None;
    for pos in w.edits_near(ChunkPos::at(x, z), RADIUS.div_ceil(WIDTH as u32) as u16) {
        let Some(column) = w.loaded(pos) else {
            continue;
        };
        let (Some(base_x), Some(base_z)) = (
            pos.x.checked_mul(WIDTH as i32),
            pos.z.checked_mul(WIDTH as i32),
        ) else {
            continue;
        };
        for (index, block) in w.column_edits(pos) {
            if block.rod_facing().is_none() {
                continue;
            }
            let n = index as usize;
            let (i, j, k) = (n % WIDTH, n / (WIDTH * WIDTH), n / WIDTH % WIDTH);
            let rod = [
                base_x + i as i32,
                column.min_y() + j as i32,
                base_z + k as i32,
            ];
            let d2 =
                x.abs_diff(rod[0]).pow(2) + y.abs_diff(rod[1]).pow(2) + z.abs_diff(rod[2]).pow(2);
            // A stable coordinate tie break makes save order irrelevant.
            if d2 <= RADIUS * RADIUS
                && best.is_none_or(|old| (d2, rod) < old)
                && (rod[1] + 1..column.min_y() + column.occupied_height() as i32)
                    .all(|above| column.get_signed(i, above, k).is_air())
            {
                best = Some((d2, rod));
            }
        }
    }
    best.map(|(_, rod)| rod)
}

pub(crate) fn catches(w: &World, p: Cell) -> bool {
    w.contains_y(p[1]) && w.loaded_block(p) == Some(Block::Air) && supported(w, p)
}

pub(super) fn supported(w: &World, p: Cell) -> bool {
    let down = [0, -1, 0];
    // Soul sand supports soul fire despite its recessed collision surface.
    w.loaded_block(add(p, down))
        .is_some_and(|b| super::soul_fire_base(b) || shape::full_face(b, down))
        || ADJ
            .into_iter()
            .any(|side| w.loaded_block(add(p, side)).is_some_and(super::flammable))
}

impl Environment {
    /// The arc terminates in the air above the tip. Never replace the
    /// rod or the face receiving its strong signal, even for sideways rods.
    pub(crate) fn spark_rod(&mut self, w: &mut World, time: u64, rod: Cell) {
        let Some(face) = w.loaded_block(rod).and_then(Block::rod_facing) else {
            return;
        };
        let support = add(rod, face.map(|v| -v));
        let at = add(rod, [0, 1, 0]);
        let mut roll = Self::fire_roll(w, time, at);
        for attempt in 0..=4 {
            let offset = if attempt == 0 {
                [0; 3]
            } else {
                roll = mix(roll);
                [
                    (roll % 3) as i32 - 1,
                    (roll / 3 % 3) as i32 - 1,
                    (roll / 9 % 3) as i32 - 1,
                ]
            };
            let cell = add(at, offset);
            if cell != rod
                && cell != support
                && catches(w, cell)
                && self.set(w, time, cell, Block::Fire)
            {
                self.lightning_fire = true;
            }
        }
    }
}

#[cfg(test)]
mod tests;
