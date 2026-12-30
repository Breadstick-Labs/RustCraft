//! Merge adjacent visible faces before uploading a column to the GPU.
use rustcraft_voxel::{Block, ChunkPos, Column, WIDTH, water};

// Cardinal sides first, then the corner neighbors used by the lighting solver.
pub(crate) fn neighbors(p: ChunkPos) -> [ChunkPos; 8] {
    [
        (-1, 0),
        (1, 0),
        (0, -1),
        (0, 1),
        (-1, -1),
        (1, -1),
        (-1, 1),
        (1, 1),
    ]
    .map(|(dx, dz)| ChunkPos {
        x: p.x.saturating_add(dx),
        z: p.z.saturating_add(dz),
    })
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub color: [f32; 3],
    pub tile: u32,
}

/// Input to the static quad packer. Keep world X and Z at full precision. Heights fit in
/// 1/256-block steps with one block of margin below the floor for models.
/// Unlike the moving actor format, no UVs are stored in the color channels.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ColumnVertex {
    xz: [f32; 2],
    color_light: [u8; 4],
    height: u16,
    material: u16,
    // CPU only. The quad packer moves this bit to the corner word.
    high_y: u32,
}
pub(crate) mod quad;
pub(crate) use quad::{ColumnLighting, ColumnMesh, ColumnQuad, Draws, Rectangle, column_quads};

/// The glass tint flag shares the water pass, packed just above
/// the nine atlas bits. Clear glass still cuts out its opaque rim.
fn translucent(material: u16) -> bool {
    let index = (material & 511) | ((material >> 3) & 3584);
    if u32::from(index) == crate::textures::channel::FIRST {
        return true;
    }
    if crate::textures::amber::TINTED.contains(&u32::from(index))
        || crate::textures::rime::ICE.contains(&u32::from(index))
    {
        return true;
    }
    match index / 3 {
        8 | 9 | 79 | 90 => true,
        20 | 102 => material & 512 != 0,
        _ => {
            crate::textures::garden::GEL.contains(&u32::from(index))
                || crate::textures::apiary::HONEY.contains(&u32::from(index))
        }
    }
}

impl ColumnVertex {
    pub(crate) fn translucent(&self) -> bool {
        translucent(self.material)
    }

    // See the column vertex entry point in voxel.wgsl and quad.rs.
    fn new([x, y, z]: [f32; 3], color: [f32; 3], tile: u32, light: u8, occlusion: u8) -> Self {
        debug_assert!((-129.0..383.0).contains(&y));
        let height = ((y + 1.) * 256.).round() as i32;
        let [r, g, b] = color.map(|v| (v * 255. + 0.5) as u8);
        let variant = (tile & VARIANT_TINT) >> 9;
        // Material bits 9, 10..11, 12..14 hold tint, occlusion, selector bank.
        // Bit 15 flags animated lids or piston heads, distinguished by atlas tile.
        let bank = ((tile >> 18) & 0x3000) | ((tile >> 3) & 0x4000);
        Self {
            xz: [x, z],
            color_light: [r, g, b, light],
            height: height as u16,
            material: ((tile & 511) | variant | (u32::from(occlusion) << 10) | bank) as u16,
            high_y: (height as u32 >> 16) & 1,
        }
    }

    fn fixed_y(self) -> i32 {
        let raw = i32::from(self.height) | ((self.high_y as i32) << 16);
        if raw >= 0x18000 { raw - 0x20000 } else { raw }
    }

    #[cfg(test)]
    fn position(self) -> [f32; 3] {
        [self.xz[0], self.fixed_y() as f32 / 256. - 1., self.xz[1]]
    }
}

// Moving vertices keep selector bits 0..8 and 9..10 at 0..8 and 30..31.
// Bit 17 holds selector bit 11. Light uses 9..16, tint and miniature
// use 18..19, and one-based motion indices use 20..29. See voxel.wgsl.
const LIGHT: u32 = 255 << 9;
pub(crate) const MOTION: u32 = 1023 << 20;
// There are 545 offsets. Reserve codes 1020..1023 for unsampled light
// (shader value 511). In that case the light byte holds the low eight
// motion bits, and the other two remain in the code. BRIGHT alone means no motion.
pub(crate) const BRIGHT: u32 = 1020 << 20;

pub(crate) const fn pack_tile(index: u32) -> u32 {
    assert!(index < 4095);
    (index & 511) | ((index & 1536) << 21) | ((index & 2048) << 6)
}

pub(crate) const fn tile_index(tile: u32) -> u32 {
    match (tile & 511) | ((tile >> 30) << 9) | ((tile >> 6) & 2048) {
        // Preserve the procedural-color sentinel through interpolation.
        4095 => 511,
        index => index,
    }
}

// Miniature blocks need object-space UVs even as they move and turn.
pub(crate) const MINIATURE: u32 = 1 << 19;
pub(crate) const VARIANT_TINT: u32 = 1 << 18;

// Shared by the world, carried models and inventory projection. For
// fronted blocks, slot 2 also supplies the plain back and side panels.
pub(crate) fn face_index(block: Block, axis: usize, positive: bool) -> u32 {
    if matches!(block.launch_id(), 4394..=4398) {
        return crate::textures::logic::face(block, axis, positive);
    }
    if let Some(pose) = block.automation() {
        return crate::textures::automation::face(pose, axis, positive);
    }
    if block.launch_id() == 4328 && axis == 1 && !positive {
        return 3;
    }
    if block.launch_id() == 4327 {
        if axis == 1 {
            return if positive { 1 } else { 3 };
        }
        let side = match (axis, positive) {
            (2, false) => 0,
            (0, true) => 1,
            (2, true) => 2,
            _ => 3,
        };
        return if side == block.storage_turn() { 0 } else { 2 };
    }
    if block.is_head() {
        return match (axis, positive) {
            (2, true) => 0,
            (1, true) => 1,
            (2, false) => 3,
            (1, false) => 4,
            _ => 2,
        };
    }
    if let Some((face, _, _)) = block.vault_state() {
        if axis == 1 {
            return if positive { 1 } else { 3 };
        }
        let front = [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]][face as usize];
        return if front[axis] == if positive { 1 } else { -1 } {
            0
        } else {
            2
        };
    }
    if let Some(statue) = block.copper_statue() {
        return crate::textures::effigy::face(statue, axis, positive);
    }
    if let Some((grain, _, _)) = block.heart() {
        return crate::textures::quarry::pillar_face(grain, axis);
    }
    if let Some(pores) = block.mushroom_pores() {
        let bit = 2 * axis + usize::from(positive);
        return if pores & (1 << bit) != 0 {
            2
        } else {
            u32::from(axis == 1)
        };
    }
    if block.shelf().is_some() {
        return match (axis, positive) {
            (1, false) => 3,
            (1, true) => 1,
            (0, _) => 2,
            _ => 0,
        };
    }
    if matches!(block.launch_id(), 4291..=4293) {
        return crate::textures::crafts::face(block, axis, positive);
    }
    if let Some((turn, _, _)) = block.dried_ghast_state() {
        return match (axis, positive) {
            (1, true) => 1,
            (2, false) if turn == 0 => 0,
            (0, true) if turn == 1 => 0,
            (2, true) if turn == 2 => 0,
            (0, false) if turn == 3 => 0,
            _ => 2,
        };
    }
    if block.is_barrel() {
        let front = block.barrel_front();
        return match front[axis] * if positive { 1 } else { -1 } {
            1 => 1,
            -1 => 2,
            // A north/south barrel runs down the V axis on horizontal faces.
            _ if axis == 1 && front[2] != 0 => 3,
            _ => 0,
        };
    }
    if matches!(block.launch_id(), 91 | 4256) {
        if axis == 1 {
            return if positive {
                1
            } else if block.launch_id() == 91 {
                2
            } else {
                3
            };
        }
        let mut facing = [0, 0, -1];
        for _ in 0..block.plant_turn().unwrap() {
            facing = [-facing[2], 0, facing[0]];
        }
        return if facing[axis] == if positive { 1 } else { -1 } {
            0
        } else {
            2
        };
    }
    if let Some(watch) = block.observer_face() {
        // Only positive faces are visible in the three-tile icon.
        // The far end (eyes or power port) takes the fourth selector.
        let arrow_axis = if watch[1] == 0 { 1 } else { 2 };
        if watch[axis] != 0 {
            return if positive { 0 } else { 3 };
        }
        return if axis == arrow_axis { 1 } else { 2 };
    }
    if matches!(block, Block::SmithingTable | Block::CraftingTable) {
        return match axis {
            0 => 0, // Hanging hammers face east and west.
            1 if positive => 1,
            1 => 3,
            _ => 2,
        };
    }
    if block.is_straw_bed() {
        // The three inventory faces show the side, top and cut end.
        // Reserve the fourth selector for the underside in the world.
        return match axis {
            1 if positive => 1,
            1 => 3,
            _ if block.bed_turn().unwrap().is_multiple_of(2) == (axis == 2) => 2,
            _ => 0,
        };
    }
    if let Some(direction) = block.timber_axis().or_else(|| block.root_axis()) {
        return match (direction, axis) {
            (2, 1) => 3, // Z beams keep vertical bark in the XZ plane
            (a, b) if a == b => {
                if positive {
                    1
                } else {
                    2
                }
            }
            _ => 0,
        };
    }
    if let Some((_, axis_of_grain)) = block.stone_pillar() {
        let face = crate::textures::quarry::pillar_face(axis_of_grain, axis);
        if matches!(block.launch_id(), 4224 | 4225 | 4228) {
            // The light sheets reserve separate positive and negative ends.
            return match face {
                1 if !positive => 2,
                2 => 3,
                _ => face,
            };
        }
        return face;
    }
    if let Some(facing) = block.glaze_turn() {
        return crate::textures::glaze::turn(facing, axis, positive);
    }
    let direction = if positive { 1 } else { -1 };
    if let Some(front) = block.device_front() {
        return match (block.launch_id(), front[axis] * direction) {
            (23, 1) => 0,
            (23, _) | (_, -1) => 2,
            (_, 1) => 1,
            _ => 0,
        };
    }
    if axis == 1 && !positive && matches!(block.launch_id(), 4294 | 4295) {
        return 3;
    }
    if axis == 1 {
        return if positive { 1 } else { 2 };
    }
    let front = match block.launch_id() {
        54 | 239..=241 => Some(block.chest_front()),
        23 | 86 | 95 => Some([0, 0, 1]),
        236 | 237 => block.hive_face(),
        4329 => block.sculk_input(),
        _ => block.furnace_front(),
    };
    if block.is_chest() && block.chest_side() != 0 && block.chest_front()[axis] == -direction {
        return 3; // continuous back panel
    }
    if front.is_some_and(|v| v[axis] != direction) {
        2
    } else {
        0
    }
}

/// Keep historical stair slots intact. New steps and walls use their source
/// for pack assignments, generated selectors and the palette tint.
pub(crate) fn masonry_surface(block: Block) -> Block {
    let block = block.infested_host().unwrap_or(block);
    // Small switches use their source board or metal at every scale,
    // including custom packs. No new art slots are required.
    match block.launch_id() {
        72 | 206 => return block.wood_kind().unwrap().planks,
        63 | 68 | 212 | 213 if block.is_inscription_addition() => {
            return block.wood_kind().unwrap().planks;
        }
        207 => return Block::GoldBlock,
        208 => return Block::IronBlock,
        _ => {}
    }
    if let Some(rock) = block.quarry_source() {
        rock
    } else if let Some(source) = block.wall_source() {
        source
    } else if matches!(block.launch_id(), 140 | 141 | 146 | 148 | 225 | 245) {
        block.stair().unwrap().source()
    } else {
        block
    }
}

fn slab_surface(block: Block) -> Block {
    // The launch slab IDs keep their original user-assigned faces.
    if matches!(block.launch_id(), 137 | 138 | 145 | 147 | 224 | 244 | 4153) {
        block.slab().unwrap().source
    } else {
        block
    }
}

pub(crate) fn face_tile(block: Block, face: u32) -> u32 {
    // Heads include a fifth face for the neck.
    if face >= 4 {
        return select_tile(block, face);
    }
    // Selectors depend only on the material state and face. Packs and looks
    // replace pixels in those slots. Rotated beams and glaze use slot three.
    use std::sync::OnceLock;
    static TILES: [[OnceLock<u32>; 4]; Block::ALL.len()] =
        [const { [const { OnceLock::new() }; 4] }; Block::ALL.len()];
    *TILES[block as usize][face as usize].get_or_init(|| select_tile(block, face))
}

