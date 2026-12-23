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

fn limbs(
    out: &mut Vec<Vertex>,
    peer: &Peer,
    layer: u32,
    waist: Vec3,
    lean: Quat,
    legs: [Vec3; 3],
    grips: [Vec3; 2],
) -> [std::ops::Range<usize>; 2] {
    let mut arms = [0..0, 0..0];
    let [hip, knee, sole] = legs;
    for (side, grip) in [-1., 1.].into_iter().zip(grips) {
        let reflect = |v: Vec3| v * Vec3::new(side, 1., 1.);
        let [hip, knee, sole, hand] = [hip, knee, sole, grip].map(reflect);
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
            let start = out.len();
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
            arms[usize::from(right)] = start..out.len();
        }
    }
    arms
}

// Rider coordinates: +X right, -Z forward. Keep both limb sections at
// six skin pixels and solve the knee above the foot instead of shortening
// a standing player or burying the boots in the keel.
fn folded(kind: rustcraft_voxel::vehicles::VehicleKind, index: usize) -> [Vec3; 3] {
    use rustcraft_voxel::vehicles::VehicleKind as Kind;
    let floor = match kind {
        Kind::Cart => 0.20,
        Kind::WoodBoat(641) | Kind::ChestBoat(631) => 0.16,
        _ => 0.14,
    };
    let hip = Vec3::new(2. * UNIT, 0., 0.);
    let foot = Vec3::new(0.151, floor + 0.043 - kind.seat_hip(index), -0.185) * 32.;
    let axis = foot - hip;
    let lift = (LINK * LINK - 0.25 * axis.length_squared()).sqrt();
    let knee = hip.lerp(foot, 0.5) + Vec3::new(0., -axis.z, axis.y).normalize() * lift;
    [hip, knee, foot]
}

#[derive(Default)]
pub(crate) struct Seated {
    pub head: [std::ops::Range<usize>; 2],
    pub upper: [std::ops::Range<usize>; 3],
}

