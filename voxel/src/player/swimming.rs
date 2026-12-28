//! The controller decides when a player can fold or stand. A single pose
//! determines collision, camera height and the observer's silhouette.
use super::{Contact, HEIGHT, Player, Vec3, World, blocked, blocked_by};

pub const SWIM_HEIGHT: f32 = 0.6;
pub const SWIM_EYE: f32 = 0.4;

pub(super) fn height(swimming: bool) -> f32 {
    if swimming { SWIM_HEIGHT } else { HEIGHT }
}

impl Player {
    pub fn height(&self) -> f32 {
        height(self.swimming)
    }

    pub(super) fn blocked_at(&self, world: &mut World, p: Vec3) -> bool {
        blocked_by(|x, y, z| world.get(x, y, z), p, p, self.height(), false)
    }

    pub(super) fn contact_at(&self, world: &mut World, feet: [f32; 3]) -> Contact {
        Contact::player(world, feet, self.swimming)
    }

    pub(super) fn stand_if_clear(&mut self, world: &mut World) {
        if self.swimming && !blocked(world, self.feet.into()) {
            self.swimming = false;
        }
    }

    pub(super) fn update_pose(&mut self, world: &mut World, stroking: bool) -> Contact {
        let body = self.contact_at(world, self.feet);
        let before = self.swimming;
        // A player wading or brushing a hanging fall cannot start a
        // dive. Ongoing strokes only need contact with the short body.
        let immersed = |w: &mut World| {
            w.loaded_water_at_eye(self.eye().into()).is_some() && w.medium(self.feet).is_water()
        };
        if stroking && body.in_water && (before || immersed(world)) {
            self.swimming = true;
        } else {
            self.stand_if_clear(world);
        }
        if self.swimming == before {
            body
        } else {
            self.contact_at(world, self.feet)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Block, ChunkPos, Column, player::Motion};
    use glam::Vec2;

    #[test]
    fn fire_contact_and_stroke_depth_are_distinct_at_a_falling_edge() {
        let mut w = World::new(7);
        w.install(ChunkPos { x: 0, z: 0 }, Column::empty_for(w.generator()));
        let mut player = Player::new(7);
        let top = 110. + 8. / 9.;
        for (depth, immersed) in [(0.0009, false), (0.001, true), (0.0011, true)] {
            player.relocate([8.5, top - depth, 8.5]);
            w.set(8, 110, 8, Block::FallingWater);
            player.swimming = true;
            let water = player.update_pose(&mut w, true);
            assert!(water.water && water.breaks_fall());
            assert_eq!(player.swimming, immersed, "{depth}");
            w.set(8, 110, 8, Block::FallingLava);
            let lava = player.update_pose(&mut w, true);
            assert!(lava.lava && !lava.breaks_fall());
            assert_eq!(lava.lava_stroke, immersed, "{depth}");
        }
    }

    #[test]
    fn touching_only_the_tip_of_a_fall_can_sustain_but_never_start_a_dive() {
        let mut w = World::new(7);
        w.install(ChunkPos { x: 0, z: 0 }, Column::empty_for(w.generator()));
        for y in 111..=113 {
            w.set(8, y, 8, Block::FallingWater);
        }
        let mut player = Player::new(7);
        player.relocate([8.5, 110.8, 8.5]);
        assert!(player.update_pose(&mut w, true).water);
        assert!(!player.swimming);
        player.feet[1] = 111.;
        player.update_pose(&mut w, true);
        assert!(player.swimming);
        player.feet[1] = 110.8;
        player.update_pose(&mut w, true);
        assert!(player.swimming);
        player.feet[1] = 110.;
        player.update_pose(&mut w, true);
        assert!(!player.swimming);
    }

    #[test]
    fn a_dry_gap_between_a_shallow_tip_and_a_hanging_fall_cannot_toggle_the_pose() {
        let mut w = World::new(7);
        w.install(ChunkPos { x: 0, z: 0 }, Column::empty_for(w.generator()));
        w.set(8, 110, 8, Block::WaterFlow7);
        w.set(8, 112, 8, Block::FallingWater);
        let mut p = Player::new(7);
        p.relocate([8.5, 110.7, 8.5]);
        for _ in 0..3 {
            assert!(p.update_pose(&mut w, true).water);
            assert!(!p.swimming);
        }
    }

    #[test]
    fn aiming_a_stroke_steers_the_eye_without_adding_speed_at_any_step_rate() {
        let mut world = World::new(7);
        world.install(
            ChunkPos { x: 0, z: 0 },
            Column::empty_for(world.generator()),
        );
        for x in 3..=12 {
            for y in 108..=119 {
                for z in 3..=12 {
                    world.set(x, y, z, Block::Water);
                }
            }
        }
        let control = Motion {
            sprint: true,
            speed: 1.3,
            ..Motion::default()
        };
        for hz in [20, 60, 120] {
            for pitch in [-0.9, 0., 0.9] {
                let mut p = Player::new(7);
                let start = Vec3::new(8.5, 113., 8.5);
                p.relocate(start.into());
                p.yaw = 0.;
                p.pitch = pitch;
                let mut distance = 0.;
                for _ in 0..hz {
                    distance += p
                        .step_with_motion(&mut world, Vec2::Y, false, 1. / hz as f32, control)
                        .swim;
                }
                let expected = start + p.forward() * (2.8 * 1.3);
                assert!(p.swimming);
                assert!(
                    Vec3::from(p.feet).distance(expected) < 0.001,
                    "{hz} {pitch} {:?}",
                    p.feet
                );
                assert!((distance - 2.8 * 1.3).abs() < 0.001);
                p.step(&mut world, Vec2::ZERO, false, 1. / hz as f32);
                assert!(!p.swimming);
            }
        }
    }
}
