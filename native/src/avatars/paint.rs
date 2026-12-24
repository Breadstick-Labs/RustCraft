//! Face art for shared mob meshes. An extra texture lookup on a painted
//! face costs no additional geometry. The base coat, joint, lighting, hurt
//! flash and wool tint still belong to the creature, independent of the atlas.
use super::{Vertex, animals, folk, wild};
use image::{Rgba, RgbaImage};

// The low byte belongs to motion. 0/1 are the two diagonals of a walking
// animal. Unpainted static cuboids keep their usual all-ones sentinel.
pub(super) const GLOW: u32 = 254;

/// Order of faces in avatars::cuboid. A drawing reads left to right, top to
/// bottom, facing that surface from outside. On the top, -Z is the far edge.
#[derive(Clone, Copy)]
pub(super) enum Face {
    NegX,
    PosX,
    Bottom,
    Top,
    Front,
    Back,
}

/// A dot retains the base coat. Uppercase letters select absolute RGB
/// swatches, lowercase letters tint the coat (including dyed wool).
pub(super) struct Patch {
    rows: &'static [&'static str],
    palette: &'static [u32],
}

impl Patch {
    pub(super) const fn new(rows: &'static [&'static str], palette: &'static [u32]) -> Self {
        Self { rows, palette }
    }

    fn write(&self, image: &mut RgbaImage, id: usize) {
        let [x, y] = origin(id);
        assert!((1..=16).contains(&self.rows.len()), "patch {id}: height");
        assert!((1..=16).contains(&self.rows[0].len()), "patch {id}: width");
        for (j, row) in self.rows.iter().enumerate() {
            assert_eq!(row.len(), self.rows[0].len(), "patch {id} row {j}");
            for (i, letter) in row.bytes().enumerate() {
                if letter == b'.' {
                    continue;
                }
                let slot = usize::from(letter.to_ascii_uppercase() - b'A');
                let [_, r, g, b] = self.palette[slot].to_be_bytes();
                let alpha = if letter.is_ascii_uppercase() {
                    255
                } else {
                    128
                };
                image.put_pixel(x + i as u32, y + j as u32, Rgba([r, g, b, alpha]));
            }
        }
    }
}

// The 12-bit coordinates address 256 × 256 pixels. Mesh and sheet
// share these offsets so unused tiles are available to any collection.
const WILD: usize = animals::COATS.len();
const FOLK: usize = WILD + wild::HIDES.len();
const CAPACITY: usize = 256;
const _: () = assert!(FOLK + folk::CLOTH.len() <= CAPACITY);
const fn origin(id: usize) -> [u32; 2] {
    [id as u32 % 16 * 16, id as u32 / 16 * 16]
}

pub(crate) fn sheet() -> RgbaImage {
    let mut sheet = RgbaImage::new(256, 256);
    for (start, patches) in [
        (0, animals::COATS),
        (WILD, wild::HIDES),
        (FOLK, folk::CLOTH),
    ] {
        for (i, patch) in patches.iter().enumerate() {
            patch.write(&mut sheet, start + i);
        }
    }
    sheet
}

pub(super) fn coat(vertices: &mut [Vertex], face: Face, index: usize) {
    apply(vertices, face, index, &animals::COATS[index], false);
}

pub(super) fn coat_flipped(vertices: &mut [Vertex], face: Face, index: usize) {
    apply(vertices, face, index, &animals::COATS[index], true);
}

pub(super) fn hide(vertices: &mut [Vertex], face: Face, index: usize) {
    apply(vertices, face, WILD + index, &wild::HIDES[index], false);
}

pub(super) fn cloth(vertices: &mut [Vertex], face: Face, index: usize) {
    apply(vertices, face, FOLK + index, &folk::CLOTH[index], false);
}

fn apply(vertices: &mut [Vertex], face: Face, id: usize, patch: &Patch, flipped: bool) {
    let [x, y] = origin(id);
    let start = vertices.len() - 36 + face as usize * 6;
    let w = patch.rows[0].len() as u32;
    let h = patch.rows.len() as u32;
    // Two 12-bit fixed-point coordinates with 1/16 texel insets. No
    // neighbouring patch can bleed into the last row or column at a seam.
    for (v, (a, b)) in
        vertices[start..start + 6]
            .iter_mut()
            .zip([(0, 0), (1, 0), (1, 1), (0, 0), (1, 1), (0, 1)])
    {
        let (right, down) = match face {
            Face::NegX => (b, a),
            Face::PosX => (1 - b, 1 - a),
            Face::Bottom => (b, a),
            Face::Top => (b, a),
            Face::Front | Face::Back => (a, 1 - b),
        };
        let right = if flipped { 1 - right } else { right };
        let u = x * 16 + 1 + right * (w * 16 - 2);
        let t = y * 16 + 1 + down * (h * 16 - 2);
        v.tile = (v.tile & 255) | (u << 8) | (t << 20);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn painted_faces_cover_their_own_texels_and_preserve_joints() {
        let mut mesh = vec![];
        super::super::cuboid(&mut mesh, [0.; 3], 0., [0.; 3], [0.5; 3], [1.; 3]);
        let mut pixels = sheet();
        let pattern = Patch::new(&["Ab.", ".bA"], &[0x123456, 0xabbcde]);
        let id = CAPACITY - 1;
        pattern.write(&mut pixels, id);
        for (i, face) in [
            Face::NegX,
            Face::PosX,
            Face::Bottom,
            Face::Top,
            Face::Front,
            Face::Back,
        ]
        .into_iter()
        .enumerate()
        {
            let joint = [0, 1, GLOW, u32::MAX, 1, 0][i];
            for v in &mut mesh[6 * i..6 * i + 6] {
                v.tile = joint;
            }
            apply(&mut mesh, face, id, &pattern, false);
            for v in &mesh[6 * i..6 * i + 6] {
                let [x, y, z] = v.pos;
                let (right, down) = match face {
                    Face::NegX => (z, -y),
                    Face::PosX => (-z, -y),
                    Face::Bottom => (x, -z),
                    Face::Top => (x, z),
                    Face::Front => (-x, -y),
                    Face::Back => (x, -y),
                };
                let uv = ((v.tile >> 12) & 255, v.tile >> 24);
                assert_eq!(
                    uv,
                    (240 + 2 * u32::from(right > 0.), 240 + u32::from(down > 0.))
                );
                assert_eq!(v.tile & 255, joint & 255);
            }
        }
        assert_eq!(pixels[(240, 240)].0, [0x12, 0x34, 0x56, 255]);
        assert_eq!(pixels[(241, 240)].0, [0xab, 0xbc, 0xde, 128]);
    }
}
