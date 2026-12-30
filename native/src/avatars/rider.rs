//! The support points use the same 32-unit grid as the saddle. Skin and
//! armor boxes remain at full scale, including both halves of each limb.
use super::{Peer, Vertex, append_explorer, skin_box, worn};
use glam::{Quat, Vec3};
use rustcraft_survival::life::{
    Creature,
    horses::{self, Appearance},
};

const UNIT: f32 = 1.8;
const LINK: f32 = 6. * UNIT;
const SHOULDER: Vec3 = Vec3::new(10.8, 19.8, 0.);
const GRIP: Vec3 = Vec3::new(7.35, 48., -5.);
const HIP: Vec3 = Vec3::new(6.25, 0., 1.);

pub(super) fn free_hand(peer: &Peer, side: f32) -> bool {
    peer.weapon_pose.is_none()
        && if side < 0. {
            peer.offhand.is_none()
        } else {
            peer.held.is_none() && peer.swing == 0
        }
}

fn seat() -> f32 {
    40.5
}

// Reins for tall animals must rise with the seat. The rider's shoulders
// are about 23 units above the pad and their arms reach just under 22.
fn grip(base: f32) -> Vec3 {
    GRIP + Vec3::Y * (base - seat()).max(0.)
}

fn legs(base: f32) -> [Vec3; 3] {
    let hip = HIP + Vec3::Y * (base + 2. * UNIT);
    let drop = |dx: f32, dz: f32| (LINK * LINK - dx * dx - dz * dz).sqrt();
    let knee = Vec3::new(15.5, hip.y - drop(15.5 - hip.x, 3.3), -2.3);
    let sole = Vec3::new(knee.x, knee.y - drop(0., 0.55), -1.75);
    [hip, knee, sole]
}

pub(super) fn sole() -> f32 {
    legs(seat())[2].y
}

fn elbow(shoulder: Vec3, grip: Vec3) -> Vec3 {
    let arm = grip - shoulder;
    let height = (LINK * LINK - 0.25 * arm.length_squared()).max(0.).sqrt();
    shoulder.lerp(grip, 0.5) + Vec3::Z.reject_from(arm).normalize_or_zero() * height
}

fn limb_rotation(a: Vec3, b: Vec3) -> Quat {
    Quat::from_rotation_arc(-Vec3::Y, (b - a).normalize())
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
            let bend = limb_rotation(a, b);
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
    let rotation = limb_rotation(a, b);
    // The outer skin is 0.23 texels proud of each joint. Wrap both
    // caps so a bent elbow or knee never exposes coplanar skin. Flare
    // the boot slightly where it overlaps the straight shin.
    let half_len = 0.5 * a.distance(b) / UNIT + 0.30;
    let radius = if matches!(finish, worn::Finish::Boot) {
        2.54
    } else {
        2.42
    };
    worn::plate(out, id, [0.; 3], [radius, half_len, radius + 0.03], finish);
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
            let shoulder = waist + lean * reflect(SHOULDER);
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
    pub head: super::GazeParts,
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
        session: 0,
        epoch: 0,
        feet: [0.; 3],
        yaw: peer.yaw + turn,
        pitch: peer.pitch,
        sneak: false,
        name: String::new(),
        skin: None,
        gesture: peer.gesture,
        armor: peer.armor,
        held: peer.held,
        offhand: peer.offhand,
        weapon_pose: peer.weapon_pose,
        swing: peer.swing,
    };
    let start = out.len();
    let (head, _) = append_explorer(out, &local, layer, 0., 0., Some(lean), None);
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
    (view, mount): (&Appearance, Option<Creature>),

    moving: bool,
    tick: u64,
) {
    let kind = mount.unwrap_or(Creature::Horse);
    let base = if kind == Creature::HappyGhast {
        horses::seat(kind) * 32.
    } else if kind.camel() {
        kind.species().adult[1] * if view.tack.saddle.is_some() { 25. } else { 23. }
    } else if kind == Creature::Strider {
        kind.species().adult[1] * 35.
    } else if kind.nautilus() {
        if view.tack.saddle.is_some() {
            horses::seat(kind) * 32.
        } else {
            kind.species().adult[1] * 32.
        }
    } else if view.tack.saddle.is_some() {
        seat()
    } else {
        37.
    };
    let joints = if kind == Creature::HappyGhast {
        // Sit with bent knees on the broad deck, clear of the crown straps.
        bent_knees(base + 8.)
    } else {
        (legs(base), grip(base))
    };
    let lean = Quat::from_rotation_x(if view.airborne {
        -0.27
    } else if moving {
        -0.12
    } else {
        0.
    });
    let anchor = Vec3::from(peer.feet) - Vec3::Y * horses::seat(kind);
    seated_pose(
        out,
        peer,
        layer,
        anchor,
        lean,
        joints,
        moving.then_some(tick),
    );
}

