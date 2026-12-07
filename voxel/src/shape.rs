//! Local bounds use sixteenths of a block. They are shared by collision,
//! picking and the mesh builder so partial blocks have a single definition.
use crate::Block;
use glam::Vec3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bounds {
    pub min: [u8; 3],
    pub max: [u8; 3],
}
impl Bounds {
    const FULL: Self = Self {
        min: [0; 3],
        max: [16; 3],
    };
    pub fn overlaps(self, low: Vec3, high: Vec3) -> bool {
        let a = Vec3::from_array(self.min.map(|v| f32::from(v) / 16.));
        let b = Vec3::from_array(self.max.map(|v| f32::from(v) / 16.));
        a.cmplt(high).all() && b.cmpgt(low).all()
    }
    pub fn ray(self, origin: Vec3, dir: Vec3, reach: f32) -> Option<f32> {
        let (mut enter, mut exit) = (0f32, reach);
        for i in 0..3 {
            let lo = self.min[i] as f32 / 16.;
            let hi = self.max[i] as f32 / 16.;
            if dir[i].abs() < 0.000001 {
                if origin[i] < lo || origin[i] > hi {
                    return None;
                }
            } else {
                let a = (lo - origin[i]) / dir[i];
                let b = (hi - origin[i]) / dir[i];
                enter = enter.max(a.min(b));
                exit = exit.min(a.max(b));
                if exit < enter {
                    return None;
                }
            }
        }
        Some(enter)
    }
}

#[derive(Clone, Copy)]
pub struct Shape {
    parts: [Bounds; 5],
    count: usize,
}
impl Shape {
    pub fn parts(&self) -> &[Bounds] {
        &self.parts[..self.count]
    }
    fn empty() -> Self {
        Self {
            parts: [Bounds::FULL; 5],
            count: 0,
        }
    }
    fn add(&mut self, min: [u8; 3], max: [u8; 3]) {
        self.parts[self.count] = Bounds { min, max };
        self.count += 1;
    }
    pub fn full(&self) -> bool {
        self.parts() == [Bounds::FULL]
    }
}
fn joins(block: Block, neighbor: Block) -> bool {
    if matches!(block.launch_id(), 101 | 102) {
        neighbor == block || neighbor == Block::Glass || neighbor.is_solid()
    } else {
        neighbor == block
            || neighbor == Block::FenceGate
            || (neighbor.is_solid() && !matches!(neighbor.launch_id(), 20 | 85 | 113))
    }
}
pub fn connected(b: Block) -> bool {
    matches!(b.launch_id(), 85 | 101 | 102 | 113)
}
pub fn at(block: Block, neighbors: [Block; 4], collision: bool) -> Shape {
    let mut shape = Shape::empty();
    let id = block.launch_id();
    if !block.is_solid() && collision && !matches!(id, 64 | 71 | 78 | 96 | 111) {
        return shape;
    }
    match id {
        0 => {}
        26 => shape.add([0, 0, 0], [16, 9, 16]),
        27 | 28 | 66 => shape.add([0, 0, 0], [16, 2, 16]),
        34 => {
            shape.add([0, 12, 0], [16, 16, 16]);
            shape.add([6, 0, 6], [10, 12, 10]);
        }
        44 => shape.add([0, 0, 0], [16, 8, 16]),
        50 | 75 | 76 => shape.add([6, 0, 6], [10, 11, 10]),
        53 | 67 | 108 | 109 | 114 => {
            shape.add([0, 0, 0], [16, 8, 16]);
            shape.add([0, 8, 8], [16, 16, 16]);
        }
        54 => shape.add([1, 0, 1], [15, 14, 15]),
        60 => shape.add([0, 0, 0], [16, 15, 16]),
        64 | 71 => {
            if block.is_open_door() {
                shape.add([0, 0, 0], [3, 16, 16]);
            } else {
                shape.add([0, 0, 0], [16, 16, 3]);
            }
        }
        65 => shape.add([0, 0, 0], [16, 16, 2]),
        69 => shape.add([4, 0, 4], [12, 10, 12]),
        70 | 72 => shape.add([1, 0, 1], [15, 1, 15]),
        77 => shape.add([5, 0, 5], [11, 2, 11]),
        78 | 111 | 55 => shape.add([0, 0, 0], [16, 1, 16]),
        81 => shape.add([1, 0, 1], [15, 16, 15]),
        85 | 101 | 102 | 113 => {
            let fence = matches!(id, 85 | 113);
            let h = if collision && fence { 24 } else { 16 };
            let l = if fence { 6 } else { 7 };
            let r = 16 - l;
            shape.add([l, 0, l], [r, h, r]);
            let linked = neighbors.map(|n| joins(block, n));
            for (i, arm) in linked.iter().enumerate() {
                if *arm || (!fence && !linked.iter().any(|v| *v)) {
                    let mut a = [l, if fence && !collision { 5 } else { 0 }, l];
                    let mut b = [r, h, r];
                    let axis = if i < 2 { 0 } else { 2 };
                    if i % 2 == 0 {
                        a[axis] = 0;
                        b[axis] = l;
                    } else {
                        a[axis] = r;
                        b[axis] = 16;
                    }
                    shape.add(a, b);
                }
            }
        }
        88 => shape.add([0, 0, 0], [16, 14, 16]),
        92 => shape.add([1, 0, 1], [15, 8, 15]),
        93 | 94 => shape.add([0, 0, 0], [16, 2, 16]),
        96 if block == Block::OpenTrapdoor => shape.add([0, 0, 0], [16, 16, 3]),
        96 => shape.add([0, 0, 0], [16, 3, 16]),
        107 => shape.add([0, 0, 6], [16, if collision { 24 } else { 16 }, 10]),
        116 | 120 => shape.add([0, 0, 0], [16, 12, 16]),
        117 => {
            shape.add([1, 0, 1], [15, 2, 15]);
            shape.add([7, 2, 7], [9, 14, 9]);
        }
        118 => {
            shape.add([0, 0, 0], [16, 5, 16]);
            shape.add([0, 5, 0], [2, 16, 16]);
            shape.add([14, 5, 0], [16, 16, 16]);
            shape.add([2, 5, 0], [14, 16, 2]);
            shape.add([2, 5, 14], [14, 16, 16]);
        }
        _ => shape.add([0; 3], [16; 3]),
    }
    shape
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ray_passes_over_slab_and_between_fence_posts() {
        let slab = at(Block::Slab, [Block::Air; 4], true);
        assert!(
            slab.parts()[0]
                .ray(Vec3::new(-1., 0.7, 0.5), Vec3::X, 5.)
                .is_none()
        );
        assert_eq!(
            slab.parts()[0].ray(Vec3::new(-1., 0.25, 0.5), Vec3::X, 5.),
            Some(1.)
        );
        let fence = at(
            Block::Fence,
            [Block::Air, Block::Fence, Block::Air, Block::Air],
            true,
        );
        assert_eq!(fence.parts().len(), 2);
        assert_eq!(fence.parts()[1].max, [16, 24, 10]);
        assert_eq!(at(Block::Cauldron, [Block::Air; 4], true).parts().len(), 5);
    }
}
