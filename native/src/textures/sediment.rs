//! The host grain survives brushing. Drift marks lengthen into fissures
//! on all six sides, independently of which face is yielding the find.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 3401;
pub(crate) const TOP: u32 = 3104;
pub(crate) const HEIGHT: u32 = 32;

pub(crate) fn selector(block: Block, face: u32) -> Option<u32> {
    let stage = u32::from(block.dusted()?);
    Some(FIRST + u32::from(block.launch_id() == 4336) * 12 + stage * 3 + face.min(2))
}

pub(crate) fn index(tile: u32) -> Option<u32> {
    (FIRST..FIRST + 24).contains(&tile).then(|| tile - FIRST)
}

// Sheltered sand hollows curve with the drift. Gravel flakes along
// staggered planes. The digits mark the first stroke that opens a seam.
const SAND: [&[u8; 16]; 16] = [
    b"................",
    b"................",
    b"..........00....",
    b"...00....1..3...",
    b"....01122...3...",
    b".....3.......3..",
    b"......2.....2...",
    b".....0.21..0....",
    b".....13.100.....",
    b".....2...1......",
    b"...1.1222321....",
    b"...00..3....1...",
    b"..0..........0..",
    b"...2.........0..",
    b"................",
    b"................",
];
const GRAVEL: [&[u8; 16]; 16] = [
    b"................",
    b"................",
    b"........3.......",
    b".......3....00..",
    b"......112..10...",
    b"..0001...221....",
    b"...01....21.....",
    b"....322220......",
    b"...3..3..100....",
    b"......3.2...1...",
    b".....3..1...1...",
    b"....011.0..22...",
    b"...1...00.......",
    b"..0.............",
    b"................",
    b"................",
];

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::new(256, HEIGHT);
    for (id, seams) in [(12, SAND), (13, GRAVEL)] {
        for face in 0..3 {
            let tile = id * 3 + face;

            for stage in 0..4 {
                let slot = (id - 12) * 12 + stage * 3 + face;
                for i in 0..256 {
                    let (x, y) = (i % 16, i / 16);
                    let [r, g, b, _] = pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)].0;
                    let open = |x: u32, y: u32| {
                        let mark = seams[(y % 16) as usize][(x % 16) as usize];
                        mark != b'.' && u32::from(mark - b'0') <= stage
                    };
                    let depth = [34, 59, 83, 108][stage as usize] + if id == 13 { 14 } else { 0 };
                    let rgb = [r, g, b].map(|c| {
                        if open(x, y) {
                            c.saturating_sub(depth)
                        } else if open(x, y + 15) {
                            c.saturating_add(20)
                        } else {
                            c
                        }
                    });
                    out[(slot % 16 * 16 + x, slot / 16 * 16 + y)] =
                        Rgba([rgb[0], rgb[1], rgb[2], 255]);
                }
            }
        }
    }
    out
}

#[test]
fn archaeology_faces_keep_their_pack_and_progress_on_every_pose() {
    use crate::terrain::{face_tile, source_tile, tile_index};
    for look in Look::ALL {
        let pack = look.terrain();
        let sheet = sheet(&pack);
        let mut count = [0; 2];
        for &block in Block::ALL {
            let Some(host) = block.brush_host() else {
                continue;
            };
            count[usize::from(host == Block::Gravel)] += 1;
            // A well, ruin, pyramid or trail must not reveal its loot source.
            // Only the material and brushing progress should affect the tile.
            let plain = if host == Block::Sand {
                Block::SuspiciousSand
            } else {
                Block::SuspiciousGravel
            }
            .with_dust(block.dusted().unwrap(), [0, 1, 0])
            .unwrap();
            for face in 0..3 {
                assert_eq!(face_tile(block, face), face_tile(plain, face));
                let parent = source_tile(host, face);
                assert_eq!(source_tile(block, face), parent);
                let slot = index(tile_index(face_tile(block, face))).unwrap();
                let stage = u32::from(block.dusted().unwrap());
                assert_eq!(
                    slot,
                    (u32::from(host.launch_id()) - 12) * 12 + stage * 3 + face
                );
                let mut marked = 0;
                for i in 0..256 {
                    let original = pack[(parent % 16 * 16 + i % 16, parent / 16 * 16 + i / 16)];
                    let pixel = sheet[(slot % 16 * 16 + i % 16, slot / 16 * 16 + i / 16)];
                    assert_eq!(pixel[3], 255);
                    // Count seams.
                    let threshold = [24, 36, 44, 48][stage as usize];
                    if original[0].saturating_sub(pixel[0]) >= threshold {
                        marked += 1;
                    }
                }
                let counts = if host == Block::Sand {
                    [14, 25, 36, 43]
                } else {
                    [15, 29, 40, 47]
                };
                assert_eq!(marked, counts[stage as usize], "{look:?} {block:?}");
            }
        }
        // Four plain stages and three generated sources per material.
        // Each source has one untouched pose and three stages on six faces.
        assert_eq!(count, [4 + 3 * (1 + 3 * 6); 2]);
    }
}