fn bent_knees(height: f32) -> ([Vec3; 3], Vec3) {
    let hip = Vec3::new(4., height, 0.);
    let foot = hip - Vec3::Z * 20.;
    let knee = hip.lerp(foot, 0.5) + Vec3::Y * (LINK * LINK - 100.).sqrt();
    ([hip, knee, foot], Vec3::new(9., hip.y + 7., -10.))
}

pub(super) fn sit(out: &mut Vec<Vertex>, peer: &Peer, layer: u32) {
    seated_pose(
        out,
        peer,
        layer,
        Vec3::from(peer.feet),
        Quat::IDENTITY,
        bent_knees(4.),
        None,
    );
}

fn seated_pose(
    out: &mut Vec<Vertex>,
    peer: &Peer,
    layer: u32,
    anchor: Vec3,
    lean: Quat,
    ([hip, knee, sole], hand): ([Vec3; 3], Vec3),
    walk: Option<u64>,
) {
    let waist = Vec3::new(0., hip.y, hip.z);
    let yaw = Quat::from_rotation_y(-peer.yaw);
    // Author the pose at the origin. Keep the final transform in one
    // place even for riders far from spawn and for the outer skin layer.
    let local = Peer {
        session: 0,
        epoch: 0,
        feet: [0.; 3],
        yaw: 0.,
        sneak: false,
        name: String::new(),
        skin: None,
        gesture: peer.gesture,
        armor: peer.armor,
        held: peer.held,
        pitch: peer.pitch,
        offhand: peer.offhand,
        weapon_pose: peer.weapon_pose,
        swing: peer.swing,
    };
    let start = out.len();
    // This saddle tilts the entire rider, including the head.
    append_explorer(out, &local, layer, 0., 0., Some(Quat::IDENTITY), walk);
    for v in &mut out[start..] {
        v.pos = (waist + lean * (Vec3::from(v.pos) * 32. - Vec3::Y * (12. * UNIT))).to_array();
    }
    limbs(out, peer, layer, waist, lean, [hip, knee, sole], [hand; 2]);
    for v in &mut out[start..] {
        v.pos = (anchor + yaw * Vec3::from(v.pos) / 32.).to_array();
    }
}

#[test]
fn seated_armor_wraps_both_ends_of_each_skin_segment() {
    let a = Vec3::new(7., 19., 1.);
    let b = a + Vec3::new(0.2, -0.75, -0.45).normalize() * LINK;
    for (piece, panel) in [
        (307, worn::Finish::Sleeve),
        (308, worn::Finish::Leg),
        (309, worn::Finish::Boot),
    ] {
        let mut mesh = Vec::new();
        armor(&mut mesh, piece, a, b, panel);
        let axis = (b - a).normalize();
        for v in mesh {
            let end = (Vec3::from(v.pos) - a.lerp(b, 0.5)).dot(axis).abs();
            assert!(end > 0.5 * LINK + 0.23 * UNIT);
        }
    }
}

