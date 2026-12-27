//! Surface selections are independent from motion. Each selection names
//! an authored skin region and optionally reflects it around the vertical.
use super::rig::Vertex;
pub(super) use super::rig::uv::Face;

pub(super) const GLOW: u32 = super::rig::joints::GLOW.first as u32;

pub(super) fn coat(vertices: &mut [Vertex], face: Face, index: usize) {
    apply(vertices, face, index, false);
}

pub(super) fn coat_flipped(vertices: &mut [Vertex], face: Face, index: usize) {
    apply(vertices, face, index, true);
}

pub(super) use coat as hide;
pub(super) use coat as cloth;

fn apply(vertices: &mut [Vertex], face: Face, id: usize, flipped: bool) {
    let start = vertices.len() - 36 + face as usize * 6;
    for v in &mut vertices[start..start + 6] {
        v.marking = id as u16;
        v.mirror = flipped;
    }
}
