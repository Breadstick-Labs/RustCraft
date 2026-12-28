//! Swim on the confirmed simulation clock. A repeated snapshot must draw
//! the same stroke even when a remote player's feet are still interpolating.
use super::{
    HeadRanges, Peer, Vertex, append_upright,
    limb::{self, LINK, UNIT},
};
use crate::held;
use glam::{Quat, Vec3};
use rustcraft_voxel::player::{SWIM_EYE, SWIM_HEIGHT};
use std::f32::consts::{FRAC_PI_2, TAU};

#[cfg(test)]
mod tests;

const PERIOD: u64 = 24;

fn kick(roll: Quat, phase: f32, side: f32) -> [Vec3; 3] {
    // Three alternating flutter kicks per cycle. The boot follows the
    // knee a little later, with both sections staying at their full length.
    let hip = roll * Vec3::new(2. * side, 0., 4.) * UNIT;
    let step = |angle: f32| Quat::from_rotation_x(side * angle) * Vec3::Z * LINK;
    let knee = hip + step(0.14 * (3. * phase).sin());
    let foot = knee + step(0.21 * (3. * phase - 0.8).sin());
    [hip, knee, foot]
}

fn stroke(roll: Quat, phase: f32, side: f32, peer: &Peer, angle: f32) -> [Vec3; 3] {
    // Reach, pull below the shoulder, recover over the surface. The elbow
    // leads the hand through the sweep. Mirror the opposite arm half a
    // cycle later, so one hand always reaches while the other pushes back.
    let wave = side * phase.sin();
    let (upper, lower, depth) = if limb::free_hand(peer, side) {
        let sweep = FRAC_PI_2 - 1.29 * side * phase.cos();
        (sweep, sweep - 1.62 * wave * wave.abs(), -0.17 * wave)
    } else {
        // Keep a working hand ahead of the body and clear of the head.
        let eating = side > 0. && peer.gesture.meal_tick.is_some();
        let inward = if eating { -1.12 } else { -0.15 };
        (
            0.30 + 0.06 * wave,
            inward,
            (angle - 0.3).clamp(-1., 1.) * 0.12,
        )
    };
    let shoulder = roll * Vec3::new(side * (5.9 - 2. * upper.sin().powi(2)), 0., -6.) * UNIT;
    let reach = |azimuth: f32, lift: f32| {
        let (s, c) = azimuth.sin_cos();
        let (y, r) = lift.sin_cos();
        Vec3::new(side * s * r, y, -c * r) * LINK
    };
    let elbow = shoulder + reach(upper, depth);
    let hand = elbow + reach(lower, depth * 0.55);
    [shoulder, elbow, hand]
}

fn carry(out: &mut Vec<Vertex>, local: &Peer, side: f32, angle: f32, [_, elbow, hand]: [Vec3; 3]) {
    let start = out.len();
    if side > 0. {
        held::attach(out, local, Quat::IDENTITY, angle, 0.);
    } else {
        held::attach_left(out, local, Quat::IDENTITY, angle, 0.);
    }
    if out.len() == start {
        return;
    }

    // Rebase the existing grip at its elbow. Keep the item's own handle
    // offset, eating motion and weapon pose relative to this forearm.
    let upper = Quat::from_rotation_x(angle);
    let lower = if side > 0. && local.gesture.meal_tick.is_some() {
        held::forearm(local, angle)
    } else {
        upper
    };
    let joint = (Vec3::new(side * 6., 23., 0.) - upper * Vec3::Y * 5.) * UNIT;
    let rotation = limb::rotation(elbow, hand) * lower.inverse();
    for v in &mut out[start..] {
        v.pos = (elbow + rotation * (Vec3::from(v.pos) * 32. - joint)).to_array();
    }
}

pub(super) fn append(out: &mut Vec<Vertex>, peer: &Peer, layer: u32, tick: u64) -> HeadRanges {
    let phase = (tick % PERIOD) as f32 * (TAU / PERIOD as f32);
    let roll = Quat::from_rotation_z(phase.cos() * 0.05);
    // Author at the origin for accuracy far from spawn. Keep both hands
    // free here so the upright rig emits only the head and torso.
    let mut local = Peer {
        feet: [0.; 3],
        yaw: 0.,
        pitch: 0.,
        name: String::new(),
        skin: None,
        held: None,
        offhand_spear: None,
        weapon_pose: None,
        gesture: Default::default(),
        sneak: false,
        swing: 0,
        armor: peer.armor,
    };
    let start = out.len();
    let head = append_upright(out, &local, layer, 0., 0., true, Some(tick));
    let prone = roll * Quat::from_rotation_x(-FRAC_PI_2);
    // Pitch about the head center, keeping the eye line on the forward
    // face and the whole outer skin inside the narrow swim clearance.
    let eye = (SWIM_EYE - SWIM_HEIGHT * 0.5) * 32.;
    let (lift, limit) = if peer.armor[0] == 0 {
        (eye - 1.5 * UNIT, 0.12)
    } else {
        // Center bulkier hats in the clearance and reserve room to nod.
        (0., 0.05)
    };
    let nod = Quat::from_rotation_x(peer.pitch.clamp(-limit, limit));
    let crown = Vec3::new(0., lift, -11.8 * UNIT);
    for (i, v) in out.iter_mut().enumerate().skip(start) {
        let point = Vec3::from(v.pos) * 32.;
        v.pos = if head.iter().any(|range| range.contains(&i)) {
            crown + nod * (point - Vec3::Y * (28. * UNIT))
        } else {
            prone * (point - Vec3::Y * (16. * UNIT))
        }
        .to_array();
    }

    local.held = peer.held;
    local.offhand_spear = peer.offhand_spear;
    local.weapon_pose = peer.weapon_pose;
    local.swing = peer.swing;
    local.gesture = peer.gesture;
    local.pitch = peer.pitch;
    let (right, left) = held::arm_angles(peer, 0.);
    for (side, angle) in [(-1., left), (1., right)] {
        limb::leg(out, peer, layer, side, kick(roll, phase, side));
        let arm = stroke(roll, phase, side, peer, angle);
        limb::arm(out, peer, layer, side, arm);
        carry(out, &local, side, angle, arm);
    }

    let root = Vec3::from(peer.feet) + Vec3::Y * (SWIM_HEIGHT * 0.5);
    let yaw = Quat::from_rotation_y(-peer.yaw);
    for v in &mut out[start..] {
        v.pos = (root + yaw * Vec3::from(v.pos) / 32.).to_array();
    }
    head
}