#[test]
fn a_cushion_keeps_the_boots_on_the_ground_and_the_face_at_the_viewers_eye() {
    use rustcraft_survival::furnishings::Cushion;
    let feet = Vec3::new(1197.5, -24.8125, 314.5);
    let mut peer = Peer {
        session: 1,
        epoch: 1,
        gesture: Default::default(),
        name: String::new(),
        skin: None,
        feet: feet.to_array(),
        swing: 0,
        sneak: false,
        pitch: 0.,
        yaw: 0.,
        held: None,
        offhand: None,
        weapon_pose: None,
        armor: [0; 4],
    };
    peer.gesture.sitting = true;
    for yaw in [0., 0.7, 1.9, 3.6] {
        peer.yaw = yaw;
        for armor in [[0; 4], [306, 307, 308, 309]] {
            peer.armor = armor;
            let mut vertices = Vec::new();
            super::append_peer(&mut vertices, &peer, 1, 1.);
            assert!(!vertices.is_empty());
            let mut toe = 0_f32;
            let mut crown = 0_f32;
            for v in vertices {
                let p = Quat::from_rotation_y(yaw) * (Vec3::from(v.pos) - feet);
                assert!(p.is_finite() && p.y > -0.10);
                if p.y < 0.35 {
                    toe = toe.max(-p.z);
                }
                crown = crown.max(p.y);
            }
            assert!(toe > 0.55);
            assert!((Cushion::EYE_HEIGHT + 0.10..Cushion::EYE_HEIGHT + 0.32).contains(&crown));
        }
    }
}

#[test]
fn both_stirrups_and_reins_are_reachable_with_full_size_limbs() {
    {
        let [hip, knee, foot] = legs(seat());
        assert_eq!(foot.y, sole());
        for offset in [0., -0.12, -0.27] {
            let shoulder = Vec3::new(0., hip.y, hip.z) + Quat::from_rotation_x(offset) * SHOULDER;
            let arm = elbow(shoulder, GRIP);
            for (a, b) in [(hip, knee), (knee, foot), (shoulder, arm), (arm, GRIP)] {
                assert!((a.distance(b) - LINK).abs() < 0.001);
            }
        }
    }
}

#[test]
fn harness_seats_keep_boots_above_the_deck() {
    let mount = Creature::HappyGhast;
    let view = Appearance {
        id: 7,
        rider: Some(0),
        tack: Default::default(),
        cargo_slots: 0,
        tame: true,
        max_health: 20,
        charge: 0,
        grazing: false,
        airborne: false,
        jockey: None,
    };
    let peer = Peer {
        session: 0,
        epoch: 0,
        gesture: Default::default(),
        name: String::new(),
        skin: None,
        feet: [0., 64., -1.7],
        swing: 0,
        sneak: false,
        pitch: 0.15,
        yaw: 1.2,
        held: None,
        offhand: None,
        weapon_pose: None,
        armor: [306, 307, 308, 309],
    };
    {
        for moving in [false, true] {
            let mut mesh = Vec::new();
            append(&mut mesh, &peer, 0, (&view, Some(mount)), moving, 0);
            let min = mesh
                .iter()
                .map(|v| v.pos[1] - peer.feet[1])
                .fold(f32::INFINITY, f32::min);
            assert!((0.09..0.16).contains(&min), "lowest point {min}");
        }
    }
}

#[test]
fn tall_mount_reins_leave_both_elbows_in_reach() {
    for (kind, units) in [
        (Creature::Camel, 23.),
        (Creature::CamelHusk, 25.),
        (Creature::Strider, 35.),
    ] {
        let base = kind.species().adult[1] * units;
        let hip = legs(base)[0];
        for offset in [0., -0.12, -0.27] {
            let shoulder = Vec3::new(0., hip.y, hip.z) + Quat::from_rotation_x(offset) * SHOULDER;
            let hand = grip(base);
            let joint = elbow(shoulder, hand);
            assert!((joint.distance(shoulder) - LINK).abs() < 0.001);
            assert!((joint.distance(hand) - LINK).abs() < 0.001);
        }
    }
}

#[test]
fn craft_rig_keeps_the_boots_over_the_floor_with_full_length_legs() {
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
            assert!((hip.distance(knee) - LINK).abs() < 0.001);
            assert!((knee.distance(foot) - LINK).abs() < 0.001);
        }
    }
}

