//! Inventory/world translations shared by Creative picking, repeated
//! placement and authoritative use. Transient machine states stay in-world.
use crate::Stack;
use rustcraft_voxel::{Block, World, machines::PressureBody, player::Player, shape};

mod joinery;
mod walls;
pub(crate) use walls::wall_edit;
mod stairs;
pub(crate) use stairs::stair_edit;
mod scaffolding;
pub(crate) use scaffolding::{scaffold_edit, scaffold_state};
mod support;
pub(crate) use support::supports;

/// Keep a wall bell on the remaining anchor if either wall is removed.
pub(crate) fn bell_mount(w: &mut World, [x, y, z]: Cell, b: Block) -> Block {
    use rustcraft_voxel::BellMount::*;
    let Some((turn, SingleWall | DoubleWall, powered)) = b.bell_state() else {
        return b;
    };
    let [dx, _, dz] = b.support().unwrap();
    let primary = supports(w, [x + dx, y, z + dz], b, [dx, 0, dz]);
    let secondary = supports(w, [x - dx, y, z - dz], b, [-dx, 0, -dz]);
    match (primary, secondary) {
        (true, true) => Block::bell(turn, DoubleWall, powered),
        (false, true) => Block::bell(turn ^ 2, SingleWall, powered),
        _ => Block::bell(turn, SingleWall, powered),
    }
}

type Cell = [i32; 3];

/// Like-colored candles share a cell. Preserve the cluster's flame or
/// source water, never the pose of an item or its original placement.
pub(crate) fn add_candle(cluster: Block, item: Block) -> Option<Block> {
    let (count, lit) = cluster.candle()?;
    if cluster.launch_id() != item.launch_id() {
        return None;
    }
    cluster.with_candles(count + 1, lit, cluster.is_waterlogged())
}

/// Resolve direct fills and pours before checking a recipient's view.
/// An empty bucket draws from the hit cell. Water can also enter a dry
/// fitting there. Other pours act on the neighboring cell, even when a
/// player occupies it and ordinary placement is unavailable.
pub fn bucket_target(id: u16, face: Block, (hit, adjacent): (Cell, Cell)) -> Option<Cell> {
    match id {
        325 => Some(hit),
        326 if face.can_waterlog() && !face.is_waterlogged() => Some(hit),
        327 if face.cauldron_fill().is_some() => Some(hit),
        326 if face.cauldron_level().is_some() || face == Block::LavaCauldron => Some(hit),
        652 if matches!(face, Block::Cauldron | Block::LavaCauldron) => Some(hit),
        326 | 327 | 652 => Some(adjacent),
        _ => None,
    }
}

/// Resulting terrain and vessel for a liquid draw. A cauldron exchanges
/// its contents separately. Plants that need water keep their host liquid.
pub(crate) fn draw_liquid(block: Block) -> Option<(Block, u16)> {
    use rustcraft_voxel::FluidKind;
    let fluid = block.fluid().filter(|f| f.is_source())?;
    match fluid.kind {
        FluidKind::Lava => Some((Block::Air, 327)),
        FluidKind::Water if block.is_water_source() => Some((Block::Air, 326)),
        FluidKind::Water if !block.requires_water() => Some((block.with_waterlogged(false), 326)),
        FluidKind::Water => None,
    }
}

/// Only an empty bucket inspects the supply. Waterlogged fittings keep
/// their normal material labels, including orientation and finish.
pub fn bucket_label(block: Block) -> Option<&'static str> {
    use rustcraft_voxel::FluidKind;
    if !block.is_fluid() {
        return None;
    }
    let fluid = block.fluid()?;
    Some(match (fluid.kind, fluid.is_source()) {
        (FluidKind::Water, true) => "Water source",
        (FluidKind::Lava, true) => "Lava source",
        (FluidKind::Water, false) => "Flowing water",
        (FluidKind::Lava, false) => "Flowing lava",
    })
}

// The source-only ray stops at the first solid shape, including a
// fitting. Keep a visible current selected when the bucket can't draw
// anything, so a failed press never acts on a block behind the stream.
fn bucket_ray(w: &mut World, player: &Player) -> Option<rustcraft_voxel::player::Hit> {
    let surface = player.target_surface(w)?;
    let [x, y, z] = surface.cell.to_array();
    let front = w.get(x, y, z);
    if front.is_fluid()
        && draw_liquid(front).is_none()
        && let Some(hit) = player.target_with_bucket(w, true)
        && draw_liquid(w.get(hit.cell.x, hit.cell.y, hit.cell.z)).is_some()
    {
        return Some(hit);
    }
    Some(surface)
}

