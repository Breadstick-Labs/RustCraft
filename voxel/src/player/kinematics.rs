//! Extra state for restarting movement from a confirmed multiplayer step.
//! The binary Player codec omits these fields. JSON saves keep their
//! existing fall state. Platforms are refreshed from the entity view.
use super::{Deserialize, Player, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Kinematics {
    velocity: f32,
    wings: super::wings::Wings,
    grounded: bool,
    sneaking: bool,
    soul_jump: bool,
    sweep: [f32; 3],
}

impl Player {
    pub fn kinematics(&self) -> Kinematics {
        Kinematics {
            velocity: self.velocity,
            wings: self.wings,
            grounded: self.grounded,
            sneaking: self.sneaking,
            soul_jump: self.soul_jump,
            sweep: self.throw_motion(),
        }
    }

    /// The shared launch projection already contains the velocity of any
    /// active impulse. Reject inconsistent samples before changing the pose.
    pub fn restore_kinematics(&mut self, sample: Kinematics, launch: Option<[f32; 3]>) -> bool {
        if !(sample.wings.valid()
            && sample.velocity.abs() <= 35.
            && sample.sweep.into_iter().all(|v| v.abs() <= 3.)
            && launch.is_none_or(|[x, y, z]| {
                y == sample.velocity
                    && x.abs() <= super::MAX_HORIZONTAL_LAUNCH
                    && z.abs() <= super::MAX_HORIZONTAL_LAUNCH
            }))
        {
            return false;
        }
        self.launch = launch.map(|[x, _, z]| [x, z]);
        self.velocity = sample.velocity;
        self.wings = sample.wings;
        self.grounded = sample.grounded;
        self.sneaking = sample.sneaking;
        self.soul_jump = sample.soul_jump;
        self.sweep = (self.feet, sample.sweep);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejected_motion_does_not_replace_a_live_sample() {
        let mut player = Player::new(0);
        let launch = Some([14., -9., 2.]);
        player.reconcile_launch(launch);
        player.sneaking = true;
        let current = player.kinematics();
        for (mut invalid, impulse) in [
            (
                Kinematics {
                    velocity: f32::NAN,
                    ..current
                },
                None,
            ),
            (
                Kinematics {
                    sweep: [3.01, 0., 0.],
                    ..current
                },
                launch,
            ),
            (current, Some([0., -10., 0.])),
            (current, Some([0., -9., f32::INFINITY])),
        ] {
            invalid.sneaking = false;
            assert!(!player.restore_kinematics(invalid, impulse));
            assert_eq!(player.launch_velocity(), launch);
            assert!(player.sneaking);
        }
    }

    #[test]
    fn motion_restores_fall_and_surface_carry_but_relocation_clears_it() {
        let mut host = Player::new(0);
        host.velocity = -4.;
        host.soul_jump = true;
        host.sweep = (host.feet, [0.2, -0.2, 0.]);
        let mut owner = Player::new(0);
        owner.reconcile_launch(Some([1., 2., 3.]));
        assert!(owner.restore_kinematics(host.kinematics(), None));
        assert_eq!(owner.launch_velocity(), None);
        assert_eq!(owner.velocity, host.velocity);
        assert_eq!(owner.throw_motion(), host.throw_motion());
        assert!(owner.soul_jump);
        owner.relocate([1., 2., 3.]);
        assert!(!owner.soul_jump);
        assert_eq!(owner.throw_motion(), [0.; 3]);
        assert_eq!(owner.velocity, 0.);
    }
}
