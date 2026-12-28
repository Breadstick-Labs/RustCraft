//! Arms and legs shared by riders and swimmers. Positions use 32 units
//! per block, with two rigid six-texel sections per limb.
use super::{Peer, Vertex, skin_box, worn};
use glam::{Quat, Vec3};

pub(super) const UNIT: f32 = 1.8;
pub(super) const LINK: f32 = 6. * UNIT;

pub(super) fn free_hand(peer: &Peer, side: f32) -> bool {
    peer.weapon_pose.is_none()
        && if side < 0. {
            peer.offhand_spear.is_none()
        } else {
            peer.held.is_none() && peer.swing == 0
        }
}

pub(super) fn rotation(a: Vec3, b: Vec3) -> Quat {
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
            let bend = rotation(a, b);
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
    let rotation = rotation(a, b);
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

pub(super) fn leg(out: &mut Vec<Vertex>, peer: &Peer, layer: u32, side: f32, joint: [Vec3; 3]) {
    let (origin, overlay) = if side > 0. {
        ([0, 16], [0, 32])
    } else {
        ([16, 48], [0, 48])
    };
    Limb {
        joint,
        origin,
        overlay,
    }
    .skin(out, layer);
    let [hip, knee, sole] = joint;
    let ankle = knee.lerp(sole, 0.68);
    armor(out, peer.armor[2], hip, knee, worn::Finish::Leg);
    armor(out, peer.armor[2], knee, ankle, worn::Finish::Leg);
    armor(out, peer.armor[3], ankle, sole, worn::Finish::Boot);
}

pub(super) fn arm(out: &mut Vec<Vertex>, peer: &Peer, layer: u32, side: f32, joint: [Vec3; 3]) {
    let (origin, overlay) = if side > 0. {
        ([40, 16], [40, 32])
    } else {
        ([32, 48], [48, 48])
    };
    Limb {
        joint,
        origin,
        overlay,
    }
    .skin(out, layer);
    armor(out, peer.armor[1], joint[0], joint[1], worn::Finish::Sleeve);
}
