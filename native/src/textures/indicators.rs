//! Portable marks for invisible tools. Keep the tiny numerals on dark enamel,
//! clear of the stack count. The wet forms share the dry mark over real water.
use super::{Rgba, RgbaImage};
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

// The sixteen lamps include their level on the shoulder so the
// lower-right corner stays clear of stack counts. Slots 16 and 17 are
// the open barrier and wireframe. No terrain pack tint is applied.
static TOOLS: super::Sheet =
    super::Sheet::new(include_bytes!("../../assets/classic/indicators.png"), 6, 3);

pub(crate) fn sheet(_: &RgbaImage) -> RgbaImage {
    RgbaImage::from_fn(256, HEIGHT, |x, y| {
        let slot = y / 16 * 16 + x / 16;
        if slot < 18 {
            Rgba(TOOLS.pixel(slot, x % 16, y % 16))
        } else {
            Rgba([0; 4])
        }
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
        let sheets =
            [crate::textures::original(), crate::textures::repainted()].map(|pack| sheet(&pack));
        let shader = include_str!("../voxel.wgsl");
        let end = FIRST - TOP + finishes::END;
        assert!(shader.contains(&format!("in_range(tile, 1929u, {end}u)")));
        assert!(shader.contains(&format!("tile >= 1929u && tile < {end}u")));
        assert!(shader.contains(&format!("in_range(tile, {FIRST}u, {}u)", FIRST + 18)));
        for slot in 0..HEIGHT {
            let tiles = sheets.each_ref().map(|art| {
                image::imageops::crop_imm(art, slot % 16 * 16, slot / 16 * 16, 16, 16).to_image()
            });
            if slot >= 18 {
                assert!(tiles.iter().all(|t| t.pixels().all(|px| px[3] == 0)));
                assert_eq!(index(FIRST + slot), None);
                continue;
            }
            assert_eq!(
                tiles[0], tiles[1],
                "editor symbols are independent of terrain"
            );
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
    fn light_levels_warm_the_glass_even_without_the_digits() {
        let mut last = 0;
        for level in 0..16 {
            // Sample only the bowl, excluding enamel, socket and rays.
            let mut red = 0;
            for y in 4..12 {
                for x in 8..14 {
                    red += u32::from(super::TOOLS.pixel(level, x, y)[0]);
                }
            }
            assert!(red > last, "light {level}: {red} after {last}");
            last = red;
        }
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
