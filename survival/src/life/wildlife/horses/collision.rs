//! A rider is narrower than the mount. Sweep both parts through the same
//! resolved voxel shapes, including fence lips and connected stair turns.
use super::{height, radius};
use crate::life::Point;
use rustcraft_voxel::{Block, World, shape};

pub const SEAT: f32 = 0.95;
const RIDER: [f32; 2] = [0.29, 1.8];

fn rider(mut at: Point) -> Point {
    at[1] += SEAT;
    at
}

// Clip an axis displacement to the first face. Face-to-face contact is
// legal. None indicates that the initial volume is already occupied.
fn sweep(
    world: &mut World,
    [x, y, z]: Point,
    [r, h]: [f32; 2],
    axis: usize,
    mut delta: f32,
) -> Option<f32> {
    let lo = [x - r, y, z - r];
    let hi = [x + r, y + h, z + r];
    if hi[1] > world.max_y() as f32 {
        return None;
    }
    if axis == 1 {
        delta = delta.min(world.max_y() as f32 - hi[1]);
    }
    let mut start = lo;
    let mut end = hi;
    start[axis] += delta.min(0.);
    end[axis] += delta.max(0.);
    let [x0, y0, z0] = start.map(|c| c.floor() as i32);
    let [x1, y1, z1] = end.map(|c| c.floor() as i32);
    for x in x0..=x1 {
        for z in z0..=z1 {
            for y in y0 - 1..=y1 {
                let b = world.get(x, y, z);
                if b == Block::Air {
                    continue;
                }
                let cell = [x, y, z];
                let shape = shape::resolve(b, cell, true, |[x, y, z]| world.get(x, y, z));
                for part in shape.parts() {
                    let face = |i: usize, edge: u8| cell[i] as f32 + f32::from(edge) / 16.;
                    if (0..3).any(|i| {
                        i != axis
                            && (lo[i] >= face(i, part.max[i]) || hi[i] <= face(i, part.min[i]))
                    }) {
                        continue;
                    }
                    let before = face(axis, part.min[axis]) - hi[axis];
                    let after = face(axis, part.max[axis]) - lo[axis];
                    if before >= 0. {
                        delta = delta.min(before);
                    } else if after <= 0. {
                        delta = delta.max(after);
                    } else {
                        return None;
                    }
                }
            }
        }
    }
    Some(delta)
}

pub(in crate::life) fn room_for_rider(world: &mut World, at: Point) -> bool {
    room_for_passenger(world, rider(at))
}

pub(in crate::life) fn room_for_passenger(world: &mut World, feet: Point) -> bool {
    sweep(world, feet, RIDER, 1, 0.).is_some()
}

pub(super) fn allowed(world: &mut World, at: Point, mounted: bool, axis: usize, delta: f32) -> f32 {
    let body = [radius(false), height(false)];
    let mut limit = sweep(world, at, body, axis, delta).unwrap_or(0.);
    if mounted {
        limit = sweep(world, rider(at), RIDER, axis, limit).unwrap_or(0.);
    }
    limit
}

/// Try an unobstructed step up, then settle on the actual surface. A rail
/// or half slab must not lift the mount a full block for a single frame.
pub(super) fn walk(world: &mut World, at: &mut Point, axis: usize, delta: f32, step: f32) {
    if delta == 0. {
        return;
    }
    let flat = allowed(world, *at, true, axis, delta);
    if step > 0. && flat != delta {
        let mut raised = *at;
        let up = allowed(world, *at, true, 1, step);
        raised[1] += up;
        let high = allowed(world, raised, true, axis, delta);
        if high.abs() > flat.abs() {
            raised[axis] += high;
            let down = allowed(world, raised, true, 1, -up);
            raised[1] += down;
            *at = raised;
            return;
        }
    }
    at[axis] += flat;
}

pub(in crate::life) fn exit(world: &mut World, at: Point, yaw: f32) -> Option<Point> {
    let (s, c) = yaw.sin_cos();
    for [dx, dz] in [[c, s], [-c, -s], [-s, c], [s, -c]] {
        let mut p = rider(at);
        // Normalize by the longer axis to clear the square footprint
        // even when facing along a diagonal.
        let scale = 1.05 / dx.abs().max(dz.abs());
        let mut clear = true;
        for (axis, d) in [(0, dx * scale), (2, dz * scale)] {
            if sweep(world, p, RIDER, axis, d) != Some(d) {
                clear = false;
                break;
            }
            p[axis] += d;
        }
        if !clear {
            continue;
        }
        let Some(drop) = sweep(world, p, RIDER, 1, -2.5) else {
            continue;
        };
        if drop <= -2.5 {
            continue;
        }
        p[1] += drop;
        let block = |w: &mut World, offset: f32| {
            w.get(
                p[0].floor() as i32,
                (p[1] + offset).floor() as i32,
                p[2].floor() as i32,
            )
        };
        if [-0.01, 0., 1.].into_iter().any(|h| {
            matches!(
                block(world, h),
                Block::Fire | Block::SoulFire | Block::Cactus | Block::Lava | Block::FlowingLava
            )
        }) {
            continue;
        }
        return Some(p);
    }
    None
}
