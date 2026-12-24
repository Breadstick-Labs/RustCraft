//! Portable marks for invisible tools. Keep the tiny numerals on dark enamel,
//! clear of the stack count. The wet forms share the dry mark over real water.
use super::{Look, Rgba, RgbaImage, Tile, builtin};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 3945;
pub(crate) const TOP: u32 = 3648;
pub(crate) const HEIGHT: u32 = 32;

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&n| n < 18)
}

pub(crate) fn selector(block: Block) -> Option<u32> {
    Some(
        FIRST
            + match block.launch_id() {
                4389 => 16,
                4390 => u32::from(block.light_level()?),
                4391 => 17,
                _ => return None,
            },
    )
}

// A riveted stop frame, a faceted lamp on a brass foot and a hollow
// registration cube. The Storybook signs use rolled corners and gilt seams.
const BARRIER: Tile = Tile {
    colors: &[0x3c1627, 0x7a1b30, 0xb32534, 0xed3740, 0xff6b54, 0xffc395],
    rows: &[
        b"..000000000000..",
        b".05444444444440.",
        b"0543333333334540",
        b"0431100000133320",
        b"04300....0432130",
        b"0430....04320130",
        b"0430...04320.130",
        b"0430..04320..130",
        b"0430..04320..130",
        b"0430.04320...130",
        b"04304320....0130",
        b"0434320.....0130",
        b"0433300000133320",
        b"0345333333334530",
        b".03222222222220.",
        b"..000000000000..",
    ],
};
const SEAL: Tile = Tile {
    colors: &[0x491e37, 0x871f3c, 0xbd2846, 0xe94449, 0xff8056, 0xffda91],
    rows: &[
        b"....00000000....",
        b"..005444444500..",
        b".05433333333450.",
        b".04321000014430.",
        b"05320.....043320",
        b"0430.....0432130",
        b"0430....04320130",
        b"0430...05320.130",
        b"0430..04320..130",
        b"0430.04320..0130",
        b"043004320...0130",
        b"04334320...01230",
        b".04332000011230.",
        b".05433333333450.",
        b"..002222222200..",
        b"....00000000....",
    ],
};
const VOID: Tile = Tile {
    colors: &[0x351734, 0x722452, 0xc13c80, 0xf85b9c, 0xff9cd1, 0xffedae],
    rows: &[
        b"......0000......",
        b"....00455400....",
        b"..004433334400..",
        b"0044330110334400",
        b"0543010..0103450",
        b"0344300..0034320",
        b"0320433003340120",
        b"032.00455400.120",
        b"032...0430...120",
        b"032...0430...120",
        b"032...0430...120",
        b"03430.0430.01220",
        b"0023300430012200",
        b"..002345432200..",
        b"....00233200....",
        b"......0000......",
    ],
};
const GEM: Tile = Tile {
    colors: &[0x451941, 0x90265d, 0xcb337a, 0xf65493, 0xff9fbc, 0xffebae],
    rows: &[
        b"......0000......",
        b"....00544500....",
        b"..004433334400..",
        b".05432000023450.",
        b"054430....034450",
        b"0340430..0340320",
        b"032.04300340.120",
        b"010..045540..010",
        b".....035430.....",
        b"010...0430...010",
        b"032...0430...120",
        b"05340.0430.03450",
        b".02340043004320.",
        b"..002345543200..",
        b"....00233200....",
        b"......0000......",
    ],
};
const LAMP: Tile = Tile {
    colors: &[
        0x37253b, 0x75412c, 0xb67029, 0xfba925, 0xffdf56, 0xfffdd3, 0x98838a,
    ],
    rows: &[
        b"..........03....",
        b"..........04..3.",
        b".............43.",
        b".........0000...",
        b"........045540..",
        b"........0554430.",
        b"........0545430.",
        b"......034545430.",
        b"......034554430.",
        b"...34.023444320.",
        b".......0233320..",
        b"....43..01110...",
        b"...3....06560...",
        b"........01210...",
        b".........060....",
        b"..........0.....",
    ],
};
const LANTERN: Tile = Tile {
    colors: &[
        0x492139, 0x8a4126, 0xd6741d, 0xffab2b, 0xffdf72, 0xffffe2, 0xc88c65,
    ],
    rows: &[
        b"..........0.....",
        b".........040..4.",
        b"..........0..45.",
        b"........00300...",
        b"........345430..",
        b"........4554430.",
        b"........5554540.",
        b"......034555430.",
        b"......034454430.",
        b"..4...023444320.",
        b".454...0233320..",
        b"..4..3..01510...",
        b".......0644460..",
        b"........01210...",
        b".........030....",
        b"..........0.....",
    ],
};

