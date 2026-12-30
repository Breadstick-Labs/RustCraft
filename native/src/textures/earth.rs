//! Compressed earth and staggered, sun-dried bricks. Each profile cuts
//! into the same courses as the full cube.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, Tile, is_original_face};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 1792;
pub(crate) const TOP: u32 = super::chests::TOP + super::chests::HEIGHT;
pub(crate) const HEIGHT: u32 = 16;

// Use one editable face per finish so the grain wraps around every side.
const SOURCES: [u32; 2] = [3 * 3, 45 * 3];

pub(crate) fn index(tile: u32) -> Option<u32> {
    (FIRST..FIRST + 2).contains(&tile).then(|| tile - FIRST)
}

pub(crate) fn selector(b: Block) -> Option<u32> {
    match b.launch_id() {
        242 => Some(FIRST),
        243..=246 => Some(FIRST + 1),
        _ => None,
    }
}

pub(crate) fn source(b: Block, _face: u32) -> u32 {
    SOURCES[usize::from(b.launch_id() != 242)]
}

pub(crate) fn pigment(b: Block) -> [u8; 3] {
    if b.launch_id() == 242 {
        [145, 108, 81]
    } else {
        [140, 103, 77]
    }
}

// Shallow impressions in the clay, with short strands of chaff breaking
// across the edges. No perimeter shadow on the uncut surface.
const PACKED: Tile = Tile {
    colors: &[
        0x5e4333, 0x70513e, 0x7f5c45, 0x8a664c, 0x967254, 0xa37d5c, 0xb49068,
    ],
    rows: &[
        b"2222345544411333",
        b"2223534344602322",
        b"1244433342223321",
        b"3334622332434433",
        b"4465322223345443",
        b"5433233331344434",
        b"4443443334344433",
        b"2344363334454323",
        b"3334432345430234",
        b"5422350555432144",
        b"4432211344442234",
        b"4323222232342243",
        b"3012223322222334",
        b"4233422443222316",
        b"3323344456312233",
        b"2323344444312223",
    ],
};

// Two courses, offset by half a brick. A worn top lip catches the light
// above each face. The lower edge recedes into a single row of mortar.
const BRICKS: Tile = Tile {
    colors: &[
        0x5e3f35, 0x704d3e, 0x7e5743, 0x846049, 0x8f694e, 0x977254, 0x9f7959, 0xac825b, 0xb58963,
    ],
    rows: &[
        b"6671465776528766",
        b"5542675656526555",
        b"5461545555417543",
        b"5542546344315434",
        b"4431758545426534",
        b"4541655444316655",
        b"3321343333213234",
        b"1100122121001112",
        b"5777553266767851",
        b"6555564176545541",
        b"6644454264545442",
        b"5865344166443542",
        b"5544443176444851",
        b"5665442165555441",
        b"4443321033443330",
        b"1211010011212100",
    ],
};

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for (i, art) in [PACKED, BRICKS].iter().enumerate() {
        let tile = SOURCES[i];
        let look = is_original_face(pack, tile / 3, tile % 3);
        for y in 0..16 {
            for x in 0..16 {
                let [r, g, b] = art.solid(x, y);
                let color = [r, g, b, 255];
                let pixel = match look {
                    true => color,
                    // Grade both as earth. Fired brick ornaments would add
                    // false joints halfway down these taller courses.
                    false => {
                        let tint = pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)];
                        let mut pixel = color;
                        for c in 0..3 {
                            let delta = i32::from(tint[c]) - i32::from(color[c]);
                            pixel[c] = (i32::from(color[c])
                                + delta * i32::from(tint[3]) / (7 * 255))
                                as u8;
                        }
                        pixel
                    }
                };
                sheet[(i as u32 * 16 + x, y)] = Rgba(pixel);
            }
        }
    }
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_mud_brick_profiles_share_the_cube_finish() {
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FIRST + 2), None);
        assert_eq!(selector(Block::Mud), None);
        assert_eq!(selector(Block::Bricks), None);
        let mut count = [0; 5];
        for &b in Block::ALL {
            let Some(tile) = selector(b) else { continue };
            let id = b.launch_id();
            count[usize::from(id - 242)] += 1;
            let packed = id == 242;
            assert_eq!(index(tile), Some(u32::from(!packed)));
            for face in 0..3 {
                assert_eq!(source(b, face), if packed { 9 } else { 135 });
            }
            if !packed {
                assert_eq!(pigment(b), pigment(Block::MudBricks));
            }
        }
        assert_eq!(count, [1, 1, 5, 16, 2]);
    }

    #[test]
    fn two_courses_stay_visible_and_only_the_edited_finish_tints() {
        let [classic, repaint] =
            [crate::textures::original(), crate::textures::repainted()].map(|pack| sheet(&pack));
        for row in [&classic, &repaint] {
            assert_eq!(row.dimensions(), (256, 16));
            for (x, _, p) in row.enumerate_pixels() {
                assert_eq!(p[3], if x < 32 { 255 } else { 0 });
            }
            // Each course starts with a brighter lip, interrupted by
            // the two vertical joints. Their positions alternate.
            for (seam, lip, joint) in [(7, 8, 7), (15, 0, 3)] {
                for x in 16..32 {
                    if x % 8 == joint {
                        assert!(row[(x, lip)][0] < row[(x - 1, lip)][0]);
                    } else {
                        assert!(row[(x, seam)][0] < row[(x, lip)][0]);
                    }
                }
            }
        }
        for (i, tile) in SOURCES.into_iter().enumerate() {
            let mut pack = Look::Classic.terrain();
            let pos = (tile % 16 * 16, tile / 16 * 16);
            pack[pos] = Rgba([0, 255, 255, 255]);
            let edited = sheet(&pack);
            let x = i as u32 * 16;
            assert_ne!(classic[(x, 0)], repaint[(x, 0)]);
            assert_ne!(edited[(x, 0)], classic[(x, 0)]);
            assert_eq!(edited[(16 - x, 0)], classic[(16 - x, 0)]);
            pack[pos] = Rgba([0; 4]);
            assert_eq!(sheet(&pack)[(x, 0)], classic[(x, 0)]);
        }
    }
}
