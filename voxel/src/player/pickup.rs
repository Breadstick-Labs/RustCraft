//! Item coordinates refer to the bottom center, just like player feet.
//! Use the same connected and partial block shapes that stop a player.
use super::{Block, HALF, HEIGHT, IVec3, Vec3, World, block_shape};

pub(crate) const RADIUS: f32 = 0.125;
// Coordinates saved at a block face can be a few float steps inside it.
const CONTACT_EPSILON: f32 = 0.0001;
const LOW: Vec3 = Vec3::new(-RADIUS, 0., -RADIUS);
const HIGH: Vec3 = Vec3::new(RADIUS, 2. * RADIUS, RADIUS);

pub fn can_collect(feet: [f32; 3], item: [f32; 3]) -> bool {
    let offset = Vec3::from(item) - Vec3::from(feet);
    let side = HALF + 1. + RADIUS;
    offset.x.abs() <= side
        && offset.z.abs() <= side
        && offset.y + HIGH.y > -0.5
        && offset.y < HEIGHT + 0.5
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
    let top = HEIGHT + 0.5;
    for (y, reachable) in [
        (bottom, false),
        (bottom.next_up(), true),
        (top.next_down(), true),
        (top, false),
    ] {
        assert_eq!(can_collect([0.; 3], [0., y, 0.]), reachable);
    }
}

fn collisions(
    world: &mut World,
    low: Vec3,
    high: Vec3,
    mut visit: impl FnMut(IVec3, Block, crate::shape::Bounds),
) {
    let lo = low.floor().as_ivec3();
    let hi = high.floor().as_ivec3();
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
                for &part in block_shape(world, cell, block, true).parts() {
                    if part.overlaps(low - base, high - base) {
                        visit(cell, block, part);
                    }
                }
            }
        }
    }
}

/// Look under the settled footprint first. If the stack slid off an edge
/// in the same tick, the downward collision occurred before the slide.
pub fn pickup_support(world: &mut World, at: [f32; 3], from: [f32; 3]) -> Option<Block> {
    let mut below = |p: Vec3| {
        let mut floor = None;
        let extent = Vec3::new(RADIUS, CONTACT_EPSILON, RADIUS);
        collisions(world, p - extent, p + extent, |cell, block, part| {
            let top = cell.y as f32 + f32::from(part.max[1]) / 16.;
            if (top - p.y).abs() <= CONTACT_EPSILON
                && floor.is_none_or(|(other, _)| super::contact::closer(p, cell, other))
            {
                floor = Some((cell, block));
            }
        });
        floor.map(|(_, block)| block)
    };
    below(at.into()).or_else(|| {
        if at[0] == from[0] && at[2] == from[2] {
            None
        } else {
            below(Vec3::new(from[0], at[1], from[2]))
        }
    })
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
        let mut travel = step;
        collisions(world, start, end, |cell, _, part| {
            let base = cell.as_vec3();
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
        });
        pos[axis] += travel;
        if travel != step {
            velocity[axis] = 0.;
        }
    }
    *at = pos.to_array();
}