#[test]
fn oar_strokes_keep_the_cuff_clear_of_the_sleeve_and_its_armor() {
    for stroke in 0..16 {
        let angle = stroke as f32 * std::f32::consts::TAU / 16.;
        for side in [-1., 1.] {
            let mirror = Vec3::new(side, 1., 1.);
            let shoulder = SHOULDER * mirror;
            let hand = crate::machine_art::oar_grip(angle) * 32. * mirror;
            let bend = elbow(shoulder, hand);
            assert!((shoulder.distance(bend) - LINK).abs() < 0.001);
            assert!((bend.distance(hand) - LINK).abs() < 0.001);

            let arm = Limb {
                joint: [shoulder, bend, hand],
                origin: [40, 16],
                overlay: [40, 32],
            };
            let mut cloth = Vec::new();
            arm.skin(&mut cloth, 0);
            let (sleeve, cuff) = cloth.split_at(cloth.len() / 2);
            let mut plate = Vec::new();
            armor(&mut plate, 307, shoulder, bend, worn::Finish::Sleeve);

            // Project the painted sides onto the upper arm's lateral axis.
            // Flush cloth panels flicker. Neither may breach the iron plate.
            let across = limb_rotation(shoulder, bend) * Vec3::X;
            let reach = |faces: &[Vertex]| {
                faces
                    .iter()
                    .map(|v| (Vec3::from(v.pos) - bend).dot(across).abs() / UNIT)
                    .fold(0., f32::max)
            };
            let (a, b, outer) = (reach(sleeve), reach(cuff), reach(&plate));
            assert!((a - b).abs() > 0.02, "flush sleeves at stroke {stroke}");
            assert!(a.max(b) < outer, "exposed sleeve at stroke {stroke}");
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
            session: 0,
            epoch: 0,
            gesture: Default::default(),
            name: String::new(),
            skin: None,
            feet: view.seat(seat).unwrap(),
            swing: 3,
            sneak: false,
            pitch: 0.22,
            yaw: gaze,
            held: Some(rustcraft_survival::Stack::one(264)),
            offhand: None,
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
fn camel_rider_keeps_one_rein_while_lowering_a_left_spear() {
    use rustcraft_survival::life::{Offhand, combat::spear::DISENGAGED};
    let view = Appearance {
        id: 1,
        tame: true,
        tack: Default::default(),
        max_health: 32,
        cargo_slots: 0,
        charge: 0,
        grazing: false,
        airborne: false,
        rider: Some(0),
        jockey: None,
    };
    let mut peer = Peer {
        session: 0,
        epoch: 0,
        gesture: Default::default(),
        name: String::new(),
        skin: None,
        feet: [2., 4., 1.],
        swing: 0,
        sneak: false,
        pitch: 0.15,
        yaw: 1.2,
        held: None,
        offhand: None,
        weapon_pose: None,
        armor: [306, 307, 308, 309],
    };
    let mut pose = |charge| {
        peer.offhand = Some(Offhand {
            stack: rustcraft_survival::Stack::one(536),
            active: true,
            pose: Some(charge),
        });
        assert!(!free_hand(&peer, -1.));
        assert!(free_hand(&peer, 1.));
        let mut out = vec![];
        append(&mut out, &peer, 0, (&view, Some(Creature::Camel)), true, 12);
        assert!(out.iter().all(|v| Vec3::from(v.pos).is_finite()));
        out.into_iter().map(|v| v.pos).collect::<Vec<_>>()
    };
    let ready = pose(21);
    let lowered = pose(DISENGAGED);
    assert_eq!(ready.len(), lowered.len());
    assert_ne!(ready, lowered);
    assert_eq!(ready.last(), lowered.last());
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
        session: 0,
        epoch: 0,
        gesture: Default::default(),
        name: String::new(),
        skin: None,
        feet: view.seat(0).unwrap(),
        swing: 0,
        sneak: false,
        pitch: 0.15,
        yaw: 1.2,
        held: None,
        offhand: None,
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
