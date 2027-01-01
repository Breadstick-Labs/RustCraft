//! The bed is a single sheaf, with a smaller roll tied crosswise at the head.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, is_original_face};

pub(crate) const FIRST: u32 = 2057;
pub(crate) const TOP: u32 = 1760;
pub(crate) const HEIGHT: u32 = 16;

const SIDE: u32 = 8;
const HEAD_SIDE: u32 = 9;
const END: u32 = 10;
const BASE: u32 = 11;

// Top faces carry the clockwise turn above the two low face bits. World
// and miniature UVs both run east and south. The cut ends share one face.
pub(crate) fn selector(head: bool, face: u32) -> u32 {
    FIRST
        + match face & 3 {
            0 => SIDE + u32::from(head),
            1 => 2 * ((face >> 2) & 3) + u32::from(head),
            2 => BASE,
            _ => END,
        }
}

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&i| i <= BASE)
}

pub(crate) fn source(face: u32) -> u32 {
    // Match the editable parent of the hay bale.
    19 * 3 + u32::from(face & 3 == 1)
}

pub(crate) fn pigment() -> [u8; 3] {
    [211, 174, 65]
}

// Ochre to sun-bleached tips, then the two shades of binding cord.
const CLASSIC: [u32; 10] = [
    0x523616, 0x704817, 0x89651c, 0x9c7f24, 0xb8942f, 0xd6af3a, 0xeac954, 0xf9dd78, 0x942e20,
    0xc44525,
];

// Offset the knots along the length of each hollow stem. The stagger
// continues through the join of the two blocks without another selvage.
const PHASE: [u32; 16] = [1, 11, 13, 6, 2, 14, 15, 7, 4, 8, 6, 13, 9, 11, 4, 5];
const STEM: [usize; 16] = [3, 5, 3, 5, 6, 5, 4, 6, 3, 4, 5, 5, 4, 6, 3, 4];

fn fiber(x: u32, length: u32) -> usize {
    let phase = (length + PHASE[x as usize]) % 19;
    let ridge = STEM[x as usize];
    match phase {
        0..=1 => ridge - 2,
        2..=4 if ridge >= 4 => ridge + 1,
        8..=12 => ridge - 1,
        15 | 18 if ridge <= 4 => ridge + 1,

        _ => ridge,
    }
}

// Rows 1 through 7 sit on the raised pillow. The dark eighth row is
// the contact shadow on the mat. Two cords turn over the rounded ends.
const ROLL: [&[u8; 16]; 8] = [
    b"3234833333183113",
    b"3536945666696635",
    b"3657957666595764",
    b"3546855555686513",
    b"3455934344593345",
    b"5346834555486553",
    b"4212834223182142",
    b"1110012110011221",
];

// Whole lengths along the sides, with the bottom courses pressed flat.
// The bolster meets the compressed mat along row eight.
const SIDE_STEMS: [&[u8; 32]; 10] = [
    b"12213221122312211223322112213321",
    b"44555543444566544443345666544334",
    b"22233444332222222224444422233442",
    b"44453322224444444433222233355544",
    b"32112223333322333322334444112233",
    b"23444455332211222211123345554332",
    b"22221112224443322224443322211122",
    b"34333344443322233333322222344333",
    b"11222111111233311112233332221111",
    b"00111100001111000011110000111100",
];

