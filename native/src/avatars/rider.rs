//! The support points use the same 32-unit grid as the saddle. Skin and
//! armor boxes remain at full scale, including both halves of each limb.
use super::{Peer, Vertex, append_explorer, skin_box, worn};
use glam::{Quat, Vec3};
use rustcraft_survival::life::horses::{Appearance, SEAT};

const UNIT: f32 = 1.8;
const LINK: f32 = 6. * UNIT;
const GRIP: Vec3 = Vec3::new(7.35, 48., -5.);
const HIP: Vec3 = Vec3::new(6.25, 0., 1.);

pub(super) fn free_hand(peer: &Peer, side: f32) -> bool {
    peer.weapon_pose.is_none() && (side < 0. || (peer.held.is_none() && peer.swing == 0))
}

fn seat(ornate: bool) -> f32 {
    if ornate { 41.05 } else { 40.5 }
}

fn legs(base: f32) -> [Vec3; 3] {
    let hip = HIP + Vec3::Y * (base + 2. * UNIT);
    let drop = |dx: f32, dz: f32| (LINK * LINK - dx * dx - dz * dz).sqrt();
    let knee = Vec3::new(15.5, hip.y - drop(15.5 - hip.x, 3.3), -2.3);
    let sole = Vec3::new(knee.x, knee.y - drop(0., 0.55), -1.75);
    [hip, knee, sole]
}

pub(super) fn sole(ornate: bool) -> f32 {
    legs(seat(ornate))[2].y
}

fn elbow(shoulder: Vec3, grip: Vec3) -> Vec3 {
    let arm = grip - shoulder;
    let height = (LINK * LINK - 0.25 * arm.length_squared()).max(0.).sqrt();
    shoulder.lerp(grip, 0.5) + Vec3::Z.reject_from(arm).normalize_or_zero() * height
}

struct Limb {
    joint: [Vec3; 3],
    origin: [u8; 2],
    overlay: [u8; 2],
}
impl Limb {
    fn skin(&self, out: &mut Vec<Vertex>, layer: u32) {
        for i in 0..2 {
            let (a, b) = (self.joint[i], self.joint[i + 1]);
            let bend = Quat::from_rotation_arc(-Vec3::Y, (b - a).normalize());
            let start = out.len();
            skin_box(out, layer, [4., 6., 4.], self.origin, self.overlay, |p| {
                a.lerp(b, 0.5) + bend * p * UNIT
            });
            // Keep the original sleeve or trouser cuff on the lower segment.
            for (face, vertices) in out[start..].as_chunks_mut::<6>().0.iter_mut().enumerate() {
                let down = face % 6 == 5;
                if down || (i == 1 && face % 6 != 4) {
                    for v in vertices {
                        v.color[1] += 6.;
                    }
                }
            }
        }
    }
}

fn armor(out: &mut Vec<Vertex>, id: u16, a: Vec3, b: Vec3, finish: worn::Finish) {
    let start = out.len();
    let rotation = Quat::from_rotation_arc(-Vec3::Y, (b - a).normalize());
    worn::plate(
        out,
        id,
        [0.; 3],
        [2.42, 0.5 * a.distance(b) / UNIT, 2.45],
        finish,
    );
    for v in &mut out[start..] {
        v.pos = (a.lerp(b, 0.5) + rotation * Vec3::from(v.pos) * UNIT).to_array();
    }
}

pub(crate) fn append(
    out: &mut Vec<Vertex>,
    peer: &Peer,
    layer: u32,
    view: &Appearance,
    ornate: bool,
    moving: bool,
    tick: u64,
) {
    let base = if view.tack.saddle.is_some() {
        seat(ornate)
    } else {
        37.
    };
    let [hip, knee, sole] = legs(base);
    let waist = Vec3::new(0., hip.y, hip.z);
    let lean = Quat::from_rotation_x(if view.airborne {
        -0.27
    } else if moving {
        -0.12
    } else {
        0.
    });
    let yaw = Quat::from_rotation_y(-peer.yaw);
    let anchor = Vec3::from(peer.feet) - Vec3::Y * SEAT;
    // Author the pose at the origin. Keep the final transform in one
    // place even for riders far from spawn and for the outer skin layer.
    let local = Peer {
        feet: [0.; 3],
        yaw: 0.,
        sneak: false,
        name: String::new(),
        skin: None,
        gesture: peer.gesture,
        armor: peer.armor,
        held: peer.held,
        pitch: peer.pitch,
        weapon_pose: peer.weapon_pose,
        swing: peer.swing,
    };
    let start = out.len();
    append_explorer(out, &local, layer, 0., 0., true, moving.then_some(tick));
    for v in &mut out[start..] {
        v.pos = (waist + lean * (Vec3::from(v.pos) * 32. - Vec3::Y * (12. * UNIT))).to_array();
    }
    for side in [-1., 1.] {
        let reflect = |v: Vec3| v * Vec3::new(side, 1., 1.);
        let [hip, knee, sole, hand] = [hip, knee, sole, GRIP].map(reflect);
        let right = side > 0.;
        let (origin, overlay) = if right {
            ([0, 16], [0, 32])
        } else {
            ([16, 48], [0, 48])
        };
        let leg = Limb {
            joint: [hip, knee, sole],
            origin,
            overlay,
        };
        leg.skin(out, layer);
        let ankle = knee.lerp(sole, 0.68);
        armor(out, peer.armor[2], hip, knee, worn::Finish::Leg);
        armor(out, peer.armor[2], knee, ankle, worn::Finish::Leg);
        armor(out, peer.armor[3], ankle, sole, worn::Finish::Boot);
        if free_hand(peer, side) {
            let shoulder = waist + lean * Vec3::new(10.8 * side, 19.8, 0.);
            let elbow = elbow(shoulder, hand);
            let (origin, overlay) = if right {
                ([40, 16], [40, 32])
            } else {
                ([32, 48], [48, 48])
            };
            let arm = Limb {
                joint: [shoulder, elbow, hand],
                origin,
                overlay,
            };
            arm.skin(out, layer);
            armor(out, peer.armor[1], shoulder, elbow, worn::Finish::Sleeve);
        }
    }
    for v in &mut out[start..] {
        v.pos = (anchor + yaw * Vec3::from(v.pos) / 32.).to_array();
    }
}

#[test]
fn both_stirrups_and_reins_are_reachable_with_full_size_limbs() {
    for ornate in [false, true] {
        let [hip, knee, foot] = legs(seat(ornate));
        assert_eq!(foot.y, sole(ornate));
        for offset in [0., -0.12, -0.27] {
            let shoulder = Vec3::new(0., hip.y, hip.z)
                + Quat::from_rotation_x(offset) * Vec3::new(10.8, 19.8, 0.);
            let arm = elbow(shoulder, GRIP);
            for (a, b) in [(hip, knee), (knee, foot), (shoulder, arm), (arm, GRIP)] {
                assert!((a.distance(b) - LINK).abs() < 0.001);
            }
        }
    }
}