fn select_tile(block: Block, face: u32) -> u32 {
    if matches!(block.launch_id(), 4399 | 4400) {
        return pack_tile(crate::textures::test_blocks::selector(block, face));
    }
    if matches!(block.launch_id(), 4394..=4398) {
        return pack_tile(crate::textures::logic::selector(block, face));
    }
    if let Some(selector) = crate::textures::indicators::selector(block) {
        return pack_tile(selector);
    }
    if matches!(block.launch_id(), 4382..=4384) {
        return pack_tile(crate::textures::passage::selector(block, face));
    }
    if let Some((_, bottom, _)) = block.scaffolding() {
        return pack_tile(crate::textures::scaffolding::selector(bottom, face));
    }
    if matches!(block.launch_id(), 4385..=4388) {
        return pack_tile(crate::textures::rime::selector(block));
    }
    if let Some(pose) = block.automation() {
        return pack_tile(crate::textures::automation::selector(
            block.launch_id(),
            pose,
            face,
        ));
    }
    if matches!(block.launch_id(), 4373..=4376) {
        return pack_tile(crate::textures::incubation::selector(block, face));
    }
    if block.is_shulker_box() {
        return pack_tile(crate::textures::shulker::tile(block.launch_id(), face));
    }
    if block.is_head() {
        return pack_tile(crate::textures::heads::selector(block.launch_id(), face));
    }
    if matches!(block.launch_id(), 4380 | 4381) {
        return pack_tile(crate::textures::channel::selector(block.launch_id(), face));
    }
    if let Some(tile) = crate::textures::sediment::selector(block, face) {
        return pack_tile(tile);
    }
    if matches!(block.launch_id(), 4329..=4334) {
        return pack_tile(crate::textures::sculk::selector(block, face));
    }
    if matches!(block.launch_id(), 4317..=4319) {
        return pack_tile(crate::textures::relic::selector(block, face));
    }
    if let Some(statue) = block.copper_statue() {
        return pack_tile(crate::textures::effigy::selector(statue, face));
    }
    if matches!(block.launch_id(), 4291..=4293) {
        return pack_tile(crate::textures::crafts::selector(block, face));
    }
    if matches!(block.launch_id(), 4284..=4287) {
        return pack_tile(crate::textures::sensors::selector(block, face));
    }
    if block.is_aquatic_plant() {
        return pack_tile(crate::textures::ocean::selector(block, face));
    }
    if let Some(tile) = crate::textures::power::selector(block, face) {
        return pack_tile(tile);
    }
    if let Some(banner) = block.banner() {
        return pack_tile(crate::textures::pennants::fabric(banner.color, face == 1));
    }
    if block.is_barrel() {
        let [x, y, z] = block.barrel_front();
        let slot = match face {
            1 if block.barrel_open() => 3,
            1 | 2 => face,
            3 if z > 0 => 5,
            3 => 0,
            _ if y < 0 => 5,
            _ if x + z > 0 => 4,
            _ if x + z < 0 => 6,
            _ => 0,
        };
        return pack_tile(crate::textures::staves::FIRST + slot);
    }
    if let Some((hanging, thickness)) = block.sulfur_spike() {
        return pack_tile(crate::textures::sulfur::spike(
            hanging,
            thickness,
            block.is_waterlogged(),
        ));
    }
    if let Some((hanging, thickness)) = block.pointed_dripstone() {
        return pack_tile(crate::textures::staves::spike(hanging, thickness));
    }
    let block = block.infested_host().unwrap_or(block);
    if let Some(tile) = crate::textures::ancient::selector(block, face) {
        return pack_tile(tile);
    }
    if let Some(tile) = crate::textures::orchard::tile(block, face) {
        return pack_tile(tile);
    }
    if matches!(block.launch_id(), 4288..=4290) {
        return pack_tile(crate::textures::village::selector(block, face));
    }
    if matches!(block.launch_id(), 4294 | 4295) {
        return pack_tile(crate::textures::kilns::selector(block, face));
    }
    if matches!(block.launch_id(), 4296..=4300) {
        return pack_tile(crate::textures::forge::selector(block, face));
    }
    if matches!(block.launch_id(), 4301..=4304) {
        return pack_tile(crate::textures::wild_growth::selector(block, face));
    }
    if let Some(tile) = crate::textures::pale::selector(block, face) {
        return pack_tile(tile);
    }
    if block.is_meadow() {
        let tile = crate::textures::meadow::selector(
            block.launch_id(),
            block.meadow_half().unwrap_or(false),
            block.flower_count().unwrap_or(1),
            block.plant_turn().unwrap_or(0),
        );
        return pack_tile(tile.expect("meadow state"));
    }
    if block.is_chest() && (block.launch_id() != 54 || block.chest_side() != 0) {
        return pack_tile(crate::textures::chests::tile(block, face));
    }
    if let Some(coral) = block.coral() {
        return pack_tile(crate::textures::reef::selector(coral));
    }
    if block.is_straw_bed() {
        let slot = match face {
            1 => 1 + 4 * block.bed_turn().unwrap() as u32,
            2 => 3,
            3 => 2,
            _ => 0,
        };
        return pack_tile(crate::textures::straw::selector(block.is_bed_head(), slot));
    }
    if face == 0 && block.lantern_hanging() == Some(true) {
        return pack_tile(crate::textures::fixtures::hanging(block.launch_id()).unwrap());
    }
    if let Some(bulb) = block.copper_bulb() {
        return pack_tile(crate::textures::bulb::selector(
            bulb.finish,
            bulb.lit,
            bulb.powered,
            face,
        ));
    }
    if block.chain_axis().is_some() {
        return pack_tile(crate::textures::chain::selector(block, face));
    }
    if block.is_copper_addition() {
        return pack_tile(crate::textures::copper::selector(block, face));
    }
    if matches!(block.launch_id(), 4327 | 4328) {
        return pack_tile(crate::textures::earthen::selector(block, face));
    }
    if block.bee_home() || block == Block::HoneyBlock {
        return pack_tile(crate::textures::apiary::selector(block, face));
    }
    if block.is_garden() {
        return pack_tile(crate::textures::lush::selector(block, face));
    }
    if block.is_flower_pot() {
        return pack_tile(crate::textures::pots::selector(face));
    }
    if block.launch_id() == 250 {
        return pack_tile(crate::textures::flora::selector(block.variant(), false));
    }
    if let Some(tile) =
        crate::textures::ores::selector(block.launch_id(), block.is_lit_redstone_ore(), face)
    {
        return pack_tile(tile);
    }
    if let Some(tile) = crate::textures::prism::selector(block.launch_id(), face) {
        return pack_tile(tile);
    }
    if let Some(tile) = crate::textures::finishes::selector(block.launch_id(), face) {
        return pack_tile(tile);
    }
    if let Some(tile) = crate::textures::resources::selector(block.launch_id(), face) {
        return pack_tile(tile);
    }
    if let Some(tile) = crate::textures::earth::selector(block) {
        return pack_tile(tile);
    }
    if block.is_quarry() {
        return pack_tile(crate::textures::quarry::selector(block, face));
    }
    if let Some(tile) = crate::textures::garden::selector(block, face) {
        return pack_tile(tile);
    }
    if face < 3 && block.brewing_wells().is_some_and(|wells| wells != 0) {
        return pack_tile(brewing::selector(face));
    }
    if block.launch_id() == 210 {
        return pack_tile(crate::textures::hopper::FIRST + face.min(2));
    }
    if block.launch_id() == 149 {
        return pack_tile(stonecutter::selector(block, face));
    }
    let block = masonry_surface(block);
    if let Some(tile) = crate::textures::masonry::selector(block, face) {
        return pack_tile(tile);
    }
    // Petrified oak shares the editable plank texture. Retain its
    // identity here so the built-in pack can show the mineral veins.
    let block = if block.launch_id() == 4153 {
        block
    } else {
        slab_surface(block)
    };
    if let Some(tile) = crate::textures::timber::board_selector(block, face) {
        return pack_tile(tile);
    }
    if let Some(tile) = crate::textures::joinery::selector(block, face) {
        return pack_tile(tile);
    }
    if let Some(tile) = crate::textures::canopy::selector(block, face) {
        return pack_tile(tile);
    }
    if let Some(tile) = crate::textures::timber::selector(block, face) {
        return pack_tile(tile);
    }
    if block.launch_id() == 235 {
        return crate::textures::glaze::selector(block, face);
    }
    if let Some(i) = crate::textures::variants::index(block, face) {
        return crate::textures::variants::START + i;
    }
    source_tile(block, face)
}

// A pack assigns faces to the base material. Some variants use an
// additional row of pixels prepared when the pack is selected.
pub(crate) fn source_tile(block: Block, face: u32) -> u32 {
    if matches!(block.launch_id(), 4399 | 4400) {
        return crate::textures::test_blocks::source(block.launch_id(), face);
    }
    if matches!(block.launch_id(), 4394..=4398) {
        return crate::textures::logic::source(block.launch_id(), face);
    }
    if block.is_air() || matches!(block.launch_id(), 4389..=4391) {
        return 0;
    }
    if block.scaffolding().is_some() {
        return crate::textures::scaffolding::source(face);
    }
    if block.is_shulker_box() {
        return 54 * 3 + face.min(2);
    }
    if matches!(block.launch_id(), 4380 | 4381) {
        return crate::textures::channel::source(block.launch_id(), face);
    }
    if let Some(host) = block.brush_host() {
        return u32::from(host.launch_id()) * 3 + face.min(2);
    }
    if matches!(block.launch_id(), 4329..=4334) {
        return crate::textures::sculk::SOURCE;
    }
    if block.is_head() {
        return crate::textures::heads::source(block.launch_id(), face);
    }
    if matches!(block.launch_id(), 4317..=4319) {
        return crate::textures::relic::source(block.launch_id());
    }
    if matches!(block.launch_id(), 4291..=4293) {
        return crate::textures::crafts::source(block, face);
    }
    if matches!(block.launch_id(), 4284..=4287) {
        return crate::textures::sensors::source(block.launch_id(), face);
    }
    if block.is_aquatic_plant() {
        return crate::textures::ocean::source(block.launch_id());
    }
    if let Some(tile) = crate::textures::power::selector(block, face) {
        return crate::textures::power::source(tile);
    }
    if block.is_banner() {
        return crate::textures::pennants::SOURCE;
    }
    let block = block.infested_host().unwrap_or(block);
    if matches!(block.launch_id(), 4253..=4256 | 4273 | 4274) {
        return crate::textures::orchard::source(block.launch_id(), face);
    }
    if matches!(block.launch_id(), 4288..=4290) {
        return crate::textures::village::source(block.launch_id(), face);
    }
    if matches!(block.launch_id(), 4294 | 4295) {
        return crate::textures::kilns::source(block, face);
    }
    if matches!(block.launch_id(), 4301..=4304) {
        return crate::textures::wild_growth::source(block.launch_id());
    }
    if let Some(coral) = block.coral() {
        return crate::textures::reef::source(crate::textures::reef::selector(coral));
    }
    if block.is_straw_bed() {
        return crate::textures::straw::source(face);
    }
    if block.copper_statue().is_some() {
        return crate::textures::effigy::SOURCE;
    }
    if block.copper_bulb().is_some() {
        return crate::textures::bulb::SOURCE;
    }
    if block.chain_axis().is_some() {
        use crate::textures::chain;
        return chain::source(chain::selector(block, face));
    }
    if block.is_copper_addition() {
        use crate::textures::copper;
        return copper::source(copper::selector(block, face));
    }
    if block.is_garden() {
        return crate::textures::lush::source(crate::textures::lush::selector(block, face));
    }
    if block.is_flower_pot() {
        return crate::textures::pots::source(face);
    }
    if matches!(block.launch_id(), 4327 | 4328) {
        return crate::textures::earthen::source(block.launch_id(), face);
    }
    if block.launch_id() == 250 {
        return crate::textures::flora::source(block.variant());
    }
    if matches!(block.launch_id(), 4382..=4384) {
        return crate::textures::passage::source(block.launch_id(), face);
    }
    if matches!(block.launch_id(), 4367..=4371) {
        return crate::textures::ancient::source(block.launch_id());
    }
    if matches!(block.launch_id(), 4305..=4308) {
        return crate::textures::pale::source(block.launch_id(), face);
    }
    if block.is_meadow() {
        return crate::textures::meadow::source(block.launch_id());
    }
    if matches!(block.launch_id(), 4111..=4121) {
        return crate::textures::prism::source(block.launch_id(), face);
    }
    if matches!(block.launch_id(), 4122..=4152 | 4154..=4162 | 4171 | 4172 | 4174..=4186 | 4200..=4239 | 4246..=4252 | 4354..=4366 | 4373..=4378 | 4385..=4388)
    {
        return crate::textures::finishes::source(block.launch_id(), face);
    }
    if matches!(block.launch_id(), 4103..=4110) {
        return crate::textures::ores::source(block.launch_id(), face);
    }
    if matches!(block.launch_id(), 4096..=4102) {
        return crate::textures::resources::source(block.launch_id(), face);
    }
    if crate::textures::earth::selector(block).is_some() {
        return crate::textures::earth::source(block, face);
    }
    if block.is_quarry() {
        return crate::textures::quarry::source(block, face);
    }
    if let Some(tile) = crate::textures::garden::selector(block, face) {
        return crate::textures::garden::source(tile);
    }
    let block = masonry_surface(block);
    if let Some(tile) = crate::textures::masonry::selector(block, face) {
        return crate::textures::masonry::source(tile);
    }
    let block = slab_surface(block);
    if let Some(tile) = crate::textures::joinery::selector(block, face) {
        return crate::textures::joinery::source(tile);
    }
    match block.launch_id() {
        0 => return 0,
        4296..=4300 => return crate::textures::forge::source(block.launch_id(), face),
        58 if face == 3 => return source_tile(Block::Planks, 2),
        149 => return [126, 3, 15][face as usize],
        210 => return crate::textures::hopper::source(face.min(2)),
        239..=241 => return 54 * 3 + face.min(2),
        247 => return source_tile(Block::Planks, face),
        248 => return source_tile(Block::Wool, face),
        236..=238 => return crate::textures::apiary::source(block, face),
        154..=158 => {
            return crate::textures::canopy::ground_source(
                crate::textures::canopy::selector(block, face).unwrap(),
            );
        }
        17 | 151..=153 => {
            if let Some(tile) = crate::textures::timber::selector(block, face) {
                return crate::textures::timber::source(tile);
            }
        }
        159 | 172 => return VARIANT_TINT | (82 * 3 + face),
        160 => return VARIANT_TINT | (102 * 3 + face),
        253 => return VARIANT_TINT | (20 * 3 + face),
        235 => return crate::textures::glaze::CLAY,
        251 => return VARIANT_TINT | 1,
        252 => return VARIANT_TINT | 2,
        _ => {}
    }
    if block.is_upper_door() && face == 0 {
        return u32::from(block.launch_id()) * 3 + 1;
    }
    if matches!(block.launch_id(), 43 | 44) && block.variant() != 0 {
        let material = [0, 24, 5, 4, 45, 98][block.variant() as usize];
        return material * 3 + face;
    }
    // Carpet shares the installed wool faces and dye tint, including white.
    let material = if block.launch_id() == 171 {
        35
    } else {
        block.launch_id()
    };
    (u32::from(material) * 3 + face)
        | if (block.variant() != 0 && !(block.launch_id() == 26 && face == 2))
            || block.launch_id() == 123
        {
            VARIANT_TINT
        } else {
            0
        }
}
impl Vertex {
    // Carry object-space UVs through the wrist and pickup transforms.
    // A negative third channel tags an RGB8 fallback encoded exactly
    // in one float, keeping the existing moving vertex stride. See
    // moving_surface in voxel.wgsl and the inventory character preview.
    pub(crate) fn project_face(&mut self, axis: usize) {
        let [x, y, z] = self.pos;
        let [u, v] = match axis {
            0 => [z, y],
            1 => [x, 16. - z],
            _ => [x, y],
        };
        self.set_uv([u / 16., v / 16.]);
    }

    pub(crate) fn set_uv(&mut self, [u, v]: [f32; 2]) {
        let [r, g, b] = self.color.map(|c| (c * 255. + 0.5) as u8);
        let packed = u32::from_le_bytes([r, g, b, 0]);
        self.color = [u, v, -1. - packed as f32];
    }

    // The CPU painters also need the fallback when a material is
    // missing from a pack. UVs occupy the first two channels in that case.
    pub(crate) fn fallback_color(&self) -> [f32; 3] {
        if self.color[2] < 0. {
            let [r, g, b, _] = ((-self.color[2] - 1.) as u32).to_le_bytes();
            [r, g, b].map(|v| f32::from(v) / 255.)
        } else {
            self.color
        }
    }

    pub(crate) fn set_motion(&mut self, index: u32) {
        debug_assert!(index < BRIGHT >> 20);
        if self.tile & BRIGHT == BRIGHT {
            self.tile = (self.tile & !(MOTION | LIGHT))
                | BRIGHT
                | ((index >> 8) << 20)
                | ((index & 255) << 9);
        } else {
            self.tile = (self.tile & !MOTION) | (index << 20);
        }
    }

    pub fn light(&mut self, packed: u8) {
        // Relighting a bright face restores the ordinary motion field.
        if self.tile == u32::MAX {
            self.tile = 511 | VARIANT_TINT | MINIATURE;
        } else if self.tile & BRIGHT == BRIGHT {
            let index = (((self.tile >> 20) & 3) << 8) | ((self.tile >> 9) & 255);
            self.tile = (self.tile & !MOTION) | (index << 20);
        }
        self.tile = (self.tile & !LIGHT) | (u32::from(packed) << 9);
    }
}

// Pigment for the pale wool tile. Dyed surfaces pick up the tile's
// luminance in the same way in the inventory and in the world. Keep
// these separate from the dyes used to decorate glass and bedding.
pub(crate) const FLEECE: [[u8; 3]; 16] = [
    [234, 237, 235],
    [188, 88, 16],
    [146, 51, 141],
    [42, 132, 169],
    [196, 153, 26],
    [85, 142, 20],
    [187, 106, 132],
    [47, 52, 56],
    [108, 109, 102],
    [16, 103, 110],
    [92, 32, 132],
    [39, 43, 119],
    [88, 55, 30],
    [64, 84, 21],
    [128, 30, 25],
    [23, 25, 30],
];

#[test]
fn iron_chain_keeps_the_pack_grain_with_a_cool_dark_tint_on_every_axis() {
    let dark = crate::textures::chain::sheet(&image::RgbaImage::from_pixel(
        256,
        384,
        image::Rgba([32, 32, 32, 255]),
    ));
    let light = crate::textures::chain::sheet(&image::RgbaImage::from_pixel(
        256,
        384,
        image::Rgba([220, 220, 220, 255]),
    ));
    let mut count = 0;
    for &block in Block::ALL {
        if block.launch_id() != 214 {
            continue;
        }
        count += 1;
        for face in 0..3 {
            let tile = crate::textures::chain::selector(block, face);
            assert_eq!(face_tile(block, face), pack_tile(tile));
            let source = crate::textures::chain::source(tile);
            assert_eq!(source_tile(block, face), source);
            assert_eq!(source / 3, 42);
        }
        for axis in 0..3 {
            let slot = crate::textures::chain::index(tile_index(face_tile(block, axis))).unwrap();
            let loc = (slot % 16 * 16 + 7, slot / 16 * 16 + 7);
            let [r, g, b, a] = light[loc].0;
            assert!(dark[loc][0] < r && r < g && g < b && b < 128);
            assert_eq!(a, 255);
        }
    }
    assert_eq!(count, 6);
}

