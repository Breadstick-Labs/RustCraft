//! Compressed earth and staggered, sun-dried bricks. Each profile cuts
//! into the same courses as the full cube.
use super::{Look, Rgba, RgbaImage, Tile, builtin, storybook};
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
        0x704e3d, 0x7d5944, 0x865f4c, 0x88664c, 0x926d51, 0x977158, 0x9e795b, 0xa8815c, 0xb28a62,
    ],
    rows: &[
        b"3455223545544233",
        b"4561234644531465",
        b"6334577652557445",
        b"4443533401465542",
        b"2354621445675221",
        b"1676344354433653",
        b"5442646355455876",
        b"4231536743213454",
        b"3375445633122344",
        b"6554245441556545",
        b"4443456423555443",
        b"2345568643323732",
        b"2554333446201554",
        b"4320255344345764",
        b"3444574233453234",
        b"5446542236754454",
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
        let look = builtin(pack, tile / 3, tile % 3);
        for y in 0..16 {
            for x in 0..16 {
                let [r, g, b] = art.solid(x, y);
                let color = [r, g, b, 255];
                let pixel = match look {
                    Some(Look::Classic) => color,
                    // Grade both as earth. Fired brick ornaments would add
                    // false joints halfway down these taller courses.
                    Some(Look::Storybook) => storybook::pixel(3, 0, x, y, color),
                    None => {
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
    fn two_courses_stay_visible_in_both_looks_and_only_the_edited_finish_tints() {
        let [classic, storybook] = Look::ALL.map(|look| sheet(&look.terrain()));
        for row in [&classic, &storybook] {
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
            assert_ne!(classic[(x, 0)], storybook[(x, 0)]);
            assert_ne!(edited[(x, 0)], classic[(x, 0)]);
            assert_eq!(edited[(16 - x, 0)], classic[(16 - x, 0)]);
            pack[pos] = Rgba([0; 4]);
            assert_eq!(sheet(&pack)[(x, 0)], classic[(x, 0)]);
        }
    }
}
