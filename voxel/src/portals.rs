use crate::{Block, World};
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
    if origin[1] <= world.min_y() || origin[1] >= world.max_y() - 3 {
        return false;
    }
    frame_matches(origin, z_axis, |p| at(world, p))
}

fn frame_matches(origin: Cell, z_axis: bool, mut read: impl FnMut(Cell) -> Block) -> bool {
    for x in 0..2 {
        for y in [-1, 3] {
            if read(shift(origin, z_axis, x, y)) != Block::Obsidian {
                return false;
            }
        }
    }
    for y in 0..3 {
        for x in [-1, 2] {
            if read(shift(origin, z_axis, x, y)) != Block::Obsidian {
                return false;
            }
        }
    }
    (0..3).all(|y| {
        (0..2).all(|x| {
            let block = read(shift(origin, z_axis, x, y));
            block.is_fire() || matches!(block, Block::Air | Block::NetherPortal)
        })
    })
}

fn field(origin: Cell, axis: bool) -> [Cell; 6] {
    std::array::from_fn(|i| shift(origin, axis, (i % 2) as i32, (i / 2) as i32))
}

/// The gate index stores only the lower corner to keep earlier worlds
/// readable. Check all six cells and their shared frame before using it.
pub fn active_field(world: &mut World, origin: Cell) -> Option<[Cell; 6]> {
    [false, true].into_iter().find_map(|axis| {
        let cells = field(origin, axis);
        (cells.iter().all(|&p| at(world, p) == Block::NetherPortal) && frame(world, origin, axis))
            .then_some(cells)
    })
}

/// Travel from an old save must reject a detached fragment even before
/// another player touches the frame.
pub fn active_at(world: &mut World, cell: Cell) -> bool {
    active_field_at(world, cell).is_some()
}

/// Resolve the exact field touched by a traveler, including either orientation
/// and contacts above or beside its recorded lower corner.
pub fn active_field_at(world: &mut World, cell: Cell) -> Option<[Cell; 6]> {
    covering(cell, |origin, axis| {
        let cells = field(origin, axis);
        (cells.iter().all(|&p| at(world, p) == Block::NetherPortal) && frame(world, origin, axis))
            .then_some(cells)
    })
}

fn covering(
    cell: Cell,
    mut check: impl FnMut(Cell, bool) -> Option<[Cell; 6]>,
) -> Option<[Cell; 6]> {
    [false, true].into_iter().find_map(|axis| {
        (0..2).find_map(|x| (0..3).find_map(|y| check(shift(cell, axis, -x, -y), axis)))
    })
}

fn loaded_axis(world: &World, origin: Cell, axis: bool) -> Option<[Cell; 6]> {
    let cells = field(origin, axis);
    (cells
        .iter()
        .all(|&p| world.loaded_block(p) == Some(Block::NetherPortal))
        && frame_matches(origin, axis, |p| {
            world.loaded_block(p).unwrap_or(Block::Air)
        }))
    .then_some(cells)
}

/// Verify an indexed partner without loading any part of the frame.
pub fn loaded_field(world: &World, origin: Cell) -> Option<[Cell; 6]> {
    [false, true]
        .into_iter()
        .find_map(|axis| loaded_axis(world, origin, axis))
}

/// Identify a touched gate without opening neighboring columns.
pub fn loaded_field_at(world: &World, cell: Cell) -> Option<[Cell; 6]> {
    covering(cell, |origin, axis| loaded_axis(world, origin, axis))
}

/// Clear a broken field even when its lower corner or direction marker
/// was the first cell removed. Never break an intact neighboring gate.
pub fn extinguish(world: &mut World, origin: Cell) -> Vec<Cell> {
    if active_field(world, origin).is_some() {
        return Vec::new();
    }
    // Both orientations can leave remnants in a malformed older world.
    let cells = [false, true]
        .into_iter()
        .flat_map(|axis| field(origin, axis));
    let mut removed = Vec::new();
    for p in cells {
        if at(world, p) == Block::NetherPortal && !active_at(world, p) {
            set(world, p, Block::Air);
            removed.push(p);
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
                    let cells = field(start, z_axis);
                    if cells
                        .iter()
                        .any(|&p| at(world, p) == Block::NetherPortal && active_at(world, p))
                    {
                        continue;
                    }
                    for p in cells {
                        set(world, p, Block::NetherPortal);
                    }
                    return Some(start);
                }
            }
        }
    }
    None
}

