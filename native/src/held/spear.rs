//! First-person and observer views use the same clock as charge contacts.
use super::*;
use rustcraft_survival::life::combat::spear::{DISENGAGED, EXPIRED, FIRST_TIRED, LAST_TIRED};

// Roll the flat of the blade into view as the grip tires. A whole
// oscillation spans eight simulation ticks, including across snapshots.
fn fatigue(pose: Option<u8>) -> (f32, f32, f32) {
    match pose {
        Some(t @ FIRST_TIRED..=LAST_TIRED) => {
            let wave = TAU * f32::from(t - FIRST_TIRED) / 8.;
            (1.18 + 0.14 * wave.cos(), 0.045 * wave.sin(), 0.)
        }
        Some(DISENGAGED) => (1.32, 0., 0.72),
        Some(EXPIRED) => (1.48, 0., 1.),
        _ => (0., 0., 0.),
    }
}

pub(super) fn rest(pose: Option<u8>) -> Pose {
    let lower = windup(pose);
    let (roll, shake, drop) = fatigue(pose);
    let mut result = Pose::new(
        [
            16. - lower * 2.,
            -13. + lower * 3. - drop * 4.,
            -25. - lower * 5.,
        ],
        [
            -0.08,
            0.18 + lower * 0.07,
            0.92 - 0.78 * lower + shake - drop * 0.33,
        ],
        0.72,
    );
    result.rotation *= Quat::from_rotation_z(roll);
    result
}

pub(super) fn first_person(out: &mut Vec<Vertex>, hand: Hand, left: OffhandSpear) {
    let other = Hand {
        stack: Some(Stack::one(left.item)),
        left: None,
        meal: None,
        pose: left.pose,
        swing: 0.,
        lower: 0.,
        sway: Vec2::new(-hand.sway.x, hand.sway.y),
        ..hand
    };
    let mut pose = other.transform();
    // Reflect the grip about the camera, preserving mesh winding.
    pose.wrist.x *= -1.;
    let q = pose.rotation;
    let rotation = Quat::from_xyzw(q.x, -q.y, -q.z, q.w);
    model::append(
        out,
        other.stack,
        left.pose,
        false,
        pose.wrist,
        rotation,
        pose.size,
    );
}

pub(super) fn arm(pose: Option<u8>, rest: f32, pitch: f32) -> f32 {
    let (_, shake, drop) = fatigue(pose);
    rest + (1.12 + 0.6 * pitch - rest + shake - 0.46 * drop) * windup(pose)
}

pub(crate) fn attach_left(
    out: &mut Vec<Vertex>,
    p: &rustcraft_net::Peer,
    body: Quat,
    arm: f32,
    crouch: f32,
) {
    if let Some(left) = p.offhand_spear {
        attach(out, p, body, arm, crouch, Some(left));
    }
}

pub(super) fn attach(
    out: &mut Vec<Vertex>,
    p: &rustcraft_net::Peer,
    body: Quat,
    arm: f32,
    crouch: f32,
    left: Option<OffhandSpear>,
) {
    let (side, stack, pose) = match left {
        Some(s) => (-1., Some(Stack::one(s.item)), s.pose),
        None => (1., p.held, p.weapon_pose),
    };
    let scale = 1.8 / 32.;
    let bend = Quat::from_rotation_x(arm);
    let wrist = Vec3::new(side * 6., 23. - crouch, 0.) + bend * Vec3::new(0., -9.3, -0.5);
    let (roll, shake, drop) = fatigue(pose);
    let tilt = 0.94 + (p.pitch - 0.94 + shake - drop * 0.34) * windup(pose);
    let orientation =
        body * Quat::from_rotation_x(tilt) * Quat::from_rotation_z(side * (0.06 + roll));
    let center = Vec3::from(p.feet) + body * wrist * scale;
    model::append(out, stack, pose, false, center, orientation, scale * 0.68);
}
