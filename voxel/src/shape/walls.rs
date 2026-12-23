//! Resolve a run from its top. No saved corner flags, recursive reads, or
//! borrowed references survive a change to the block covering the wall.
use super::{Block, Bounds, Shape, at, full_face_with, horizontal};

mod growth;
pub use growth::WallGrowth;

// Bits run west, east, north, south.
const SIDES: [[i32; 3]; 4] = [[-1, 0, 0], [1, 0, 0], [0, 0, -1], [0, 0, 1]];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WallForm {
    arms: u8,
    high: u8,
    post: bool,
}

#[derive(Default, Clone, Copy)]
struct Cover {
    through: u8,
    middle: bool,
    force: bool,
}

fn links(neighbors: [Block; 4], mut around: impl FnMut([i32; 3]) -> [Block; 4]) -> u8 {
    let mut arms = 0;
    for (i, b) in neighbors.into_iter().enumerate() {
        let joined = match b.launch_id() {
            101 | 102 | 160 | 226 => true,
            _ if b.is_wall() => true,
            107 => b.rotation() % 2 == i / 2,
            18 | 85 | 86 | 91 | 103 | 113 | 4256 | 4389 => false,
            _ if b.is_solid() => {
                let sides = if b.stair().is_some() {
                    around(SIDES[i])
                } else {
                    [Block::Air; 4]
                };
                full_face_with(b, SIDES[i], sides)
            }
            _ => false,
        };
        arms |= u8::from(joined) << i;
    }
    arms
}

impl Cover {
    fn from_bottom(b: Block, shape: Shape) -> Self {
        // Noncolliding plates need the same post as their support check.
        let force = b.is_banner()
            || matches!(b.circuit_id(), 63 | 70 | 72 | 75 | 76 | 248)
            || matches!(b, Block::Torch | Block::CopperTorch | Block::SoulTorch);
        // Merge bottom rectangles first. A turned stair or other multipart
        // base can cover a strip with more than one component.
        let mut rows = [0u16; 16];
        for part in shape.parts().iter().filter(|p| p.min[1] == 0) {
            let bits = ((1u32 << part.max[0]) - (1u32 << part.min[0])) as u16;
            for row in &mut rows[usize::from(part.min[2])..usize::from(part.max[2])] {
                *row |= bits;
            }
        }
        let covered = |range: std::ops::Range<usize>, mask: u16| {
            rows[range].iter().all(|row| row & mask == mask)
        };
        let center = 0x0180;
        let middle = covered(7..9, center);
        let mut through = 0;
        for (side, yes) in [
            covered(7..9, 0x01ff),
            covered(7..9, 0xff80),
            covered(0..9, center),
            covered(7..16, center),
        ]
        .into_iter()
        .enumerate()
        {
            through |= u8::from(yes) << side;
        }
        Self {
            through,
            middle,
            force,
        }
    }

    fn below(self, arms: u8) -> WallForm {
        let high = arms & self.through;
        let opposite = high & 3 == 3 || high & 12 == 12;
        let post = !matches!(arms, 3 | 12 | 15) || self.force || (self.middle && !opposite);
        WallForm { arms, high, post }
    }
}

fn row_links(cell @ [x, y, z]: [i32; 3], mut read: impl FnMut([i32; 3]) -> Block) -> u8 {
    links(horizontal(cell, &mut read), |[dx, _, dz]| {
        horizontal([x + dx, y, z + dz], &mut read)
    })
}

impl WallForm {
    fn cover(self) -> Cover {
        Cover {
            through: self.arms,
            middle: true,
            force: self.post,
        }
    }

