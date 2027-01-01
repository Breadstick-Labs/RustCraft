//! Each slot is a material, independent of the block's state number.
//! Resolve the palette once. Every subsequent pack paints each distinct
//! source, color treatment and fallback on the page just once.
use super::{PAGE_TILES, Rgb, STATES, block_color, earthen, flat_icon_face};
use rustcraft_voxel::Block;
use std::{collections::HashMap, sync::OnceLock};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) struct Face {
    pub tile: u32,
    pub tint: Option<crate::textures::variants::Tint>,
    pub solid: Option<Rgb>,
}

impl Face {
    fn new(block: Block, face: u32) -> Self {
        let packed = if face == 3
            && let Some(board) = block.sign()
        {
            crate::textures::timber::writing_tile(board.kind)
        } else if block.launch_id() == 4328 && !block.pot_cracked() && face >= 3 {
            crate::terrain::pack_tile(earthen::mark_tile(face - 3))
        } else {
            crate::terrain::face_tile(block, face)
        };
        // Cropping a paired flower to its lower cell hides the blossom.
        let tile = block
            .banner()
            .filter(|_| face == 2)
            .map(|b| crate::textures::pennants::icon(b.color))
            .or_else(|| {
                (block == rustcraft_voxel::Block::StructureBlock)
                    .then_some(crate::textures::logic::BLANK)
            })
            .or_else(|| crate::textures::meadow::icon(block.launch_id()))
            .or_else(|| crate::textures::pale::icon(block.launch_id()))
            .or_else(|| crate::textures::ancient::icon(block.launch_id()))
            .or_else(|| crate::textures::geodes::icon(block.launch_id()))
            .or_else(|| crate::textures::rime::icon(block.launch_id()))
            .or_else(|| crate::textures::sulfur::icon(block.launch_id()))
            .or_else(|| crate::textures::staves::icon(block.launch_id()))
            .or_else(|| crate::textures::hearth::icon(block.launch_id()))
            .or_else(|| crate::textures::candles::icon(block.launch_id()))
            .or_else(|| crate::textures::incubation::icon(block.launch_id()))
            .unwrap_or_else(|| crate::terrain::tile_index(packed));
        let solid = if block.is_wall() {
            Some(crate::terrain::color(block, 1, true).map(|c| (255. * c).round() as u8))
        } else {
            matches!(block.launch_id(), 35 | 147 | 148 | 171)
                .then(|| block_color(block.launch_id(), block.variant().into()))
        };

        let tint = (packed & crate::terrain::VARIANT_TINT != 0)
            .then(|| crate::textures::variants::Tint::new(block));
        Self { tile, tint, solid }
    }
}

// Most inventory models need three sides. Wardrobe rotations also
// expose the neck, end grain or the underside of a hinged part.
fn surfaces(block: Block) -> usize {
    if block.is_head() {
        5
    } else if matches!(block.launch_id(), 58|235 | 4291..=4293 | 4377 | 4378 | 4394..=4397)
        || extra_grain(block)
    {
        4
    } else {
        3
    }
}

fn portrait_slots(block: Block) -> usize {
    let sides = surfaces(block);
    if block.launch_id() == 4328 && !block.pot_cracked() {
        sides + earthen::SHERDS.len()
    } else {
        sides
    }
}

// A placed variant can expose another side in the slot projection.
// Use the actual model here so a new pose needs no reserved tile range.
fn face_count(block: Block) -> usize {
    let shape = rustcraft_voxel::shape::item(block);
    // Reserve a separate writing surface without changing which plank
    // faces the pack must supply for a sign to be visible.
    let mut count = portrait_slots(block) + usize::from(block.is_sign());
    for part in crate::terrain::portable_parts(block, &shape) {
        for axis in 0..3 {
            let side = crate::terrain::part_face(block, part, axis, true);
            count = count.max(side as usize + 1);
        }
    }
    count
}

fn extra_grain(block: Block) -> bool {
    block.timber_axis() == Some(2) || block.is_barrel() && block.barrel_front()[2] != 0
}

// A custom pack may leave a pane rim, the bottom of an ordinary cube
// or the rotated beam end transparent. Keep the original visibility test
// on the source alpha even where a fallback fills a missing pixel.
fn required(block: Block, face: usize) -> bool {
    if matches!(block.launch_id(), 102 | 160) {
        face == 0
    } else if let Some(flat) = flat_icon_face(block) {
        face == flat as usize
    } else {
        face < portrait_slots(block) && face != 2 && (face != 3 || !extra_grain(block))
    }
}

#[derive(Default)]
struct Pages {
    sources: Vec<Option<Face>>,
    current: HashMap<Face, u32>,
}

impl Pages {
    // Every quad of a model uses one texture. Start a new page when
    // the model could outgrow the current one, including its extra sides.
    fn reserve(&mut self, count: usize) {
        let used = self.sources.len() % PAGE_TILES;
        if used + count > PAGE_TILES {
            self.sources
                .resize(self.sources.len() + PAGE_TILES - used, None);
            self.current.clear();
        } else if used == 0 {
            self.current.clear();
        }
    }
    fn slot(&mut self, face: Face) -> u32 {
        *self.current.entry(face).or_insert_with(|| {
            let id = self.sources.len() as u32;
            self.sources.push(Some(face));
            id
        })
    }
}

