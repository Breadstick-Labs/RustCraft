//! Item coordinates refer to the bottom center, just like player feet.
//! Use the same connected and partial block shapes that stop a player.
use super::{Block, HALF, IVec3, Vec3, World, block_shape, swimming};

pub(crate) const RADIUS: f32 = 0.125;
// Coordinates saved at a block face can be a few float steps inside it.
const CONTACT_EPSILON: f32 = 0.0001;
const LOW: Vec3 = Vec3::new(-RADIUS, 0., -RADIUS);
const HIGH: Vec3 = Vec3::new(RADIUS, 2. * RADIUS, RADIUS);

/// Standing reach for position-only callers and historical pickup receipts.
pub fn can_collect(feet: [f32; 3], item: [f32; 3]) -> bool {
    can_collect_in_pose(feet, item, false)
}

/// Expand the current body by the same margin for loose items and lodged shots.
pub fn can_collect_in_pose(feet: [f32; 3], item: [f32; 3], swimming: bool) -> bool {
    let offset = Vec3::from(item) - Vec3::from(feet);
    let side = HALF + 1. + RADIUS;
    offset.x.abs() <= side
        && offset.z.abs() <= side
        && offset.y + HIGH.y > -0.5
        && offset.y < swimming::height(swimming) + 0.5
}

#[test]
fn pickup_reach_includes_side_contact_but_excludes_top_and_bottom_contact() {
    let side = HALF + 1. + RADIUS;
    for sign in [-1., 1.] {
        for axis in [0, 2] {
            let mut item = [sign * side, 0., -sign * side];
            assert!(can_collect([0.; 3], item));
            item[axis] = sign * side.next_up();
            assert!(!can_collect([0.; 3], item));
        }
    }
    let bottom = -0.5 - HIGH.y;
    let top = super::HEIGHT + 0.5;
    for (y, reachable) in [
        (bottom, false),
        (bottom.next_up(), true),
        (top.next_down(), true),
        (top, false),
    ] {
        assert_eq!(can_collect([0.; 3], [0., y, 0.]), reachable);
    }
}

#[test]
fn short_pose_only_lowers_the_top_of_the_pickup_box() {
    let near = |y| can_collect_in_pose([0.; 3], [HALF + 1. + RADIUS, y, 0.], true);
    let top = super::SWIM_HEIGHT + 0.5;
    assert!(near(top.next_down()));
    assert!(!near(top));
    assert!(!near(-0.75));
    assert!(near((-0.75f32).next_up()));
}

/// Move by one simulation step. Clip each axis at the first blocking face
/// and cancel only that component of velocity so a toss can slide down a wall.
pub fn move_pickup(world: &mut World, at: &mut [f32; 3], velocity: &mut [f32; 3]) {
    let mut pos = Vec3::from(*at);
    for axis in [1, 0, 2] {
        let step = velocity[axis].clamp(-1., 1.);
        if step == 0. {
            continue;
        }
        let a = pos + LOW;
        let b = pos + HIGH;
        let mut start = a;
        let mut end = b;
        start[axis] += step.min(0.);
        end[axis] += step.max(0.);
        let lo = start.floor().as_ivec3();
        let hi = end.floor().as_ivec3();
        let mut travel = step;
        for x in lo.x..=hi.x {
            for z in lo.z..=hi.z {
                // Fences and gates can reach into the cell above.
                for y in lo.y - 1..=hi.y {
                    let block = world.get(x, y, z);
                    if block == Block::Air {
                        continue;
                    }
                    let cell = IVec3::new(x, y, z);
                    let base = cell.as_vec3();
                    for part in block_shape(world, cell, block, true).parts() {
                        if !part.overlaps(start - base, end - base) {
                            continue;
                        }
                        if step > 0. {
                            let edge = base[axis] + f32::from(part.min[axis]) / 16.;
                            if edge >= b[axis] - CONTACT_EPSILON {
                                travel = travel.min(edge - b[axis]);
                            }
                        } else {
                            let edge = base[axis] + f32::from(part.max[axis]) / 16.;
                            if edge <= a[axis] + CONTACT_EPSILON {
                                travel = travel.max(edge - a[axis]);
                            }
                        }
                    }
                }
            }
        }
        pos[axis] += travel;
        if travel != step {
            velocity[axis] = 0.;
        }
    }
    *at = pos.to_array();
}
