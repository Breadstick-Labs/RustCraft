//! A fang can emerge through the obstacle immediately above its support.
//! Pick a cell first, then use the full collision height of that obstacle.
use super::*;
use rustcraft_voxel::shape;

pub(super) fn floor(w: &World, at: Point, low: f32) -> Option<f32> {
    let [x, high, z] = cell(at);
    // The base can be one level below the lower actor's ordinary floor.
    let bottom = (low.floor() as i32).saturating_sub(2).max(w.min_y());
    let top = high.saturating_sub(1).min(w.max_y() - 1);
    for y in (bottom..=top).rev() {
        let b = w.loaded_block([x, y, z])?;
        if b == Block::Air || b.is_leaves() || !shape::full_face(b, [0, -1, 0]) {
            continue;
        }
        let above = [x, y + 1, z];
        let obstacle = w.loaded_block(above)?;
        let extra = shape::resolve(obstacle, above, true, |p| {
            w.loaded_block(p).unwrap_or(Block::Air)
        })
        .parts()
        .iter()
        .map(|part| part.max[1])
        .max()
        .unwrap_or(0);
        return Some((y + 1) as f32 + f32::from(extra) / 16.);
    }
    None
}