pub(crate) fn color(block: Block, axis: usize, positive: bool) -> [f32; 3] {
    let wall = block.is_wall();
    let block = block.brush_host().unwrap_or(block);
    let block = slab_surface(masonry_surface(block));
    let variant = block.variant() as usize;
    let mut rgb = match block {
        b if matches!(b.launch_id(), 4389..=4391) => [1.; 3],
        b if b.is_air() => [0.; 3],
        b if b.scaffolding().is_some() => {
            crate::textures::scaffolding::PIGMENT.map(|v| f32::from(v) / 255.)
        }
        b if b.is_shulker_box() => {
            crate::textures::shulker::pigment(b.launch_id()).map(|v| f32::from(v) / 255.)
        }
        b if matches!(b.launch_id(), 4329..=4334) => {
            if b.sculk_active() {
                [0.08, 0.47, 0.52]
            } else {
                [0.046, 0.15, 0.19]
            }
        }
        b if b.is_head() => {
            crate::textures::heads::pigment(b.launch_id()).map(|v| f32::from(v) / 255.)
        }
        b if b.is_banner() => {
            FLEECE[usize::from(b.banner().unwrap().color)].map(|v| f32::from(v) / 255.)
        }
        b if matches!(b.launch_id(), 4253..=4256 | 4273 | 4274) => {
            crate::textures::orchard::pigment(b.launch_id()).map(|c| f32::from(c) / 255.)
        }
        b if b.is_garden() => match b.launch_id() {
            182..=184 => [0.48, 0.32, 0.21],
            185 => [0.66, 0.51, 0.26],
            187 | 189 | 190 => [0.45, 0.49, 0.46],
            192 | 194 => [0.42, 0.49, 0.22],
            195 | 198 => [0.52, 0.34, 0.21],
            196 => [0.84, 0.31, 0.60],
            200 | 201 => [0.49, 0.64, 0.19],
            _ => [0.31, 0.43, 0.15],
        },
        b if matches!(b.launch_id(), 4399 | 4400) => {
            crate::textures::test_blocks::pigment(b.launch_id()).map(|c| f32::from(c) / 255.)
        }
        b if matches!(b.launch_id(), 4394..=4398) => {
            crate::textures::logic::pigment(b.launch_id()).map(|c| f32::from(c) / 255.)
        }
        b if matches!(b.launch_id(), 4380 | 4381) => {
            crate::textures::channel::pigment(b.launch_id()).map(|c| f32::from(c) / 255.)
        }
        b if matches!(b.launch_id(), 4317..=4319) => {
            crate::textures::relic::pigment(b.launch_id()).map(|c| f32::from(c) / 255.)
        }
        b if matches!(b.launch_id(), 4291..=4293) => {
            crate::textures::crafts::pigment(b.launch_id()).map(|v| f32::from(v) / 255.)
        }
        b if matches!(b.launch_id(), 4294 | 4295) => {
            crate::textures::kilns::pigment(b.launch_id()).map(|v| f32::from(v) / 255.)
        }
        b if b.is_straw_bed() => crate::textures::straw::pigment().map(|v| f32::from(v) / 255.),
        b if b.copper_statue().is_some() => {
            crate::textures::effigy::pigment(b.launch_id()).map(|c| f32::from(c) / 255.)
        }
        b if b.copper_bulb().is_some() => {
            let bulb = b.copper_bulb().unwrap();
            crate::textures::bulb::pigment(bulb.finish, bulb.lit).map(|c| f32::from(c) / 255.)
        }
        b if b.is_copper_chain() => crate::textures::chain::pigment(b).map(|c| f32::from(c) / 255.),
        b if b.is_copper_addition() => {
            crate::textures::copper::pigment(b).map(|c| f32::from(c) / 255.)
        }
        b if b.launch_id() == 210 => [0.245, 0.249, 0.265],
        b if b.coral().is_some() => {
            crate::textures::reef::palette(b.variant())[3].map(|v| f32::from(v) / 255.)
        }
        b if b.launch_id() == 236 => [0.88, 0.63, 0.23],
        b if b.launch_id() == 237 => [0.69, 0.49, 0.31],
        Block::HoneyBlock => [0.93, 0.56, 0.13],
        b if b.is_joinery() => crate::textures::joinery::pigment(b),
        b if matches!(b.launch_id(), 4367..=4371) => {
            crate::textures::ancient::pigment(b.launch_id()).map(|x| f32::from(x) / 255.)
        }
        b if matches!(b.launch_id(), 4305..=4308) => {
            crate::textures::pale::pigment(b.launch_id()).map(|x| f32::from(x) / 255.)
        }
        b if matches!(b.launch_id(), 75 | 76 | 4275..=4277) => {
            crate::textures::power::pigment(b).map(|x| f32::from(x) / 255.)
        }
        b if matches!(b.launch_id(), 4284..=4287) => {
            crate::textures::sensors::pigment(b.launch_id()).map(|x| f32::from(x) / 255.)
        }
        b if matches!(b.launch_id(), 4288..=4290) => {
            crate::textures::village::pigment(b.launch_id()).map(|v| f32::from(v) / 255.)
        }
        b if matches!(b.launch_id(), 4301..=4304) => {
            crate::textures::wild_growth::pigment(b).map(|x| f32::from(x) / 255.)
        }
        b if b.is_meadow() => {
            crate::textures::meadow::pigment(b.launch_id()).map(|x| f32::from(x) / 255.)
        }
        b if b.launch_id() == 250 => {
            crate::textures::flora::pigment(b.variant()).map(|v| f32::from(v) / 255.)
        }
        b if matches!(b.launch_id(), 4327 | 4328) => {
            crate::textures::earthen::pigment(b.launch_id()).map(|v| f32::from(v) / 255.)
        }
        b if b.is_flower_pot() => crate::textures::pots::pigment().map(|v| f32::from(v) / 255.),
        b if matches!(b.launch_id(), 4111..=4121) => {
            crate::textures::prism::pigment(b.launch_id()).map(|v| f32::from(v) / 255.)
        }
        b if b.is_aquatic_plant() => {
            crate::textures::ocean::pigment(b.launch_id()).map(|v| f32::from(v) / 255.)
        }
        b if matches!(b.launch_id(), 4122..=4152 | 4154..=4162 | 4171 | 4172 | 4174..=4186 | 4200..=4239 | 4246..=4252 | 4354..=4366 | 4373..=4378 | 4385..=4388) => {
            crate::textures::finishes::pigment(b.launch_id()).map(|v| f32::from(v) / 255.)
        }
        b if matches!(b.launch_id(), 4103..=4110) => {
            crate::textures::ores::pigment(b.launch_id()).map(|v| f32::from(v) / 255.)
        }
        b if matches!(b.launch_id(), 4096..=4102) => {
            crate::textures::resources::pigment(b.launch_id()).map(|v| f32::from(v) / 255.)
        }
        b if crate::textures::earth::selector(b).is_some() => {
            crate::textures::earth::pigment(b).map(|v| f32::from(v) / 255.)
        }
        b if b.is_quarry() => crate::textures::quarry::pigment(b).map(|v| f32::from(v) / 255.),
        // A distant or missing face still identifies the wall material.
        Block::Bricks if wall => [0.66, 0.37, 0.28],
        Block::Sandstone if wall => [0.86, 0.76, 0.55],
        Block::MossyCobblestone if wall => [0.36, 0.43, 0.30],
        Block::Grass if axis == 1 && positive => [0.38, 0.54, 0.23],
        Block::Grass | Block::Dirt => [0.54, 0.37, 0.24],
        Block::Stone => [0.48, 0.48, 0.49],
        Block::EndStone => [0.90, 0.87, 0.64],
        Block::Obsidian => [0.082, 0.055, 0.13],
        b if matches!(b.launch_id(), 4382..=4384) => {
            crate::textures::passage::pigment(b.launch_id()).map(|c| f32::from(c) / 255.)
        }
        b if b.launch_id() == 120 => [0.25, 0.44, 0.36],
        Block::EndPortal => [0.045, 0.085, 0.13],
        Block::DragonEgg => [0.15, 0.09, 0.21],
        Block::Bedrock => [0.25, 0.26, 0.27],
        Block::CoalOre => [0.35, 0.35, 0.34],
        Block::Sand => [0.89, 0.82, 0.63],
        Block::Gravel => [0.52, 0.49, 0.50],
        Block::Water => [0.22, 0.52, 0.64],
        Block::Log => [0.41, 0.29, 0.17],
        Block::Leaves | Block::PlacedLeaves => [0.24, 0.45, 0.19],
        _ => match block.launch_id() {
            123 => {
                let strength = f32::from(block.emission()) / 15.;
                [
                    0.18 + strength * 0.42,
                    0.34 + strength * 0.65,
                    0.41 + strength * 0.45,
                ]
            }
            4 => [0.47, 0.46, 0.48],
            48 => [0.40, 0.44, 0.35],
            78 | 80 => [0.89, 0.94, 0.97],
            151..=153 => crate::textures::timber::pigment(block),
            154 | 155 => [0.29, 0.22, 0.14],
            156 => [0.25, 0.22, 0.24],
            157 if variant == 4 => [1., 0.71, 0.35],
            157 if variant == 1 || variant == 3 => [0.06, 0.50, 0.45],
            158 if matches!(variant, 1 | 3 | 4 | 6) => [0.01, 0.61, 0.56],
            157 | 158 => [0.55, 0.08, 0.13],
            5 | 53 | 85 => [0.69, 0.50, 0.28],
            58 if axis == 1 => [0.64, 0.43, 0.18],
            58 => [0.45, 0.27, 0.13],
            50 | 89 | 91 => [1.0, 0.82, 0.39],
            61 | 62 => [0.32, 0.34, 0.34],
            26 => [0.7, 0.18, 0.16],
            35 | 171 => FLEECE[usize::from(block.variant())].map(|v| f32::from(v) / 255.),
            160 | 253 => {
                crate::item_art::DYES[usize::from(block.variant())].map(|v| f32::from(v) / 255.)
            }
            159 | 172 => crate::textures::glaze::FIRED[if block.launch_id() == 172 {
                16
            } else {
                usize::from(block.variant())
            }]
            .map(|v| f32::from(v) / 255.),
            id @ (235 | 251 | 252) => {
                crate::textures::concrete::pigment(id, block.variant()).map(|v| f32::from(v) / 255.)
            }
            10 | 11 => [0.97, 0.38, 0.07],
            8 => [0.22, 0.52, 0.64],
            20 | 79 | 102 => [0.61, 0.82, 0.91],
            14 | 41 => [0.83, 0.68, 0.23],
            15 | 42 => [0.74, 0.67, 0.57],
            214 => [0.225, 0.245, 0.31],
            56 | 57 => [0.29, 0.79, 0.76],
            87 | 112 | 135 | 136 => [0.46, 0.23, 0.23],
            130..=132 => [0.86, 0.76, 0.55],
            133 => [0.84, 0.83, 0.61],
            134 => [0.55, 0.15, 0.17],
            6 | 31 | 59 | 106 | 180 => [0.37, 0.59, 0.18],
            181 => [0.35, 0.71, 0.31],
            51 => [1., 0.49, 0.12],
            _ => [0.55, 0.54, 0.50],
        },
    };
    if variant != 0 {
        rgb = match block.launch_id() {
            5 | 17 if (3..12).contains(&variant) => crate::textures::timber::pigment(block),
            5 if variant == 1 => [0.45, 0.29, 0.18],
            5 if variant == 2 => [0.86, 0.76, 0.51],
            26 => crate::item_art::quilt(variant as u8).map(|v| f32::from(v) / 255.),
            17 if variant == 2 => [0.84, 0.81, 0.69],
            17 => [0.38, 0.28, 0.17],
            6 | 18 if variant >= 3 => crate::textures::canopy::pigment(block),
            18 if variant == 2 => [0.50, 0.66, 0.26],
            18 => [0.19, 0.44, 0.32],
            6 if variant == 2 => [0.42, 0.59, 0.27],
            6 => [0.22, 0.39, 0.27],
            31 if variant == 2 => [0.21, 0.43, 0.28],
            31 => [0.38, 0.59, 0.23],
            98 if variant == 1 => [0.38, 0.49, 0.32],
            98 => [0.45, 0.44, 0.43],
            43 | 44 => [
                [0.55, 0.55, 0.53],
                [0.86, 0.76, 0.55],
                [0.75, 0.55, 0.31],
                [0.54, 0.55, 0.51],
                [0.66, 0.37, 0.28],
                [0.57, 0.59, 0.56],
            ][variant],
            _ => rgb,
        }
    }
    let shade = match (axis, positive) {
        (1, true) => 1.0,
        (1, false) => 0.56,
        (0, true) | (2, false) => 0.86,
        _ => 0.73,
    };
    rgb.map(|c| c * shade)
}

#[test]
fn every_barrel_has_one_openable_end_one_base_and_four_stave_faces() {
    use crate::textures::staves::FIRST;
    for turn in 0..6 {
        let shut = Block::Barrel.barrel_pose(turn, false);
        let open = Block::Barrel.barrel_pose(turn, true);
        let mut counts = [0u8; 3];
        for (axis, direction) in shut.barrel_front().into_iter().enumerate() {
            for positive in [false, true] {
                let tile =
                    |block| tile_index(face_tile(block, face_index(block, axis, positive))) - FIRST;
                let (a, b) = (tile(shut), tile(open));
                match direction * if positive { 1 } else { -1 } {
                    1 => {
                        assert_eq!((a, b), (1, 3));
                        counts[0] += 1;
                    }
                    -1 => {
                        assert_eq!((a, b), (2, 2));
                        counts[1] += 1;
                    }
                    _ => {
                        assert_eq!(a, b);
                        assert!(matches!(a, 0 | 4..=6));
                        counts[2] += 1;
                    }
                }
            }
        }
        assert_eq!(counts, [1, 1, 4]);
    }
}

#[test]
fn tapered_spikes_preserve_tip_direction_width_and_mineral_in_the_atlas() {
    let mut tiles = std::collections::BTreeSet::new();
    for wet in [false, true] {
        for hanging in [false, true] {
            for width in 0..5 {
                let stone = Block::dripstone(hanging, width, wet);
                let sulfur = Block::spike(hanging, width, wet);
                for block in [stone, sulfur] {
                    assert!(plant(block));
                    let tile = tile_index(face_tile(block, 0));
                    assert_eq!(tile, tile_index(face_tile(block, 1)));
                    let expected = if block == stone {
                        crate::textures::staves::spike(hanging, width)
                    } else {
                        crate::textures::sulfur::spike(hanging, width, wet)
                    };
                    assert_eq!(tile, expected);
                    tiles.insert(tile);
                }
            }
        }
    }
    assert_eq!(tiles.len(), 30);
}

#[test]
fn tideglass_keeps_sixteen_distinct_tints_in_the_packed_column_mesh() {
    for face in 0..3 {
        let mut previous = 0;
        for power in 0..=15 {
            let b = Block::tideglass(power);
            let vertex = ColumnVertex::new(
                [0.; 3],
                color(b, face as usize, true),
                face_tile(b, face),
                b.emission(),
                0,
            );
            assert_eq!(u32::from(vertex.material & 511), 123 * 3 + face);
            assert_ne!(vertex.material & 512, 0, "missing variant tint");
            assert_eq!(vertex.color_light[3], power);
            assert!(vertex.color_light[1] > previous, "power={power}");
            previous = vertex.color_light[1];
        }
    }
}

// Thin cutouts need two diagonals, each visible from both sides.
pub(crate) const fn plant(b: Block) -> bool {
    b.is_meadow()
        || matches!(b.launch_id(), 4367..=4371)
        || b.spike_profile().is_some()
        || b.amethyst_facing().is_some()
        || b.ice_crystal_facing().is_some()
        || matches!(
            b.launch_id(),
            6 | 30..=32 | 37..=40 | 51 | 59 | 83 | 104..=106 | 115 | 124 | 158 | 180 | 190 | 195 | 197 | 199 | 215 | 250 | 4233 | 4253 | 4255 | 4273 | 4274 | 4305 | 4306
        )
}
#[cfg(test)]
fn foliage(out: &mut Vec<ColumnVertex>, pos: ChunkPos, p: [i32; 3], block: Block, light: u8) {
    foliage_at(out, pos, p, block, light, &|_| Block::Air);
}

