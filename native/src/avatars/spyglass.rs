//! Anchor the eyepiece to the face while the shoulders catch up with a turn.
use super::{Peer, Vertex, cuboid};
use glam::{Quat, Vec3};
use rustcraft_survival::life::combat::SPYGLASS;

#[derive(Clone, Copy)]
pub(super) struct Raised {
    pub left: bool,
    pub shoulder: Vec3,
    pub arm: Quat,
    eye: Vec3,
    sight: Quat,
}

impl Raised {
    pub fn new(
        peer: &Peer,
        body: Quat,
        head: Quat,
        center: Vec3,
        seat_lean: Option<Quat>,
    ) -> Option<Self> {
        let left = peer
            .offhand
            .is_some_and(|s| s.active && s.stack.id == SPYGLASS && s.pose == Some(0));
        let right = peer.weapon_pose == Some(0) && peer.held.is_some_and(|s| s.id == SPYGLASS);
        if !left && !right {
            return None;
        }
        let side = if left { -1. } else { 1. };
        let sight = body.inverse() * head;
        let shoulder = Vec3::new(6. * side, 23., 0.);
        let eye = body.inverse() * center + sight * Vec3::new(2. * side, 0.5, -4.3);
        // Let the hand slide along the barrel as the head tilts. Intersect
        // the grip line with the wrist's reach from the shoulder.
        // A sloped cart turns the torso under a level gaze. Solve the wrist
        // in the unrotated arm frame about the neck where both poses meet.
        let unlean = seat_lean.unwrap_or(Quat::IDENTITY).inverse();
        let neck = Vec3::Y * 24.;
        let forward = unlean * (sight * Vec3::NEG_Z);
        let grip = neck - shoulder + unlean * (eye - neck + sight * Vec3::new(side, -1.6, 0.));
        let along = grip.dot(forward);
        let reach = (9.5 * 9.5 - grip.length_squared() + along * along)
            .max(0.)
            .sqrt();
        let wrist = grip + forward * (reach - along).clamp(1., 8.);
        let arm = Quat::from_rotation_arc(Vec3::NEG_Y, wrist.normalize());
        Some(Self {
            left,
            shoulder,
            arm,
            eye,
            sight,
        })
    }

    pub fn draw(
        self,
        mesh: &mut Vec<Vertex>,
        peer: &Peer,
        body: Quat,
        crouch: f32,
    ) -> std::ops::Range<usize> {
        let start = mesh.len();
        // Three copper tubes, dark collars and an inset amethyst lens.
        for (from, to, radius, tint) in [
            (0., 0.9, 1.15, [0.31, 0.16, 0.12]),
            (0.9, 3.4, 0.82, [0.95, 0.58, 0.31]),
            (3.4, 6.9, 1.02, [0.78, 0.38, 0.19]),
            (6.9, 7.4, 1.24, [0.37, 0.18, 0.13]),
            (7.4, 9.8, 1.38, [0.93, 0.51, 0.27]),
            (9.8, 10.3, 1.50, [1., 0.72, 0.38]),
            (10.3, 10.4, 1.11, [0.27, 0.31, 0.62]),
        ] {
            cuboid(
                mesh,
                [0.; 3],
                0.,
                [0., 0., -(from + to) * 0.5],
                [radius, radius, (to - from) * 0.5],
                tint,
            );
        }
        cuboid(
            mesh,
            [0.; 3],
            0.,
            [-0.47, 0.47, -10.45],
            [0.36, 0.36, 0.05],
            [0.83, 0.97, 1.],
        );
        for vertex in &mut mesh[start..] {
            let local = self.eye - Vec3::Y * crouch + self.sight * Vec3::from(vertex.pos);
            vertex.pos = (Vec3::from(peer.feet) + body * local * (1.8 / 32.)).to_array();
        }
        start..mesh.len()
    }
}

#[cfg(test)]
fn observer(left: bool, raised: bool) -> Peer {
    use rustcraft_survival::{Stack, life::Offhand};
    let stack = Stack::one(SPYGLASS);
    Peer {
        session: 1,
        epoch: 0,
        gesture: Default::default(),
        name: "Observer".into(),
        skin: None,
        feet: [0.5, 92., 0.5],
        swing: 0,
        sneak: false,
        pitch: 0.,
        yaw: 0.8,
        held: (!left).then_some(stack),
        weapon_pose: (!left && raised).then_some(0),
        offhand: left.then_some(Offhand {
            stack,
            pose: raised.then_some(0),
            active: true,
        }),
        armor: [0, 307, 0, 0],
    }
}

#[test]
fn the_spyglass_lens_tracks_the_eye_and_the_active_sleeve_follows_the_grip() {
    for left in [false, true] {
        let mut peer = observer(left, true);
        let body = Quat::from_rotation_y(-0.65);
        let lowered = observer(left, false);
        assert!(Raised::new(&lowered, body, Quat::IDENTITY, Vec3::ZERO, None).is_none());
        for (pitch, sneak) in [(-1.2, false), (0., true), (1.2, true)] {
            peer.sneak = sneak;
            peer.pitch = pitch;
            let head = Quat::from_rotation_y(-peer.yaw) * Quat::from_rotation_x(pitch);
            let center = Vec3::Y * 24. + head * (Vec3::Y * 4.);
            let scope = Raised::new(&peer, body, head, center, None).unwrap();
            let wrist = scope.shoulder - scope.arm * Vec3::Y * 9.5;
            let grip = scope.sight.inverse() * (wrist - scope.eye);
            assert!(grip.x.abs() < 2. && grip.y.abs() < 2. && (-9.0..0.).contains(&grip.z));
            let mut mesh = Vec::new();
            super::append_standing(&mut mesh, &peer, 0, 0.8, 0.65);
            assert!(mesh.iter().all(|v| Vec3::from(v.pos).is_finite()));
            let neck = Vec3::Y * if sneak { 22. } else { 24. };
            let side = if left { -1. } else { 1. };
            let lens = mesh
                .iter()
                .rev()
                .take(36)
                .map(|v| {
                    let point = (Vec3::from(v.pos) - Vec3::from(peer.feet)) * (32. / 1.8);
                    head.inverse() * (point - neck)
                })
                .sum::<Vec3>()
                / 36.;
            assert!(lens.distance(Vec3::new(side * 2. - 0.47, 4.97, -14.75)) < 0.001);
        }
    }
}

