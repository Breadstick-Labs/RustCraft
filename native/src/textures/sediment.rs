//! The host grain survives brushing. Drift marks lengthen into fissures
//! on all six sides, independently of which face is yielding the find.
use super::{Look, Rgba, RgbaImage, builtin};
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
    b"......3.........",
    b"......3....00...",
    b"..00...2..1.....",
    b"....1..211......",
    b".....110.....0..",
    b"......0.....0...",
    b".....1....22....",
    b"..322.1112......",
    b".....2...0......",
    b"...02.....1.....",
    b"...0.......22...",
    b"....3...0...3...",
    b".....3.00....3..",
    b"................",
    b"................",
];
const GRAVEL: [&[u8; 16]; 16] = [
    b"................",
    b"..........3.....",
    b"..00.....3...0..",
    b"....111.2....0..",
    b".......0....1...",
    b".....22.1111....",
    b"....2...0...33..",
    b"...0....1.......",
    b"..00...1........",
    b"......1.22......",
    b"..3220....000...",
    b"......1......2..",
    b".......11....2..",
    b"....00...2....3.",
    b"..........3.....",
    b"................",
];

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::new(256, HEIGHT);
    for (id, seams) in [(12, SAND), (13, GRAVEL)] {
        for face in 0..3 {
            let tile = id * 3 + face;
            let story = builtin(pack, id, face) == Some(Look::Storybook);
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
                            c.saturating_add(if story { 30 } else { 20 })
                        } else if story && open(x + 15, y) {
                            c.saturating_sub(depth / 3)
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
        let mut count = 0;
        for &block in Block::ALL {
            let Some(host) = block.brush_host() else {
                continue;
            };
            count += 1;
            for face in 0..3 {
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
                    // Count seams, excluding the lighter bevel in Storybook.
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
        assert_eq!(count, 65);
        // The loot source is hidden until the find starts to emerge.
        for offset in 0..19 {
            let well = Block::ALL[Block::DesertWellSand as usize + offset];
            let ruin = Block::ALL[Block::WarmRuinSand as usize + offset];
            let cold = Block::ALL[Block::ColdRuinGravel as usize + offset];
            let gravel = Block::SuspiciousGravel
                .with_dust(cold.dusted().unwrap(), [0, 1, 0])
                .unwrap();
            for face in 0..3 {
                assert_eq!(face_tile(well, face), face_tile(ruin, face));
                assert_eq!(face_tile(cold, face), face_tile(gravel, face));
            }
        }
    }
}
