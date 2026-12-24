//! Grow a connected vent pool across a dry ledge. Complete all checks on
//! the untouched ledge so an unsuitable basin cannot leave shallow cuts.
use super::{Block, Block::*, Column, Habitat, WIDTH, watershed};

#[derive(Clone, Copy)]
struct Vent {
    x: usize,
    z: usize,
    y: i32,
    bits: u64,
}

#[derive(Clone, Copy)]
struct PoolCell {
    x: usize,
    z: usize,
    bed: i32,
}

fn rock(b: Block) -> bool {
    matches!(b, Sulfur | Cinnabar | Stone | Deepslate | Tuff)
}

fn sides(x: usize, z: usize) -> [(usize, usize); 4] {
    [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)]
}

impl Vent {
    fn depth(&self, x: usize, z: usize) -> i32 {
        let (u, v) = (x as i32 - self.x as i32, z as i32 - self.z as i32);
        let a = 3 + ((self.bits >> 2) % 3) as i32;
        let b = 3 + ((self.bits >> 8) % 3) as i32;
        let q = ((self.bits >> 13) % 3) as i32 - 1;
        let score = (u * 8 + v * q * 3).pow(2) * b * b + (v * 8).pow(2) * a * a;
        let bound = 64 * a * a * b * b;
        if score >= bound {
            return 0;
        }
        let depth = match (self.bits >> 17) % 8 {
            0..=4 => 1,
            5..=6 => 2,
            _ => 3,
        };
        depth - score * depth / bound
    }

    fn bank(&self, col: &Column, x: usize, z: usize) -> Option<PoolCell> {
        let depth = self.depth(x, z);
        if depth == 0 {
            return None;
        }
        let get = |h| col.get_signed(x, h, z);
        let y = self.y;
        if !rock(get(y)) || get(y + 1) != Air || get(y + 2) != Air {
            return None;
        }
        // A cut can be shallower next to an aquifer or another gallery.
        // Keep the deepest bed with an intact rim and leave ores untouched.
        let mut bed = y;
        for h in (y - depth + 1..=y).rev() {
            if !rock(get(h - 1))
                || !sides(x, z)
                    .into_iter()
                    .all(|(i, k)| col.get_signed(i, h, k).is_solid())
            {
                break;
            }
            bed = h - 1;
        }
        (bed < y).then_some(PoolCell { x, z, bed })
    }

    fn cut(&self, col: &mut Column, allowed: impl Fn(usize, usize) -> bool) -> bool {
        let inside =
            |x: usize, z: usize| (1..WIDTH - 1).contains(&x) && (1..WIDTH - 1).contains(&z);
        if !inside(self.x, self.z) || !allowed(self.x, self.z) {
            return false;
        }
        let Some(center) = self.bank(col, self.x, self.z) else {
            return false;
        };
        // A cave pool makes gas. Erupting vents belong to surface springs.
        if !rock(col.get_signed(center.x, center.bed - 1, center.z)) {
            return false;
        }
        let mut shape = Vec::with_capacity(48);
        shape.push(center);
        let mut seen = [0_u16; WIDTH];
        seen[self.z] |= 1 << self.x;
        let mut next = 0;
        while next < shape.len() {
            let cell = shape[next];
            next += 1;
            for (x, z) in sides(cell.x, cell.z) {
                if seen[z] & (1 << x) != 0 {
                    continue;
                }
                seen[z] |= 1 << x;
                if inside(x, z)
                    && let Some(q) = self.bank(col, x, z)
                    && allowed(x, z)
                {
                    shape.push(q);
                }
            }
        }
        if shape.len() < 9 {
            return false;
        }
        for &PoolCell { x, z, bed } in &shape {
            col.set_signed(x, bed, z, Sulfur);
            for h in bed + 1..=self.y {
                for (i, k) in sides(x, z) {
                    if rock(col.get_signed(i, h, k)) && allowed(i, k) {
                        col.set_signed(i, h, k, Sulfur);
                    }
                }
                col.set_signed(x, h, z, Water);
            }
        }
        col.set_signed(self.x, center.bed, self.z, WetPotentSulfur);
        true
    }
}

// Collect viable roots before spikes narrow a gallery. Grow only after
// cutting the pools, and recheck the root in case it became water.
#[derive(Default)]
pub(super) struct Shelf {
    vents: Vec<Vent>,
    spikes: Vec<(Vent, i32)>,
}

impl Shelf {
    pub(super) fn sample(
        &mut self,
        [x, z]: [usize; 2],
        y: i32,
        bits: u64,
        cell: Block,
        [below, above]: [Block; 2],
        patch: i32,
    ) {
        let here = Vent { x, z, y, bits };
        if cell == Air
            && y > -49
            && below == Sulfur
            && above == Air
            && (bits >> 32).is_multiple_of(7)
        {
            self.vents.push(Vent { y: y - 1, ..here });
        }
        let step = if matches!(below, Sulfur | Cinnabar) {
            1
        } else if matches!(above, Sulfur | Cinnabar) {
            -1
        } else {
            return;
        };
        let odds = match (cell, step) {
            (Water, _) => 5,
            (_, 1) => 2,
            _ => 4,
        };
        if patch >= 120 && bits.is_multiple_of(odds) {
            self.spikes.push((here, step));
        }
    }