pub(crate) fn craft(
    out: &mut Vec<Vertex>,
    peer: &Peer,
    layer: u32,
    view: rustcraft_voxel::vehicles::VehicleView,
    index: usize,
    stroke: [f32; 2],
    rail: crate::machine_art::TrackPose,
) -> Seated {
    let Some(feet) = view.seat(index) else {
        return Default::default();
    };
    let mut anchor = Vec3::from(feet);
    let height = view.kind.seat_hip(index);
    anchor.y = view.at[1];
    anchor += rail.seat(view.yaw, height);
    // Pitch the footwell and lean over the lap to keep the neck centered
    // above the simulation seat. The face remains free to turn and nod.
    let deck = Quat::from_rotation_x(rail.pitch);
    let neck = Vec3::Y * (12. * UNIT);
    let lean = Quat::from_rotation_x(-(height * rail.pitch.sin() * 32. / neck.y).asin());
    let turn = view.yaw + std::f32::consts::PI;
    // The head follows the aim. The torso, active hand, armor and carried
    // item stay attached to the rider when the boat turns under that aim.
    let local = Peer {
        feet: [0.; 3],
        yaw: peer.yaw + turn,
        pitch: peer.pitch,
        sneak: false,
        name: String::new(),
        skin: None,
        gesture: peer.gesture,
        armor: peer.armor,
        held: peer.held,
        weapon_pose: peer.weapon_pose,
        swing: peer.swing,
    };
    let start = out.len();
    let head = append_explorer(out, &local, layer, 0., 0., true, None);
    let grip = if index == 0 && view.kind.boat() {
        stroke.map(crate::machine_art::oar_grip)
    } else {
        [Vec3::new(0.29, 0.225, -0.235); 2]
    };
    let torso = start..out.len();
    let [left, right] = limbs(
        out,
        peer,
        layer,
        Vec3::ZERO,
        Quat::IDENTITY,
        folded(view.kind, index),
        grip.map(|hand| hand * 32.),
    );
    let rotation = Quat::from_rotation_y(turn);
    let upper = [torso, left, right];
    for (i, v) in out.iter_mut().enumerate().skip(start) {
        let mut p = Vec3::from(v.pos);
        if upper[0].contains(&i) {
            p = p * 32. - neck;
        }
        if rail.pitch != 0. {
            p = if head.iter().any(|r| r.contains(&i)) {
                p + (lean * neck - neck)
            } else if upper.iter().any(|r| r.contains(&i)) {
                lean * p
            } else {
                deck * p
            };
        }
        v.pos = (anchor + rotation * p / 32.).to_array();
    }
    Seated { head, upper }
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
    limbs(out, peer, layer, waist, lean, [hip, knee, sole], [GRIP; 2]);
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

#[test]
fn craft_rig_keeps_full_limb_lengths_and_both_grips_in_reach() {
    use rustcraft_voxel::vehicles::VehicleKind as Kind;
    for kind in [
        Kind::Boat,
        Kind::WoodBoat(641),
        Kind::ChestBoat(621),
        Kind::ChestBoat(631),
        Kind::Cart,
    ] {
        for seat in 0..kind.seat_count() {
            let [hip, knee, foot] = folded(kind, seat);
            assert!(foot.y < hip.y && foot.z < hip.z && knee.z < foot.z);
            let floor = match kind {
                Kind::Cart => 0.20,
                Kind::WoodBoat(641) | Kind::ChestBoat(631) => 0.16,
                _ => 0.14,
            };
            assert!((kind.seat_hip(seat) + foot.y / 32. - floor - 0.043).abs() < 0.001);
            for stroke in 0..16 {
                let shoulder = Vec3::new(10.8, 19.8, 0.);
                let hand =
                    crate::machine_art::oar_grip(stroke as f32 * std::f32::consts::TAU / 16.) * 32.;
                let bend = elbow(shoulder, hand);
                for (a, b) in [(hip, knee), (knee, foot), (shoulder, bend), (bend, hand)] {
                    assert!((a.distance(b) - LINK).abs() < 0.001);
                }
            }
        }
    }
}

#[test]
fn hull_yaw_carries_armor_and_held_item_without_dragging_the_gaze() {
    use rustcraft_voxel::vehicles::{VehicleKind, VehicleView};
    let pose = |yaw: f32, gaze: f32, seat: usize| {
        let view = VehicleView {
            at: [0.; 3],
            id: 1,
            kind: VehicleKind::Boat,
            yaw,
        };
        let peer = Peer {
            gesture: Default::default(),
            name: String::new(),
            skin: None,
            feet: view.seat(seat).unwrap(),
            swing: 3,
            sneak: false,
            pitch: 0.22,
            yaw: gaze,
            held: Some(rustcraft_survival::Stack::one(264)),
            weapon_pose: None,
            armor: [306, 307, 308, 309],
        };
        let mut mesh = vec![];
        craft(
            &mut mesh,
            &peer,
            0,
            view,
            seat,
            [1.5, 0.],
            Default::default(),
        );
        mesh.into_iter()
            .map(|v| Vec3::from(v.pos))
            .collect::<Vec<_>>()
    };
    for seat in 0..2 {
        let angle = 1.3;
        let rotation = Quat::from_rotation_y(angle);
        let start = pose(0., 0., seat);
        let end = pose(angle, -angle, seat);
        assert!(start.len() > 1000);
        assert_eq!(start.len(), end.len());
        for (&a, b) in start.iter().zip(end) {
            assert!((rotation * a).abs_diff_eq(b, 1e-5));
        }
        let look = pose(0., 0.85, seat);
        assert_ne!(start[0], look[0]);
        assert_eq!(start.last(), look.last());
    }
}

#[test]
fn cart_grade_keeps_the_neck_over_the_seat_and_both_boots_above_the_floor() {
    use rustcraft_voxel::vehicles::{VehicleKind, VehicleView};
    let view = VehicleView {
        id: 1,
        kind: VehicleKind::Cart,
        yaw: 0.7,
        at: [2., 4., 1.],
    };
    let peer = Peer {
        gesture: Default::default(),
        name: String::new(),
        skin: None,
        feet: view.seat(0).unwrap(),
        swing: 0,
        sneak: false,
        pitch: 0.15,
        yaw: 1.2,
        held: None,
        weapon_pose: None,
        armor: [306, 307, 308, 309],
    };
    let mut flat = Vec::new();
    craft(&mut flat, &peer, 0, view, 0, [0.; 2], Default::default());
    let turn = Quat::from_rotation_y(view.yaw);
    use std::f32::consts::FRAC_PI_4;
    for pitch in [-FRAC_PI_4, FRAC_PI_4] {
        let pose = crate::machine_art::TrackPose { pitch, lift: 0. };
        let mut mesh = Vec::new();
        let ranges = craft(&mut mesh, &peer, 0, view, 0, [0.; 2], pose);
        let waist = pose.seat(view.yaw, view.kind.seat_hip(0));
        let deck = Quat::from_rotation_x(pitch);
        // Walk the shader's slope correction back to level track. Every
        // vertex, including the cuffs and helmet, must meet the prior pose.
        let center = Vec3::from(view.at);
        let lean = -(0.34 * pitch.sin() / 0.675).asin();
        for (i, (v, initial)) in mesh.iter().zip(&flat).enumerate() {
            let p = Vec3::from(v.pos) - center;
            let prior = if ranges.head.iter().any(|r| r.contains(&i)) {
                p + Vec3::Y * (0.34 - waist.y + 0.675 * (1. - lean.cos()))
            } else if ranges.upper.iter().any(|r| r.contains(&i)) {
                Vec3::Y * 0.34 + turn * Quat::from_rotation_x(lean) * turn.conjugate() * (p - waist)
            } else {
                turn * deck * turn.conjugate() * p
            };
            assert!((center + prior).abs_diff_eq(initial.pos.into(), 1e-5));
        }
        for sign in [-1., 1.] {
            let boot = folded(view.kind, 0)[2] * Vec3::new(sign, 1., 1.) / 32.;
            let p = waist + turn * Quat::from_rotation_y(std::f32::consts::PI) * deck * boot;
            let floor = deck * turn.conjugate() * p;
            assert!((floor.y - 0.243).abs() < 1e-5);
        }
    }
}
