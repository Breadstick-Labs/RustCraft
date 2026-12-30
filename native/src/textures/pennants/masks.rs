//! One bit per loom choice at each point on a 16 by 32 bolt. The
//! inventory and terrain shader sample the same masks and dyed fabric.
use rustcraft_survival::Stack;

// The first plane has one word per pixel. The second has one halfword
// per pixel, with the even pixel in the low half. See voxel.wgsl.
pub(crate) const MASKS: [u32; 768] = masks();

// The seven- and eight-layer outpost flag has a fixed prefix. Let the
// black fess and the cyan lozenge meet in a stepped brow at this scale.
// The light gray roundel still peeks through at the bridge of the nose.
// Encode dye + 1 in five spare bits of the stencil halfword. Zero keeps
// the loom result, including the replaceable outer border.
const fn brow(x: usize, y: usize) -> u32 {
    const STITCHES: [&[u8; 6]; 9] = [
        b"778888", b"ff7788", b"fff778", b"00fff8", b"0099ff", b"00999f", b"809997", b"888877",
        b"888877",
    ];
    if y < 14 || y > 22 || x < 2 || x > 13 {
        return 0;
    }
    let col = if x < 8 { x } else { 15 - x };
    let ink = STITCHES[y - 14][col - 2];
    if ink == b'f' {
        16
    } else {
        (ink - b'0') as u32 + 1
    }
}

const fn masks() -> [u32; 768] {
    let mut table = [0; 768];
    let mut i = 0;
    while i < 512 {
        let x = (i % 16) as i32;
        let y = (i / 16) as i32;
        let dx = (2 * x - 15).abs();
        let dy = (2 * y - 31).abs();
        let bend = 2 * x - y;
        let sinister = 30 - 2 * x - y;
        let tooth = (2 * (x % 8) - 7).abs();
        // A little ordered hatching lets the dye taper into the ground.
        let threshold = [0, 4, 1, 5, 6, 2, 7, 3][(i % 4) + (i / 16 % 2) * 4] * 4 + 2;
        let marks = [
            y >= 23,
            y < 9,
            x < 4,
            x >= 12,
            dx < 4,
            dy < 8,
            bend.abs() <= 4,
            sinister.abs() <= 4,
            x % 4 < 2,
            bend.abs() <= 3 || sinister.abs() <= 3,
            dx < 4 || dy < 6,
            sinister >= 0,
            bend >= 0,
            bend < 0,
            sinister < 0,
            x < 8,
            x >= 8,
            y < 16,
            y >= 16,
            x < 7 && y >= 21,
            x >= 9 && y >= 21,
            x < 7 && y < 11,
            x >= 9 && y < 11,
            y >= 15 + dx,
            y <= 16 - dx,
            y >= 21 + tooth,
            y < 11 - tooth,
            dx * dx + dy * dy <= 100,
            2 * dx + dy <= 25,
            dx >= 13 || dy >= 27,
            y < threshold,
            31 - y < threshold,
        ];
        let mut n = 0;
        while n < marks.len() {
            table[i] |= (marks[n] as u32) << n;
            n += 1;
        }
        // Stencils in the append-only order of stations::STENCILS. Use
        // strong central silhouettes so each reads on both sides of a flag.
        let radius = dx * dx + dy * dy;
        let stripe = (x + (y / 4 % 2) * 4) % 8;
        let ring = radius >= 110 && radius <= 166;
        let curl = ((x - 7) * (x - 7) + (y - 15) * (y - 15)) as usize;
        let sigils = [
            dx >= 15 - (y % 5) || dy >= 31 - (x % 5),
            (radius <= 152 && (dx <= 3 || dy <= 3 || (dx - dy).abs() <= 2)) || radius <= 32,
            y % 4 != 0 && stripe > 0,
            (y >= 7 && y <= 24) && ((y - (x / 3 % 2) * 2) % 6 < 3),
            (radius < 116 && radius > 12 && (dx <= 3 || dy <= 3 || (dx - dy).abs() <= 3)),
            ring || (radius < 110 && (dy <= 1 || dx <= 1 || dy == 7 || 3 * dx + dy == 18)),
            (curl >= 27 && curl <= 43 && (x > 8 || y > 12))
                || (curl >= 6 && curl <= 15 && (x < 7 || y < 18))
                || (y >= 9 && y <= 12 && x == 7),
            (dy < 17 && dx + (dy / 2 - 4).abs() <= 8 && (dx >= 5 || dy >= 9))
                || (dx <= 3 && dy <= 3),
            (dx <= 11 && dy <= 7 && !(dy <= 3 && dx >= 3 && dx <= 5))
                || (dy >= 9 && dy <= 11 && dx <= 5),
            (dx * dx + (dy - 3) * (dy - 3) < 102
                && y <= 18
                && !(y >= 13 && y <= 15 && dx >= 3 && dx <= 7))
                || (y >= 17 && y <= 22 && dx <= 7 && x % 3 != 0),
        ];
        let mut s = 0;
        while s < sigils.len() {
            table[512 + i / 2] |= (sigils[s] as u32) << (s + i % 2 * 16);
            s += 1;
        }
        table[512 + i / 2] |= brow(i % 16, i / 16) << (10 + i % 2 * 16);
        i += 1;
    }
    table
}