    pub(super) fn place(mut self, col: &mut Column, seed: u64, [x0, z0]: [i64; 2], reserve: i64) {
        let world = |x: usize, z: usize| (x0 + x as i64, z0 + z as i64);
        self.vents.sort_unstable_by_key(|v| v.bits);
        for vent in self.vents {
            let y = vent.y;
            if vent.cut(col, |x, z| {
                let (wx, wz) = world(x, z);
                let r = watershed(seed, wx, wz);
                wx.abs().max(wz.abs()) > reserve
                    && r.at(y) == Habitat::SulfurCaves
                    && r.at(y - 3) == Habitat::SulfurCaves
            }) {
                break;
            }
        }
        for (Vent { x, z, y, bits }, step) in self.spikes {
            let root = y - step;
            if !matches!(col.get_signed(x, root, z), Sulfur | Cinnabar) {
                continue;
            }
            let (wx, wz) = world(x, z);
            let region = watershed(seed, wx, wz);
            let kind = Habitat::SulfurCaves;
            if region.at(root) != kind {
                continue;
            }
            let (_, len) = super::mineral_draw(kind, step, bits);
            let wet = col.get_signed(x, y, z) == Water;
            let spike = Block::spike(step < 0, 0, wet);
            super::mineral(col, [x, z], y, step, kind, (spike, len), &mut |y| {
                region.at(y)
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Generator;

    fn ledge() -> (Column, Vent) {
        let mut col = Column::empty_for(Generator::Watersheds);
        for x in 0..WIDTH {
            for z in 0..WIDTH {
                for y in -16..=-12 {
                    col.set_signed(x, y, z, if y == -12 { Sulfur } else { Deepslate });
                }
            }
        }
        (
            col,
            Vent {
                x: 7,
                z: 7,
                y: -12,
                bits: 7 << 17,
            },
        )
    }

    #[test]
    fn a_connected_pool_respects_the_cave_edge_aquifer_and_ore() {
        let (mut col, vent) = ledge();
        col.set_signed(6, -13, 6, DeepslateDiamondOre);
        col.set_signed(8, -13, 7, Water);
        col.set_signed(7, -11, 8, SulfurSpike);
        // Leave the surrounding bank intact on the other side of the cave.
        col.set_signed(9, -12, 7, Stone);
        assert!(vent.cut(&mut col, |x, _| x < 9));
        assert_eq!(col.get_signed(9, -12, 7), Stone);
        assert_eq!(col.get_signed(6, -13, 6), DeepslateDiamondOre);
        assert_eq!(col.get_signed(8, -13, 7), Water);
        assert_eq!(col.get_signed(7, -11, 8), SulfurSpike);
        assert_eq!(col.get_signed(7, -12, 8), Sulfur);
        // The existing water truncates the center without opening a channel.
        assert_eq!(col.get_signed(7, -12, 7), Water);
        assert_eq!(col.get_signed(7, -13, 7), WetPotentSulfur);
        assert_eq!(col.get_signed(8, -12, 7), Sulfur);
        for x in 1..WIDTH - 1 {
            for z in 1..WIDTH - 1 {
                let get = |y| col.get_signed(x, y, z);
                if get(-12) != Water {
                    continue;
                }
                assert_eq!([get(-11), get(-10)], [Air, Air]);
                let mut h = -12;
                while get(h) == Water {
                    for (i, k) in sides(x, z) {
                        let b = col.get_signed(i, h, k);
                        assert!(b.is_solid() || b == Water);
                    }
                    h -= 1;
                }
                assert!(matches!(get(h), Sulfur | WetPotentSulfur));
            }
        }
    }

    #[test]
    fn narrow_leaking_hot_or_protected_sites_leave_no_partial_pool() {
        let (base, v) = ledge();
        for i in 0..6 {
            let mut col = base.clone();
            let mut trial = v;
            match i {
                0 => {
                    col.set_signed(7, -12, 6, Air);
                }
                1 => {
                    col.set_signed(7, -16, 7, MagmaBlock);
                }
                2 => {
                    col.set_signed(7, -16, 7, Lava);
                }
                3 => trial.x = 0,
                4 => {
                    col.set_signed(7, -11, 7, Stone);
                }
                _ => {}
            }
            let prior = col.clone();
            assert!(!trial.cut(&mut col, |x, z| i != 5 || x == 7 && z == 7));
            for x in 0..WIDTH {
                for z in 0..WIDTH {
                    for y in -17..=-9 {
                        assert_eq!(col.get_signed(x, y, z), prior.get_signed(x, y, z));
                    }
                }
            }
        }
    }

    #[test]
    fn wet_and_dry_spikes_face_the_gap_and_own_their_roots() {
        for step in [-1, 1] {
            for cell in [Water, Air] {
                let mut col = Column::empty_for(Generator::Watersheds);
                let get = |c: &Column, k| c.get_signed(1, -6 + step * k, 2);
                col.set_signed(1, -6, 2, Cinnabar);
                for i in 1..=4 {
                    col.set_signed(1, -6 + step * i, 2, cell);
                }
                col.set_signed(1, -6 + step * 5, 2, Stone);
                let wet = cell == Water;
                super::super::mineral(
                    &mut col,
                    [1, 2],
                    -6 + step,
                    step,
                    Habitat::SulfurCaves,
                    (Block::spike(step < 0, 0, wet), 4),
                    &mut |_| Habitat::SulfurCaves,
                );
                assert_eq!(get(&col, 0), Sulfur);
                assert_eq!(get(&col, 1), Block::spike(step < 0, 2, wet));
                assert_eq!(get(&col, 2), Block::spike(step < 0, 0, wet));
                assert_eq!([get(&col, 3), get(&col, 4)], [cell, cell]);
            }
        }
    }
}