    /// Partition the free volume into disjoint strips. The north and south
    /// strips own the corners. Each connected arm can split its strip in
    /// two and leave a shallow water cap. No allocation in contact checks.
    pub fn water(self) -> impl Iterator<Item = Bounds> {
        let mut free = [Bounds::default(); 13];
        let mut count = 0;
        let mut add = |min: [u8; 3], max: [u8; 3]| {
            if (0..3).all(|axis| min[axis] < max[axis]) {
                free[count] = Bounds { min, max };
                count += 1;
            }
        };
        let lo = if self.post { 4 } else { 5 };
        let hi = 16 - lo;
        for side in 0..4 {
            let mut min = [0, 0, 0];
            let mut max = [16, 16, 16];
            let axis = if side < 2 { 0 } else { 2 };
            let across = 2 - axis;
            if side < 2 {
                min[2] = lo;
                max[2] = hi;
            }
            if side % 2 == 0 {
                max[axis] = lo;
            } else {
                min[axis] = hi;
            }
            if self.arms & (1 << side) == 0 {
                add(min, max);
            } else {
                let mut end = max;
                end[across] = 5;
                add(min, end);
                let mut start = min;
                start[across] = 11;
                add(start, max);
                if self.high & (1 << side) == 0 {
                    min[across] = 5;
                    max[across] = 11;
                    min[1] = 14;
                    add(min, max);
                }
            }
        }
        if !self.post && self.high == 0 {
            add([lo, 14, lo], [hi, 16, hi]);
        }
        free.into_iter().take(count)
    }

    pub fn geometry(self, collision: bool) -> Shape {
        let mut s = Shape::empty();
        let lo = if self.post { 4 } else { 5 };
        let hi = 16 - lo;
        let height = |high| {
            if collision {
                24
            } else if high {
                16
            } else {
                14
            }
        };
        s.add([lo, 0, lo], [hi, height(self.post || self.high != 0), hi]);
        for i in 0..4 {
            if self.arms & (1 << i) == 0 {
                continue;
            }
            let mut min = [5, 0, 5];
            let mut max = [11, height(self.high & (1 << i) != 0), 11];
            let d = if i < 2 { 0 } else { 2 };
            if i % 2 == 0 {
                min[d] = 0;
                max[d] = lo;
            } else {
                min[d] = hi;
                max[d] = 16;
            }
            s.add(min, max);
        }
        s
    }
}

/// Resolve the requested cell and every adjoining wall above it, handing
/// the other forms to a mesh cache in descending order. For aiming and
/// movement the caller can discard the intermediate forms.
pub fn wall_stack(
    [x, y, z]: [i32; 3],
    mut read: impl FnMut([i32; 3]) -> Block,
    mut emit: impl FnMut([i32; 3], WallForm),
) -> WallForm {
    let mut top = y + 1;
    let mut above = Block::Air;
    while top < crate::Generator::Tall.max_y() {
        above = read([x, top, z]);
        if !above.is_wall() {
            break;
        }
        top += 1;
        above = Block::Air;
    }
    let mut cover = Cover::default();
    if above != Block::Air {
        let around = if super::connected(above) {
            horizontal([x, top, z], &mut read)
        } else {
            [Block::Air; 4]
        };
        // Use the same attachment face as full_face_with for a honey cap.
        cover = Cover::from_bottom(above, at(above, around, above != Block::HoneyBlock));
    }
    for row in (y..top).rev() {
        let cell = [x, row, z];
        let arms = row_links(cell, &mut read);
        let form = cover.below(arms);
        if row == y {
            return form;
        }
        emit(cell, form);
        cover = form.cover();
    }
    unreachable!("the queried wall is included")
}

pub(super) fn column(
    cell: [i32; 3],
    collision: bool,
    read: impl FnMut([i32; 3]) -> Block,
) -> Shape {
    wall_stack(cell, read, |_, _| {}).geometry(collision)
}
pub(super) fn single(neighbors: [Block; 4], collision: bool) -> Shape {
    Cover::default()
        .below(links(neighbors, |_| [Block::Air; 4]))
        .geometry(collision)
}

pub(super) fn item() -> Shape {
    let mut shape = WallForm {
        arms: 3,
        high: 0,
        post: true,
    }
    .geometry(false);
    shape.parts[..shape.count].sort_unstable_by_key(|part| part.min[0]);
    shape
}

#[cfg(test)]
mod tests;
