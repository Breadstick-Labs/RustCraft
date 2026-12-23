//! End buds and bracket fungi. The shelf is painted in a south-facing
//! coordinate system, from the woody attachment out to the soft lip.
use super::{Look, Rgba, RgbaImage, builtin};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 2953;
pub(crate) const TOP: u32 = 2656;
pub(crate) const HEIGHT: u32 = 64;

// Two corollas, branch, stem, pores, then four planes per shelf pose.
// Slots 5..7 are padding between the two materials.
pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST)
        .filter(|slot| matches!(slot, 0..=4 | 8..=39))
}

pub(crate) fn selector(block: Block, face: u32) -> u32 {
    FIRST
        + match block.launch_id() {
            4301 => u32::from(block == Block::DeadChorusFlower),
            4302 => 2,
            4303 => 3 + u32::from(face == 2),
            4304 => {
                let (turn, large) = block.shelf().unwrap();
                8 + u32::from(turn) * 4 + u32::from(large) * 16 + face
            }
            _ => unreachable!(),
        }
}

pub(crate) fn source(id: u16) -> u32 {
    match id {
        4301 | 4302 => 49 * 3,
        4303 => 99 * 3 + 2,
        4304 => 99 * 3,
        _ => unreachable!(),
    }
}

pub(crate) fn pigment(b: Block) -> [u8; 3] {
    match b.launch_id() {
        4301 if b != Block::DeadChorusFlower => [204, 176, 211],
        4301 | 4302 => [101, 62, 111],
        4303 => [207, 199, 183],
        4304 => [210, 145, 76],
        _ => unreachable!(),
    }
}

// Split lilac ribs meet at the center of the knot. The grain returns to
// the same width at both ends so a branch can continue along either axis.
const KNOT: [&[u8; 16]; 16] = [
    b"1122143322112211",
    b"1221133221143221",
    b"2221032211432212",
    b"2110032113321122",
    b"1133032113211221",
    b"1344321001233221",
    b"3322342102344322",
    b"2211234333211233",
    b"3211023432110122",
    b"2331122334322112",
    b"1223232012343321",
    b"1134321101233211",
    b"1233211310022112",
    b"2222103421122212",
    b"2211144321111222",
    b"1122143322112211",
];

fn chorus(slot: u32, x: usize, y: usize, story: bool) -> usize {
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    let bark = usize::from(KNOT[y][x] - b'0');
    if slot == 2 || u.min(v) < 3 {
        return if story && bark == 0 { 1 } else { bark };
    }
    // Four rounded, cleft petals and a recessed throat. When dry only
    // the amber seed remains visible between the curled purple scales.
    let (r, t) = (u.min(v), u.max(v));
    match (slot, r, t) {
        (1, 7, 7) => 5,
        (1, 6, 6..=7) => 0,
        (1, 4..=5, 7) => 4,
        (1, _, _) => bark,
        (_, 3, 3..=4) => 1,
        (_, 3, 7) | (_, 7, 7) => 4,
        (_, 3, _) | (_, 4, 4) => 6,
        (_, 6, 6..=7) => 7,
        (_, 4, 5..=6) if story => 8,
        (_, 5, 5..=6) | (_, 4, 7) => 9,
        _ => 8,
    }
}

// Broad ribbons of flesh are interrupted by short, tapered fibers.
// Recessed pores sit on staggered rows instead of sharing the grain.
fn stem(pores: bool, x: usize, y: usize, story: bool) -> usize {
    if pores {
        let u = (x + [0, 5, 3, 1][y / 4]) % 8;
        let v = y % 4;
        return match (u, v) {
            (1..=2, 1) | (1, 2) => 0,
            (2, 2) | (6, 0) => 1,
            (1..=2, 3) | (6, 1) => 3,
            (4..=5, 2..=3) if !story => 4,
            _ => 2,
        };
    }
    let u = (x + usize::from((4..=9).contains(&y))) % 16;
    let v = (y + u / 4 * 5) % 16;
    match (u, v) {
        (1 | 9, 2..=7) | (5 | 14, 10..=13) => 5,
        (2 | 10, 3..=8) | (6 | 15, 11..=14) => 9,
        (0..=2 | 8..=10, 0..=10) => 6,
        (4..=6 | 12..=15, 6..=15) if story || v > 7 => 8,
        _ => 7,
    }
}

