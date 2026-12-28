//! Framing the local explorer when terrain crowds the two external cameras.

use super::ViewMode;
use glam::Vec3;
use rustcraft_voxel::{World, player::third_person_eye};

// A camera just outside the head still fills the screen with hat or armor.
// Measure to the body axis so a vertical view can't end up inside the torso.
pub(super) fn clear_of_body(camera: Vec3, eye: Vec3) -> bool {
    let mut gap = camera - eye;
    gap.y -= gap.y.clamp(-1.62, 0.);
    gap.length_squared() >= 0.8 * 0.8
}

pub(super) fn pose(world: &mut World, eye: Vec3, forward: Vec3, mode: ViewMode) -> (Vec3, Vec3) {
    if mode == ViewMode::Behind {
        // The reticle must keep pointing down the actual interaction ray.
        return (third_person_eye(world, eye, -forward), forward);
    }
    // Facing has no reticle. As the wall approaches, swing sideways on a
    // short arc instead of letting the camera back through the player's face.
    const ARM: f32 = 2.;
    let direct = third_person_eye(world, eye, forward);
    let mut distance = direct.distance(eye);
    let mut best = (direct, -forward);
    if distance < ARM
        && let Some(right) = forward.cross(Vec3::Y).try_normalize()
    {
        let along = distance / ARM;
        let side = right * (1. - along * along).sqrt();
        for lateral in [side, -side] {
            let away = forward * along + lateral;
            let travel = third_person_eye(world, eye, away).distance(eye).min(ARM);
            if travel > distance {
                best = (eye + away * travel, -away);
                distance = travel;
            }
            if distance >= ARM - 0.001 {
                break;
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use ViewMode::{Behind, Facing};
    use rustcraft_voxel::Block;

    #[test]
    fn wall_clipping_changes_the_camera_medium_without_moving_the_swimmers_eyes() {
        let mut world = World::new(64);
        for x in 6..=10 {
            for z in 6..=13 {
                for y in 109..=110 {
                    world.set(x, y, z, Block::Water);
                }
            }
        }
        let eye = Vec3::new(8.5, 110.25, 8.5);
        let look = Vec3::new(0., -0.5, -0.8660254);
        for wall in [false, true, false] {
            for x in 6..=10 {
                for y in 109..=113 {
                    let open = if y <= 110 { Block::Water } else { Block::Air };
                    world.set(x, y, 9, if wall { Block::Stone } else { open });
                }
            }
            let (camera, _) = pose(&mut world, eye, look, Behind);
            assert_eq!(clear_of_body(camera, eye), !wall);
            assert_eq!(world.loaded_medium(camera.into()).is_water(), wall);
            assert!(world.loaded_medium(eye.into()).is_water());
        }
    }

    #[test]
    fn open_space_preserves_the_look_direction_and_full_distance() {
        let mut world = World::new(64);
        let eye = Vec3::new(-3.5, 115., -6.5);
        for yaw in [0_f32, 0.75, 1.57, 2.4, std::f32::consts::PI, -1.32] {
            for pitch in [-1.56_f32, -0.65, 0., 0.25, 1.56] {
                let forward = Vec3::new(
                    yaw.sin() * pitch.cos(),
                    pitch.sin(),
                    -yaw.cos() * pitch.cos(),
                );
                for (mode, look) in [(Behind, forward), (Facing, -forward)] {
                    let (at, toward) = pose(&mut world, eye, forward, mode);
                    assert_eq!(toward, look);
                    assert!(clear_of_body(at, eye));
                    assert!((at + toward * 3.68).abs_diff_eq(eye, 0.00001));
                }
            }
        }
    }

    #[test]
    fn at_a_wall_the_front_camera_keeps_the_player_in_frame_on_either_side() {
        let mut world = World::new(64);
        for x in 1..12 {
            for y in 115..125 {
                world.set(x, y, 2, Block::Bricks);
            }
        }
        for walls in [&[][..], &[5], &[7], &[5, 7]] {
            for x in [5, 7] {
                let block = if walls.contains(&x) {
                    Block::Stone
                } else {
                    Block::Air
                };
                for z in 3..6 {
                    for y in 115..125 {
                        world.set(x, y, z, block);
                    }
                }
            }
            for y in [117.62, 121.8075] {
                let forward = Vec3::new(0., -0.25_f32.sin(), -0.25_f32.cos());
                for i in 0..=60 {
                    let eye = Vec3::new(6.5, y, 3.30 + i as f32 * 0.05);
                    let (at, look) = pose(&mut world, eye, forward, Facing);
                    assert!(at.z >= 3.1199 && look.is_normalized());
                    assert!(look.dot(forward) < 0.);
                    assert!((at + look * at.distance(eye)).abs_diff_eq(eye, 0.00002));
                    if walls.len() < 2 {
                        assert!(clear_of_body(at, eye), "{walls:?} {at}");
                        assert!(at.distance(eye) > 1.99);
                    } else if i == 0 {
                        assert!(!clear_of_body(at, eye));
                    }
                    if walls.contains(&7) {
                        assert!(at.x <= 6.881);
                    }
                    if walls.contains(&5) {
                        assert!(at.x >= 6.119);
                    }
                }
            }
        }
    }

    #[test]
    fn flying_under_glass_preserves_aim_and_hides_the_close_mesh_until_clear() {
        let mut world = World::new(64);
        for x in 3..10 {
            for z in 3..11 {
                world.set(x, 122, z, Block::Glass);
            }
        }
        let aim = Vec3::new(0., -0.25_f32.sin(), -0.25_f32.cos());
        let mut clear = false;
        for i in 0..=32 {
            let eye = Vec3::new(6.5, 121.8075 - i as f32 * 0.0625, 3.32);
            let (at, look) = pose(&mut world, eye, aim, Behind);
            assert_eq!(look, aim);
            assert!(at.y <= 121.8801);
            assert!((at + look * at.distance(eye)).abs_diff_eq(eye, 0.00002));
            if i == 0 {
                assert!(!clear_of_body(at, eye));
            }
            if clear {
                assert!(clear_of_body(at, eye));
            }
            clear = clear_of_body(at, eye);
        }
        assert!(clear);
        assert!(!clear_of_body(Vec3::NEG_Y * 1.4, Vec3::ZERO));
    }
}
