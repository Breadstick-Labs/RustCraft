//! Unpowered gliding trades altitude for speed. Keep the launch vector
//! and the jump edge in the player so prediction replays the same flight.
use super::*;

/// Flight and low landings use the same square cross section.
pub const PRONE_HEIGHT: f32 = 0.6;
pub const PRONE_EYE: f32 = 0.4;

#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize)]
pub(super) struct Wings {
    pressed: bool,
    open: bool,
    steps: u8,
    // A landing must not expand the hull into the roof of a tunnel.
    #[serde(default)]
    crawling: bool,
}

impl Wings {
    pub(super) fn folded(crawling: bool) -> Self {
        Self {
            crawling,
            ..Self::default()
        }
    }

    pub(super) fn idle(&self) -> bool {
        !self.open && !self.pressed && !self.crawling
    }
    pub(super) fn valid(&self) -> bool {
        self.steps < 60 && (self.open || self.steps == 0) && !(self.open && self.crawling)
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Glide {
    pub airborne: bool,
    pub wear: bool,
    pub impact: u8,
}

impl Player {
    pub fn gliding(&self) -> bool {
        self.wings.open
    }

    /// Wings can wear out or be removed while passing through a gap.
    /// Keep the low profile until the standing hull actually fits.
    pub fn fold_wings(&mut self) {
        self.wings = Wings::folded(self.prone());
    }

    pub fn prone(&self) -> bool {
        self.wings.open || self.wings.crawling
    }

    pub(super) fn stand_if_clear(&mut self, w: &mut World) {
        if self.wings.crawling && !blocked(w, self.feet.into()) {
            self.wings.crawling = false;
        }
    }

    /// Vertical extent of the current player, including a low landing.
    pub fn height(&self) -> f32 {
        self.body().height
    }

    /// One fixed physics step (three per world tick). Returning None lets the
    /// usual controller take the whole step, including any medium changes.
    pub fn glide_step(
        &mut self,
        w: &mut World,
        jump: bool,
        boost: bool,
        slow_falling: bool,
    ) -> Option<Glide> {
        let pressed = jump && !self.wings.pressed;
        self.wings.pressed = jump;
        if !self.wings.open && !pressed {
            return None;
        }
        self.resolve_overlap(w);
        let body = self.contact(w);
        if self.grounded || body.breaks_fall() || body.lava {
            self.wings.crawling = self.prone();
            self.wings.open = false;
            self.wings.steps = 0;
            return None;
        }
        let start = Vec3::from(self.feet);
        let [x, z] = self.launch.unwrap_or_else(|| {
            let [x, _, z] = self.throw_motion();
            [x * 20., z * 20.]
        });
        let initial = Vec3::new(x, self.velocity, z);
        let mut speed = soar(initial, self.forward(), self.yaw, boost, slow_falling);
        self.soul_jump = false;
        self.sneaking = false;
        self.descent.observe(start.y, body);
        // Preserve the distance of a steep dive. Levelling out limits the
        // next landing to one block until the player starts diving again.
        if speed.y > -10. && self.descent.touchdown.is_none() {
            self.descent.interrupted = true;
            self.descent.peak = Some(self.descent.peak.unwrap_or(start.y).min(start.y + 1.));
        }
        let travel = speed / 60.;
        self.velocity = speed.y;
        // The takeoff stride already uses the flight hull.
        self.wings.open = true;
        self.wings.crawling = false;
        self.move_by(w, start, travel, false, self.platform);
        let moved = Vec3::from(self.feet) - start;
        let mut wall = false;
        for axis in [0, 2] {
            let tolerance = 0.001 + start[axis].abs() * f32::EPSILON * 4.;
            if moved[axis].abs() + tolerance < travel[axis].abs() {
                wall = true;
                speed[axis] = 0.;
            }
        }
        let lost = x.hypot(z) - speed.x.hypot(speed.z);
        let impact = if wall {
            (lost * 0.5 - 3.).ceil().max(0.) as u8
        } else {
            0
        };
        self.launch = Some([speed.x, speed.z]);
        self.wings.open = !self.grounded;
        self.wings.steps = (self.wings.steps + 1) % 60;
        let wear = self.wings.steps == 0;
        if self.grounded {
            self.wings.crawling = blocked(w, self.feet.into());
            self.wings.steps = 0;
            let floor = contact::landing_support(w, self.feet);
            if self.descent.touchdown.is_none() {
                self.descent.touchdown =
                    Some((self.feet[1], floor.0.is_some_and(Block::springy_landing)));
                self.descent.honey_landing = floor.0 == Some(Block::HoneyBlock);
                self.descent.hay_landing = floor.0.is_some_and(Block::is_hay_bale);
                self.descent.field_landing = floor.1;
            }
        }
        self.sample_motion(Vec3::new(moved.x, self.velocity / 60., moved.z), 1. / 60.);
        Some(Glide {
            airborne: self.gliding(),
            wear,
            impact,
        })
    }
}

/// Velocities are blocks per second. Scale lift and gravity to the local
/// 60 Hz controller and spread the directional drag over each third-tick.
fn soar(mut v: Vec3, look: Vec3, yaw: f32, boost: bool, slow: bool) -> Vec3 {
    const STEP: f32 = 1. / 3.;
    let heading = Vec3::new(yaw.sin(), 0., -yaw.cos());
    let horizontal = v.x.hypot(v.z);
    let lift = (1. - look.y * look.y).clamp(0., 1.);
    let gravity = if slow && v.y <= 0. { 0.2 } else { 1.6 };
    v.y -= gravity * (1. - 0.75 * lift) * STEP;
    let dive = (-v.y).max(0.) * 0.10 * lift * STEP;
    let flare = horizontal * look.y.max(0.) * 0.04 * STEP;
    v += heading * (dive - flare);
    v.y += dive + 3.2 * flare;
    let turn = 1. - 0.9_f32.powf(STEP);
    v.x += (heading.x * horizontal - v.x) * turn;
    v.z += (heading.z * horizontal - v.z) * turn;
    let drag = 0.99_f32.powf(STEP);
    v *= Vec3::new(drag, 0.98_f32.powf(STEP), drag);
    if boost {
        v = v.lerp(look * 34., 1. - 0.5_f32.powf(STEP));
    }
    v.clamp(Vec3::splat(-35.), Vec3::splat(35.))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Generator;

    #[test]
    fn posture_keeps_wind_pushes_under_a_low_arch_separate() {
        let mut w = World::with_generator(42, Generator::Void);
        w.set(1, 115, 0, Block::Stone);
        let feet = [0.5, 114., 0.5];
        let mut standing = Player::from_pose(feet, 0., 0., 0);
        let mut low = standing;
        low.wings = Wings::folded(true);
        for _ in 0..2 {
            w.wind_push_body(low.body(), [0.5, 0., 0.]);
            w.wind_push(feet, [0.5, 0., 0.]);
        }
        standing.apply_push(&w);
        low.apply_push(&w);
        assert!(standing.feet[0] < 0.71);
        assert!((low.feet[0] - 1.5).abs() < 0.001);
    }

    #[test]
    fn aiming_down_builds_speed_and_flaring_trades_it_for_height() {
        let down = Vec3::new(0., -0.8, -0.6);
        let mut v = Vec3::new(0., -4., -10.);
        for _ in 0..80 {
            v = soar(v, down, 0., false, false);
        }
        let dive = v;
        assert!(dive.y < -10.);
        for _ in 0..60 {
            v = soar(v, -Vec3::Z, 0., false, false);
        }
        assert!(v.z < dive.z && v.y > dive.y);
        let start = v;
        for _ in 0..30 {
            v = soar(v, Vec3::new(0., 0.6, -0.8), 0., false, false);
        }
        assert!(v.y > start.y && v.z > start.z);
        for _ in 0..60 {
            v = soar(v, Vec3::new(0., 0.6, -0.8), 0., true, false);
        }
        assert!(v.y > 15. && v.length() < 35.);
    }

    #[test]
    fn a_ground_jump_needs_a_second_press_and_checkpoints_restore_the_exact_glide() {
        let mut w = World::with_generator(42, Generator::Void);
        w.set(2, 114, 2, Block::Stone);
        let mut host = Player::from_pose([2.5, 115., 2.5], 0., 0., 0);
        host.step(&mut w, Vec2::ZERO, false, 1. / 60.);
        assert!(host.grounded());
        assert!(host.glide_step(&mut w, true, false, false).is_none());
        host.step(&mut w, Vec2::ZERO, true, 1. / 60.);
        assert!(!host.grounded());
        assert!(host.glide_step(&mut w, true, false, false).is_none());
        assert!(host.glide_step(&mut w, false, false, false).is_none());
        assert!(
            host.glide_step(&mut w, true, false, false)
                .unwrap()
                .airborne
        );
        let mut copy = Player::from_pose(host.feet, host.yaw, host.pitch, host.slot);
        assert!(copy.restore_kinematics(host.kinematics(), host.launch_velocity()));
        for _ in 0..60 {
            let result = host.glide_step(&mut w, false, false, false).unwrap();
            let same = copy.glide_step(&mut w, false, false, false).unwrap();
            assert_eq!(same.wear, result.wear);
            assert_eq!(copy.feet, host.feet);
            assert_eq!(copy.launch_velocity(), host.launch_velocity());
            assert!(copy.valid());
        }
        copy.relocate([2., 112., 8.]);
        assert!(!copy.gliding());
    }

    #[test]
    fn a_low_arch_clears_the_flight_hull_but_a_slab_in_the_opening_stops_it() {
        for low_slab in [false, true] {
            let mut w = World::with_generator(42, Generator::Void);
            w.set(1, 115, 0, Block::Stone);
            if low_slab {
                w.set(1, 114, 0, Block::Slab);
            }
            let mut p = Player::from_pose([0.6, 114.25, 0.5], std::f32::consts::FRAC_PI_2, 0., 0);
            p.reconcile_launch(Some([24., 0., 0.]));
            let entry = p.glide_step(&mut w, true, false, false).unwrap();
            assert_eq!(entry.impact != 0, low_slab);
            assert_eq!(p.feet[0] > 0.95, !low_slab);
            assert!(p.prone());
            assert!((p.eye().y - p.feet[1] - PRONE_EYE).abs() < 0.0001);
            assert!(!p.overlaps(IVec3::new(1, 115, 0)));
            if !low_slab {
                assert!(!p.obstructed_by_edit(&w));
                // Taking the wings off under a lintel must not catch the player in it.
                p.fold_wings();
                p.step(&mut w, Vec2::Y, false, 1. / 60.);
                assert!(p.prone() && !p.gliding());
                assert!(p.feet[0] > 1.);
                p.relocate([0., 116., 0.]);
                assert!(!p.prone());
            }
        }
    }

    #[test]
    fn a_crawler_can_return_over_snow_but_cannot_step_into_a_low_roof() {
        let mut w = World::with_generator(42, Generator::Void);
        for x in 0..=9 {
            w.set(x, 113, 2, Block::Stone);
            if x > 0 {
                w.set(x, 115, 2, Block::Stone);
            }
        }
        w.set(1, 114, 2, Block::SnowLayer2);
        let mut landed = Player::from_pose([0.5, 114.34, 2.5], std::f32::consts::FRAC_PI_2, 0., 0);
        landed.reconcile_launch(Some([20., -1.2, 0.]));
        for i in 0..30 {
            let flight = landed.glide_step(&mut w, i == 0, false, false).unwrap();
            assert_eq!(flight.impact, 0);
            if !flight.airborne {
                break;
            }
        }
        assert!(landed.grounded() && landed.prone() && landed.feet[0] > 2.3);
        for (lip, height) in [
            (Block::SnowLayer2, Some(0.125)),
            (Block::SnowLayer4, Some(0.375)),
            (Block::SnowLayer5, None),
            (Block::Slab, None),
        ] {
            w.set(1, 114, 2, lip);
            let mut p = landed;
            let mut crossed = false;
            for _ in 0..360 {
                p.step(&mut w, -Vec2::Y, false, 1. / 60.);
                assert!(!p.obstructed_by_edit(&w), "{lip:?} {:?}", p.feet);
                if (1.0..2.).contains(&p.feet[0]) {
                    assert!(p.prone());
                    assert_eq!(Some(p.feet[1] - 114.), height);
                    crossed = true;
                }
                if !p.prone() {
                    break;
                }
            }
            assert_eq!(crossed, height.is_some(), "{lip:?}");
            if crossed {
                assert!(!p.prone() && p.feet[0] < 0.72);
            } else {
                assert!(p.prone() && (2.28..2.32).contains(&p.feet[0]));
            }
        }
    }

    #[test]
    fn a_wall_costs_only_the_lost_horizontal_speed_and_a_safe_landing_closes_wings() {
        let mut w = World::with_generator(42, Generator::Void);
        for y in 112..119 {
            w.set(1, y, 0, Block::Stone);
        }
        w.set(0, 113, 0, Block::Stone);
        let mut p = Player::from_pose([0.6, 114.2, 0.5], std::f32::consts::FRAC_PI_2, 0., 0);
        p.reconcile_launch(Some([24., -4., 0.]));
        let step = p.glide_step(&mut w, true, false, false).unwrap();
        assert!(step.impact >= 8 && p.feet[0] < 0.72);
        for _ in 0..12 {
            if p.grounded() {
                break;
            }
            assert_eq!(p.glide_step(&mut w, false, false, false).unwrap().impact, 0);
        }
        assert!(p.grounded() && !p.gliding());
        let motion = p.take_descent();
        assert!(motion.interrupted);
        assert_eq!(motion.touchdown.map(|(y, _)| y), Some(114.));
    }
}