fn foliage_at(
    out: &mut Vec<ColumnVertex>,
    pos: ChunkPos,
    p: [i32; 3],
    block: Block,
    light: u8,
    read: &impl Fn([i32; 3]) -> Block,
) {
    let base = [
        pos.x * WIDTH as i32 + p[0],
        p[1],
        pos.z * WIDTH as i32 + p[2],
    ];
    if block.fire_age().is_some() || block == Block::SoulFire {
        if block == Block::SoulFire
            || !resin::flame(out, base, block, light, |d| {
                read(std::array::from_fn(|i| p[i] + d[i]))
            })
        {
            resin::blaze(out, base, block, light);
        }
        return;
    }

    if block == Block::Vines {
        resin::hanging(out, base, light, |d| {
            read(std::array::from_fn(|i| p[i] + d[i]))
        });
        return;
    }
    if block.vine_faces() != 0 {
        resin::append(out, base, block, light);
        return;
    }
    if let Some(normal) = block
        .amethyst_facing()
        .or_else(|| block.ice_crystal_facing())
    {
        // Two intersecting sheets share the support plane and point away
        // from it. A wall growth uses Y as one of its two transverse axes.
        let (axis, u, v, turn) = match normal {
            [0, 1, 0] => (1, 0, 2, 0),
            [0, -1, 0] => (1, 0, 2, 1),
            [1, 0, 0] => (0, 2, 1, 2),
            [-1, 0, 0] => (0, 2, 1, 3),
            [0, 0, 1] => (2, 0, 1, 4),
            [0, 0, -1] => (2, 0, 1, 5),
            _ => unreachable!(),
        };
        let tile = if block.ice_crystal_facing().is_some() {
            face_tile(block, 0)
        } else {
            pack_tile(crate::textures::geodes::oriented(block.launch_id(), turn))
        };
        let tint = color(block, axis, normal[axis] > 0);
        for mirror in [0, 1] {
            for i in [0, 1, 2, 3, 3, 2, 1, 0] {
                let mut corner = base;
                corner[axis] += i32::from(i >= 2) ^ i32::from(normal[axis] < 0);
                let across = i32::from(i == 1 || i == 2);
                corner[u] += across;
                corner[v] += across ^ mirror;
                out.push(ColumnVertex::new(
                    corner.map(|n| n as f32),
                    tint,
                    tile,
                    light,
                    0,
                ));
            }
        }
        return;
    }
    if block.flower_count().is_some() || block == Block::SunflowerUpper {
        meadow::append(out, base, block, light);
        return;
    }
    let mut tile = face_tile(block, 0);
    if let Some((down, _)) = block.icicle() {
        let dy = if down { 1 } else { -1 };
        let anchor = read([p[0], p[1] + dy, p[2]]);
        if rustcraft_voxel::shape::full_face(anchor, [0, dy, 0]) {
            tile = pack_tile(crate::textures::rime::selector(block) + 12);
        }
    }
    let mut color = color(block, 1, true);
    if matches!(block.launch_id(), 4273 | 4274) {
        // Match the bent leader to its neighbor and cross it with the leaf
        // spray. Both faces meet farmland one texel below the cell.
        let along_x = block.plant_turn().unwrap() % 2 == 1;
        for (across, material, height) in [
            (along_x, tile, 10.),
            (
                !along_x,
                pack_tile(crate::textures::orchard::LEAVES_TILE),
                6.,
            ),
        ] {
            for i in [0, 1, 2, 3, 3, 2, 1, 0] {
                let t = f32::from(i == 1 || i == 2);
                let (x, z) = if across { (t, 0.5) } else { (0.5, t) };
                let y = if i >= 2 { height } else { -1. };
                out.push(ColumnVertex::new(
                    [
                        base[0] as f32 + x,
                        base[1] as f32 + y / 16.,
                        base[2] as f32 + z,
                    ],
                    color,
                    material,
                    light,
                    0,
                ));
            }
        }
        return;
    }
    let mut y = [0., 1.];
    if matches!(block.launch_id(), 104 | 105) {
        let age = block.young_stem_age().unwrap_or(7);
        y = [-1. / 16., f32::from(2 + 2 * age) / 16.];
        if age < 7 {
            tile |= VARIANT_TINT;
            color = [0.1 + f32::from(age) * 0.08, 0.52, 0.08];
        }
    } else if let Some(age) = block.beetroot_age() {
        y = [-1. / 16., f32::from(2 + 2 * age) / 16.];
    } else if let Some(age) = block.torchflower_age() {
        y = [-1. / 16., f32::from(6 + 4 * age) / 16.];
    } else if block == Block::Torchflower {
        // Also cover the one-texel gap when grown on farmland.
        y = [-1. / 16., 14. / 16.];
    } else if let Some(age) = block.pitcher_age()
        && block.meadow_half() != Some(true)
    {
        ancient::bulb(out, base, age == 0, color, light);
        if age == 0 {
            return;
        }
        y = [3. / 16., if age == 1 { 14. / 16. } else { 1. }];
    } else if let Some(age) = block.carrot_age().or(block.potato_age()) {
        y = [-1. / 16., crate::textures::garden::carrot_top(age)];
    } else if let Some(age) = block.wheat_age() {
        // Meet the lowered farmland surface. Green blades gradually reach
        // full height and the last stage uses the original golden ears.
        y = [-1. / 16., (f32::from(age) * 2. + 1.) / 16.];
        if age < 7 {
            tile |= VARIANT_TINT;
            color = [0.12 + f32::from(age) * 0.073, 0.48, 0.08];
        }
    }
    if block.wheat_age().is_some()
        || block == Block::NetherWart
        || block.beetroot_age().is_some()
        || block.carrot_age().is_some()
        || block.potato_age().is_some()
    {
        // Two short rows of crops. Each row meets its perpendicular
        // fronds at a quarter or three quarters of the cell, so the
        // patch stays full even when viewed straight down a row.
        for offset in [0.25, 0.75] {
            for across in [false, true] {
                for i in [0, 1, 2, 3, 3, 2, 1, 0] {
                    let t = f32::from(i == 1 || i == 2);
                    let (x, z) = if across { (t, offset) } else { (offset, t) };
                    out.push(ColumnVertex::new(
                        [
                            base[0] as f32 + x,
                            base[1] as f32 + y[usize::from(i >= 2)],
                            base[2] as f32 + z,
                        ],
                        color,
                        tile,
                        light,
                        0,
                    ));
                }
            }
        }
        return;
    }
    for (a, b) in [(0, 1), (1, 0)] {
        let corners = [[0, 0, a], [1, 0, b], [1, 1, b], [0, 1, a]];
        for i in [0, 1, 2, 3, 3, 2, 1, 0] {
            out.push(ColumnVertex::new(
                [
                    (base[0] + corners[i][0]) as f32,
                    base[1] as f32 + y[corners[i][1] as usize],
                    (base[2] + corners[i][2]) as f32,
                ],
                color,
                tile,
                light,
                0,
            ));
        }
    }
}
pub(crate) const fn partial_block(b: Block) -> bool {
    b.scaffolding().is_some()
        || b.is_shulker_box()
        || b.is_head()
        || b.is_aquatic_plant()
        || b.is_upper_slab()
        || b.is_wood_shelf()
        || b.stair().is_some()
        || b.is_wall()
        || rustcraft_voxel::shape::layer_height(b).is_some()
        || matches!(
            b.launch_id(),
            26 | 236 | 237 | 4308 | 4173..=4177 | 4179..=4186 | 4200..=4216 | 4246 | 4247 | 4284 | 4285 | 4288..=4290 | 4296..=4299 | 4301 | 4302 | 4304 | 4309..=4316 | 4328 | 4334 | 4373..=4376 | 34
                | 50
                | 52
                | 4380 | 4381
                | 4317..=4319
                | 54 | 239..=241
                | 64
                | 65
                | 71
                | 75
                | 76
                | 81
                | 85
                | 90 | 119
                | 92
                | 96
                | 101
                | 102
                | 107
                | 111
                | 113
                | 117
                | 118
                | 122
                | 149
                | 154
                | 160
                | 178
                | 179
                | 189
                | 191
                | 192
                | 196
                | 198
                | 200
                | 201
                | 203
                | 72
                | 206..=208 | 210 | 214 | 217 | 221 | 223 | 226..=229 | 247..=249 | 254 | 4254 | 4275
        )
}
mod ancient;
mod book;
pub(crate) mod brewing;
pub(crate) mod candles;
pub(crate) mod chests;
mod details;
mod flow;
pub(crate) mod heads;
pub(crate) mod hearth;
mod incubation;
mod lush;
mod meadow;
mod models;
mod ocean;
pub(crate) mod pennants;
mod portals;
mod pots;
mod reef;
mod resin;
mod shelves;
pub(crate) mod sherds;
mod shulker;
mod stairs;
mod statues;
pub(crate) mod stonecutter;
mod tripwire;
pub(crate) use candles::{detail as candle_detail, part_tile};
pub(crate) use details::{lectern_rise, mesh_parts, part_face, portable_parts, visual_parts};
pub(crate) use models::{bed_halves, part_material};

// Lookup per solid face in the plane just outside it. On a straight edge
// both neighboring faces see the same samples, even across a column border.
static OCCLUDES: std::sync::LazyLock<[bool; Block::ALL.len()]> = std::sync::LazyLock::new(|| {
    let mut table = [false; Block::ALL.len()];
    let mut i = 0;
    while i < table.len() {
        let b = Block::ALL[i];
        table[b as usize] = rustcraft_voxel::lighting::opacity(b) == 15 && b.emission() == 0;
        i += 1;
    }
    table
});
fn corner_shades(p: [i32; 3], u: usize, v: usize, read: &impl Fn([i32; 3]) -> Block) -> u8 {
    let occludes = &*OCCLUDES;
    let blocked = |du, dv| {
        let mut at = p;
        at[u] += du;
        at[v] += dv;
        u8::from(occludes[read(at) as usize])
    };
    let (left, right) = (blocked(-1, 0), blocked(1, 0));
    let (bottom, top) = (blocked(0, -1), blocked(0, 1));
    let shade = |a, b, du, dv| {
        if a + b == 2 {
            3
        } else {
            a + b + blocked(du, dv)
        }
    };
    shade(left, bottom, -1, -1)
        | (shade(right, bottom, 1, -1) << 2)
        | (shade(right, top, 1, 1) << 4)
        | (shade(left, top, -1, 1) << 6)
}

mod visibility;

#[cfg(test)]
pub fn mesh_column(
    pos: ChunkPos,
    column: &Column,
    neighbors: [Option<&Column>; 8],
) -> (Vec<ColumnVertex>, Box<[u8]>) {
    mesh_groups(
        pos,
        column,
        neighbors,
        &mut [0; 6],
        rustcraft_voxel::lighting::ColumnLight::build(column, neighbors),
    )
}

