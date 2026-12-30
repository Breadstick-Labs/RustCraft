//! End buds and bracket fungi. The shelf is painted in a south-facing
//! coordinate system, from the woody attachment out to the soft lip.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, is_original_face};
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

// The ribs die away at the shoulder and return on the thinner joint.
// The two outer pixels run onto the sides of the raised corolla.
const KNOT: Tile = [
    b"1121322234310132",
    b"1212212334211222",
    b"2120112332201322",
    b"1200011222110023",
    b"2321442331344112",
    b"3321321102233112",
    b"2113310021133211",
    b"1013201334102101",
    b"1023101232101321",
    b"1122100122011332",
    b"2323321011232232",
    b"3211432211344212",
    b"2210112221110021",
    b"2231023332110112",
    b"1212133443221113",
    b"1121322234310132",
];

const BUD: Tile = [
    b"1223232212233132",
    b"2321112221011222",
    b"3110122443320011",
    b"2103436799863212",
    b"1027894788876312",
    b"2238899788779821",
    b"2127888777899731",
    b"2166776678998632",
    b"1368877898778422",
    b"2379987988676312",
    b"1268878887787721",
    b"1137766788897312",
    b"1103443678862112",
    b"3211012334321023",
    b"2322332101012132",
    b"1221322122332232",
];

const HUSK: Tile = [
    b"1223232212233132",
    b"2321112221011222",
    b"3110122443320011",
    b"2103421234313212",
    b"1024420333204312",
    b"2123431132103321",
    b"2110221011021331",
    b"2121011550133222",
    b"1333210530111022",
    b"2321210101210412",
    b"1232101321333421",
    b"1144312322233212",
    b"1103312431120112",
    b"3211012334321023",
    b"2322332101012132",
    b"1221322122332232",
];

// Broad ribbons of flesh are interrupted by short, tapered fibers.
// The pore face is exposed where the stem grows into another block.
type Tile = [&'static [u8; 16]; 16];
const FLESH: Tile = [
    b"7777687777778777",
    b"7888887887788887",
    b"6787887888776776",
    b"6997877888876667",
    b"6788778988885767",
    b"7888876688876767",
    b"8888875778877777",
    b"8888886788788888",
    b"9887766778877778",
    b"8887767778777788",
    b"8877777777788897",
    b"7777788778888887",
    b"7777888886777887",
    b"7675887786888898",
    b"7666788788888885",
    b"7776889677778877",
];
const PORES: Tile = [
    b"2244334344432123",
    b"3023344343422223",
    b"4142340444443233",
    b"3322343444310224",
    b"4433433334424223",
    b"3433333243342232",
    b"4433433233322234",
    b"3444433033433234",
    b"2233222142333333",
    b"3222322233332033",
    b"2331333334223143",
    b"4302344333223233",
    b"3243344443222322",
    b"2333444332112222",
    b"3334343331233223",
    b"3243332434432133",
];

fn stem(pores: bool, x: usize, y: usize) -> usize {
    let tile = if pores { &PORES } else { &FLESH };
    (tile[y][x] - b'0') as usize
}

fn shelf(turn: u32, large: bool, face: u32, x: usize, y: usize) -> usize {
    let depth: usize = if large { 14 } else { 8 };
    let margin = if large { 0 } else { 2 };
    if face == 0 || face == 2 {
        let bottom = if large { 11 } else { 9 };
        let ripple = [0, 0, 1, 2, 1, 1, 0, 1, 1, 2, 2, 1, 0, 0, 1, 0][(x + face as usize * 3) % 16];
        return match y {
            6 if ripple == 2 => 7,
            6 => 8 + usize::from(ripple == 0),
            7 if ripple == 1 => 7,
            7 if ripple == 0 => 8,
            _ if y == bottom => 4,
            _ => 5 + usize::from(ripple == 0),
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
    // Follow the stepped edge of the fan and break up successive rings.
    let arc = reach.saturating_sub([3, 1, 1, 0, 0, 0, 0, 0][edge]);
    let grain = [0, 1, 1, 2, 1, 1, 0, 0, 1, 2, 2, 1, 1, 0, 0, 1][u];
    match (v, arc) {
        (0, _) => 0,
        (_, 0) => 8 + usize::from(grain != 2),
        (_, 1) => 7 - usize::from(grain == 0),
        (_, 2) if grain == 2 => 3,
        _ => [1, 1, 2, 3, 2, 1, 0, 1][(arc + grain + v / 5) % 8],
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut image = RgbaImage::new(256, HEIGHT);
    for (id, slots) in [(4301, 0..2), (4302, 2..3), (4303, 3..5), (4304, 8..40)] {
        let parent = source(id);
        let look = is_original_face(pack, parent / 3, parent % 3);

        let colors: [u32; 10] = match id {
            4301 | 4302 => [
                0x271329, 0x39203e, 0x502954, 0x6c4370, 0x916193, 0xdcbc8d, 0xb18cb5, 0xdbc2de,
                0xf0ddf2, 0xfff8fd,
            ],

            4303 => [
                0xa98259, 0xc99f70, 0xdbb88b, 0xefcea3, 0xe5c799, 0xb9ab97, 0xc7bba9, 0xd2c8b7,
                0xdad1bf, 0xe5dece,
            ],

            _ => [
                0x6d3517, 0x8f431d, 0xb25d24, 0xd58136, 0x9f7043, 0xbc8c53, 0xd5984f, 0xf2bd70,
                0xf4cc87, 0xfde1ac,
            ],
        };
        for slot in slots {
            for y in 0..16 {
                for x in 0..16 {
                    let mark = match id {
                        4301 | 4302 => {
                            usize::from([&BUD, &HUSK, &KNOT][slot as usize][y][x] - b'0')
                        }
                        4303 => stem(slot == 4, x, y),
                        _ => shelf((slot - 8) / 4 % 4, slot >= 24, slot % 4, x, y),
                    };
                    let [_, r, g, b] = colors[mark].to_be_bytes();
                    let mut pixel = Rgba([r, g, b, 255]);
                    let (x, y) = (x as u32, y as u32);
                    if !look {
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
        let b = sheet(&crate::textures::repainted());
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
    fn bracket_faces_turn_with_their_support() {
        use crate::terrain::visual_parts;
        use rustcraft_voxel::shape;
        let mut seen = 0;
        for &b in Block::ALL {
            let Some((turn, large)) = b.shelf() else {
                continue;
            };
            let model = shape::item(b);
            let bounds = model.parts()[0];
            let parts = visual_parts(b, &model);
            assert_eq!(parts.len(), 3);
            let axis = if turn % 2 == 0 { 2 } else { 0 };
            let u = 2 - axis;
            assert_eq!(parts[0].min[u], bounds.min[u]);
            assert_eq!(parts[0].max[u], bounds.max[u]);
            assert_eq!(parts[2].min[1], if large { 5 } else { 7 });
            for p in parts {
                for a in 0..3 {
                    assert!(
                        p.min[a] >= bounds.min[a] && p.max[a] <= bounds.max[a],
                        "{b:?}"
                    );
                }
            }
            seen += 1;
        }
        assert_eq!(seen, 8);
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
            assert_eq!(
                parts.len(),
                match id {
                    4301 | 4302 => 5,
                    4304 => 3,
                    _ => 1,
                }
            );
            let mut mesh = Vec::new();
            crate::avatars::miniature(&mut mesh, [0.; 3], 0., stack);
            assert_eq!(mesh.len(), parts.len() * 36);
            assert!(mesh.iter().all(|v| index(tile_index(v.tile)).is_some()));
        }
    }
}
