//! The bed is a single sheaf, with a smaller roll tied crosswise at the head.
use super::{Look, Rgba, RgbaImage, builtin};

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
    0x60401b, 0x82581c, 0x9e7725, 0xb9902e, 0xd0ab3e, 0xe5c452, 0xf3d772, 0xffea96, 0x933728,
    0xcd5932,
];
const STORY: [u32; 10] = [
    0x61333a, 0x88422c, 0xab6128, 0xca8830, 0xe7a940, 0xf7c456, 0xffdb76, 0xffefae, 0x922443,
    0xe74750,
];

// Offset the knots along the length of each hollow stem. The stagger
// continues through the join of the two blocks without another selvage.
const PHASE: [u32; 16] = [9, 3, 10, 15, 5, 8, 1, 4, 13, 0, 8, 10, 2, 7, 14, 6];
const STEM: [usize; 16] = [3, 6, 4, 3, 5, 4, 6, 3, 3, 6, 4, 5, 3, 4, 6, 3];

fn fiber(x: u32, length: u32, story: bool) -> usize {
    let phase = (length + PHASE[x as usize]) % 17;
    let ridge = STEM[x as usize];
    match phase {
        0..=1 => ridge - 2,
        2..=4 if ridge >= 4 => ridge + 1,
        10..=15 => ridge - 1,
        _ if story && ridge == 3 => 4,
        _ => ridge,
    }
}

// Rows 1 through 7 sit on the raised pillow. The dark eighth row is
// the contact shadow on the mat. Two cords turn over the rounded ends.
const ROLL: [&[u8; 16]; 8] = [
    b"3233812222183213",
    b"4345845555485434",
    b"2556967776596653",
    b"4467955555697543",
    b"3545834444386542",
    b"2234856665484432",
    b"2312812222183213",
    b"2111011111101112",
];

// Whole lengths along the sides, with the bottom courses pressed flat.
// The head's narrow upper lip samples row six, immediately above these.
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

fn shade(slot: u32, x: u32, y: u32, story: bool) -> usize {
    match slot {
        SIDE | HEAD_SIDE => {
            let u = x as usize + 16 * usize::from(slot == SIDE);
            usize::from(SIDE_STEMS[y.saturating_sub(6) as usize][u] - b'0')
        }
        END if y == 6 && matches!(x, 4 | 11) => 8,
        END => {
            let fold = usize::from(y == 15) + usize::from(y >= 13 || y == 6);
            fiber(x, y + 6, story).saturating_sub(1 + fold)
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
        1 if (1..=8).contains(&y) => {
            // A doubled hitch picks out each Storybook tie.
            match (story, x, y) {
                (true, 3 | 12, 5) => 8,
                (true, 4 | 11, 5) => 9,
                _ => usize::from(ROLL[(y - 1) as usize][x as usize] - b'0'),
            }
        }
        _ => {
            let z = if slot == 1 { y } else { y + 16 };
            fiber(x, z, story) - usize::from(z == 0 || z == 31)
        }
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for slot in [0, 1, SIDE, HEAD_SIDE, END, BASE] {
        let parent = source(u32::from(slot < SIDE));
        let look = builtin(pack, parent / 3, parent % 3);
        let story = look == Some(Look::Storybook);
        let inks = if story { STORY } else { CLASSIC };
        for y in 0..16 {
            for x in 0..16 {
                let [_, r, g, b] = inks[shade(slot, x, y, story)].to_be_bytes();
                let mut pixel = [r, g, b, 255];
                if look.is_none() {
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
    fn raised_roll_and_mat_turn_together_in_both_looks() {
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
            let inks = if look == Look::Classic {
                CLASSIC
            } else {
                STORY
            };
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
                        let hitch = look == Look::Storybook && y == 5 && matches!(x, 3 | 12);
                        assert_eq!(
                            cord,
                            head && (1..8).contains(&y) && (matches!(x, 4 | 11) || hitch)
                        );
                    }
                }
            }
            let [_, r, g, b] = inks[8].to_be_bytes();
            assert_eq!(sample(true, 3, 4, 6), Rgba([r, g, b, 255]));
            assert_ne!(sample(true, 3, 4, 7), sample(true, 3, 4, 6));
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