/// Both the camera and portable meshes have 60 bits for six loom layers.
/// The only longer designs have a fixed prefix. Codes 33 and 34 in the last
/// slot tell voxel.wgsl to expand its per-fess into two or three layers.
/// Never pass the item-name bits into the base dye or a float vertex.
pub(crate) fn packed(stack: Stack) -> u64 {
    let mut layers = stack.banner_layers();
    let mut bits = 0;
    for (slot, (pattern, dye)) in layers.by_ref().take(6).enumerate() {
        bits |= (u64::from(pattern) << 4 | u64::from(dye)) << (10 * slot);
    }
    let pattern = match layers.count() {
        1 => 33,
        2 => 34,
        _ => return bits,
    };
    (bits & ((1 << 54) - 1)) | (pattern << 54)
}

pub(crate) fn ink(pattern: u8, pixel: usize) -> bool {
    match pattern {
        1..=32 => MASKS[pixel] & (1 << (pattern - 1)) != 0,
        35..=44 => {
            MASKS[512 + pixel / 2] & (1 << (pixel % 2 * 16 + usize::from(pattern - 35))) != 0
        }
        _ => false,
    }
}

pub(crate) fn colors(stack: Stack) -> [u8; 512] {
    let mut result = [(stack.id - 4257) as u8; 512];
    for (pattern, dye) in stack.banner_layers() {
        for (i, pixel) in result.iter_mut().enumerate() {
            if ink(pattern, i) {
                *pixel = dye;
            }
        }
    }
    if stack.is_ominous_banner() && stack.banner_layers().count() >= 7 {
        for (i, pixel) in result.iter_mut().enumerate() {
            let ink = brow(i % 16, i / 16);
            if ink != 0 {
                *pixel = ink as u8 - 1;
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_survival::stations::{STENCILS, stencil_pattern, weave};

    #[test]
    fn outpost_eyes_match_the_gpu_stitches_until_the_roundel_washes_out() {
        let flag = Stack::ominous_banner();
        let seven = flag.wash_banner().unwrap();
        let six = seven.wash_banner().unwrap();
        let plain = colors(six);
        assert_eq!(plain[14 * 16 + 3], 8);
        for stack in [flag, seven] {
            let bolt = colors(stack);
            for (i, &dye) in bolt.iter().enumerate() {
                let thread = MASKS[512 + i / 2] >> (10 + i % 2 * 16) & 31;
                if thread != 0 {
                    assert_eq!(dye, (thread - 1) as u8);
                    assert_eq!(dye, bolt[i ^ 15]);
                }
            }
            assert_eq!(bolt[14 * 16 + 3], 7);
            assert_eq!(bolt[16 * 16 + 4], 15);
            assert_eq!(bolt[19 * 16 + 4], 9);
        }
    }

    #[test]
    fn every_stencil_and_dye_matches_its_gpu_halfword_in_all_six_layers() {
        let mut patterns = std::collections::HashSet::new();
        for &(id, _) in STENCILS {
            let stencil = Stack::one(id);
            let pattern = stencil_pattern(stencil).unwrap();
            let mut bits = [false; 512];
            for (i, value) in bits.iter_mut().enumerate() {
                let word = MASKS[512 + i / 2];
                *value = word & (1 << (16 * (i % 2) + usize::from(pattern - 35))) != 0;
            }
            assert!(bits.contains(&true) && bits.contains(&false));
            assert!(patterns.insert(bits));
            for color in 0..16 {
                let base = (color + 1) % 16;
                let mut cloth = Stack::one(4257 + u16::from(base));
                let dye = Stack::dye(15 - color).unwrap();
                for i in 0..6 {
                    cloth = weave([cloth, dye], pattern, Some(stencil)).unwrap();
                    assert_eq!(
                        packed(cloth) >> (10 * i),
                        u64::from(pattern) << 4 | u64::from(color)
                    );
                    assert_eq!(
                        colors(cloth),
                        bits.map(|set| if set { color } else { base })
                    );
                }
            }
        }
    }
}
