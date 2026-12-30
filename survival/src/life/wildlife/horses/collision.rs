//! A rider is narrower than the mount. Sweep both parts through the same
//! resolved voxel shapes, including fence lips and connected stair turns.
use super::{height, radius};
use crate::life::{Creature, Point, wildlife::terrain::TerrainRead};
use rustcraft_voxel::{Block, World, shape};

pub const SEAT: f32 = 0.95;
pub fn seat(kind: Creature) -> f32 {
    if kind == Creature::HappyGhast {
        4.
    } else if kind.camel() {
        1.4
    } else if kind.nautilus() {
        1.1375
    } else if kind == Creature::Strider {
        1.1
    } else {
        SEAT
    }
}
pub(super) const RIDER: [f32; 2] = [0.29, 1.8];

fn rider(mut at: Point) -> Point {
    at[1] += SEAT;
    at
}

// Clip an axis displacement to the first face. Face-to-face contact is
// legal. None indicates that the initial volume is already occupied.
fn sweep(world: &mut World, at: Point, size: [f32; 2], axis: usize, delta: f32) -> Option<f32> {
    sweep_in(world, at, size, axis, delta, TerrainRead::Generate)
}

pub(super) fn sweep_in(
    world: &mut World,
    [x, y, z]: Point,
    [r, h]: [f32; 2],
    axis: usize,
    mut delta: f32,
    terrain: TerrainRead,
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
                let b = terrain.get(world, [x, y, z])?;
                if b == Block::Air {
                    continue;
                }
                let cell = [x, y, z];
                let shape = shape::resolve(b, cell, true, |p| {
                    terrain.get(world, p).unwrap_or(Block::Stone)
                });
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

impl crate::life::Actor {
    /// A fishing line pulls the actual body. Clip against the same faces
    /// as mounted movement, with no rider clearance or step up.
    pub(in crate::life) fn reel(&mut self, world: &mut World, delta: Point) {
        let Some(me) = self.collision_body() else {
            return;
        };
        for axis in [1, 0, 2] {
            if delta[axis] != 0. {
                self.at[axis] += sweep_in(
                    world,
                    self.at,
                    [me.radius(), me.height()],
                    axis,
                    delta[axis],
                    TerrainRead::Loaded,
                )
                .unwrap_or(0.);
            }
        }
    }
}

pub(super) fn rider_limit(
    world: &mut World,
    me: crate::life::wildlife::Mob,
    axis: usize,
    delta: f32,
) -> f32 {
    let limit = sweep_in(
        world,
        me.at,
        [me.radius(), me.height()],
        axis,
        delta,
        TerrainRead::Loaded,
    )
    .unwrap_or(0.);
    let mut position = me.at;
    position[1] += seat(me.kind);
    sweep_in(world, position, RIDER, axis, limit, TerrainRead::Loaded).unwrap_or(0.)
}

pub(in crate::life) fn clear_seat(world: &mut World, mut at: Point, kind: Creature) -> bool {
    if kind.nautilus() || kind == Creature::Strider {
        at[1] += seat(kind);
        sweep_in(world, at, RIDER, 1, 0., TerrainRead::Loaded).is_some()
    } else {
        room_for_rider(world, at)
    }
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
    step_with(at, axis, delta, step, |at, axis, d| {
        allowed(world, at, true, axis, d)
    });
}

/// Return whether terrain shortened the requested travel. Compare swept
/// deltas directly so large world coordinates do not swallow momentum.
pub(super) fn step_with(
    at: &mut Point,
    axis: usize,
    delta: f32,
    step: f32,
    mut limit: impl FnMut(Point, usize, f32) -> f32,
) -> bool {
    if delta == 0. {
        return false;
    }
    let flat = limit(*at, axis, delta);
    if step > 0. && flat != delta {
        let mut raised = *at;
        let up = limit(*at, 1, step);
        raised[1] += up;
        let high = limit(raised, axis, delta);
        if high.abs() > flat.abs() {
            raised[axis] += high;
            let down = limit(raised, 1, -up);
            raised[1] += down;
            *at = raised;
            return high != delta;
        }
    }
    at[axis] += flat;
    flat != delta
}

pub(in crate::life) fn exit(world: &mut World, at: Point, yaw: f32) -> Option<Point> {
    exit_from(world, rider(at), yaw, false)
}

pub(super) fn exit_from(world: &mut World, seat: Point, yaw: f32, aquatic: bool) -> Option<Point> {
    exit_near(world, seat, seat, yaw, aquatic, 1.05, RIDER)
}

pub(super) fn land_exit(world: &mut World, seat: Point, at: Point, yaw: f32) -> Option<Point> {
    exit_near(world, seat, at, yaw, false, 1.2, RIDER)
}

pub(super) fn exit_near(
    world: &mut World,
    seat: Point,
    center: Point,
    yaw: f32,
    aquatic: bool,
    clearance: f32,
    size: [f32; 2],
) -> Option<Point> {
    let mode = if aquatic || seat != center {
        TerrainRead::Loaded
    } else {
        TerrainRead::Generate
    };
    let (s, c) = yaw.sin_cos();
    for [dx, dz] in [[c, s], [-c, -s], [-s, c], [s, -c]] {
        let mut p = seat;
        // Normalize by the longer axis to clear the square footprint
        // even when facing along a diagonal.
        let scale = clearance / dx.abs().max(dz.abs());
        let mut clear = true;
        for (axis, d) in [
            (0, dx * scale + (center[0] - seat[0])),
            (2, dz * scale + (center[2] - seat[2])),
        ] {
            if sweep_in(world, p, size, axis, d, mode) != Some(d) {
                clear = false;
                break;
            }
            p[axis] += d;
        }
        if !clear {
            continue;
        }
        // A water exit requires no foothold, but the whole path must
        // still fit the passenger and remain within loaded terrain.
        if aquatic
            && world
                .loaded_block(crate::life::cell(p))
                .is_some_and(|b| b.is_water())
        {
            return Some(p);
        }
        // A double Strider seat sits 2.8 blocks above the parent's feet.
        // Allow a half-step down from its ground without extending other exits.
        let reach = (seat[1] - center[1] + 0.5).max(2.5);
        let Some(drop) = sweep_in(world, p, size, 1, -reach, mode) else {
            continue;
        };
        if drop <= -reach {
            continue;
        }
        p[1] += drop;
        let block = |w: &mut World, offset: f32| {
            mode.get(
                w,
                [
                    p[0].floor() as i32,
                    (p[1] + offset).floor() as i32,
                    p[2].floor() as i32,
                ],
            )
            .unwrap_or(Block::Lava)
        };
        if [-0.01, 0., 1.].into_iter().any(|h| {
            matches!(
                block(world, h),
                b if b.is_fire() || b == Block::Cactus || b.is_lava()
            )
        }) {
            continue;
        }
        return Some(p);
    }
    None
}