fn digit(n: u32, x: u32, y: u32) -> bool {
    let rows = [
        [7, 5, 5, 5, 7],
        [2, 6, 2, 2, 7],
        [7, 1, 7, 4, 7],
        [7, 1, 7, 1, 7],
        [5, 5, 7, 1, 1],
        [7, 4, 7, 1, 7],
        [7, 4, 7, 5, 7],
        [7, 1, 2, 2, 2],
        [7, 5, 7, 5, 7],
        [7, 5, 7, 1, 7],
    ];
    rows[n as usize][y as usize] & (4 >> x) != 0
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let story = builtin(pack, 5, 0) == Some(Look::Storybook);
    let [lamp, stop, void] = if story {
        [&LANTERN, &SEAL, &GEM]
    } else {
        [&LAMP, &BARRIER, &VOID]
    };
    RgbaImage::from_fn(256, HEIGHT, |u, v| {
        let (slot, x, y) = (v / 16 * 16 + u / 16, u % 16, v % 16);
        let rgb = match slot {
            16 => stop.sample(x, y),
            17 => void.sample(x, y),
            0..=15 if y < 7 && x < 9 => {
                let left = if slot < 10 { 3 } else { 1 };
                let ink = (1..6).contains(&y)
                    && ((left..left + 3).contains(&x)
                        && digit(if slot < 10 { slot } else { 1 }, x - left, y - 1)
                        || slot >= 10 && (5..8).contains(&x) && digit(slot % 10, x - 5, y - 1));
                Some(if ink { [255, 250, 201] } else { [44, 28, 49] })
            }
            0..=15 => lamp.sample(x, y).map(|rgb| {
                if slot == 0 && rgb[0] >= 200 {
                    [120, 157, 182]
                } else {
                    rgb
                }
            }),
            _ => None,
        };
        rgb.map_or(Rgba([0; 4]), |[r, g, b]| Rgba([r, g, b, 255]))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{avatars, item_art, terrain, textures::finishes};
    use rustcraft_survival::Stack;
    use rustcraft_voxel::{ChunkPos, Column, World};

    #[test]
    fn indicator_tiles_distinguish_every_level_and_leave_padding_clear() {
        let sheets = Look::ALL.map(|look| sheet(&look.terrain()));
        let shader = include_str!("../voxel.wgsl");
        let bound = format!("tile >= 1929u && tile < {}u", FIRST - TOP + finishes::END);
        assert_eq!(shader.matches(&bound).count(), 2);
        assert!(shader.contains(&format!("tile >= {FIRST}u && tile < {}u", FIRST + 18)));
        for slot in 0..HEIGHT {
            let tiles = sheets.each_ref().map(|art| {
                image::imageops::crop_imm(art, slot % 16 * 16, slot / 16 * 16, 16, 16).to_image()
            });
            if slot >= 18 {
                assert!(tiles.iter().all(|t| t.pixels().all(|px| px[3] == 0)));
                assert_eq!(index(FIRST + slot), None);
                continue;
            }
            assert_ne!(tiles[0], tiles[1]);
            for tile in tiles {
                assert!(tile.pixels().any(|p| p[3] == 0));
                assert!(tile.pixels().filter(|p| p[3] == 255).count() > 70);
            }
            let b = match slot {
                16 => Block::Barrier,
                17 => Block::StructureVoid,
                n => Block::light(n as u8, false),
            };
            let tile = terrain::tile_index(terrain::face_tile(b, 0));
            assert_eq!(tile, FIRST + slot);
            assert_eq!(finishes::index(tile).unwrap().1, slot);
            let stack = item_art::material_stack(b);
            assert_eq!(item_art::model_block(stack), Some(b));
            let mut vertices = vec![];
            avatars::miniature(&mut vertices, [0.; 3], 0., stack);
            assert_eq!(vertices.len(), 12);
            assert!(
                vertices.iter().all(
                    |v| terrain::tile_index(v.tile) == tile && v.tile & terrain::MINIATURE != 0
                )
            );
        }
        assert_eq!(item_art::model_block(Stack::one(4390)), Some(Block::Light));
    }

    #[test]
    fn invisible_cells_expose_the_neighbor_and_leave_only_water_across_column_edges() {
        let mut world = World::new(73);
        let left = ChunkPos::at(-1, 0);
        let right = ChunkPos::at(0, 0);
        for pos in [left, right] {
            world.install(pos, Column::empty());
        }
        world.set(-1, 109, 3, Block::Stone);
        let mesh = |world: &World, pos| {
            terrain::mesh_column(
                pos,
                world.loaded(pos).unwrap(),
                terrain::neighbors(pos).map(|p| world.loaded(p)),
            )
            .0
        };
        for b in [
            Block::Barrier,
            Block::CaveAir,
            Block::VoidAir,
            Block::StructureVoid,
            Block::Light0,
            Block::Light,
            Block::WetLight,
            Block::WetLight0,
            Block::WetBarrier,
        ] {
            world.set(0, 109, 3, b);
            assert_eq!(mesh(&world, left).len(), 6 * 4, "{b:?}");
            let faces = mesh(&world, right);
            assert_eq!(
                faces.len(),
                if b.is_waterlogged() { 5 * 4 } else { 0 },
                "{b:?}"
            );
            assert!(faces.iter().all(|v| v.translucent()));
        }
        world.set(-1, 109, 3, Block::Water);
        assert_eq!(mesh(&world, right).len(), 5 * 4);
        assert_eq!(mesh(&world, left).len(), 5 * 4);
        world.set(0, 109, 3, Block::StructureVoid);
        assert_eq!(mesh(&world, left).len(), 6 * 4);
    }
}
