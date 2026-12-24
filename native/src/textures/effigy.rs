//! Cast copper, with inset glass eyes, a rolled collar and a stepped plinth.
//! Each row holds four projections of each pose in block-space texels. Metal
//! under wax keeps its color. Flooding adds water in the terrain pass.
use super::{Look, Rgba, RgbaImage, builtin, chain};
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
    chain::inks(usize::from((id - 4309) % 4), false)[3]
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

// Half elevation, from the center seam outward. The face and jacket sit two
// texels lower when seated. 6 and 7 are islands of patina on the casting.
fn elevation(pose: u32, view: u32, u: u32, v: u32, story: bool) -> usize {
    let x = u.abs_diff(7).min(u.abs_diff(8)) as usize;
    let side = view == 2;
    let seated = pose == 1;
    let y = v.saturating_sub(if seated { 2 } else { 0 });
    let row: &[u8; 8] = match (v, y) {
        (15, _) => b"11102110",
        (14, _) => b"33347531",
        (_, 0) => b"53222222",
        (_, 1) => b"12222222",
        (_, 2) if story => b"55543333",
        (_, 2) => b"44533333",
        (_, 3) if view == 0 => b"30033333",
        (_, 4) if view == 0 => b"48843333",
        (_, 5) if view == 0 => b"33673333",
        (_, 6) if view == 0 => b"21103333",
        (_, 3) if side => b"13433333",
        (_, 4) if side => b"05234333",
        (_, 5) if side => b"12632333",
        (_, 6) if side => b"21112333",
        (_, 3) => b"22313333",
        (_, 4) => b"36723333",
        (_, 5) => b"24123333",
        (_, 6) => b"10013333",
        (_, 7) if side && pose == 2 => b"44335333",
        (_, 8) if side && pose == 2 => b"21701333",
        (_, 7) if side => b"54133333",
        (_, 8) if side => b"21333333",
        (_, 7) if pose == 3 => b"33455434",
        (_, 8) if pose == 3 => b"52110261",
        (_, 7) => b"33454333",
        (_, 8) => b"52112333",
        (_, 9) if side => b"23333333",
        (_, 10) if side => b"71333333",
        (_, 9) => b"31367333",
        (_, 10) => b"10101333",
        (_, 11) if side && seated => b"12454333",
        (_, 11) if side => b"32333333",
        (_, 11) if pose == 3 => b"23475333",
        (_, 11) => b"21343333",
        (_, 12) if side => b"36414333",
        (_, 12) if pose == 3 => b"24621333",
        (_, 12) => b"24333333",
        _ if side => b"12012333",
        _ => b"21011333",
    };
    usize::from(row[x] - b'0')
}

fn horizontal(x: u32, z: u32) -> usize {
    let fold = |n: u32| n.min(15 - n) as usize;
    let (a, b) = (fold(x), fold(z));
    let stamp = [
        b"11111111",
        b"11111111",
        b"11433343",
        b"11323332",
        b"11333444",
        b"11334453",
        b"11434520",
        b"11324305",
    ];
    usize::from(stamp[a][b] - b'0')
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let look = builtin(pack, SOURCE / 3, 0);
    let story = look == Some(Look::Storybook);
    let ramps = [0, 1, 2, 3].map(|age| chain::inks(age, story));
    RgbaImage::from_fn(256, HEIGHT, |x, y| {
        let (u, v) = (x % 16, y % 16);
        let view = x / 16 % 4;
        let mark = if view == 1 {
            horizontal(u, v)
        } else {
            elevation(x / 64, view, u, v, story)
        };
        let mut rgb = if mark == 8 {
            if story { [39, 23, 49] } else { [34, 26, 28] }
        } else {
            ramps[y as usize / 16][mark]
        };
        if look.is_none() {
            let grain = pack[(SOURCE % 16 * 16 + u, SOURCE / 16 * 16 + v)];
            for c in 0..3 {
                let delta = i32::from(grain[c]) - i32::from(rgb[c]);
                rgb[c] = (i32::from(rgb[c]) + delta * i32::from(grain[3]) / (7 * 255)) as u8;
            }
        }
        Rgba([rgb[0], rgb[1], rgb[2], 255])
    })
}
