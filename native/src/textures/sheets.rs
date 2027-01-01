//! Paint the terrain and inventory from one short-lived set of sheets.
//! The level-zero atlas and the inventory use different layouts. They
//! must agree on the source texel before layering on dyes or pigments.
use super::*;

type Lookup = fn(u32) -> Option<u32>;

struct Sheet {
    top: u32,
    pixels: RgbaImage,
    lookup: Lookup,
}

pub(crate) struct TerrainSheets<'a> {
    pack: &'a RgbaImage,
    blocks: Vec<Sheet>,
    finishes: [(u32, RgbaImage); finishes::COUNT],
}

impl<'a> TerrainSheets<'a> {
    pub(crate) fn new(pack: &'a RgbaImage) -> Self {
        let variants = variants::row(pack);
        let logs = timber::sheet(pack, &variants);
        let canopy = canopy::sheet(pack);
        let flowers = pots::sheet_with_plants(pack, &variants, &canopy);
        let quarry = quarry::sheet(pack);
        let ores = ores::sheet(pack, &quarry);
        let mut blocks = Vec::with_capacity(24);
        let mut top = HEIGHT;
        // Each full-width sheet starts where the preceding one ends.
        let mut stack = |lookup: Lookup, pixels: RgbaImage| {
            let height = pixels.height();
            blocks.push(Sheet {
                top,
                pixels,
                lookup,
            });
            top += height;
        };
        stack(
            |tile| tile.checked_sub(variants::START).filter(|&n| n < 16),
            variants,
        );
        stack(
            |tile| glaze::decode(tile).map(|(color, _)| u32::from(color)),
            glaze::row(pack),
        );
        stack(masonry::index, masonry::row(pack));
        stack(
            crate::terrain::stonecutter::index,
            crate::terrain::stonecutter::row(pack),
        );
        stack(timber::index, logs);
        stack(canopy::index, canopy);
        stack(quarry::index, quarry);
        stack(garden::index, garden::row(pack));
        stack(joinery::index, joinery::sheet(pack));
        stack(
            crate::terrain::brewing::index,
            crate::terrain::brewing::row(pack),
        );
        stack(lush::index, lush::sheet(pack));
        stack(hopper::index, hopper::row(pack));
        stack(reef::index, reef::sheet(pack));
        stack(copper::atlas_slot, copper::sheet(pack));
        debug_assert_eq!(top, chests::TOP);
        // The apiary fills a reserved row inside the copper sheet.
        let mut place = |top, lookup: Lookup, pixels| {
            blocks.push(Sheet {
                top,
                pixels,
                lookup,
            })
        };
        place(apiary::TOP, apiary::index, apiary::row(pack));
        place(chests::TOP, chests::index, chests::sheet(pack));
        place(earth::TOP, earth::index, earth::sheet(pack));
        place(pots::TOP, pots::index, flowers);
        place(flora::TOP, flora::index, flora::sheet(pack));
        place(resources::TOP, resources::index, resources::sheet(pack));
        place(chain::TOP, chain::index, chain::sheet(pack));
        place(ores::TOP, ores::index, ores);
        place(prism::TOP, prism::index, prism::sheet(pack));
        place(
            timber::BOARD_TOP,
            timber::board_index,
            timber::board_sheet(pack),
        );
        Self {
            pack,
            blocks,
            finishes: finishes::sheets(pack),
        }
    }

    pub(crate) fn face(&self, tile: u32) -> (&RgbaImage, u32) {
        if tile < variants::START {
            return (self.pack, tile);
        }
        for sheet in &self.blocks {
            if let Some(slot) = (sheet.lookup)(tile) {
                return (&sheet.pixels, slot);
            }
        }
        let (sheet, slot) = finishes::index(tile).expect("inventory face has a terrain sheet");
        (&self.finishes[sheet].1, slot)
    }

    // Stitch virtual rows before reducing so no level needs one write per sheet.
    pub(super) fn atlas(self) -> RgbaImage {
        let size = atlas_extent(flames::END);
        let mut atlas = RgbaImage::new(size.width, size.height);
        let mut place = |top, sheet: &RgbaImage| {
            for (origin, _, data) in strips(top, sheet) {
                for (j, src) in data
                    .as_chunks::<{ WIDTH as usize * 4 }>()
                    .0
                    .iter()
                    .enumerate()
                {
                    let start =
                        ((origin.y as usize + j) * size.width as usize + origin.x as usize) * 4;
                    atlas.as_mut()[start..start + src.len()].copy_from_slice(src);
                }
            }
        };

        place(0, self.pack);
        place(flames::TOP, &flames::sheet(self.pack));
        for sheet in &self.blocks {
            place(sheet.top, &sheet.pixels);
        }
        for (top, sheet) in &self.finishes {
            place(*top, sheet);
        }
        atlas
    }
}

#[test]
fn every_generated_face_has_one_owner_and_matches_the_stitched_atlas() {
    let pack = crate::textures::repainted();
    let painted = TerrainSheets::new(&pack);
    let atlas = TerrainSheets::new(&pack).atlas();
    let mut covered = vec![false; painted.finishes.len()];
    for tile in variants::START..4095 {
        let mut owners = painted
            .blocks
            .iter()
            .filter_map(|sheet| (sheet.lookup)(tile).map(|slot| (sheet.top, slot)));
        let block = owners.next();
        assert!(owners.next().is_none(), "duplicate face {tile}");
        let mut finishes = finishes::owners(tile);
        let (top, slot) = if let Some((sheet, slot)) = finishes.next() {
            assert!(finishes.next().is_none(), "ambiguous finish {tile}");
            assert!(block.is_none(), "duplicate finish {tile}");
            let top = painted.finishes[sheet].0;
            // In voxel.wgsl six facings project a single upright crystal.
            // All other finishes use the contiguous finish_origin range.
            let source = match tile {
                3889..=3894 => 3889,
                _ => tile,
            };
            assert_eq!(
                top + slot - prism::TOP,
                source - prism::FIRST,
                "finish {tile}"
            );
            covered[sheet] = true;
            (top, slot)
        } else if let Some(block) = block {
            block
        } else {
            continue;
        };
        let (pixels, address) = painted.face(tile);
        assert_eq!(address, slot);
        let row = top + (slot / 16) * 16;
        for y in 0..16 {
            for x in 0..16 {
                let u = (slot % 16) * 16 + x;
                let v = (slot / 16) * 16 + y;
                let gpu = ((row / BANK_HEIGHT) * WIDTH + u, row % BANK_HEIGHT + y);
                assert_eq!(pixels[(u, v)], atlas[gpu], "face {tile} at {x}, {y}");
            }
        }
    }
    assert!(covered.iter().all(|hit| *hit));
}