fn shade(slot: u32, x: u32, y: u32) -> usize {
    match slot {
        SIDE | HEAD_SIDE => {
            let u = x as usize + 16 * usize::from(slot == SIDE);
            let rank = usize::from(SIDE_STEMS[y.saturating_sub(6) as usize][u] - b'0');
            if y >= 14 { rank + 1 } else { (rank + 2).min(7) }
        }
        END if matches!(y, 8 | 9) && matches!(x, 4 | 11) => 8,
        END => {
            let fold = usize::from(y == 15) + usize::from(y >= 14 || y == 8);
            fiber(x, y + 6).saturating_sub(1 + fold)
        }
        // Crossed reeds form the underside. The weave continues across
        // the joint whichever way the bed faces.
        BASE => {
            let (u, v) = if (x / 4 + y / 4).is_multiple_of(2) {
                (x, y)
            } else {
                (y, x)
            };
            [1, 4, 3, 2][u as usize % 4] - usize::from(v.is_multiple_of(4))
        }
        1 if (1..=8).contains(&y) => usize::from(ROLL[(y - 1) as usize][x as usize] - b'0'),
        _ => {
            let z = if slot == 1 { y } else { y + 16 };
            fiber(x, z) - usize::from(z == 0 || z == 31)
        }
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for slot in [0, 1, SIDE, HEAD_SIDE, END, BASE] {
        let parent = source(u32::from(slot < SIDE));
        let look = is_original_face(pack, parent / 3, parent % 3);

        let inks = CLASSIC;
        for y in 0..16 {
            for x in 0..16 {
                let [_, r, g, b] = inks[shade(slot, x, y)].to_be_bytes();
                let mut pixel = [r, g, b, 255];
                if !look {
                    let base = super::pixel(parent / 3, parent % 3, x, y);
                    let wash = pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)];
                    for c in 0..3 {
                        let delta = i32::from(wash[c]) - i32::from(base[c]);
                        pixel[c] = (i32::from(pixel[c]) + delta * i32::from(wash[3]) / (4 * 255))
                            .clamp(0, 255) as u8;
                    }
                }
                sheet[(slot * 16 + x, y)] = Rgba(pixel);
                if slot < SIDE {
                    for (turn, (u, v)) in [(15 - y, x), (15 - x, 15 - y), (y, 15 - x)]
                        .into_iter()
                        .enumerate()
                    {
                        sheet[((slot + 2 + 2 * turn as u32) * 16 + u, v)] = Rgba(pixel);
                    }
                }
            }
        }
    }
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raised_roll_and_mat_turn_together() {
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FIRST + 12), None);
        for head in [false, true] {
            let slots = [0, 1, 2, 3].map(|face| index(selector(head, face)).unwrap());
            let half = u32::from(head);
            assert_eq!(slots, [8 + half, half, 11, 10]);
        }
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            assert_eq!(art.dimensions(), (256, 16));
            for (x, _, p) in art.enumerate_pixels() {
                assert_eq!(p[3], if x < 192 { 255 } else { 0 });
            }
            let sample = |head, face, x, y| {
                let slot = index(selector(head, face)).unwrap();
                art[(slot * 16 + x, y)]
            };
            let inks = CLASSIC;
            for y in 0..16 {
                for x in 0..16 {
                    for head in [false, true] {
                        let p = sample(head, 1, x, y);
                        assert_eq!(sample(head, 5, 15 - y, x), p);
                        assert_eq!(sample(head, 9, 15 - x, 15 - y), p);
                        assert_eq!(sample(head, 13, y, 15 - x), p);
                        // Both cords stay within the 14 by 7 pillow, never
                        // crossing onto the lower half or the straw border.
                        let cord = p[0].saturating_sub(p[1]) > 80;
                        assert_eq!(cord, head && (1..8).contains(&y) && matches!(x, 4 | 11));
                    }
                }
            }
            let [_, r, g, b] = inks[8].to_be_bytes();
            assert_eq!(sample(true, 3, 4, 8), Rgba([r, g, b, 255]));
            assert_ne!(sample(true, 3, 4, 10), sample(true, 3, 4, 8));
        }
    }

    #[test]
    fn hay_parent_edits_follow_the_top_without_touching_the_edges() {
        let mut pack = Look::Classic.terrain();
        let before = sheet(&pack);
        let tile = source(1);
        assert_eq!(tile, 58);
        for face in [0, 2, 3] {
            assert_eq!(source(face), 57);
        }
        let at = (tile % 16 * 16 + 3, tile / 16 * 16 + 2);
        pack[at] = Rgba([0; 4]);
        assert_eq!(sheet(&pack), before);
        pack[at] = Rgba([0, 0, 255, 255]);
        let after = sheet(&pack);
        for (face, x, y) in [(1, 3, 2), (5, 13, 3), (9, 12, 13), (13, 2, 12)] {
            for head in [true, false] {
                let at = (index(selector(head, face)).unwrap() * 16 + x, y);
                assert_ne!(after[at], before[at]);
            }
        }
        assert_eq!(
            before
                .pixels()
                .zip(after.pixels())
                .filter(|(a, b)| a != b)
                .count(),
            8
        );
    }
}