pub(super) struct Layout {
    pub sources: Vec<Option<Face>>,
    tiles: Vec<u32>,
    states: Vec<std::ops::Range<usize>>,
}

impl Layout {
    fn new() -> Self {
        let mut pages = Pages::default();
        let mut states = vec![0..0; STATES];
        let mut tiles = Vec::with_capacity(STATES * 3);
        // A banner draws all dyes in one mesh. A bed draws both halves,
        // planks and wool together. Keep their materials on the first page
        // even when the rest of the catalog grows past one texture.
        let composite =
            |&&b: &&Block| b.is_banner() || b.is_bed() || matches!(b, Block::Planks | Block::Wool);
        let blocks = Block::ALL.iter();
        for &block in blocks
            .clone()
            .filter(composite)
            .chain(blocks.filter(|b| !composite(b)))
        {
            let start = tiles.len();
            let count = face_count(block);
            pages.reserve(count);
            for side in 0..count {
                tiles.push(pages.slot(Face::new(block, side as u32)));
            }
            states[block as usize] = start..tiles.len();
        }
        Self {
            sources: pages.sources,
            tiles,
            states,
        }
    }

    pub fn tiles(&self, block: Block) -> &[u32] {
        &self.tiles[self.states[block as usize].clone()]
    }

    pub fn visibility(&self, painted: &[bool]) -> [bool; STATES] {
        let mut visible = [false; STATES];
        for &block in Block::ALL {
            visible[block as usize] = self
                .tiles(block)
                .iter()
                .enumerate()
                .all(|(i, &tile)| painted[tile as usize] || !required(block, i));
        }
        visible
    }
}

pub(super) fn layout() -> &'static Layout {
    static LAYOUT: OnceLock<Layout> = OnceLock::new();
    LAYOUT.get_or_init(Layout::new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item_art::{icon_address, icon_texel, page_size};

    #[test]
    fn every_projected_part_has_its_requested_face() {
        let map = layout();
        let mut missing = std::collections::BTreeSet::new();
        for &block in Block::ALL {
            for part in rustcraft_voxel::shape::item(block).parts() {
                let material = crate::terrain::part_material(block, part);
                for axis in 0..3 {
                    let face = crate::terrain::part_face(material, part, axis, true);
                    if face as usize >= map.tiles(material).len() {
                        missing.insert((material.launch_id(), face));
                    }
                }
            }
        }
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn every_pose_resolves_to_the_same_material_as_its_own_faces() {
        let map = layout();
        let mut used = vec![false; map.sources.len()];
        for &block in Block::ALL {
            let tiles = map.tiles(block);
            let page = icon_address(tiles[0] as usize).0;
            let [width, height] = page_size(map.sources.len(), page);
            if block.is_banner() || block.is_bed() || matches!(block, Block::Planks | Block::Wool) {
                assert_eq!(page, 0);
            }
            for (side, &slot) in tiles.iter().enumerate() {
                let id = slot as usize;
                let (p, local) = icon_address(id);
                assert_eq!(p, page, "{block:?} {side}");
                assert_eq!(map.sources[id], Some(Face::new(block, side as u32)));
                let (x, y) = icon_texel(local, 15, 15);
                assert!(x < width as u32 && y < height as u32);
                used[id] = true;
            }
        }
        for (active, src) in used.into_iter().zip(&map.sources) {
            assert_eq!(active, src.is_some());
        }
        // Material sharing should still matter when more blocks are added.
        assert!(map.sources.len() * 4 < map.tiles.len());
    }

    #[test]
    fn a_full_registry_of_distinct_triples_never_splits_a_model_across_pages() {
        let mut pages = Pages::default();
        for id in 0..=u32::from(u16::MAX) {
            pages.reserve(3);
            let mut page = None;
            for side in 0..3 {
                let key = Face {
                    tile: id * 3 + side,
                    tint: None,
                    solid: None,
                };
                let before = pages.sources.len();
                let addr = pages.slot(key);
                assert_eq!(before, addr as usize);
                assert_eq!(pages.slot(key), addr);
                let (p, local) = icon_address(before);
                assert_eq!(*page.get_or_insert(p), p);
                let (x, y) = icon_texel(local, 15, 15);
                assert!(x < 2048 && y < 2048);
            }
        }
    }

    #[test]
    fn a_larger_model_gets_all_its_materials_on_the_new_page() {
        let mut pages = Pages::default();
        let face = Face::new(Block::Stone, 0);
        assert_eq!(pages.slot(face), 0);
        pages.sources.resize(PAGE_TILES - 4, None);
        pages.reserve(5);
        assert_eq!(pages.slot(face) as usize, PAGE_TILES);
        pages.sources.resize(PAGE_TILES * 2, None);
        pages.reserve(3);
        assert_eq!(pages.slot(face) as usize, PAGE_TILES * 2);
    }
}
