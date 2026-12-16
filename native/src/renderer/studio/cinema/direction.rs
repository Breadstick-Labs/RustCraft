//! Camera paths and performer marks for the film and gallery. Angles are in radians except lens FOV.
use super::*;
use std::f32::consts::{FRAC_PI_2, PI};
fn ease(x: f32) -> f32 {
    let a = x.clamp(0., 1.);
    a * a * (3. - 2. * a)
}
impl Shoot {
    fn walk(&mut self, i: usize, feet: Vec3, yaw: f32) {
        let peer = &mut self.peers[i];
        peer.feet = (self.origin.as_vec3() + Vec3::new(0.5, 0., 0.5) + feet).to_array();
        peer.yaw = yaw;
        peer.pitch = 0.;
        peer.held = None;
        peer.swing = 0;
        peer.gesture = Default::default();
    }

    fn actor(&mut self, at: Vec3, body: Body) {
        self.life.entity(
            (self.origin.as_vec3() + at + vec3(0.5, 0., 0.5)).to_array(),
            body,
            10,
        );
    }

    pub(super) fn direct(&mut self, shot: Shot, t: f32, length: f32) -> Camera {
        self.life = Life::default();
        self.courting.clear();
        let u = t / length;
        let a = ease(u);
        let (eye, aim, fov, clock) = match shot {
            Dawn => {
                let x = 11.7 * u - 1.8;
                self.walk(0, vec3(x + 0.5, 0., -1.), FRAC_PI_2);
                self.walk(1, vec3(x, 0., 1.), FRAC_PI_2);
                self.actor(
                    vec3(10. + 1.6 * u, 0., 3.3),
                    Body::Creature(Creature::Sheep),
                );
                let eye = vec3(
                    -6.78 + (x + 1.88 - 3. * a) * ease((t - 11.) / 15.),
                    1.12 + 1.05 * a,
                    -2. + 1.45 * ease(t / 25.) - 0.25 * a,
                );
                (
                    eye,
                    vec3(x, 1.13 + 0.32 * a, -1.32 - 0.23 * a),
                    46.,
                    655. + 110. * u,
                )
            }
            Timber => {
                self.walk(0, vec3(-1.65, 0., 1.17), 0.43);
                self.walk(1, vec3(2.27, 0., 0.72), -1.08);
                for (i, p) in self.peers.iter_mut().enumerate() {
                    p.held = Some(Stack::one(271));
                    p.swing = 6 - (((t + if i == 0 { 2. } else { 0. }) * 2. / 3.) as u8 % 6);
                    p.pitch = if t < 38. {
                        0.06
                    } else if t < 63. {
                        -0.5
                    } else {
                        0.55
                    };
                }
                (
                    vec3(-3.6 + 4.85 * a, 0.82 + 0.65 * a, 5.53 + 1.16 * a),
                    vec3(-0.57, 1.05, 0.4),
                    42.,
                    2650. + 300. * u,
                )
            }
            Rise => {
                let angle = 1.43 - 1.74 * a;
                let lift = (PI * u).sin();
                let radius = 20.5 + 5.3 * lift;
                for (i, side) in [1., -1.].into_iter().enumerate() {
                    let ramp = ((t - 66.) / 3.)
                        .clamp(0., 9.)
                        .min(((137. - t) / 2.).clamp(0., 9.));
                    let roof = ease((t - 90.) / 14.) * (1. - ease((t - 107.) / 13.));
                    let x = 6. + 2. * ease((t - 139.) / 22.);
                    let z = side * (5. - 3.9 * ease((t - 139.) / 19.));
                    self.walk(
                        i,
                        vec3(x, ramp, z),
                        -FRAC_PI_2 + side * (0.38 + 0.68 * roof),
                    );
                    let p = &mut self.peers[i];
                    p.held = Some(Stack::one(if t > 90. { 45 } else { 17 }));
                    p.swing = 6 - (t as u8 % 6);
                    p.pitch = -0.48;
                }
                let eye = vec3(radius * angle.cos(), 4.2 + 12. * lift, radius * angle.sin());
                let aim = vec3(-angle.sin() * 4.5, 1.25 + 2.85 * a, angle.cos() * 4.5);
                (eye, aim, 46., 3600. + 7890. * u)
            }
            Porch => {
                let turn = ease((t - 12.) / 24.);
                for (i, side) in [-1., 1.].into_iter().enumerate() {
                    self.walk(
                        i,
                        vec3(8.2 + 1.35 * ease((t - 35.) / 38.), 0., side * 0.96),
                        -FRAC_PI_2 + PI * turn * side,
                    );
                    self.peers[i].held = Some(Stack::one(50));
                    self.peers[i].pitch = 0.24 * (1. - turn);
                }
                (
                    vec3(16.4 + 6.5 * a, 1.65 + 3.7 * a, 3.5 - 6.8 * a),
                    vec3(6., 2.75 + 0.85 * a, 2.2 + 0.85 * a),
                    49.,
                    11450. + 1490. * u,
                )
            }
            Crossing => {
                let z = 13. - 19. * u;
                self.walk(0, vec3(-0.86, 0., z - 0.55), 0.);
                self.walk(1, vec3(0.86, 0., z), 0.);
                let angle = 1.54 * a;
                let eye = vec3(
                    -0.21 + 13. * angle.sin() * a,
                    1.54 + 15. * a,
                    z + (4.5 + 2. * a) * angle.cos(),
                );
                (
                    eye,
                    vec3(-1.15 + 0.9 * a, 1., z - 0.6 + 3.1 * a),
                    46.,
                    12600. + 300. * u,
                )
            }
            Charge => {
                let z = 12. - 14.5 * u;
                self.walk(0, vec3(1.06, 0., z - 0.25), 0.);
                self.walk(1, vec3(-1.06, 0., z), 0.);
                for i in 0..18 {
                    let kind = match i % 7 {
                        0 => Creature::Blaze,
                        1 | 4 => Creature::Zombie,
                        3 => Creature::Creeper,
                        _ => Creature::Skeleton,
                    };
                    let p = vec3(
                        (i % 6) as f32 * 1.03 - 2.53,
                        0.,
                        -10.9 - 1.73 * (i / 6) as f32 + 6.9 * u + 0.5 * (i as f32 * 8.7).sin(),
                    );
                    self.actor(p, Body::Creature(kind));
                }
                let rise = ease((t - 35.) / 66.);
                let wipe = ease((t - 120.) / 34.);
                let eye = vec3(
                    -0.8 + 0.4 * rise + 3.45 * wipe,
                    1.3 + 4. * rise - 2.09 * wipe,
                    z + 5.5 + 3. * rise + 3.76 * wipe,
                );
                (
                    eye,
                    vec3(-1.05 + 0.1 * rise, 1.35 + 0.5 * rise, z - 1.8),
                    44.,
                    12850. + 350. * u,
                )
            }
            Flock => {
                self.walk(0, vec3(-1.74, 0., -0.95), 2.16);
                self.peers[0].pitch = -0.39;
                self.peers[0].held = Some(Stack::one(295));
                self.peers[0].swing = 6_u8.saturating_sub((t * 0.5) as u8);
                self.walk(1, vec3(-3.3, 0., -8.), -1.);
                self.peers[1].held = Some(Stack::one(296));
                for side in [-1., 1.] {
                    self.actor(
                        vec3(
                            0.25 + side * (1.25 - 0.62 * ease(t / 69.)),
                            0.,
                            -0.55 + 0.8 * u,
                        ),
                        Body::Creature(Creature::Chicken),
                    );
                    if t < 74. {
                        self.courting.push(self.life.entities.last().unwrap().id);
                    }
                }
                if t >= 74. {
                    self.actor(
                        vec3(0.18, 0., 0.25 + 0.98 * ease((t - 74.) / 46.)),
                        Body::Young(Creature::Chicken),
                    );
                }
                self.actor(
                    vec3(2.56 - 0.5 * u, 0., -2.6),
                    Body::Creature(Creature::Sheep),
                );
                (
                    vec3(1.12 - 1.84 * a, 1.18 + 0.27 * a, 3.54),
                    vec3(-0.13, 0.72, 0.),
                    42.,
                    2800.,
                )
            }
            Supper => {
                for (i, x) in [-0.93, 0.89].into_iter().enumerate() {
                    self.walk(i, vec3(x, 0., -0.58), if i == 0 { 2.42 } else { -2.55 });
                    let item = if i == 0 { 364 } else { 335 };
                    let p = &mut self.peers[i];
                    let elapsed = (t * 2. / 3.) as u64;
                    let start = if i == 0 { 4 } else { 21 };
                    if elapsed < start + MEAL_TICKS {
                        p.held = Some(Stack::one(item));
                        if elapsed >= start {
                            p.gesture = Interaction {
                                activity: Activity::Eating {
                                    started: start,
                                    item,
                                    slot: 0,
                                },
                                ..Default::default()
                            }
                            .gesture(elapsed);
                        }
                    }
                }
                (
                    vec3(-0.8 + 1.5 * a, 1.31, 2.64),
                    vec3(0., 1.01, -0.58),
                    43.,
                    12600.,
                )
            }
            Rest => {
                for (i, x) in [-2, 0].into_iter().enumerate() {
                    self.walk(i, vec3(x as f32, 0., -2.), 0.);
                    let p = self.origin + glam::ivec3(x, 0, -3);
                    self.peers[i].gesture.bed =
                        Some((p.to_array(), (p + glam::IVec3::Z).to_array()));
                }
                (
                    vec3(1.40, 2.95, 0.15),
                    vec3(-1.08, 0.88, -2.55),
                    48.,
                    15000.,
                )
            }
            Portal => {
                self.walk(0, vec3(-1.55, 0., 1.82), 0.62);
                self.walk(1, vec3(1.77, 0., 0.43), -0.65);
                self.peers[0].held = Some(Stack::one(50));
                self.peers[1].held = Some(Stack::one(278));
                (vec3(-2.7, 1.13, 6.7), vec3(0.24, 1.71, -0.3), 44., 13230.)
            }
            Field => {
                self.walk(0, vec3(-1., 0., -8.32), -1.32);
                self.walk(1, vec3(-3., 0., -10.26), 1.56);
                self.peers[0].held = Some(Stack::one(296));
                self.peers[1].held = Some(Stack::one(292));
                (
                    vec3(1.96, 3.32, -5.65),
                    vec3(-1.42, 0.92, -8.48),
                    45.,
                    11450.,
                )
            }
        };
        let center = vec3(0.5, 0., 0.5);
        Camera {
            eye: eye + center,
            aim: aim + center,
            fov,
            clock: clock as u64,
        }
    }
}
