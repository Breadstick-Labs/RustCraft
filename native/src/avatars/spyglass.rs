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
    pub fn new(peer: &Peer, body: Quat, head: Quat) -> Option<Self> {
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
        let eye = Vec3::Y * 24. + sight * Vec3::new(2. * side, 4.5, -4.3);
        // Let the hand slide along the barrel as the head tilts. Intersect
        // the grip line with the wrist's reach from the shoulder.
        let forward = sight * Vec3::NEG_Z;
        let grip = eye - shoulder + sight * Vec3::new(side, -1.6, 0.);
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

    pub fn draw(self, mesh: &mut Vec<Vertex>, peer: &Peer, body: Quat, crouch: f32) {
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
    }
}

#[test]
fn the_spyglass_lens_tracks_the_eye_and_the_active_sleeve_follows_the_grip() {
    use rustcraft_survival::{Stack, life::Offhand};
    for left in [false, true] {
        let stack = Stack::one(SPYGLASS);
        let mut peer = Peer {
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
            weapon_pose: None,
            offhand: left.then_some(Offhand {
                stack,
                pose: None,
                active: true,
            }),
            armor: [0, 307, 0, 0],
        };
        let body = Quat::from_rotation_y(-0.65);
        assert!(Raised::new(&peer, body, Quat::IDENTITY).is_none());
        if let Some(hand) = &mut peer.offhand {
            hand.pose = Some(0);
        } else {
            peer.weapon_pose = Some(0);
        }
        for (pitch, sneak) in [(-1.2, false), (0., true), (1.2, true)] {
            peer.sneak = sneak;
            peer.pitch = pitch;
            let head = Quat::from_rotation_y(-peer.yaw) * Quat::from_rotation_x(pitch);
            let scope = Raised::new(&peer, body, head).unwrap();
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