/// Emit four perimeter vertices per face in outward-facing winding order.
/// Light rows start at min_y and omit the implicit sky above the solved area.
fn mesh_groups(
    pos: ChunkPos,
    column: &Column,
    neighbors: [Option<&Column>; 8],
    ends: &mut [u32; 6],
    field: rustcraft_voxel::lighting::ColumnLight,
) -> (Vec<ColumnVertex>, Box<[u8]>) {
    // A snowy rim is shared by three soils. It participates in greedy
    // merging but never changes the underlying block, save or drop.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Surface {
        Regular(Block),
        SnowySoil,
        Extended(Block),
    }
    let empty = (Surface::Regular(Block::Air), 0u8, 0u8);
    let size = [WIDTH, column.occupied_height(), WIDTH];
    let read = |p: [i32; 3]| {
        let [x, y, z] = p;
        let source = if !(0..WIDTH as i32).contains(&x) && !(0..WIDTH as i32).contains(&z) {
            neighbors[4 + usize::from(x >= 0) + 2 * usize::from(z >= 0)]
        } else if x < 0 {
            neighbors[0]
        } else if x >= WIDTH as i32 {
            neighbors[1]
        } else if z < 0 {
            neighbors[2]
        } else if z >= WIDTH as i32 {
            neighbors[3]
        } else {
            Some(column)
        };
        source.map_or(Block::Air, |c| {
            c.get_signed(
                x.rem_euclid(WIDTH as i32) as usize,
                y,
                z.rem_euclid(WIDTH as i32) as usize,
            )
        })
    };
    let visible = visibility::Faces::new(size, column, &read);
    let mut mesh = Vec::new();
    let mut translucent = Vec::new();
    let mut model_triangles = Vec::new();
    let mut walls = models::WallCache::default();
    for axis in 0..3 {
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        let mut mask = vec![empty; size[u] * size[v]];
        for positive in [false, true] {
            for plane in 0..size[axis] {
                let candidates = visible.plane(axis, positive, plane, size[u] * size[v]);
                for here in candidates.clone() {
                    let row = here / size[u];
                    let col = here % size[u];
                    let mut p = [0; 3];
                    p[axis] = plane as i32;
                    p[u] = col as i32;
                    p[v] = row as i32;
                    // Plane and mask indices are relative to the first section.
                    // Neighbors, light, models and vertices use signed world Y.
                    p[1] += column.min_y();
                    let block = column.get_signed(p[0] as usize, p[1], p[2] as usize);
                    // The positive X pass always includes models, even for
                    // a waterlogged cell surrounded by other fluid or rock.
                    if block.is_waterlogged()
                        && (block.stair().is_some()
                            || block.is_wall()
                            || block.is_wood_shelf()
                            || matches!(
                                block.launch_id(),
                                85 | 96 | 229 | 4275 | 4329 | 4332 | 4333
                            ))
                    {
                        if axis == 0 && positive {
                            models::append(&mut mesh, pos, p, block, &read, &field, &mut walls);
                            stairs::water(
                                &mut translucent,
                                pos,
                                p,
                                block,
                                &read,
                                &field,
                                &mut walls,
                            );
                        }
                        continue;
                    }
                    // Emit the device once before projecting a wet cell to water.
                    // Its +X face may be hidden even when the model is visible.
                    let device = crate::machine_art::special(block) || block.is_banner();
                    if device {
                        if axis == 0 && positive {
                            model_triangles.clear();
                            let origin = [
                                (pos.x * WIDTH as i32 + p[0]) as f32,
                                p[1] as f32,
                                (pos.z * WIDTH as i32 + p[2]) as f32,
                            ];
                            if let Some(banner) = block.banner() {
                                pennants::placed(&mut model_triangles, origin, banner);
                            } else {
                                crate::machine_art::device(
                                    &mut model_triangles,
                                    origin,
                                    block,
                                    |[dx, dy, dz]| read([p[0] + dx, p[1] + dy, p[2] + dz]),
                                );
                            }
                            let light = field.sample(p);
                            let (faces, tail) = model_triangles.as_chunks::<6>();
                            debug_assert!(tail.is_empty());
                            for face in faces {
                                mesh.extend([0, 1, 2, 5].map(|i| {
                                    let mut vertex = face[i];
                                    // Procedural devices still receive mining feedback.
                                    if vertex.tile == u32::MAX {
                                        vertex.tile = 509;
                                    }
                                    ColumnVertex::new(
                                        vertex.pos,
                                        vertex.color,
                                        vertex.tile,
                                        light,
                                        0,
                                    )
                                }));
                            }
                        }
                        if !block.is_waterlogged() {
                            continue;
                        }
                    }
                    if block.is_waterlogged() && axis == 0 && positive {
                        let out = if block.launch_id() == 160 {
                            &mut translucent
                        } else {
                            &mut mesh
                        };
                        if block.propagule() || plant(block) {
                            foliage_at(out, pos, p, block, field.sample(p), &read);
                        } else if !device && !matches!(block.launch_id(), 4389 | 4390) {
                            models::append(out, pos, p, block, &read, &field, &mut walls);
                        }
                        let neighbor = read([p[0] + 1, p[1], p[2]]).water_material();
                        if neighbor.is_water() || visibility::solid(neighbor) {
                            continue;
                        }
                    }
                    // A slab seals one horizontal face. Emit the solid
                    // half normally, and only expose water in the void.
                    if block.is_waterlogged()
                        && axis == 1
                        && (positive && block.is_upper_slab() || !positive && block.is_lower_slab())
                    {
                        continue;
                    }
                    let material = block;
                    let block = block.water_material();
                    if plant(block) {
                        if axis == 0 && positive {
                            foliage_at(&mut mesh, pos, p, block, field.sample(p), &read);
                        }
                        continue;
                    }
                    if partial_block(block) {
                        if axis == 1 && positive {
                            debug_assert!(rustcraft_voxel::shape::layer_height(block).is_some());
                            if models::buried_soil(block, p, &read) {
                                continue;
                            }
                            let light = if OCCLUDES[block as usize] {
                                p[1] += 1;
                                models::surface_light(p, axis, &field, &read)
                            } else {
                                field.sample(p)
                            };
                            mask[here] = (Surface::Regular(block), light, 0);
                        } else if axis == 0 && positive {
                            let out = if block == Block::NetherPortal || block.launch_id() == 160 {
                                &mut translucent
                            } else {
                                &mut mesh
                            };
                            let first = out.len();
                            models::append(out, pos, p, block, &read, &field, &mut walls);
                            // A beacon's last part is its glass case. Keep the plinth
                            // and lamp in opaque geometry even when adjacent cases join.
                            if block.launch_id() == 4380 {
                                let split =
                                    first + mesh[first..].partition_point(|v| !v.translucent());
                                translucent.extend(mesh.drain(split..));
                            }
                            if let Some(bounds) = rustcraft_voxel::shape::cauldron_contents(block) {
                                let (pool, fill) = if block == Block::LavaCauldron {
                                    (&mut mesh, Block::Lava)
                                } else if block.powder_level().is_some() {
                                    (&mut mesh, Block::PowderSnow)
                                } else {
                                    (&mut translucent, Block::Water)
                                };
                                models::basin_surface(pool, fill, pos, p, bounds, field.sample(p));
                            }
                        }
                        continue;
                    }
                    if block.is_fluid() && (axis != 1 || positive) {
                        let heights = water::corners(p, read);
                        if axis != 1
                            || !matches!(block, Block::Water | Block::Lava)
                            || heights != [water::SOURCE_HEIGHT; 4]
                        {
                            let mut outside = p;
                            outside[axis] += if positive { 1 } else { -1 };
                            let heading = if axis == 1 && matches!(block.launch_id(), 8 | 10) {
                                flow::heading(p, block, read)
                            } else {
                                0
                            };
                            flow::face(
                                if block.is_lava() {
                                    &mut mesh
                                } else {
                                    &mut translucent
                                },
                                pos,
                                p,
                                material,
                                (axis, positive),
                                (heights, heading),
                                field.sample(outside) | block.emission(),
                            );
                            continue;
                        }
                    }
                    let surface = if axis != 1
                        && matches!(block, Block::Grass | Block::Mycelium | Block::Podzol)
                        && read([p[0], p[1] + 1, p[2]]).is_snow_cover()
                    {
                        Surface::SnowySoil
                    } else if matches!(block.launch_id(), 29 | 33)
                        && let Some(d) = block.device_front()
                        && read(std::array::from_fn(|i| p[i] + d[i])).head_direction() == Some(d)
                    {
                        // The contact plate travels with the head across the
                        // join. Expose the stationary housing and shaft socket.
                        Surface::Extended(block)
                    } else {
                        Surface::Regular(block)
                    };
                    p[axis] += if positive { 1 } else { -1 };
                    // The plane mask already clips solid neighbors. Different
                    // colors retain their boundary, identical glass has none.
                    if matches!(block.launch_id(), 79 | 4385 | 4386)
                        && read(p).launch_id() == block.launch_id()
                    {
                        // Adjacent stages share the same transparent body.
                        continue;
                    }
                    if matches!(block.launch_id(), 181 | 238 | 253 | 4227) && read(p) == block {
                        continue;
                    }
                    mask[here] = {
                        let outside_light = models::surface_light(p, axis, &field, &read);
                        let occlusion = if OCCLUDES[block as usize] {
                            corner_shades(p, u, v, &read)
                        } else {
                            0
                        };
                        (
                            surface,
                            (outside_light & 0xf0) | (outside_light & 15).max(block.emission()),
                            occlusion,
                        )
                    };
                }
                // The greedy pass clears each consumed rectangle, so no full
                // plane clear is needed between these sparse masks.
                for here in candidates {
                    let row = here / size[u];
                    let col = here % size[u];
                    let face = mask[here];
                    let (surface, light, occlusion) = face;
                    let block = match surface {
                        Surface::Regular(Block::Air) => continue,
                        Surface::Regular(block) | Surface::Extended(block) => block,
                        Surface::SnowySoil => Block::Dirt,
                    };
                    let mut width = 1;
                    while col + width < size[u] && mask[here + width] == face {
                        width += 1;
                    }
                    let mut height = 1;
                    while row + height < size[v]
                        && mask[here + height * size[u]..here + height * size[u] + width]
                            .iter()
                            .all(|&b| b == face)
                    {
                        height += 1;
                    }
                    for r in 0..height {
                        mask[here + r * size[u]..here + r * size[u] + width].fill(empty);
                    }
                    let corners = [[0, 0], [width, 0], [width, height], [0, height]];
                    // Use the less occluded diagonal. A quarter-turn keeps the
                    // winding and lets both orientations share the index buffer.
                    let shade = |i: usize| (occlusion >> (2 * i)) & 3;
                    let turn = usize::from(shade(0) + shade(2) > shade(1) + shade(3));
                    let indices = if positive { [0, 1, 2, 3] } else { [0, 3, 2, 1] };
                    let (color, tile) = if surface == Surface::SnowySoil {
                        (
                            [0.59, 0.48, 0.41],
                            pack_tile(crate::textures::frost::SNOWY_SOIL),
                        )
                    } else {
                        let face = face_index(block, axis, positive);
                        let tile = if matches!(surface, Surface::Extended(_)) && face != 2 {
                            face_tile(Block::MovingPiston, face)
                        } else if matches!(block.launch_id(), 29 | 33)
                            && face == 0
                            && let Some(d) = block.device_front()
                        {
                            pack_tile(crate::textures::automation::collar(
                                block.launch_id(),
                                d,
                                axis == 1,
                            ))
                        } else {
                            face_tile(block, face)
                        };
                        (color(block, axis, positive), tile)
                    };
                    let out = if block.is_water()
                        || matches!(block.launch_id(), 79 | 181 | 238 | 253 | 4227 | 4385 | 4386)
                    {
                        &mut translucent
                    } else {
                        &mut mesh
                    };
                    for i in indices {
                        let index = (i + turn) % 4;
                        let mut p = [0.0; 3];
                        p[axis] = (plane + usize::from(positive)) as f32;
                        p[u] = (col + corners[index][0]) as f32;
                        p[v] = (row + corners[index][1]) as f32;
                        if axis == 1 && positive {
                            if matches!(block, Block::Water | Block::Lava) {
                                p[1] = plane as f32 + water::SOURCE_HEIGHT;
                            } else if let Some(h) = rustcraft_voxel::shape::layer_height(block) {
                                p[1] = plane as f32 + f32::from(h) / 16.;
                            }
                        }
                        p[0] += pos.x as f32 * WIDTH as f32;
                        p[1] += column.min_y() as f32;
                        p[2] += pos.z as f32 * WIDTH as f32;
                        out.push(ColumnVertex::new(p, color, tile, light, shade(index)));
                    }
                }
            }
            // Opaque faces are already grouped by axis and winding. All
            // arbitrary models are in +X. Never cull that group by direction.
            ends[axis * 2 + usize::from(positive)] = (mesh.len() / 4) as u32;
        }
    }
    // Keep one GPU buffer per column. Water is a contiguous suffix drawn
    // after opaque terrain and actors so the riverbed and drops show through.
    mesh.append(&mut translucent);
    (mesh, field.center_solved())
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use rustcraft_voxel::{Generator, World};

    #[test]
    fn wheat_and_stem_heights_meet_the_soil_and_match_the_pick_box() {
        for age in 0..=7 {
            for crop in [
                Block::wheat(age),
                Block::PumpkinStem.stem_at(age),
                Block::MelonStem.stem_at(age),
            ] {
                let mut vertices = vec![];
                foliage(&mut vertices, ChunkPos::at(0, 0), [0, 110, 0], crop, 0xf0);
                let top =
                    rustcraft_voxel::shape::at(crop, [Block::Air; 4], false).parts()[0].max[1];
                let heights = vertices.iter().map(|v| v.height).collect::<Vec<_>>();
                assert_eq!(*heights.iter().min().unwrap(), 111 * 256 - 16);
                assert_eq!(
                    *heights.iter().max().unwrap(),
                    111 * 256 + u16::from(top) * 16
                );
                assert_eq!(vertices[0].material & 512 != 0, age < 7);
                if crop.wheat_age().is_some() {
                    assert_eq!(vertices.len(), 32);
                    for axis in [0, 1] {
                        for t in [0.25, 0.75] {
                            assert_eq!(vertices.iter().filter(|v| v.xz[axis] == t).count(), 8);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn straight_stem_textures_span_from_the_soil_to_the_current_tip() {
        let shader = include_str!("voxel.wgsl");
        let sheets = [crate::textures::original(), crate::textures::repainted()];
        for stem in [Block::PumpkinStem, Block::MelonStem] {
            let tile = tile_index(face_tile(stem, 0));
            assert!(shader.contains(&format!("tile == {tile}u")));
            for age in 0..=7 {
                let crop = stem.stem_at(age);
                assert_eq!(tile_index(face_tile(crop, 0)), tile);
                let mut vertices = vec![];
                foliage(&mut vertices, ChunkPos::at(0, 0), [0, -10, 0], crop, 0xf0);
                // Decode the vertical endpoints used by terrain_corner in either winding.
                let mut rows = vertices
                    .iter()
                    .map(|v| match v.height & 255 {
                        240 => 16,
                        y => (256 - y) % 256 / 16,
                    })
                    .collect::<Vec<_>>();
                rows.sort_unstable();
                assert_eq!(&rows[..8], &[14 - 2 * u16::from(age); 8]);
                assert_eq!(&rows[8..], &[16; 8]);
                for sheet in &sheets {
                    let painted = |row: u32| {
                        (0..16u32)
                            .any(|x| sheet[(tile % 16 * 16 + x, tile / 16 * 16 + row)][3] != 0)
                    };
                    assert!(painted(15));
                    if age == 7 {
                        assert!(!painted(0));
                    }
                }
            }
        }
    }

    #[test]
    fn mixed_glass_and_water_draw_after_solids_and_only_hide_matching_interfaces() {
        use Block::*;
        let mut world = World::with_generator(64, Generator::End);
        let pos = ChunkPos::at(-516, 516);
        let (x, y, z) = (-517, 110, 516);
        world.set(x, y, z, RedStainedGlass);
        world.set(x, y, z + 3, Glass);
        world.set(x - 2, y, z + 3, Water);
        world.set(x - 4, y, z + 3, BlueStainedGlassPane);
        for (next, glass_faces, opaque_faces) in [
            (RedStainedGlass, 0, 0),
            (BlueStainedGlass, 2, 0),
            (TintedGlass, 2, 0),
            (Stone, 0, 1),
            (Air, 1, 0),
            (Glass, 1, 1),
        ] {
            world.set(x + 1, y, z, next);
            let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
            let opaque = mesh.partition_point(|v| !v.translucent());
            assert!(opaque > 0 && opaque < mesh.len() && opaque.is_multiple_of(4));
            assert!(mesh[..opaque].iter().all(|v| !v.translucent()));
            assert!(mesh[opaque..].iter().all(ColumnVertex::translucent));
            for id in [Water.launch_id(), Glass.launch_id(), GlassPane.launch_id()] {
                assert!(mesh[opaque..].iter().any(|v| (v.material & 511) / 3 == id));
            }
            let mut faces = [0, 0];
            let (quads, tail) = mesh.as_chunks::<4>();
            assert!(tail.is_empty());
            for quad in quads {
                if quad.iter().all(|v| {
                    let [a, b, c] = v.position();
                    a == (x + 1) as f32
                        && (y as f32..=(y + 1) as f32).contains(&b)
                        && (z as f32..=(z + 1) as f32).contains(&c)
                }) {
                    faces[usize::from(quad[0].translucent())] += 1;
                }
            }
            assert_eq!(faces, [opaque_faces, glass_faces], "{next:?}");
        }
    }

    #[test]
    fn orchard_poses_reach_the_right_neighbor_and_match_growth() {
        use crate::textures::orchard;
        let mut world = World::with_generator(64, Generator::End);
        let pos = ChunkPos::at(-517, 516);
        let (x, y, z) = (-517, 110, 516);
        let mut count = 0;
        for &b in Block::ALL {
            if !matches!(b.launch_id(), 4253..=4256 | 4273 | 4274) {
                continue;
            }
            count += 1;
            world.set(x, y, z, b);
            let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
            let mut slots = [const { Vec::new() }; 32];
            for v in mesh {
                let word = u32::from(v.material);
                let tile = (word & 511) | ((word >> 3) & 3584);
                if let Some(slot) = orchard::index(tile) {
                    let [a, h, c] = v.position();
                    slots[slot as usize].push(
                        [a - x as f32, h - y as f32, c - z as f32]
                            .map(|n| (n * 16.).round() as i32),
                    );
                }
            }
            let turn = usize::from(b.plant_turn().unwrap_or_default());
            let (axis, edge) = [(2, 0), (0, 16), (2, 16), (0, 0)][turn];
            match b.launch_id() {
                4253 => assert_eq!(slots[usize::from(b.sweet_berry_age().unwrap())].len(), 16),
                4254 => {
                    let age = usize::from(b.cocoa_age().unwrap());
                    let pod = rustcraft_voxel::shape::at(b, [Block::Air; 4], false).parts()[0];
                    let sides = &slots[8 + age];
                    assert_eq!(sides.len(), 16, "{b:?}");
                    for i in 0..3 {
                        let coord = sides.iter().map(|p| p[i]);
                        assert_eq!(coord.clone().min(), Some(i32::from(pod.min[i])));
                        assert_eq!(coord.max(), Some(i32::from(pod.max[i])));
                    }
                    assert_eq!(slots[11 + age].len(), 8);
                    assert!(slots[14].iter().any(|p| p[axis] == edge), "{b:?}");
                }
                4255 => {
                    let age = usize::from(b.potato_age().unwrap());
                    let rows = &slots[[4, 4, 5, 5, 6, 6, 6, 7][age]];
                    assert_eq!(rows.len(), 32);
                    let top = [3, 3, 5, 5, 8, 8, 8, 9][age];
                    assert!(rows.iter().all(|p| p[1] == -1 || p[1] == top));
                }
                4256 => {
                    assert_eq!(slots[15].len(), 4, "{b:?}");
                    assert!(slots[15].iter().all(|p| p[axis] == edge), "{b:?}");
                    assert_eq!(slots[[16, 24, 25, 26][turn]].len(), 4);
                    assert_eq!((slots[17].len(), slots[18].len()), (4, 12));
                }
                _ => {
                    let bend = if b.launch_id() == 4273 { 27 } else { 29 };
                    let stem = &slots[bend + usize::from(edge == 16)];
                    assert_eq!((stem.len(), slots[31].len()), (8, 8));
                    assert!(
                        stem.iter()
                            .all(|p| p[2 - axis] == 8 && matches!(p[1], -1 | 10))
                    );
                    assert!(
                        slots[31]
                            .iter()
                            .all(|p| p[axis] == 8 && matches!(p[1], -1 | 6))
                    );
                }
            }
        }
        assert_eq!(count, 36);
    }

    #[test]
    fn eight_carrot_pick_heights_share_four_visible_stages_on_the_soil() {
        let mut previous = Vec::new();
        for age in 0..=7 {
            let crop = Block::carrots(age);
            let mut vertices = vec![];
            foliage(&mut vertices, ChunkPos::at(0, 0), [0, 110, 0], crop, 0xf0);
            let top = rustcraft_voxel::shape::at(crop, [Block::Air; 4], false).parts()[0].max[1];
            let heights = vertices.iter().map(|v| v.height).collect::<Vec<_>>();
            assert_eq!(*heights.iter().min().unwrap(), 111 * 256 - 16);
            assert_eq!(top, age + 2, "pick height at age {age}");
            let visible = [3, 3, 5, 5, 8, 8, 8, 9][usize::from(age)];
            assert_eq!(*heights.iter().max().unwrap(), 111 * 256 + visible * 16);
            let bytes: &[u8] = bytemuck::cast_slice(&vertices);
            assert_eq!(bytes != previous.as_slice(), matches!(age, 0 | 2 | 4 | 7));
            previous = bytes.to_vec();
            assert_eq!(vertices.len(), 32);
            assert!(vertices.iter().all(|v| v.material & 512 == 0));
            for axis in 0..=1 {
                for t in [0.25, 0.75] {
                    assert_eq!(vertices.iter().filter(|v| v.xz[axis] == t).count(), 8);
                }
            }
        }
    }

    #[test]
    fn slime_blends_over_glass_and_water_but_hides_identical_interfaces() {
        check_gel_interfaces(Block::SlimeBlock, Block::HoneyBlock, 868..871);
    }

    #[test]
    fn honey_blends_over_glass_and_water_but_hides_identical_interfaces() {
        // Collision leaves room at the sides and top. The rendered face
        // still spans the entire cell at the same plane as the next cube.
        assert!(rustcraft_voxel::shape::item(Block::HoneyBlock).full());
        check_gel_interfaces(Block::HoneyBlock, Block::SlimeBlock, 1704..1707);
    }

    #[test]
    fn rime_icicles_only_show_a_skirt_against_a_real_support() {
        for &b in Block::ALL {
            let Some((down, _)) = b.icicle() else {
                continue;
            };
            for (base, shift) in [(Block::PackedIce, 12), (b, 0), (Block::Air, 0)] {
                let mut vertices = vec![];
                foliage_at(
                    &mut vertices,
                    ChunkPos::at(0, 0),
                    [0, -45, 0],
                    b,
                    0xf0,
                    &|at| {
                        assert_eq!(at, [0, if down { -44 } else { -46 }, 0]);
                        base
                    },
                );
                assert_eq!(vertices.len(), 16);
                let tile = crate::textures::rime::selector(b) + shift;
                assert!(
                    vertices.iter().all(|v| u32::from(
                        (v.material & 511) | ((v.material >> 3) & 3584)
                    ) == tile),
                    "{b:?}"
                );
            }
        }
    }

    #[test]
    fn rime_blends_all_sheets_and_keeps_the_boundary_between_materials() {
        check_gel_interfaces(Block::Ice, Block::FrostedIce, 237..240);
        check_gel_interfaces(Block::BrittleIce1, Block::FrostedIce2, 3882..3883);
        check_gel_interfaces(Block::FrostedIce3, Block::BrittleIce, 3888..3889);
    }

    #[test]
    fn tinted_glass_hides_internal_faces_and_keeps_foreign_boundaries() {
        check_gel_interfaces(
            Block::TintedGlass,
            Block::SlimeBlock,
            crate::textures::amber::TINTED,
        );
    }

    #[test]
    fn all_froglight_axes_use_distinct_ends_and_rotate_their_grain() {
        use Block::*;
        let first = crate::textures::amber::FIRST;
        for (color, axes) in [
            [OchreFroglightX, OchreFroglight, OchreFroglightZ],
            [
                PearlescentFroglightX,
                PearlescentFroglight,
                PearlescentFroglightZ,
            ],
            [VerdantFroglightX, VerdantFroglight, VerdantFroglightZ],
        ]
        .into_iter()
        .enumerate()
        {
            let base = first + 12 + 3 * color as u32;
            let rotated = first + 27 + color as u32;
            for (block, faces) in axes.into_iter().zip([[1, 3, 3], [0, 1, 0], [3, 0, 1]]) {
                for (axis, face) in faces.into_iter().enumerate() {
                    for positive in [false, true] {
                        let slot = if face == 1 && !positive { 2 } else { face };
                        let index = face_index(block, axis, positive);
                        assert_eq!(index, slot, "{block:?} {axis} {positive}");
                        let expected = if slot == 3 { rotated } else { base + slot };
                        assert_eq!(tile_index(face_tile(block, index)), expected);
                    }
                }
            }
        }
    }

    fn check_gel_interfaces(gel: Block, other: Block, tiles: std::ops::Range<u32>) {
        use Block::*;
        let mut world = World::with_generator(64, Generator::End);
        let pos = ChunkPos::at(-516, 516);
        let (x, y, z) = (-517, 110, 516);
        world.set(x, y, z, gel);
        world.set(x, y, z + 3, Glass);
        world.set(x - 2, y, z + 3, Water);
        world.set(x - 4, y, z + 3, BlueStainedGlassPane);
        for (next, glass_faces, opaque_faces) in [
            (gel, 0, 0),
            (other, 2, 0),
            (Water, 2, 0),
            (RedStainedGlass, 2, 0),
            (BlueStainedGlass, 2, 0),
            (TintedGlass, if gel == TintedGlass { 0 } else { 2 }, 0),
            (Stone, 0, 1),
            (Air, 1, 0),
            (Glass, 1, 1),
        ] {
            world.set(x + 1, y, z, next);
            let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
            let opaque = mesh.partition_point(|v| !v.translucent());
            assert!(opaque > 0 && opaque < mesh.len() && opaque.is_multiple_of(4));
            assert!(mesh[..opaque].iter().all(|v| !v.translucent()));
            assert!(mesh[opaque..].iter().all(ColumnVertex::translucent));
            assert!(mesh[opaque..].iter().any(|v| {
                let n = u32::from((v.material & 511) | ((v.material >> 3) & 3584));
                tiles.contains(&n)
            }));
            for id in [Water.launch_id(), GlassPane.launch_id()] {
                assert!(mesh[opaque..].iter().any(|v| (v.material & 511) / 3 == id));
            }
            if next == Air {
                let corners: Vec<_> = mesh[opaque..]
                    .iter()
                    .filter(|v| {
                        let n = u32::from((v.material & 511) | ((v.material >> 3) & 3584));
                        tiles.contains(&n)
                    })
                    .map(|v| v.position())
                    .collect();
                assert_eq!(corners.len(), 24);
                for i in 0..8 {
                    let corner = [
                        (x + (i & 1)) as f32,
                        (y + ((i >> 1) & 1)) as f32,
                        (z + (i >> 2)) as f32,
                    ];
                    assert_eq!(corners.iter().filter(|&&p| p == corner).count(), 3);
                }
            }
            let mut faces = [0, 0];
            let (quads, tail) = mesh.as_chunks::<4>();
            assert!(tail.is_empty());
            for quad in quads {
                if quad.iter().all(|v| {
                    let [a, b, c] = v.position();
                    a == (x + 1) as f32
                        && (y as f32..=(y + 1) as f32).contains(&b)
                        && (z as f32..=(z + 1) as f32).contains(&c)
                }) {
                    faces[usize::from(quad[0].translucent())] += 1;
                }
            }
            assert_eq!(faces, [opaque_faces, glass_faces], "{next:?}");
        }
    }

    #[test]
    fn high_masonry_faces_and_water_use_complementary_slab_halves() {
        use Block::*;
        let mut w = World::with_generator(64, Generator::End);
        let (x, y, z) = (-517, 110, 516);
        let pos = ChunkPos::at(x, z);
        for block in [
            ChiseledNetherBricks,
            EmeraldOre,
            DeepslateEmeraldOre,
            EmeraldBlock,
            SmoothStoneSlab,
            UpperSmoothStoneSlab,
            WetSmoothStoneSlab,
            WetUpperSmoothStoneSlab,
            DoubleSmoothStoneSlab,
        ] {
            w.set(x, y, z, block);
            let (mesh, _) = mesh_column(pos, w.column(pos), [None; 8]);
            let mut high = 0;
            let mut water = 0;
            for quad in mesh.as_chunks::<4>().0 {
                if quad.iter().any(|v| v.position()[1] < y as f32) {
                    continue;
                }
                let word = quad[0].material;
                let tile = (word & 511) | ((word >> 3) & 1536);
                let liquid = tile / 3 == 9;
                if liquid {
                    assert!(quad.iter().all(ColumnVertex::translucent));
                    water += 1;
                } else if tile >= 512 {
                    assert_eq!(
                        tile,
                        match block {
                            ChiseledNetherBricks => 512,
                            EmeraldOre => 514,
                            DeepslateEmeraldOre => 515,
                            EmeraldBlock => 516,
                            _ => 513,
                        }
                    );
                    assert!(quad.iter().all(|v| !v.translucent()));
                    high += 1;
                }
                if block.is_upper_slab() || block.is_lower_slab() {
                    for v in quad {
                        let h = v.position()[1] - y as f32;
                        if block.is_upper_slab() != liquid {
                            assert!((0.5..=1.).contains(&h), "{block:?} {tile} {h}");
                        } else {
                            assert!((0.0..=0.5).contains(&h), "{block:?} {tile} {h}");
                        }
                    }
                }
            }
            assert_eq!(high, if block.slab().is_none() { 6 } else { 4 });
            assert_eq!(water, if block.is_waterlogged() { 5 } else { 0 });
        }
    }

    #[test]
    fn furnishing_boards_emit_only_water_and_chain_links_keep_their_surface() {
        use rustcraft_voxel::{
            shape,
            signs::{Board, Mount::*},
        };
        let mut world = World::with_generator(64, Generator::End);
        let (x, y, z) = (-517, 110, 516);
        let pos = ChunkPos::at(x, z);
        let boards = [Wall, Post, Parallel, Converging, Bracket]
            .into_iter()
            .flat_map(|mount| {
                [false, true].map(|wet| {
                    Board {
                        kind: 12,
                        rotation: 4,
                        mount,
                        wet,
                    }
                    .block()
                    .unwrap()
                })
            });
        for b in boards
            .inspect(|&b| assert!(crate::machine_art::special(b)))
            .chain(
                Block::ALL
                    .iter()
                    .copied()
                    .filter(|b| b.chain_axis().is_some()),
            )
        {
            world.set(x, y, z, b);
            let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
            let (mut wet, mut links) = (0, 0);
            for q in mesh.as_chunks::<4>().0 {
                if !q.iter().all(|v| {
                    let [i, j, k] = v.position();
                    (x as f32..=(x + 1) as f32).contains(&i)
                        && (y as f32..=(y + 1) as f32).contains(&j)
                        && (z as f32..=(z + 1) as f32).contains(&k)
                }) {
                    continue;
                }
                if q.iter().all(ColumnVertex::translucent) {
                    assert_eq!((q[0].material & 511) / 3, 9);
                    wet += 1;
                } else {
                    let raw = u32::from(q[0].material);
                    let tile = (raw & 511) | ((raw & 0x3000) >> 3);
                    assert!(
                        (0..3).any(|face| tile == crate::textures::chain::selector(b, face)),
                        "{b:?} {tile}"
                    );

                    links += 1;
                }
            }
            assert_eq!(wet, if b.is_waterlogged() { 6 } else { 0 }, "{b:?}");
            assert_eq!(links > 0, b.chain_axis().is_some(), "{b:?}");
            if b.chain_axis().is_none() {
                continue;
            }
            let shape = shape::at(b, [Block::Air; 4], false);
            let cell = shape.parts()[0];
            let parts = visual_parts(b, &shape);
            assert_eq!(parts.len(), 12);
            for (i, p) in parts.iter().enumerate() {
                assert!((0..3).all(|a| cell.min[a] <= p.min[a]
                    && p.min[a] < p.max[a]
                    && p.max[a] <= cell.max[a]));
                assert!(
                    parts[..i]
                        .iter()
                        .all(|q| (0..3).any(|a| q.max[a] <= p.min[a] || p.max[a] <= q.min[a]))
                );
            }
        }
    }

    #[test]
    fn waterlogged_panes_emit_the_post_even_when_surrounded_and_cull_internal_water() {
        use Block::*;
        let mut w = World::with_generator(64, Generator::End);
        let (x, y, z) = (-517, 110, 516);
        let pos = ChunkPos::at(x, z);
        for neighbor in [Air, Water, Stone] {
            for [a, b, c] in [
                [1, 0, 0],
                [-1, 0, 0],
                [0, 1, 0],
                [0, -1, 0],
                [0, 0, 1],
                [0, 0, -1],
            ] {
                w.set(x + a, y + b, z + c, neighbor);
            }
            w.set(x, y, z, OrangeStainedGlassPaneWaterlogged);
            let (mesh, _) = mesh_column(pos, w.column(pos), [None; 8]);
            let mut pane = false;
            let mut water_faces = 0;
            for quad in mesh.as_chunks::<4>().0 {
                match (quad[0].material & 511) / 3 {
                    102 => {
                        assert!(quad.iter().all(ColumnVertex::translucent));
                        pane = true;
                    }
                    9 if quad.iter().all(|v| {
                        let [i, j, k] = v.position();
                        (x as f32..=(x + 1) as f32).contains(&i)
                            && (y as f32..=(y + 1) as f32).contains(&j)
                            && (z as f32..=(z + 1) as f32).contains(&k)
                    }) =>
                    {
                        assert!(quad.iter().all(ColumnVertex::translucent));
                        water_faces += 1;
                    }
                    _ => {}
                }
            }
            assert!(pane);
            assert_eq!(
                water_faces,
                if neighbor == Air { 6 } else { 0 },
                "{neighbor:?}"
            );
        }
    }

    #[test]
    fn all_fleece_shapes_share_the_installed_weave_and_distinct_pigments() {
        use crate::textures::variants;
        use image::Rgba;

        let mut colors = std::collections::HashSet::new();
        for meta in 0..16 {
            let wool = Block::from_item(35, meta).unwrap();
            let target = color(wool, 1, true);
            assert!(colors.insert(target.map(f32::to_bits)));
            for id in [35, 171, 147, 148] {
                let block = Block::from_item(id, meta).unwrap();
                for face in 0..3 {
                    let tile = face_tile(block, face);
                    assert_eq!(tile, face_tile(wool, face));
                    assert_eq!(tile & VARIANT_TINT != 0, meta != 0);
                }
                assert_eq!(color(block, 1, true), target);
                if meta != 0 {
                    let dark = variants::tint(Rgba([20, 20, 20, 117]), block);
                    let bright = variants::tint(Rgba([220, 220, 220, 117]), block);
                    assert_eq!((dark[3], bright[3]), (117, 117));
                    assert!((0..3).all(|i| dark[i] < bright[i]));
                    assert_eq!(bright, variants::tint(Rgba([220, 220, 220, 117]), wool));
                }
            }
        }
    }

    #[test]
    fn each_carpet_uses_matching_wool_faces_and_a_one_sixteenth_mesh() {
        let mut world = World::with_generator(64, Generator::End);
        let pos = ChunkPos::at(-517, 516);
        for meta in 0..16 {
            let wool = Block::from_item(35, meta).unwrap();
            let carpet = Block::from_item(171, meta).unwrap();
            for face in 0..3 {
                assert_eq!(face_tile(carpet, face), face_tile(wool, face));
                assert_eq!(
                    color(carpet, face as usize, true),
                    color(wool, face as usize, true)
                );
            }
            world.set(-517, 110, 516, carpet);
            let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
            let points = mesh
                .iter()
                .filter(|v| (v.material & 511) / 3 == 35)
                .collect::<Vec<_>>();
            assert_eq!(points.len(), 24);
            assert!(points.iter().all(|v| !v.translucent()));
            let heights = points.iter().map(|v| v.position()[1]);
            assert_eq!(heights.clone().reduce(f32::min), Some(110.));
            assert_eq!(heights.reduce(f32::max), Some(110.0625));
        }
    }

    #[test]
    fn wet_faces_share_edges_and_match_physics_across_the_column_boundary() {
        for liquid in [Block::water as fn(u8) -> Block, Block::lava] {
            let lava = liquid(0).is_lava();
            let mut w = World::with_generator(64, Generator::End);
            for level in 0..=7 {
                let x = -516 + level;
                w.set(x, 109, 516, Block::Planks);
                w.set(x, 110, 516, liquid(level as u8));
            }
            let mut tops = Vec::new();
            for x in [-516, -512] {
                let pos = ChunkPos::at(x, 516);
                let column = w.column(pos).clone();
                let mut neighbors = [None; 8];
                let i = usize::from(x < -512);
                neighbors[i] = Some(w.column(ChunkPos::at(if i == 0 { -513 } else { -512 }, 516)));
                let (mesh, _) = mesh_column(pos, &column, neighbors);
                if !lava {
                    let start = mesh.iter().position(ColumnVertex::translucent).unwrap();
                    assert!(start > 0 && start.is_multiple_of(4));
                    assert!(mesh[start..].iter().all(ColumnVertex::translucent));
                }
                for face in mesh.as_chunks::<4>().0 {
                    let points = face.map(ColumnVertex::position);
                    if !points.iter().any(|p| p[1] > 110.) {
                        continue;
                    }
                    assert!(face.iter().all(|v| v.translucent() != lava));
                    if lava {
                        assert_eq!(face[0].color_light[3] & 15, 15);
                    }
                    // No vertical wall where the liquid crosses into another chunk.
                    assert!(!points.iter().all(|p| p[0] == -512.));
                    if (face[0].material & 511) % 3 == 1 {
                        let [a, b, c, _] = points.map(Vec3::from);
                        assert!((b - a).cross(c - a).y > 0.);
                        let [x, _, z] = points[0];
                        let emitted = points.map(|p| p[1] - 110.);
                        assert_eq!(
                            emitted,
                            water::corners([x as i32, 110, z as i32], |[x, y, z]| w.get(x, y, z))
                        );
                        tops.push((x as i32, emitted));
                    }
                }
            }
            tops.sort_by_key(|t| t.0);
            assert_eq!(tops.len(), 8);
            assert_eq!(tops[0].1, [water::SOURCE_HEIGHT; 4]);
            for pair in tops.windows(2) {
                let [_, _, c, d] = pair[0].1;
                let [a, b, _, end] = pair[1].1;
                assert_eq!([d, c], [a, b]);
                assert!(a > end && end > 0.);
            }
            assert!(tops[7].1[3] < 0.05);
        }
    }
    #[test]
    fn moving_face_uvs_keep_each_tint_in_one_float() {
        for rgb in [[0, 0, 0], [1, 127, 254], [255, 255, 255]] {
            for (axis, expected) in [[0.75, 0.5], [0.25, 0.25], [0.25, 0.5]]
                .into_iter()
                .enumerate()
            {
                let mut vertex = Vertex {
                    pos: [4., 8., 12.],
                    color: rgb.map(|n| f32::from(n) / 255.),
                    tile: MINIATURE | 12,
                };
                let fallback = vertex.color;
                assert_eq!(vertex.fallback_color(), fallback);
                vertex.project_face(axis);
                vertex.light(0xae);
                assert_eq!(vertex.fallback_color(), fallback);
                let [u, v, tag] = vertex.color;
                assert_eq!([u, v], expected);
                assert!(tag < 0.);
                assert_eq!(&((-tag - 1.) as u32).to_le_bytes()[..3], &rgb);
                assert_eq!(vertex.tile, MINIATURE | 12 | (0xae << 9));
            }
        }
    }

    #[test]
    fn cached_selectors_match_each_material_and_rotation() {
        for &block in Block::ALL {
            let check = |face| {
                assert_eq!(
                    face_tile(block, face),
                    select_tile(block, face),
                    "{block:?} {face}"
                );
            };
            // Icons use direct slots. World and held models use oriented faces.
            for face in 0..if block.glaze_turn().is_some() { 4 } else { 3 } {
                check(face);
            }
            for axis in 0..3 {
                check(face_index(block, axis, false));
                check(face_index(block, axis, true));
            }
        }
    }

    #[test]
    fn selector_banks_survive_column_and_moving_vertex_packing() {
        assert_eq!(tile_index(u32::MAX), 511);
        let mut solid = Vertex {
            pos: [0.; 3],
            color: [1.; 3],
            tile: u32::MAX,
        };
        solid.light(55);
        assert_eq!(solid.tile, 511 | VARIANT_TINT | MINIATURE | (55 << 9));
        for i in 0..4095 {
            let packed = pack_tile(i);
            assert_eq!(packed & (MOTION | VARIANT_TINT | MINIATURE | LIGHT), 0);
            if i <= 511 {
                assert_eq!(packed, i);
            }
            for tint in [0, VARIANT_TINT] {
                let mut face = Vertex {
                    pos: [0.; 3],
                    color: [1.; 3],
                    tile: packed | MINIATURE | tint | BRIGHT,
                };
                face.set_motion(545);
                assert_eq!(tile_index(face.tile), i);
                face.light(0xba);
                assert_eq!(
                    face.tile & (MOTION | VARIANT_TINT | MINIATURE),
                    (545 << 20) | tint | MINIATURE
                );
                assert_eq!((face.tile >> 9) & 255, 0xba);
                assert_eq!(tile_index(face.tile), i);
                for ao in 0..=3 {
                    let v = ColumnVertex::new(face.pos, face.color, packed | tint, 0xba, ao);
                    let word = u32::from(v.material);
                    // Recreate the column entry point, including upper bits.
                    let tile = (word & 511)
                        | ((word & 512) << 9)
                        | ((word & 0x3000) << 18)
                        | ((word & 0x4000) << 3)
                        | (u32::from(v.color_light[3]) << 9);
                    assert_eq!(tile_index(tile), i);
                    assert_eq!((word >> 10) & 3, u32::from(ao));
                    assert_eq!(tile & VARIANT_TINT, tint);
                    assert_eq!((tile >> 9) & 255, 0xba);
                    assert_eq!(
                        v.translucent(),
                        matches!(i / 3, 8 | 9 | 79 | 90)
                            || (868..=870).contains(&i)
                            || i == crate::textures::channel::FIRST
                            || (1704..=1706).contains(&i)
                            || (2305..=2307).contains(&i)
                            || (3881..=3888).contains(&i)
                            || tint != 0 && matches!(i / 3, 20 | 102),
                        "selector {i} tint {tint} ao {ao}"
                    );
                }
            }
        }
    }

    #[test]
    fn bright_motion_and_all_sampled_light_values_are_independent_of_the_selector() {
        assert_eq!(std::mem::size_of::<Vertex>(), 28);
        for base in [
            u32::MAX,
            510 | BRIGHT,
            pack_tile(2047) | BRIGHT,
            pack_tile(2048) | MINIATURE | BRIGHT,
            pack_tile(4094) | VARIANT_TINT | MINIATURE | BRIGHT,
        ] {
            let mut v = Vertex {
                pos: [0.; 3],
                color: [1.; 3],
                tile: base,
            };
            for index in 0..=545 {
                v.set_motion(index);
                // Independently decode actor_surface and surface in voxel.wgsl.
                let code = (v.tile >> 20) & 1023;
                assert!(code >= 1020);
                assert_eq!(((code & 3) << 8) | ((v.tile >> 9) & 255), index);
                assert_eq!(tile_index(v.tile), tile_index(base));
                for light in 0..=255 {
                    let mut sampled = v;
                    sampled.light(light);
                    assert_eq!((sampled.tile >> 9) & 255, u32::from(light));
                    assert_eq!((sampled.tile >> 20) & 1023, index);
                    assert_eq!(sampled.tile & !(MOTION | LIGHT), base & !(MOTION | LIGHT));
                    sampled.set_motion(545 - index);
                    assert_eq!((sampled.tile >> 20) & 1023, 545 - index);
                    assert_eq!((sampled.tile >> 9) & 255, u32::from(light));
                }
            }
        }
    }

    #[test]
    #[should_panic]
    fn all_ones_selector_is_reserved_for_procedural_color() {
        pack_tile(4095);
    }

    #[test]
    fn amethyst_crosses_project_from_every_support_on_dry_and_wet_faces() {
        check_crystal_crosses(Block::amethyst_facing, (48, 24));
    }

    #[test]
    fn rime_crystals_project_from_every_support_on_dry_and_wet_faces() {
        check_crystal_crosses(Block::ice_crystal_facing, (12, 6));
    }

    fn check_crystal_crosses(facing: fn(Block) -> Option<[i32; 3]>, expected: (usize, usize)) {
        let mut checked = 0;
        let mut tiles = std::collections::BTreeSet::new();
        for &b in Block::ALL {
            let Some(normal) = facing(b) else {
                continue;
            };
            let axis = normal.iter().position(|&d| d != 0).unwrap();
            let mut vertices = Vec::new();
            foliage(&mut vertices, ChunkPos { x: 0, z: 0 }, [1, -55, 3], b, 12);
            assert_eq!(vertices.len(), 16);
            let root = [1., -55., 3.][axis] + f32::from(normal[axis] < 0);
            for sheet in vertices.as_chunks::<8>().0 {
                for (v, reach) in sheet.iter().zip([0., 0., 1., 1., 1., 1., 0., 0.]) {
                    assert_eq!(
                        v.position()[axis],
                        root + reach * normal[axis] as f32,
                        "{b:?}"
                    );
                    tiles.insert(v.material);
                }
            }
            checked += 1;
        }
        assert_eq!((checked, tiles.len()), expected);
    }

    #[test]
    fn infested_blocks_show_the_actual_host_on_all_faces() {
        let mut checked = 0;
        for &block in Block::ALL {
            let Some(host) = block.infested_host() else {
                continue;
            };
            for axis in 0..3 {
                for side in [false, true] {
                    let face = face_index(block, axis, side);
                    assert_eq!(face, face_index(host, axis, side), "{block:?}");
                    assert_eq!(
                        source_tile(block, face),
                        source_tile(host, face),
                        "{block:?}"
                    );
                    assert_eq!(face_tile(block, face), face_tile(host, face), "{block:?}");
                    assert_eq!(
                        color(block, axis, side),
                        color(host, axis, side),
                        "{block:?}"
                    );
                }
            }
            checked += 1;
        }
        assert_eq!(checked, 9);
    }

    #[test]
    fn packed_columns_keep_world_precision_light_and_variant() {
        assert_eq!(std::mem::size_of::<ColumnVertex>(), 20);
        for y in [-0.125, 0., 9. / 16., 127.8125, 128.] {
            let pos = [-12345.25, y, 25000.5];
            let v = ColumnVertex::new(pos, [0., 0.5, 1.], 366 | VARIANT_TINT, 0xea, 3);
            assert_eq!(v.position(), pos);
            assert_eq!(v.color_light, [0, 128, 255, 0xea]);
            assert_eq!(v.material, 366 | 512 | (3 << 10));
        }
    }

    #[test]
    fn ambient_light_uses_diagonal_columns_and_leaves_glass_clear() {
        let mut w = World::with_generator(9472, Generator::End);
        let pos = ChunkPos::at(-512, 512);
        w.set(-512, 123, 512, Block::Stone);
        let main = w.column(pos).clone();
        for (block, expected) in [(Block::Stone, 1), (Block::Glass, 0), (Block::Glowstone, 0)] {
            w.set(-513, 124, 511, block);
            let mut neighbors = [None; 8];
            neighbors[4] = Some(w.column(ChunkPos::at(-513, 511)));
            let (mesh, _) = mesh_column(pos, &main, neighbors);
            let top = mesh
                .as_chunks::<4>()
                .0
                .iter()
                .find(|quad| quad.iter().all(|p| p.position()[1] == 124.))
                .unwrap();
            for v in top {
                let corner = v.xz == [-512., 512.];
                assert_eq!(v.material >> 10, if corner { expected } else { 0 });
            }
        }
    }

    #[test]
    fn two_walls_close_a_corner_even_with_an_empty_diagonal() {
        let shades = corner_shades([0; 3], 0, 2, &|at| match at {
            [-1, 0, 0] | [0, 0, -1] => Block::Stone,
            _ => Block::Air,
        });
        assert_eq!(shades, 0b01_00_01_11);
    }

    #[test]
    fn inset_cactus_faces_receive_daylight_for_mining() {
        let mut world = World::with_generator(9472, Generator::End);
        let pos = ChunkPos::at(-512, 512);
        world.set(-508, 125, 516, Block::from_launch_id(81).unwrap());
        let (vertices, _) = mesh_column(pos, world.column(pos), [None; 8]);
        let sides: Vec<_> = vertices
            .iter()
            .filter(|v| v.material & 511 == 81 * 3)
            .collect();
        assert!(!sides.is_empty());
        assert!(sides.iter().all(|v| v.color_light[3] >> 4 == 15));
    }

    #[test]
    fn piston_head_mesh_has_a_full_outer_plate_and_a_narrow_rod() {
        let mut world = World::with_generator(9472, Generator::End);
        let p = ChunkPos::at(-512, 512);
        for direction in [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z] {
            let head = Block::piston_head(direction.as_ivec3().to_array());
            world.set(-512, 124, 512, head);
            let (mesh, _) = mesh_column(p, world.column(p), [None; 8]);
            let normals: Vec<_> = mesh
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|q| (102..105).contains(&(q[0].material & 511)))
                .map(|q| {
                    let [a, b, c, _] = q.map(|v| Vec3::from(v.position()));
                    (b - a).cross(c - a)
                })
                .collect();
            assert!(normals.contains(&direction), "{head:?} {normals:?}");
            assert!(
                normals.contains(&(-direction / 16.)),
                "{head:?} {normals:?}"
            );
        }
    }

    #[test]
    fn test_blocks_pack_side_cap_and_base_for_each_mode_and_result() {
        use crate::textures::test_blocks::index;
        use Block::*;
        let mut world = World::with_generator(9472, Generator::End);
        let p = ChunkPos::at(-512, 512);
        for (pose, block) in [
            TestBlock,
            TestLog,
            TestFail,
            TestAccept,
            TestInstanceBlock,
            TestRunning,
            TestPassed,
            TestFailed,
            TestOptionalFailed,
        ]
        .into_iter()
        .enumerate()
        {
            world.set(-512, 124, 512, block);
            let (mesh, _) = mesh_column(p, world.column(p), [None; 8]);
            let mut faces = [0; 3];
            for quad in mesh.as_chunks::<4>().0 {
                let word = u32::from(quad[0].material);
                let Some(slot) = index((word & 511) | ((word >> 3) & 3584)) else {
                    continue;
                };
                let [a, b, c, _] = quad.map(|v| Vec3::from(v.position()));
                let face = match (b - a).cross(c - a).as_ivec3().y {
                    1 => 1,
                    -1 => 2,
                    _ => 0,
                };
                assert_eq!(slot as usize, pose * 3 + face);
                faces[face] += 1;
            }
            assert_eq!(faces, [4, 1, 1], "{block:?}");
        }
    }

    #[test]
    fn logic_terminals_and_roll_marks_survive_column_packing() {
        use crate::textures::logic::index;
        let mut world = World::with_generator(9472, Generator::End);
        let p = ChunkPos::at(-512, 512);
        let mut seen = std::collections::HashSet::new();
        for &block in Block::ALL {
            if !matches!(block.launch_id(), 4394..=4398) {
                continue;
            }
            world.set(-512, 124, 512, block);
            let (mesh, _) = mesh_column(p, world.column(p), [None; 8]);
            let mut faces = std::collections::BTreeMap::new();
            for quad in mesh.as_chunks::<4>().0 {
                let word = u32::from(quad[0].material);
                let Some(slot) = index((word & 511) | ((word >> 3) & 3584)) else {
                    continue;
                };
                let [a, b, c, _] = quad.map(|v| Vec3::from(v.position()));
                let normal = (b - a).cross(c - a).as_ivec3().to_array();
                if let Some((front, conditional)) = block.command() {
                    assert_eq!(slot / 12, u32::from(block.launch_id() - 4394));
                    assert_eq!(slot % 12 >= 6, conditional);
                    assert_eq!(slot % 6 == 0, normal == front);
                    assert_eq!(slot % 6 == 5, normal == front.map(|x| -x));
                } else if let Some((front, top)) = block.jigsaw() {
                    assert_eq!((36..40).contains(&slot), normal == front);
                    assert_eq!((48..52).contains(&slot), normal == front.map(|x| -x));
                    if front[1] != 0 {
                        assert_eq!((40..44).contains(&slot), normal == top);
                    }
                } else {
                    assert_eq!(slot, 52 + u32::from(block.structure_mode().unwrap()));
                }
                assert!(faces.insert(normal, slot).is_none());
            }
            assert_eq!(faces.len(), 6, "{block:?}");
            assert!(seen.insert(faces), "{block:?}");
        }
        assert_eq!(seen.len(), 52);
    }

    #[test]
    fn automation_outlets_and_grids_follow_all_six_normals_in_the_world() {
        use crate::textures::automation::index;
        let mut world = World::with_generator(9472, Generator::End);
        let p = ChunkPos::at(-512, 512);
        let mut count = 0;
        for &b in Block::ALL {
            let Some(pose) = b.automation() else { continue };
            world.set(-512, 124, 512, b);
            let (mesh, _) = mesh_column(p, world.column(p), [None; 8]);
            let mut sides = 0;
            for quad in mesh.as_chunks::<4>().0 {
                let word = u32::from(quad[0].material);
                let Some(slot) = index((word & 511) | ((word >> 3) & 3584)) else {
                    continue;
                };
                let [a, b, c, _] = quad.map(|v| Vec3::from(v.position()));
                let normal = (b - a).cross(c - a).as_ivec3().to_array();
                assert_eq!(normal == pose.front, matches!(slot, 0..=3 | 16..=31));
                if slot >= 16 {
                    assert_eq!(normal == pose.top, matches!(slot, 32..=47));
                    if slot < 48 {
                        assert_eq!(pose.crafting, slot & 8 != 0);
                    }
                }
                if !matches!(slot, 12 | 56) {
                    let powered = match slot {
                        0..=3 => slot % 2 == 1,
                        4..=11 => slot >= 8,
                        _ => slot & 4 != 0,
                    };
                    assert_eq!(pose.triggered, powered);
                }
                sides += 1;
            }
            assert_eq!(sides, 6, "{b:?}");
            count += 1;
        }
        assert_eq!(count, 60);
    }

    #[test]
    fn an_outlet_or_piston_head_faces_the_direction_of_the_pulse_on_all_six_axes() {
        let mut world = World::with_generator(9472, Generator::End);
        let p = ChunkPos::at(-512, 512);
        for device in [Block::Dispenser, Block::Piston, Block::StickyPiston] {
            for look in [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z] {
                let block = device.facing(look.to_array());
                assert_eq!(block.device_front(), Some(look.as_ivec3().to_array()));
                assert_eq!(block.launch_id(), device.launch_id());
                assert_eq!(block.variant(), 0);
                world.set(-512, 124, 512, block);
                let (mesh, _) = mesh_column(p, world.column(p), [None; 8]);
                let tile = device.launch_id() * 3 + u16::from(device != Block::Dispenser);
                let mut fronts = mesh
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|quad| quad[0].material & 511 == tile);
                let [a, b, c, _] = fronts.next().unwrap().map(|v| Vec3::from(v.position()));
                assert!(fronts.next().is_none());
                assert_eq!((b - a).cross(c - a), look);
            }
        }
    }

    #[test]
    fn snowy_soil_reacts_to_cover_without_merging_into_bare_neighbors() {
        let mut w = World::with_generator(31, Generator::Void);
        let pos = ChunkPos::at(4, 4);
        for soil in [Block::Grass, Block::Mycelium, Block::Podzol, Block::Dirt] {
            w.set(4, 110, 4, soil);
            w.set(5, 110, 4, soil);
            for cover in (1..=8).map(|n| Block::snow_layer(n).unwrap()).chain([
                Block::Snow,
                Block::PowderSnow,
                Block::Ice,
                Block::Air,
            ]) {
                w.set(4, 111, 4, cover);
                let (vertices, _) = mesh_column(pos, w.column(pos), [None; 8]);
                let mut count = 0;
                for v in vertices {
                    let slot = u32::from((v.material & 511) | ((v.material >> 3) & 3584));
                    if slot == crate::textures::frost::SNOWY_SOIL {
                        let [x, y, z] = v.position();
                        assert!(
                            (4.0..=5.0).contains(&x)
                                && (110.0..=111.0).contains(&y)
                                && (4.0..=5.0).contains(&z)
                        );
                        count += 1;
                    }
                }
                let rim = soil != Block::Dirt && !matches!(cover, Block::Ice | Block::Air);
                assert_eq!(count, if rim { 12 } else { 0 }, "{soil:?} {cover:?}");
                assert_eq!(w.get(4, 110, 4), soil);
            }
        }
    }

    #[test]
    fn wild_growth_caps_select_gills_only_on_exposed_faces() {
        for cap in [Block::RedMushroomBlock, Block::BrownMushroomBlock] {
            for mask in 0..64 {
                let b = cap.with_mushroom_pores(mask);
                for side in 0..6 {
                    let axis = side / 2;
                    let face = if mask & (1 << side) != 0 {
                        2
                    } else {
                        u32::from(axis == 1)
                    };
                    assert_eq!(
                        face_index(b, axis, side % 2 == 1),
                        face,
                        "{b:?} side {side}"
                    );
                    assert_eq!(
                        tile_index(face_tile(b, face)),
                        u32::from(cap.launch_id()) * 3 + face
                    );
                }
            }
        }
    }

    #[test]
    fn jack_o_lantern_rotates_only_its_carved_face() {
        for (turn, front) in [(2, false), (0, true), (2, true), (0, false)]
            .into_iter()
            .enumerate()
        {
            let b = Block::jack_o_lantern(turn as u8);
            for axis in 0..3 {
                for positive in [false, true] {
                    let face = if (axis, positive) == front {
                        0
                    } else if axis == 1 && positive {
                        1
                    } else {
                        2
                    };
                    assert_eq!(face_index(b, axis, positive), face);
                    assert_eq!(tile_index(face_tile(b, face)), 91 * 3 + face);
                }
            }
        }
    }

    #[test]
    fn fronted_blocks_have_only_one_decorated_side_in_world_and_pickups() {
        let mut world = World::with_generator(9472, Generator::End);
        let pos = ChunkPos::at(-512, 512);
        for id in [23, 54, 61, 62, 86, 91, 95] {
            let b = Block::from_item(id, 0).unwrap();
            let front = u32::from(id) * 3;
            world.set(-512, 124, 512, b);
            let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
            let fronts = mesh.as_chunks::<4>().0.iter().filter(|q| {
                // The hinged lid uses a separate atlas from the pickup.
                let material = q[0].material;
                let tile = u32::from((material & 511) | ((material >> 3) & 1536));
                if b.is_chest() {
                    material & (1 << 15) != 0 && tile == crate::textures::chests::tile(b, 0)
                } else {
                    tile == front
                }
            });
            assert_eq!(fronts.count(), 1, "{b:?}");
            let mut vertices = Vec::new();
            crate::avatars::miniature(
                &mut vertices,
                [0.; 3],
                0.,
                rustcraft_survival::Stack::one(id),
            );
            let decorated = vertices
                .as_chunks::<6>()
                .0
                .iter()
                .filter(|q| q[0].tile & 511 == front)
                .collect::<Vec<_>>();
            assert_eq!(decorated.len(), 1, "{b:?}");
            assert!(decorated[0].iter().all(|v| v.pos[2] > 0.), "{b:?}");
        }
    }

    #[test]
    fn kilns_keep_one_animated_front_and_three_plain_walls() {
        use crate::textures::kilns::FIRST;
        let mut world = World::with_generator(9472, Generator::End);
        let p = ChunkPos::at(-512, 512);
        for (base, row) in [(Block::BlastFurnace, FIRST), (Block::Smoker, FIRST + 16)] {
            for look in [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z] {
                for lit in [false, true] {
                    let block = base.facing(look.to_array()).furnace_state(lit);
                    world.set(-512, 124, 512, block);
                    let (mesh, _) = mesh_column(p, world.column(p), [None; 8]);
                    assert_eq!(mesh.len(), 24);
                    for quad in mesh.as_chunks::<4>().0 {
                        let [a, b, c, _] = quad.map(|v| Vec3::from(v.position()));
                        let normal = (b - a).cross(c - a);
                        let expected = if normal == -look {
                            if lit { 4 } else { 0 }
                        } else if normal == Vec3::Y {
                            1
                        } else if normal == -Vec3::Y {
                            3
                        } else {
                            2
                        };
                        let m = quad[0].material;
                        assert_eq!(
                            u32::from((m & 511) | ((m >> 3) & 3584)),
                            row + expected,
                            "{block:?} {normal:?}"
                        );
                    }
                }
            }
            let mut model = Vec::new();
            crate::avatars::miniature(
                &mut model,
                [0.; 3],
                0.,
                rustcraft_survival::Stack::one(base.launch_id()),
            );
            let mut fronts = model
                .as_chunks::<6>()
                .0
                .iter()
                .filter(|f| tile_index(f[0].tile) == row);
            assert!(fronts.next().unwrap().iter().all(|v| v.pos[2] > 0.));
            assert!(fronts.next().is_none());
        }
    }

    #[test]
    fn furnaces_have_one_opening_on_the_side_facing_the_builder() {
        let mut world = World::with_generator(9472, Generator::End);
        let p = ChunkPos::at(-512, 512);
        for look in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
            let block = Block::LitFurnace.facing(look.to_array());
            world.set(-512, 124, 512, block);
            let (mesh, _) = mesh_column(p, world.column(p), [None; 8]);
            let fronts = mesh
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|quad| quad[0].material & 511 == 62 * 3)
                .collect::<Vec<_>>();
            assert_eq!(fronts.len(), 1);
            let [a, b, c, _] = fronts[0].map(|v| Vec3::from(v.position()));
            assert_eq!((b - a).cross(c - a), -look);
        }
    }

    #[test]
    fn indexed_cube_and_slab_keep_both_triangles_facing_outward() {
        let mut world = World::with_generator(9472, Generator::End);
        let pos = ChunkPos::at(-512, 512);
        for (block, center_y) in [
            (Block::Stone, 127.5),
            (Block::from_launch_id(44).unwrap(), 127.25),
        ] {
            world.set(-512, 127, 512, block);
            let (vertices, _) = mesh_column(pos, world.column(pos), [None; 8]);
            assert_eq!(vertices.len(), 6 * 4);
            let center = Vec3::new(-511.5, center_y, 512.5);
            for corners in vertices.as_chunks::<4>().0 {
                let [a, b, c, d] = corners.map(|v| Vec3::from(v.position()));
                assert!((b - a).cross(c - a).dot(a - center) > 0.);
                assert!((c - a).cross(d - a).dot(a - center) > 0.);
            }
        }
    }
}

#[cfg(test)]
mod trails;

#[cfg(test)]
mod joinery_tests;

#[test]
fn straw_turns_the_bolster_and_shows_cut_ends_across_all_four_facings() {
    use crate::textures::straw;
    let mut count = 0;
    for &b in Block::ALL.iter().filter(|b| b.is_straw_bed()) {
        assert!(partial_block(b));
        let (offset, other) = b.bed_partner([0; 3]).unwrap();
        let turn = b.bed_turn().unwrap();
        assert_eq!(other.bed_turn(), Some(turn));
        let tile = |axis, positive| tile_index(face_tile(b, face_index(b, axis, positive)));
        assert_eq!(
            tile(1, true),
            straw::FIRST + (2 * turn) as u32 + u32::from(b.is_bed_head())
        );
        assert_eq!(tile(1, false), straw::FIRST + 11);
        for axis in [0, 2] {
            let slot = if offset[axis] != 0 {
                10
            } else {
                8 + u32::from(b.is_bed_head())
            };
            assert_eq!(tile(axis, true), straw::FIRST + slot);
            assert_eq!(tile(axis, false), straw::FIRST + slot);
        }
        count += 1;
    }
    assert_eq!(count, 8);
}

#[test]
fn copper_faces_use_only_the_selector_fields_and_stay_inside_the_declared_pack() {
    let mut count = 0;
    for &block in Block::ALL
        .iter()
        .filter(|b| b.is_copper_addition() || b.copper_bulb().is_some())
    {
        for face in 0..3 {
            let packed = face_tile(block, face);
            let source = source_tile(block, face);
            assert_eq!(
                packed & (MOTION | MINIATURE | LIGHT),
                0,
                "{block:?} face {face} overwrote the light or motion field"
            );
            assert_eq!(
                source & !(511 | VARIANT_TINT),
                0,
                "{block:?} face {face} carries high bits into the base tile"
            );
            assert!(
                source & 511 < 384,
                "{block:?} face {face} outside 256 by 384"
            );
            let selected = tile_index(packed);
            assert!(selected < 4095 && selected != 511);
            assert_eq!(packed, pack_tile(selected) | (packed & VARIANT_TINT));
            // A carried block receives a new light level without changing its surface.
            let mut moving = Vertex {
                pos: [0.; 3],
                color: [1.; 3],
                tile: packed | MINIATURE | (545 << 20),
            };
            moving.light(0xb5);
            assert_eq!((moving.tile >> 9) & 255, 0xb5);
            assert_eq!(moving.tile & MOTION, 545 << 20);
            assert_eq!(tile_index(moving.tile), selected);
            let fixed = ColumnVertex::new([0.; 3], [1.; 3], packed, 0xb5, 3);
            let word = u32::from(fixed.material);
            assert_eq!((word & 511) | ((word >> 3) & 3584), selected);
            assert_eq!((word >> 10) & 3, 3);
            assert_eq!(fixed.color_light[3], 0xb5);
            count += 1;
        }
    }
    assert_eq!(count, (425 + 1024 + 32) * 3);
}

#[test]
fn scaffold_water_uses_a_separate_pass_and_exposed_cane_faces_stay_inside_it() {
    use rustcraft_voxel::{Generator, World};
    let mut world = World::with_generator(64, Generator::End);
    let (x, y, z) = (-517, 110, 516);
    let pos = ChunkPos::at(x, z);
    for bottom in [false, true] {
        for wet in [false, true] {
            let block = Block::scaffold(3, bottom, wet);
            world.set(x, y, z, block);
            let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
            let mut water = 0;
            let mut sides = 0;
            for q in mesh.as_chunks::<4>().0 {
                if q.iter().any(|v| v.position()[1] < y as f32) {
                    continue;
                }
                if q[0].translucent() {
                    assert_eq!((q[0].material & 511) / 3, Block::Water.launch_id());
                    water += 1;
                } else if q
                    .iter()
                    .all(|v| v.position()[0] == x as f32 + if wet { 1. / 256. } else { 0. })
                {
                    let m = q[0].material;
                    let tile = u32::from((m & 511) | ((m >> 3) & 3584));
                    assert_eq!(tile, tile_index(face_tile(block, 0)));
                    sides += 1;
                }
            }
            assert_eq!(sides, if bottom { 4 } else { 3 });
            assert_eq!(water, if wet { 6 } else { 0 });
        }
    }
}

#[test]
fn craft_station_normals_survive_column_and_carried_packing() {
    use crate::textures::crafts::FIRST;
    use glam::Vec3;
    use rustcraft_voxel::{Generator, World};
    let mut world = World::with_generator(9472, Generator::End);
    let pos = ChunkPos::at(-512, 512);
    // Slots in -X, +X, -Y, +Y, -Z, +Z order.
    for (block, expected) in [
        (Block::CartographyTable, [3, 2, 2, 1, 2, 0]),
        (Block::FletchingTable, [6, 6, 7, 5, 4, 4]),
        (Block::Loom, [9, 9, 10, 11, 8, 9]),
        (Block::LoomEast, [9, 8, 10, 12, 9, 9]),
        (Block::LoomSouth, [9, 9, 10, 13, 9, 8]),
        (Block::LoomWest, [8, 9, 10, 14, 9, 9]),
    ] {
        world.set(-512, 124, 512, block);
        let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
        let mut visible = [None; 6];
        for q in mesh.as_chunks::<4>().0 {
            let material = q[0].material;
            let tile = u32::from((material & 511) | ((material >> 3) & 3584));
            let Some(slot) = crate::textures::crafts::index(tile) else {
                continue;
            };
            let [a, b, c, _] = q.map(|v| Vec3::from(v.position()));
            let n = (b - a).cross(c - a);
            let axis = n.to_array().iter().position(|v| *v != 0.).unwrap();
            visible[axis * 2 + usize::from(n[axis] > 0.)] = Some(slot);
        }
        assert_eq!(visible, expected.map(Some), "{block:?}");
        let mut model = Vec::new();
        crate::avatars::miniature_block(&mut model, [0.; 3], 0., block, None);
        assert_eq!(model.len(), 36);
        for (face, slot) in model.as_chunks::<6>().0.iter().zip(expected) {
            assert!(
                face.iter()
                    .all(|v| tile_index(v.tile) == FIRST + slot && v.color[2] < 0.)
            );
        }
    }
}

#[test]
fn wild_growth_joins_and_separates_across_the_chunk_boundary() {
    use crate::textures::wild_growth::FIRST;
    use rustcraft_voxel::{Generator, World};
    let mut world = World::with_generator(64, Generator::End);
    let pos = ChunkPos::at(-513, 512);
    let other = ChunkPos::at(-512, 512);
    for (a, b, tile, edge) in [
        (
            Block::ChorusPlant,
            Block::ChorusPlant,
            FIRST + 2,
            -512. - 3. / 16.,
        ),
        (
            Block::ChorusPlant,
            Block::ChorusFlower,
            FIRST + 2,
            -512. - 3. / 16.,
        ),
        (Block::MushroomStem2, Block::MushroomStem1, FIRST + 4, -512.),
    ] {
        world.set(-513, 123, 512, a);
        for (neighbor, expected) in [(b, 0), (Block::Air, 1)] {
            world.set(-512, 123, 512, neighbor);
            let east = world.column(other).clone();
            let mut adjacent = [None; 8];
            adjacent[1] = Some(&east);
            let (mesh, _) = mesh_column(pos, world.column(pos), adjacent);
            let faces = mesh
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|quad| {
                    let m = quad[0].material;
                    let selector = u32::from((m & 511) | ((m >> 3) & 3584));
                    selector == tile && quad.iter().all(|v| v.position()[0] == edge)
                })
                .count();
            assert_eq!(faces, expected, "{a:?} next to {neighbor:?}");
        }
    }
}