#[test]
fn a_prone_spyglass_tracks_the_player_ray_through_turns_and_dive_angles() {
    use rustcraft_voxel::player::Player;
    for left in [false, true] {
        let mut peer = observer(left, true);
        let side = if left { -1. } else { 1. };
        let center = |vertices: &[Vertex]| {
            vertices
                .iter()
                .map(|v| Vec3::from(v.pos) - Vec3::from(peer.feet))
                .sum::<Vec3>()
                * (32. / 1.8 / vertices.len() as f32)
        };
        for gliding in [false, true] {
            peer.armor = [310, if gliding { 842 } else { 307 }, 0, 0];
            peer.gesture.gliding = gliding;
            peer.gesture.crawling = !gliding;
            for offset in [-0.9, 0., 0.7] {
                let mut resting = None;
                for pitch in [-1.2, 0., 1.2] {
                    peer.pitch = pitch;
                    let player = Player::from_pose(peer.feet, peer.yaw, pitch, 0);
                    let aim = Quat::from_rotation_y(-peer.yaw) * Quat::from_rotation_x(pitch);
                    let mut mesh = Vec::new();
                    let ([face, helmet, scope], _) = super::append_explorer(
                        &mut mesh,
                        &peer,
                        0,
                        0.5,
                        peer.yaw + offset,
                        None,
                        None,
                    );
                    assert!(mesh.iter().all(|v| Vec3::from(v.pos).is_finite()));
                    let head = center(&mesh[face]);
                    if !gliding {
                        assert!(head.distance(*resting.get_or_insert(head)) < 0.001);
                    }
                    let cap = center(&mesh[helmet.start..helmet.start + 36]);
                    assert!((cap - head).distance(aim * (Vec3::Y * 3.6)) < 0.001);
                    let scope = &mesh[scope];
                    let rear = center(&scope[..36]);
                    let lens = center(&scope[6 * 36..7 * 36]);
                    let barrel = (lens - rear).normalize();
                    assert!(barrel.distance(player.forward()) < 0.001);
                    let eye = head + aim * Vec3::new(side * 2., 0.5, -4.3);
                    assert!((rear - barrel * 0.45).distance(eye) < 0.001);
                }
            }
        }
    }
}

#[test]
fn a_cart_on_either_grade_keeps_only_the_raised_scope_with_the_face() {
    use rustcraft_survival::{Stack, life::Offhand};
    use rustcraft_voxel::vehicles::{VehicleKind, VehicleView};
    use std::f32::consts::{FRAC_PI_4, PI};

    let cart = VehicleView {
        id: 1,
        kind: VehicleKind::Cart,
        at: [2., 4., 1.],
        yaw: 0.7,
    };
    for left in [true, false] {
        let mut peer = observer(left, true);
        peer.feet = cart.seat(0).unwrap();
        peer.yaw = PI - cart.yaw + 0.3;
        peer.pitch = 0.4;
        let other = Stack::one(264);
        if left {
            peer.held = Some(other);
        } else {
            peer.offhand = Some(Offhand {
                stack: other,
                pose: None,
                active: false,
            });
        }
        let draw = |pitch| {
            let mut mesh = Vec::new();
            let track = crate::machine_art::TrackPose { pitch, lift: 0. };
            let parts = super::rider::craft(&mut mesh, &peer, 0, cart, 0, [0.; 2], track);
            (mesh, parts)
        };
        let (flat, _) = draw(0.);
        for pitch in [-FRAC_PI_4, FRAC_PI_4] {
            let (mesh, parts) = draw(pitch);
            let [face, _, scope] = parts.head;
            let shift = |i: usize| Vec3::from(mesh[i].pos) - Vec3::from(flat[i].pos);
            let gaze = shift(face.start);
            assert_eq!(scope.len(), 8 * 36);
            assert!(scope.clone().all(|i| shift(i).abs_diff_eq(gaze, 1e-5)));
            // Recover the wrist from the two end caps of the active sleeve.
            // The torso, right and left arms follow the face in the skin mesh.
            let center = |part: &[Vertex]| {
                part.iter().map(|v| Vec3::from(v.pos)).sum::<Vec3>() / part.len() as f32
            };
            let arm = face.end + if left { 2 * 72 } else { 72 };
            let top = center(&mesh[arm + 24..arm + 30]);
            let cuff = center(&mesh[arm + 30..arm + 36]);
            let wrist = top.lerp(cuff, 10.5 / 12.);
            let rear = center(&mesh[scope.start..scope.start + 36]);
            let aim = Quat::from_rotation_y(-peer.yaw) * Quat::from_rotation_x(peer.pitch);
            let grip = aim.inverse() * (wrist - rear) * (32. / 1.8);
            assert!(
                grip.x.abs() < 2. && grip.y.abs() < 2. && (-9.0..0.).contains(&grip.z),
                "{left} {pitch} {grip:?}"
            );
            // The other item stays attached to the leaning torso.
            let other = if left { scope.start - 1 } else { scope.end };
            assert!(parts.upper[0].contains(&other));
            assert!(shift(other).distance(gaze) > 0.01);
        }
    }
}