pub fn replaceable(b: Block) -> bool {
    matches!(
        b.launch_id(),
        0 | 8..=11 | 31 | 32 | 51 | 78 | 106 | 4189 | 4193 | 4195 | 4197 | 4198 | 4229 | 4233
    ) || matches!(b.launch_id(), 4282 | 4283 | 4390..=4393)
}
#[derive(Clone, Copy)]
pub(crate) struct SlabEdit {
    pub at: Cell,
    pub placed: Block,
    addition: Block,
    growth: shape::WallGrowth,
}

/// The only merge on the hit cell is through its exposed half. A
/// matching half in the neighboring cell can also accept a slab. A
/// double displaces water. A single retains a source and can fill from
/// two horizontal sources, including the water inside adjacent blocks.
pub(crate) fn slab_edit(
    w: &mut World,
    material: Block,
    (hit, adjacent): (Cell, Cell),
    height: f32,
) -> Option<SlabEdit> {
    let slab = material.slab()?;
    let read = |w: &mut World, [x, y, z]: Cell| w.get(x, y, z);
    let base = read(w, hit);
    let side = adjacent[1] - hit[1];
    let merge = |block: Block| {
        !block.is_double_slab() && block.slab().is_some_and(|s| s.lower == slab.lower)
    };
    let at = if merge(base)
        && ((side == 1 && base.is_lower_slab()) || (side == -1 && base.is_upper_slab()))
    {
        hit
    } else {
        adjacent
    };
    if !w.contains_y(at[1]) {
        return None;
    }
    let old = read(w, at);
    let (placed, addition) = if merge(old) {
        (
            slab.double,
            if old.is_upper_slab() {
                slab.lower
            } else {
                slab.upper
            },
        )
    } else if replaceable(old) {
        let upper = side < 0 || (side == 0 && height > 0.5);
        let half = if upper { slab.upper } else { slab.lower };
        let [x, y, z] = at;
        let wet = old.is_water_source()
            || ((old == Block::Air || old.is_water())
                && [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .into_iter()
                    .filter(|&(dx, dz)| {
                        let source = [x + dx, y, z + dz];
                        let block = read(w, source);
                        block.is_water_source()
                            || (block.is_waterlogged()
                                && rustcraft_voxel::water::side_open(w, source, [-dx, 0, -dz]))
                    })
                    .nth(1)
                    .is_some());
        (half.with_waterlogged(wet), half)
    } else {
        return None;
    };
    Some(SlabEdit {
        at,
        placed,
        addition,
        growth: shape::WallGrowth::project(at, placed, |p| read(w, p)),
    })
}

// Only one held material can supply a projected edit. Keep one set
// of neighbor changes for the local preview and the host's ray.
#[derive(Clone, Copy)]
pub(crate) enum Edit {
    Slab(SlabEdit),
    Stair(stairs::StairEdit),
    Wall(walls::WallEdit),
}

impl Edit {
    pub(crate) fn blocked(
        self,
        adjacent: Cell,
        mut test: impl FnMut(Cell, &shape::Shape) -> bool,
    ) -> bool {
        match self {
            Self::Slab(e) => {
                test(e.at, &shape::at(e.placed, [Block::Air; 4], true))
                    || e.growth.blocked(e.at, test)
            }
            Self::Stair(e) => e.blocked(test),
            Self::Wall(e) => e.blocked(adjacent, test),
        }
    }
}

#[derive(Clone, Copy)]
pub struct Target {
    pub hit: (Cell, Cell),
    pub destination: Cell,
    extra: Option<Cell>,
    boat_top: Option<f32>,
    cluster: Option<Block>,
    pub(crate) edit: Option<Edit>,
}
impl Target {
    /// Outline only the half about to be added, including a merge.
    pub fn slab_preview(self, player: &Player) -> Option<(Cell, shape::Bounds)> {
        let Edit::Slab(slab) = self.edit? else {
            return None;
        };
        if !self.clear_of(player) {
            return None;
        }
        Some((slab.at, shape::item(slab.addition).bounds()?))
    }

    /// Resolved occupied octants in world axes, including any corner.
    pub fn stair_preview(self, player: &Player) -> Option<(Cell, u8)> {
        let Edit::Stair(stair) = self.edit? else {
            return None;
        };
        self.clear_of(player).then_some((stair.at, stair.mask))
    }

    pub fn wall_preview(self, player: &Player) -> Option<(Cell, shape::Bounds)> {
        let Edit::Wall(wall) = self.edit? else {
            return None;
        };
        self.clear_of(player)
            .then_some((self.destination, wall.form.geometry(false).bounds()?))
    }

    pub fn clear_of(self, player: &Player) -> bool {
        if let Some(edit) = self.edit {
            return !edit.blocked(self.destination, |p, s| {
                PressureBody::Player.intersects_shape(player.feet, p, s)
            });
        }
        if let Some(cluster) = self.cluster {
            return !PressureBody::Player.intersects(player.feet, self.destination, cluster);
        }
        if self.boat_top.is_some_and(|top| player.feet[1] >= top) {
            return true;
        }
        !player.overlaps(self.destination.into())
            && self.extra.is_none_or(|cell| !player.overlaps(cell.into()))
    }
}
/// The host repeats this raycast from the authoritative position. Picking a
/// slab's top can change the cell being filled without changing the hit face.
pub fn target(w: &mut World, player: &Player, held: Option<Stack>) -> Option<Target> {
    let building = held.and_then(block);
    let mut height = 0.;
    let ray = if building.is_some_and(|b| b.launch_id() == 4390) {
        player.target_light(w)
    } else if building == Some(Block::Scaffolding) {
        player.target_scaffold(w)
    } else if building.is_some_and(|b| b.is_lower_slab() || b.stair().is_some()) {
        let (hit, local_y) = player.target_height(w)?;
        height = local_y;
        Some(hit)
    } else if held.is_some_and(|s| s.id == 325) {
        bucket_ray(w, player)
    } else if held.is_some_and(|s| matches!(s.id, 111 | 333 | 621..=641 | 374 | 4374)) {
        player.target_surface(w)
    } else if held.is_some_and(|s| s.id == 383) {
        // Target ordinary surfaces first. An open body of water or lava
        // can also be used when there is no solid surface within reach.
        player
            .target(w)
            .or_else(|| player.target_with_bucket(w, true))
    } else {
        player.target(w)
    }?;
    let cell = ray.cell.to_array();
    let [x, y, z] = cell;
    let mut adjacent = ray.previous.to_array();
    let material = w.get(x, y, z);
    if building == Some(Block::LilyPad) && (material.is_water_source() || material == Block::Ice)
        || building == Some(Block::Frogspawn) && material.water_material().is_water_source()
    {
        adjacent = [x, y + 1, z];
    } else if building.is_some() && replaceable(material)
        || building.is_some_and(|b| {
            b.launch_id() == material.launch_id() && matches!(material.flower_count(), Some(1..=3))
        })
        || !player.sneaking
            && building == Some(Block::SeaPickle)
            && matches!(material.pickle_count(), Some(1..=3))
        || !player.sneaking
            && building == Some(Block::TurtleEgg)
            && matches!(material.turtle_eggs(), Some((1..=3, _)))
        || !player.sneaking && building.and_then(|b| add_candle(material, b)).is_some()
        || building == Some(Block::LeafLitter) && matches!(material.litter_count(), Some(1..=3))
    {
        adjacent = cell;
    }
    let edit = match building {
        Some(b) if b.is_lower_slab() => slab_edit(w, b, (cell, adjacent), height).map(Edit::Slab),
        Some(b) if b.stair().is_some() => {
            stair_edit(w, b, (cell, adjacent), height, player.forward().into()).map(Edit::Stair)
        }
        Some(b) if b.is_wall() => wall_edit(w, b, adjacent).map(Edit::Wall),
        _ => None,
    };
    let boat_top = (held.is_some_and(|s| matches!(s.id, 333 | 621..=641))
        && rustcraft_voxel::vehicles::boat_surface(material))
    .then(|| rustcraft_voxel::vehicles::boat_position(w, cell)[1] + 0.4);
    // The checked hint must name the cell a bucket can change. Dry and
    // wet fittings can present exactly the same hit face.
    let bucket = held.and_then(|s| bucket_target(s.id, material, (cell, adjacent)));
    let destination = if building == Some(Block::Scaffolding) {
        scaffold_edit(w, (cell, adjacent), player.forward().into(), Some(player))
            .map_or(adjacent, |(p, _)| p)
    } else if let Some(Edit::Slab(slab)) = edit {
        slab.at
    } else if boat_top.is_some() {
        cell
    } else {
        bucket.unwrap_or(adjacent)
    };
    let extra = match building {
        // Exchanging with the host doesn't grant clearance to place
        // an ordinary block in the adjacent cell.
        _ if bucket == Some(cell) => Some(adjacent),
        _ if boat_top.is_some() => Some([x, y + 1, z]),
        Some(b) if b.meadow_half().is_some() || matches!(b.launch_id(), 64 | 71 | 200 | 228) => {
            let [x, y, z] = destination;
            Some([x, y + 1, z])
        }
        Some(bed) if bed.is_bed() => bed
            .facing(player.forward().into())
            .bed_partner(destination)
            .map(|(cell, _)| cell),
        _ => None,
    };
    // Project the new cluster for both the builder and nearby visitors.
    // A player can share the cell without intersecting the cluster.
    let cluster = building
        .filter(|b| {
            b.candle().is_some()
                || matches!(b.launch_id(), 4390 | 4391)
                || matches!(b, Block::SeaPickle | Block::TurtleEgg | Block::Scaffolding)
        })
        .map(|item| {
            let [x, y, z] = destination;
            let old = w.get(x, y, z);
            if item == Block::TurtleEgg {
                let (count, stage) = old.turtle_eggs().unwrap_or_default();
                Block::turtle_egg((count + 1).min(4), stage)
            } else if item == Block::SeaPickle {
                Block::sea_pickle(old.pickle_count().unwrap_or(0) + 1, old.is_waterlogged())
            } else {
                add_candle(old, item).unwrap_or(item)
            }
        });
    Some(Target {
        cluster,
        edit,
        hit: (cell, adjacent),
        destination,
        extra,
        boat_top,
    })
}

/// The first sparse block bank leaves the historical item and disc IDs intact.
pub(crate) const FIRST_EXTENDED_BLOCK: u16 = 4096;

/// Direct block identities only. Items such as doors and tripwire hooks
/// have separate stacks even though using them can place a block.
pub const fn is_block_id(id: u16) -> bool {
    match id {
        1..=138
        | 140..=179
        | 181..=201
        | 203..=208
        | 210
        | 211
        | 214..=229
        | 235..=246
        | 249..=254 => true,
        4178
        | 4229
        | 4233
        | 4253..=4255
        | 4273
        | 4274
        | 4280
        | 4283
        | 4308
        | 4367
        | 4368
        | 4371
        | 4382
        | 4386
        | 4392
        | 4393 => false,
        FIRST_EXTENDED_BLOCK..=8191 => Block::from_launch_id(id).is_some(),
        _ => false,
    }
}

pub fn block(stack: Stack) -> Option<Block> {
    let id = match stack.id {
        // Legacy saves can contain these stacks, but only a machine
        // may create the working parts of a piston.
        34 | 36 => return None,
        52 => return Some(Block::EmptySpawner),
        59 | 295 => return Some(Block::Wheat0),
        crate::alchemy::CARROT => return Some(Block::Carrots),
        crate::orchard::POTATO if stack.valid() => return Some(Block::Potatoes),
        crate::orchard::BEETROOT_SEEDS if stack.valid() => return Some(Block::Beetroots),
        crate::orchard::PITCHER_POD if stack.valid() => return Some(Block::PitcherCrop),
        crate::orchard::TORCHFLOWER_SEEDS if stack.valid() => return Some(Block::TorchflowerCrop),
        crate::orchard::SWEET_BERRIES if stack.valid() => return Some(Block::SweetBerryBush),
        crate::orchard::COCOA_BEANS if stack.valid() => return Some(Block::Cocoa),
        361 => 104,
        362 => 105,
        372 => 115,
        355 => 26,
        331 => 55,
        642 => 247,
        653 if stack.valid() => 4308,
        287 => 248,
        356 => 93,
        324 => 64,
        330 => 71,
        354 => 92,
        379 => 117,
        380 => 118,
        338 => 83,
        FIRST_EXTENDED_BLOCK.. if !stack.valid() => return None,
        4257..=4272 | 4328 => return Block::from_launch_id(stack.id),
        id if is_block_id(id) => id,
        _ => return None,
    };
    Block::from_item(id, stack.meta)
}

pub(crate) fn placement_direction(block: Block, look: [f32; 3]) -> [f32; 3] {
    if block.automation().is_some() || block.jigsaw().is_some() {
        // Keep the horizontal look component for vertical crafter rotation.
        return look.map(|v| -v);
    }
    if !matches!(block.launch_id(), 29 | 33) {
        return look;
    }
    // Snap to the closest face before reversing. A shallow diagonal
    // stays horizontal, with the same Z tie-break as other machines.
    let [x, y, z] = look.map(f32::abs);
    let axis = if y > x.max(z) {
        1
    } else if x > z {
        0
    } else {
        2
    };
    let mut front = [0.; 3];
    front[axis] = -look[axis].signum();
    front
}

#[test]
fn piston_diagonals_use_the_nearest_face_without_turning_other_devices() {
    for (look, front) in [
        ([0.5, -0.7, 0.5], [0., 1., 0.]),
        ([0.8, 0.6, 0.], [-1., 0., 0.]),
        ([0.5, 0.5, -0.5], [0., 0., 1.]),
    ] {
        for block in [Block::Piston, Block::StickyPiston] {
            assert_eq!(placement_direction(block, look), front);
        }
        assert_eq!(placement_direction(Block::Dispenser, look), look);
        assert_eq!(placement_direction(Block::Repeater, look), look);
    }
}

/// Bases that reject snow even when a player can select their top face.
pub(crate) fn rejects_snow_layer(base: Block) -> bool {
    matches!(base, Block::PowderSnow | Block::Barrier | Block::WetBarrier)
}

/// Resolve direction and attachment before the world or inventory is changed.
/// The hit cell is also the destination when replacing grass or a snow layer.
pub(crate) fn prepare(
    w: &mut World,
    b: Block,
    (hit, at): (Cell, Cell),
    direction: [f32; 3],
    local: [f32; 3],
) -> Option<(Block, Cell)> {
    if !w.contains_y(at[1])
        || matches!(
            b.launch_id(),
            59 | 104 | 105 | 115 | 180 | 4255 | 4367 | 4368 | 4371
        )
        || (b == Block::SnowLayer && rejects_snow_layer(w.get(at[0], at[1] - 1, at[2])))
        || (b == Block::Frogspawn
            && (at != [hit[0], hit[1] + 1, hit[2]]
                || !w
                    .get(hit[0], hit[1], hit[2])
                    .water_material()
                    .is_water_source()
                || w.get(at[0], at[1], at[2]) != Block::Air))
        || (b == Block::LilyPad
            && (at != [hit[0], hit[1] + 1, hit[2]] || w.get(at[0], at[1], at[2]) != Block::Air))
    {
        return None;
    }
    let offset = if hit == at {
        [0, -1, 0]
    } else {
        std::array::from_fn(|i| hit[i] - at[i])
    };
    // Side hits prefer the nearer horizontal face for lanterns. A torch
    // aimed at a narrow post can rest on the floor. Keep the actual anchor.
    let offset = if b.spike_profile().is_some() && offset[1] == 0 {
        let dy = if direction[1] > 0. { 1 } else { -1 };
        if supports(
            w,
            [at[0], at[1] + dy, at[2]],
            b.spike_pose(dy > 0, 0, false),
            [0, dy, 0],
        ) {
            [0, dy, 0]
        } else {
            [0, -dy, 0]
        }
    } else if b.lantern_hanging().is_some() && offset[1] == 0 {
        let dy = if local[1] > 0.5 { 1 } else { -1 };
        if supports(w, [at[0], at[1] + dy, at[2]], b, [0, dy, 0]) {
            [0, dy, 0]
        } else {
            [0, -dy, 0]
        }
    } else if matches!(b.circuit_id(), 50 | 75 | 76)
        && offset[1] == 0
        && !supports(w, hit, b, offset)
    {
        support::FLOOR
    } else {
        offset
    };
    let b = match b.launch_id() {
        // Placing against a white tip creates a tip-to-tip pair.
        4177 if w.get(hit[0], hit[1], hit[2]).end_rod_facing() == Some(offset.map(|v| -v)) => {
            b.attached(offset.map(|v| -v))?
        }
        // An old lit furnace item carries no fuel. Heat belongs to a running station.
        62 => b.furnace_state(false).facing(direction),
        210 => Block::hopper(offset, true),
        27 | 28 | 66 | 211 => rustcraft_voxel::vehicles::RailPath::place(w, at, b, direction),
        64 | 228 => joinery::hinged(w, b, at, direction, local),
        96 | 229 | 4275 => {
            let hatch = b.facing(direction).attached(offset)?;
            if offset[1] == 0 && local[1] > 0.5 {
                hatch.upper_hatch(true)
            } else {
                hatch
            }
        }
        _ => b.facing(direction).attached(offset)?.placed(),
    };
    let b = bell_mount(w, at, b);
    let b = if b.can_waterlog() {
        b.with_waterlogged(w.get(at[0], at[1], at[2]).is_water_source())
    } else {
        b
    };
    if let Some(([x, y, z], _)) = b.meadow_partner(at)
        && (!w.contains_y(y) || !replaceable(w.get(x, y, z)) || w.get(x, y, z).is_fluid())
    {
        return None;
    }
    if b.launch_id() == 200
        && (at[1] + 1 >= w.max_y()
            || !matches!(w.get(at[0], at[1] + 1, at[2]), Block::Air | Block::Water))
    {
        return None;
    }
    if !crate::environment::plant_supported(w, at, b) {
        return None;
    }
    let anchor = if b.resin_faces() != 0 || matches!(b.circuit_id(), 69 | 75..=77 | 4334) {
        Some(offset)
    } else {
        b.support()
    };
    if let Some([dx, dy, dz]) = anchor {
        let anchor = [at[0] + dx, at[1] + dy, at[2] + dz];
        if !supports(w, anchor, b, [dx, dy, dz]) {
            return None;
        }
    }
    if matches!(b.launch_id(), 26 | 92) && !w.get(at[0], at[1] - 1, at[2]).is_solid() {
        return None;
    }
    if let Some(([x, y, z], _)) = b.bed_partner(at)
        && (!replaceable(w.get(x, y, z))
            || !b.is_straw_bed() && (offset != [0, -1, 0] || !w.get(x, y - 1, z).is_solid()))
    {
        return None;
    }
    Some((b, offset))
}

/// A removed attachment returns the entire cluster. Creative pick always
/// supplies a single item, even for a shared cell.
pub(crate) fn detached(block: Block) -> Option<Stack> {
    let mut stack = pick(block)?;
    if let Some((count, _)) = block.candle() {
        stack.count = count;
    } else if block.resin_faces() != 0 {
        stack.count = block.resin_faces().count_ones() as u8;
    }
    Some(stack)
}

pub fn pick(block: Block) -> Option<Stack> {
    if Block::is_operator_item(block.launch_id()) || block.is_air() {
        return None;
    }
    let block = block.potted_plant().unwrap_or(block);
    let id = match block.launch_id() {
        0 | 8..=11 | 34 | 36 | 51 | 90 | 119 | 4229 | 4233 | 4382 | 4386 => return None,
        43 => 44,
        63 | 68 => 323,
        212 | 213 => 600,
        26 => 355,
        64 => 324,
        71 => 330,
        93 | 94 => 356,
        55 => 331,
        247 => 642,
        4308 => 653,
        248 => 287,
        62 => 61,
        74 => 73,
        75 => 76,
        92 => 354,
        118 => 380,
        4178 => 652,
        4280 => 4279,
        4283 => 4282,
        117 => 379,
        83 => 338,
        59 => 295,
        180 => crate::alchemy::CARROT,
        4253 => crate::orchard::SWEET_BERRIES,
        4254 => crate::orchard::COCOA_BEANS,
        4255 => crate::orchard::POTATO,
        4367 => crate::orchard::BEETROOT_SEEDS,
        4368 => crate::orchard::PITCHER_POD,
        4371 => crate::orchard::TORCHFLOWER_SEEDS,
        104 | 4274 => 361,
        105 | 4273 => 362,
        115 => 372,
        b => b,
    };
    crate::item(id)?;
    Some(Stack {
        meta: u64::from(block.variant()),
        ..Stack::one(id)
    })
}

#[test]
fn block_items_round_trip_and_active_states_pick_inactive_items() {
    for (item, id) in [
        (295, 59),
        (crate::alchemy::CARROT, 180),
        (181, 181),
        (361, 104),
        (362, 105),
        (372, 115),
        (355, 26),
        (331, 55),
        (356, 93),
        (324, 64),
        (330, 71),
        (354, 92),
        (379, 117),
        (380, 118),
        (338, 83),
    ] {
        let b = block(Stack::one(item)).unwrap();
        assert_eq!(b.launch_id(), id);
        assert_eq!(pick(b).unwrap().id, item);
    }
    for (b, id) in [
        (Block::LitFurnace, 61),
        (Block::UpperOpenWoodDoor, 324),
        (Block::LitWire, 331),
        (Block::GlowingOre, 73),
        (Block::PoweredRepeater, 356),
    ] {
        assert_eq!(pick(b).unwrap().id, id);
    }
    assert_eq!(pick(Block::RedWool).unwrap().meta, 14);
}
