//! Cast copper, with inset glass eyes, a rolled collar and a stepped plinth.
//! Each row holds four projections of each pose in block-space texels. Metal
//! under wax keeps its color. Flooding adds water in the terrain pass.
use super::{Rgba, RgbaImage, chain, is_original_face};
use rustcraft_voxel::CopperStatue;

pub(crate) const FIRST: u32 = 3081;
pub(crate) const TOP: u32 = 2784;
pub(crate) const HEIGHT: u32 = 64;
pub(crate) const SOURCE: u32 = 42 * 3;

pub(crate) fn index(tile: u32) -> Option<u32> {
    (FIRST..FIRST + HEIGHT)
        .contains(&tile)
        .then(|| tile - FIRST)
}

pub(crate) fn selector(s: CopperStatue, face: u32) -> u32 {
    FIRST + u32::from(s.finish % 4) * 16 + u32::from(s.pose) * 4 + face
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    chain::inks(usize::from((id - 4309) % 4))[3]
}

// Keep the three icon planes first. The back is only visible in 3D.
// All horizontal faces sample the same square, rotationally symmetric stamp.
pub(crate) fn face(s: CopperStatue, axis: usize, positive: bool) -> u32 {
    if axis == 1 {
        1
    } else if (axis == 2) != s.turn.is_multiple_of(2) {
        2
    } else if positive == matches!(s.turn, 1 | 2) {
        0
    } else {
        3
    }
}

// Elevation from the center seam outward. The same highlights catch
// the antenna, shoulders and toe caps after a quarter turn.
fn elevation(pose: u32, view: u32, u: u32, v: u32) -> usize {
    let x = u.abs_diff(7).min(u.abs_diff(8)) as usize;
    let y = v.saturating_sub(if pose == 1 { 2 } else { 0 });
    // A bright corner on the finial, a little catchlight on the cheek
    // and warm edges on the lifted hands. Keep the eye sockets clear.
    match (pose, view, u, y) {
        (_, 0, 6, 0) | (_, 0, 4, 4) => return 5,
        (_, 0, 5, 7) | (_, 0, 7, 6) | (_, 2, 6, 4) => return 4,
        (3, 0, 0 | 14, 7) | (2, 0, 3 | 11, 9) => return 4,
        (_, 0, 7, 10) => return 1,
        _ => {}
    }
    let row: &[u8; 8] = match (v, y, view) {
        (15, _, _) => b"22211222",
        (_, 0, _) => b"43333333",
        (_, 1, _) => b"22333333",
        (_, 2, _) => b"32333333",
        (_, 3, _) => b"12333333",
        (_, 4, _) => b"33443333",
        (_, 5, 0) => b"31233333",
        (_, 6, 0) => b"48822336",
        (_, 7, 0) => b"33632334",
        (_, 8, 0) => b"21121333",
        (_, 5, 2) => b"32433333",
        (_, 6, 2) => b"12363333",
        (_, 7, 2) => b"21333337",
        (_, 8, 2) => b"22232334",
        (_, 5..=7, _) => b"33662334",
        (_, 8, _) => b"21222333",
        (_, 9, 0) => b"32344343",
        (_, 10, 0) => b"44333323",
        (_, 11, 0) => b"11222333",
        (_, 9, 2) if pose == 2 => b"32624433",
        (_, 10, 2) if pose == 2 => b"32233333",
        (_, 9..=11, 2) => b"32323633",
        (_, 9..=11, _) => b"32333333",
        (_, 12, _) if pose == 1 => b"34432333",
        (_, 12, _) => b"23332222",
        (_, 13, _) => b"22333433",
        _ => b"23443333",
    };
    usize::from(row[x] - b'0')
}

fn horizontal(x: u32, z: u32) -> usize {
    let fold = |n: u32| n.min(15 - n) as usize;
    let (a, b) = (fold(x), fold(z));
    let stamp = [
        b"33343333",
        b"33333333",
        b"33333333",
        b"43342223",
        b"33323333",
        b"33323733",
        b"33323643",
        b"33333342",
    ];
    usize::from(stamp[a][b] - b'0')
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let look = is_original_face(pack, SOURCE / 3, 0);

    let ramps = [0, 1, 2, 3].map(chain::inks);
    RgbaImage::from_fn(256, HEIGHT, |x, y| {
        let (u, v) = (x % 16, y % 16);
        let view = x / 16 % 4;
        let mark = if view == 1 {
            horizontal(u, v)
        } else {
            elevation(x / 64, view, u, v)
        };
        let age = y as usize / 16;
        let mut rgb = if mark == 8 {
            [[43, 29, 35], [48, 36, 33], [32, 46, 38], [20, 51, 53]][age]
        } else {
            ramps[age][mark]
        };
        if !look {
            let grain = pack[(SOURCE % 16 * 16 + u, SOURCE / 16 * 16 + v)];
            for c in 0..3 {
                let delta = i32::from(grain[c]) - i32::from(rgb[c]);
                rgb[c] = (i32::from(rgb[c]) + delta * i32::from(grain[3]) / (7 * 255)) as u8;
            }
        }
        Rgba([rgb[0], rgb[1], rgb[2], 255])
    })
}
