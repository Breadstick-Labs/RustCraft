//! Clearance for the two external views. The sweep starts at the rendered
//! eye, which may be between physics samples on the client.

use super::{Block, Vec3, World, block_shape};
use glam::ivec3;

const REACH: f32 = 3.68;
const CLEARANCE: f32 = 0.12;

/// Move away from the player along a unit direction, stopping short of
/// collision boxes. A continuous sweep catches thin edges even at an angle.
pub fn third_person_eye(world: &mut World, eye: Vec3, away: Vec3) -> Vec3 {
    if !eye.is_finite() || !away.is_normalized() {
        return eye;
    }
    let far = eye + away * REACH;
    let low = (eye.min(far) - CLEARANCE).floor().as_ivec3();
    let high = (eye.max(far) + CLEARANCE).floor().as_ivec3();
    let mut distance = REACH;
    for x in low.x..=high.x {
        for z in low.z..=high.z {
            // Gate and fence collision extends half a block above the cell.
            for y in low.y.saturating_sub(1)..=high.y {
                let block = world.get(x, y, z);
                if block == Block::Air
                    || (y < low.y && !matches!(block.launch_id(), 85 | 107 | 113))
                {
                    continue;
                }
                let cell = ivec3(x, y, z);
                let origin = eye - cell.as_vec3();
                for part in block_shape(world, cell, block, true).parts() {
                    if let Some((hit, _)) = part.sweep(origin, away, distance, CLEARANCE) {
                        distance = hit;
                        if distance == 0. {
                            return eye;
                        }
                    }
                }
            }
        }
    }
    eye + away * distance
}

#[cfg(test)]
mod tests {
    use super::*;
    use Block::*;

    #[test]
    fn opening_a_door_moves_the_obstruction_instead_of_removing_it() {
        let mut world = World::new(52);
        let center = Vec3::new(4.5, 116.5, 5.5);
        for (door, open) in [
            (WoodDoor, OpenWoodDoor),
            (UpperWoodDoor, UpperOpenWoodDoor),
            (IronDoor, OpenIronDoor),
            (UpperIronDoor, UpperOpenIronDoor),
        ] {
            for (state, normal) in [(door, Vec3::Z), (open, Vec3::X)] {
                world.set(4, 116, 5, state);
                for toward in [Vec3::Z, Vec3::X, Vec3::NEG_X, Vec3::NEG_Z] {
                    let eye = center - toward * 2.;
                    let at = third_person_eye(&mut world, eye, toward);
                    let travel = at.distance(eye);
                    let expected = match toward.dot(normal) {
                        1. => 1.5 - CLEARANCE,
                        -1. => 2.5 - 3. / 16. - CLEARANCE,
                        _ => REACH,
                    };
                    assert!(
                        (travel - expected).abs() < 0.0001,
                        "{state:?} {toward} {travel}"
                    );
                }
            }
        }
    }

    #[test]
    fn camera_respects_step_height_skinny_sides_and_a_submerged_player() {
        let mut world = World::new(7);
        let eye = Vec3::new(-2.5, 115.8, -0.5);
        for block in [Water, Torch, Slab, Trapdoor] {
            world.set(-1, 115, -1, block);
            assert_eq!(
                third_person_eye(&mut world, eye, Vec3::X),
                eye + Vec3::X * REACH
            );
        }
        world.set(-1, 115, -1, Slab);
        let low = eye - Vec3::Y * 0.25;
        let at = third_person_eye(&mut world, low, Vec3::X);
        assert!((at.x + 1. + CLEARANCE).abs() < 0.0001);
        world.set(-1, 115, -1, Stone);
        let diagonal = Vec3::new(1., 0., 0.4).normalize();
        let at = third_person_eye(&mut world, eye, diagonal);
        assert!((at.x + 1. + CLEARANCE).abs() < 0.0001);
        world.set(-3, 115, -1, Stone);
        assert_eq!(third_person_eye(&mut world, eye, Vec3::X), eye);
    }
}
