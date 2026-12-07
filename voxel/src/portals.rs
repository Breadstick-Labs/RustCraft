use crate::{Block, HEIGHT, World};
pub type Cell = [i32; 3];

fn shift([x, y, z]: Cell, along_z: bool, a: i32, b: i32) -> Cell {
    [
        x.saturating_add(if along_z { 0 } else { a }),
        y.saturating_add(b),
        z.saturating_add(if along_z { a } else { 0 }),
    ]
}
fn at(world: &mut World, [x, y, z]: Cell) -> Block {
    world.get(x, y, z)
}
fn set(world: &mut World, [x, y, z]: Cell, b: Block) {
    world.set(x, y, z, b);
}

fn frame(world: &mut World, origin: Cell, z_axis: bool) -> bool {
    if origin[1] < 1 || origin[1] >= HEIGHT as i32 - 3 {
        return false;
    }
    for x in 0..2 {
        for y in [-1, 3] {
            if at(world, shift(origin, z_axis, x, y)) != Block::Obsidian {
                return false;
            }
        }
    }
    for y in 0..3 {
        for x in [-1, 2] {
            if at(world, shift(origin, z_axis, x, y)) != Block::Obsidian {
                return false;
            }
        }
    }
    (0..3).all(|y| {
        (0..2).all(|x| {
            matches!(
                at(world, shift(origin, z_axis, x, y)),
                Block::Air | Block::Fire | Block::NetherPortal
            )
        })
    })
}

/// Clear an active portal whose obsidian frame was broken.
pub fn extinguish(world: &mut World, origin: Cell) -> Vec<Cell> {
    let orientation = [false, true]
        .into_iter()
        .find(|&axis| at(world, shift(origin, axis, 1, 0)) == Block::NetherPortal);
    let Some(axis) = orientation else {
        return Vec::new();
    };
    if frame(world, origin, axis) {
        return Vec::new();
    }
    let mut removed = Vec::new();
    for y in 0..3 {
        for x in 0..2 {
            let p = shift(origin, axis, x, y);
            if at(world, p) == Block::NetherPortal {
                set(world, p, Block::Air);
                removed.push(p);
            }
        }
    }
    removed
}

/// Returns the lower interior cell of the ignited launch-sized frame.
pub fn ignite(world: &mut World, cell: Cell) -> Option<Cell> {
    for z_axis in [false, true] {
        for x in 0..2 {
            for y in 0..3 {
                let start = shift(cell, z_axis, -x, -y);
                if frame(world, start, z_axis) {
                    for v in 0..3 {
                        for u in 0..2 {
                            set(world, shift(start, z_axis, u, v), Block::NetherPortal)
                        }
                    }
                    return Some(start);
                }
            }
        }
    }
    None
}

/// Builds a gate with a solid landing on either side. Used at a newly linked destination.
pub fn build_gate(world: &mut World, at: Cell) -> Cell {
    let [x, y, z] = at;
    let start = [x, y.clamp(2, HEIGHT as i32 - 5), z];
    for a in -1..=2 {
        for b in -1..=3 {
            let boundary = a == -1 || a == 2 || b == -1 || b == 3;
            let cell = shift(start, false, a, b);
            set(
                world,
                cell,
                if boundary {
                    Block::Obsidian
                } else {
                    Block::NetherPortal
                },
            );
            for dz in [-1, 1] {
                set(
                    world,
                    [cell[0], cell[1], cell[2].saturating_add(dz)],
                    if b == -1 { Block::Obsidian } else { Block::Air },
                );
            }
        }
    }
    start
}

pub fn scale_nether([x, y, z]: Cell, to_nether: bool) -> Cell {
    let f = |v: i32| {
        if to_nether {
            v.div_euclid(8)
        } else {
            v.saturating_mul(8)
        }
    };
    [f(x), y, f(z)]
}

/// Match the twelve frame blocks bordering a 3×3 interior.
pub fn end_frame(world: &mut World, clicked: Cell) -> Option<(Cell, [Cell; 12])> {
    let [x, y, z] = clicked;
    for dz in -2..=2 {
        for dx in -2..=2 {
            let cx = x.saturating_add(dx);
            let cz = z.saturating_add(dz);
            let cells = std::array::from_fn(|i| {
                let offset = (i % 3) as i32 - 1;
                let (a, b) = match i / 3 {
                    0 => (offset, -2),
                    1 => (2, offset),
                    2 => (offset, 2),
                    _ => (-2, offset),
                };
                [cx.saturating_add(a), y, cz.saturating_add(b)]
            });
            if cells.contains(&clicked)
                && cells.iter().all(|&p| at(world, p) == Block::EndPortalFrame)
            {
                return Some(([cx, y, cz], cells));
            }
        }
    }
    None
}

pub fn open_end(world: &mut World, [x, y, z]: Cell) {
    for dx in -1..=1 {
        for dz in -1..=1 {
            set(world, [x + dx, y, z + dz], Block::EndPortal)
        }
    }
}

#[test]
fn ignite_requires_complete_frame_but_corners_are_optional() {
    let mut w = World::new(11);
    let p = build_gate(&mut w, [15, 105, -3]);
    for a in 0..2 {
        for b in 0..3 {
            set(&mut w, shift(p, false, a, b), Block::Air)
        }
    }
    set(&mut w, shift(p, false, -1, -1), Block::Air);
    set(&mut w, shift(p, false, -1, 2), Block::Air);
    assert!(ignite(&mut w, p).is_none());
    set(&mut w, shift(p, false, -1, 2), Block::Obsidian);
    assert_eq!(ignite(&mut w, shift(p, false, 1, 2)), Some(p));
    assert_eq!(scale_nether([-1, 70, 16], true), [-1, 70, 2]);
}