fn shelf(turn: u32, large: bool, face: u32, x: usize, y: usize, story: bool) -> usize {
    let depth: usize = if large { 14 } else { 8 };
    let margin = if large { 0 } else { 2 };
    if face == 0 || face == 2 {
        let bottom = if large { 11 } else { 9 };
        return match y {
            6 => 8 + usize::from((x + 1) % 6 < 3),
            7 if x % 7 < 3 => 7,
            7 => 6,
            _ if y == bottom => 4,
            _ => 5 + usize::from(x % 5 < 2),
        };
    }
    // Transform world x,z back into the bracket's local coordinates.
    let (u, v) = match turn {
        0 => (15 - x, 15 - y),
        1 => (15 - y, x),
        2 => (x, y),
        _ => (y, 15 - x),
    };
    let edge = u.min(15 - u).saturating_sub(margin);
    let reach = depth.saturating_sub(v + 1);
    if face == 3 {
        return if reach == 0 || edge == 0 {
            6
        } else if (u + v / 5).is_multiple_of(3) {
            4
        } else {
            5
        };
    }
    // Growth rings open into a fan. Keep a light continuous outer rim
    // across both ages, and darken the attachment against the log.
    let arc = reach.saturating_sub([2, 1, 1, 0, 0, 0, 0, 0][edge]);
    match (v, arc) {
        (0, _) => 0,
        (_, 0) if reach == 0 => 9,
        (_, 0) => 8,
        (_, 1) => 7,
        (_, 2) => 3,
        (_, 3..=4) if story || !u.is_multiple_of(5) => 2,
        (_, 5) | (_, 9) => 0,
        (_, 6..=7) => 3,
        _ => 1,
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut image = RgbaImage::new(256, HEIGHT);
    for (id, slots) in [(4301, 0..2), (4302, 2..3), (4303, 3..5), (4304, 8..40)] {
        let parent = source(id);
        let look = builtin(pack, parent / 3, parent % 3);
        let story = look == Some(Look::Storybook);
        let colors: [u32; 10] = match (id, story) {
            (4301 | 4302, false) => [
                0x2a182e, 0x43294b, 0x5e3b66, 0x78537f, 0x976c9d, 0xe1ca88, 0xab88ae, 0xddc7de,
                0xf3e5f7, 0xfff9ff,
            ],
            (4301 | 4302, true) => [
                0x301c43, 0x432752, 0x66386f, 0x8c508a, 0xba74a5, 0xffde81, 0xbc80bd, 0xf0badc,
                0xffe0ee, 0xfffae8,
            ],
            (4303, false) => [
                0xac885f, 0xc89f73, 0xe0bd90, 0xf2d5a7, 0xe7c595, 0xafa899, 0xc0b8aa, 0xcec6b7,
                0xd7cfc3, 0xe6dfd4,
            ],
            (4303, true) => [
                0x9d6751, 0xbb825f, 0xe3ad78, 0xffda9f, 0xefbd87, 0xaf9588, 0xc5ac99, 0xdec9af,
                0xecd8bd, 0xffefd6,
            ],
            (_, false) => [
                0x7a4023, 0xa8572b, 0xbf7036, 0xdf9349, 0xbb8c59, 0xd1a975, 0xe1bd85, 0xf2bc68,
                0xffd78a, 0xffe5ae,
            ],
            (_, true) => [
                0x6a2e29, 0xa34727, 0xd55e28, 0xec9137, 0xb67150, 0xe1a26b, 0xffc37e, 0xffac42,
                0xffd573, 0xffebb1,
            ],
        };
        for slot in slots {
            for y in 0..16 {
                for x in 0..16 {
                    let mark = match id {
                        4301 | 4302 => chorus(slot, x, y, story),
                        4303 => stem(slot == 4, x, y, story),
                        _ => shelf((slot - 8) / 4 % 4, slot >= 24, slot % 4, x, y, story),
                    };
                    let [_, r, g, b] = colors[mark].to_be_bytes();
                    let mut pixel = Rgba([r, g, b, 255]);
                    let (x, y) = (x as u32, y as u32);
                    if look.is_none() {
                        let tint = pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)];
                        for c in 0..3 {
                            let delta = i32::from(tint[c]) - i32::from(pixel[c]);
                            pixel[c] = (i32::from(pixel[c])
                                + delta * i32::from(tint[3]) / (5 * 255))
                                as u8;
                        }
                    }
                    image[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = pixel;
                }
            }
        }
    }
    image
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{
        face_index, face_tile, partial_block, portable_parts, tile_index, visual_parts,
    };
    use rustcraft_voxel::shape;

    #[test]
    fn wild_growth_faces_preserve_all_masks_and_mounted_planes() {
        let mut counts = [0; 4];
        let mut used = [false; 40];
        for &b in Block::ALL
            .iter()
            .filter(|b| matches!(b.launch_id(), 4301..=4304))
        {
            counts[(b.launch_id() - 4301) as usize] += 1;
            assert_eq!(partial_block(b), b.stem_pores().is_none());
            for axis in 0..3 {
                for positive in [false, true] {
                    let dir = axis * 2 + usize::from(positive);
                    let tile = tile_index(face_tile(b, face_index(b, axis, positive)));
                    let slot = match b.launch_id() {
                        4301 => u32::from(b.chorus_age() == Some(5)),
                        4302 => 2,
                        4303 => 3 + u32::from((b.stem_pores().unwrap() >> dir) & 1),
                        _ => {
                            let (turn, large) = b.shelf().unwrap();
                            8 + 4 * u32::from(turn)
                                + 16 * u32::from(large)
                                + [2, 2, 3, 1, 0, 0][dir]
                        }
                    };
                    assert_eq!(index(tile), Some(slot), "{b:?} {dir}");
                    used[slot as usize] = true;
                }
            }
        }
        assert_eq!(counts, [6, 1, 64, 8]);
        let a = sheet(&Look::Classic.terrain());
        let b = sheet(&Look::Storybook.terrain());
        for i in 0..64 {
            let x = (i % 16) * 16;
            let y = (i / 16) * 16;
            if index(FIRST + i).is_some() {
                assert!(used[i as usize]);
                let crop =
                    |img: &RgbaImage| image::imageops::crop_imm(img, x, y, 16, 16).to_image();
                let (l, r) = (crop(&a), crop(&b));
                assert!(l.pixels().chain(r.pixels()).all(|p| p[3] == 255));
                assert_ne!(l, r, "slot {i}");
            }
        }
    }

    #[test]
    fn wild_growth_connections_follow_the_world_but_cuttings_keep_stubs() {
        let b = Block::ChorusPlant;
        let bare = shape::resolve(b, [0; 3], false, |_| Block::Stone);
        assert_eq!(visual_parts(b, &bare).len(), 1);
        let tree = shape::resolve(b, [0; 3], false, |p| match p {
            [0, -1, 0] => Block::EndStone,
            [0, 1, 0] => Block::DeadChorusFlower,
            _ => b,
        });
        assert_eq!(visual_parts(b, &tree).len(), 7);
        for &id in &[4301, 4302, 4303, 4304] {
            let stack = rustcraft_survival::Stack::one(id);
            let pose = crate::item_art::item_pose(Block::from_item(id, 0).unwrap());
            let shape = shape::item(pose);
            let parts = portable_parts(pose, &shape);
            assert_eq!(parts.len(), if id <= 4302 { 5 } else { 1 });
            let mut mesh = Vec::new();
            crate::avatars::miniature(&mut mesh, [0.; 3], 0., stack);
            assert_eq!(mesh.len(), parts.len() * 36);
            assert!(mesh.iter().all(|v| index(tile_index(v.tile)).is_some()));
        }
    }
}