/// Use the same footprint when checking a new site and writing its sides,
/// landing strips and cleared walking space.
pub fn gate_layout(start: Cell) -> impl Iterator<Item = (Cell, Block)> {
    (-1..=2).flat_map(move |x| {
        (-1..=3).flat_map(move |y| {
            let [u, v, z] = shift(start, false, x, y);
            let frame = x == -1 || x == 2 || y == -1 || y == 3;
            (-1..=1).map(move |side| {
                let block = if side == 0 {
                    if frame {
                        Block::Obsidian
                    } else {
                        Block::NetherPortal
                    }
                } else if y == -1 {
                    Block::Obsidian
                } else {
                    Block::Air
                };
                ([u, v, z.saturating_add(side)], block)
            })
        })
    })
}

/// Builds a gate with a solid landing on either side in a prepared space.
pub fn build_gate(world: &mut World, at: Cell) -> Cell {
    let [x, y, z] = at;
    let start = [x, y.clamp(world.min_y() + 2, world.max_y() - 5), z];
    for (p, b) in gate_layout(start) {
        set(world, p, b);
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
    end_frame_where(world, clicked, |_| true)
}

/// Search all rings through the clicked frame. Two rings can share a
/// side, so a missing eye disqualifies only the current candidate.
pub fn end_frame_where(
    world: &mut World,
    clicked: Cell,
    eligible: impl Fn(Cell) -> bool,
) -> Option<(Cell, [Cell; 12])> {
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
            // Rows run clockwise from the north edge. A marked frame
            // fixes the polarity for every other marked frame in this ring.
            let mut inward = None;
            if cells.contains(&clicked)
                && cells.iter().copied().all(&eligible)
                && cells.iter().enumerate().all(|(i, &p)| {
                    let frame = at(world, p);
                    let Some(turn) = frame.end_frame_turn() else {
                        return frame == Block::EndPortalFrame;
                    };
                    let side = (i / 3) as u8;
                    if turn != side && turn != (side + 2) % 4 {
                        return false;
                    }
                    *inward.get_or_insert(turn != side) == (turn != side)
                })
            {
                return Some(([cx, y, cz], cells));
            }
        }
    }
    None
}

/// Use the same footprint for terrain-only callers and live block removal.
pub fn end_interior([x, y, z]: Cell) -> [Cell; 9] {
    std::array::from_fn(|i| {
        [
            x.saturating_add((i / 3) as i32 - 1),
            y,
            z.saturating_add((i % 3) as i32 - 1),
        ]
    })
}

pub fn open_end(world: &mut World, center: Cell) {
    for p in end_interior(center) {
        set(world, p, Block::EndPortal);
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

#[test]
fn loaded_links_require_the_whole_field_and_both_pillars_on_either_axis() {
    for axis in [true, false] {
        let mut w = World::new(11);
        let origin = [14, 105, 14];
        // The field fits in a single column. The far pillar does not.
        for ([x, y, z], block) in gate_layout(origin) {
            set(&mut w, if axis { [z, y, x] } else { [x, y, z] }, block);
        }
        let cells = field(origin, axis);
        assert_eq!(loaded_field(&w, origin), Some(cells));
        for p in cells {
            assert_eq!(loaded_field_at(&w, p), Some(cells));
            set(&mut w, p, Block::Air);
            assert_eq!(loaded_field_at(&w, cells[0]), None);
            set(&mut w, p, Block::NetherPortal);
        }
        let [x, _, z] = shift(origin, axis, 2, 0);
        w.unload(crate::ChunkPos::at(x, z));
        let count = w.loaded_count();
        assert_eq!(loaded_field(&w, origin), None);
        assert_eq!(loaded_field_at(&w, cells[5]), None);
        assert_eq!(w.loaded_count(), count);
    }
}
