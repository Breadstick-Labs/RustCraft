//! Shared liquid surfaces for terrain, sight lines, immersion and buoyancy.
//! A level counts horizontal steps from a source. A fall starts a fresh run.
use crate::{Block, World};
use glam::Vec3;

const LEVELS: [Block; 9] = [
    Block::Water,
    Block::FlowingWater,
    Block::WaterFlow2,
    Block::WaterFlow3,
    Block::WaterFlow4,
    Block::WaterFlow5,
    Block::WaterFlow6,
    Block::WaterFlow7,
    Block::FallingWater,
];

impl Block {
    pub const fn is_waterlogged(self) -> bool {
        (self.launch_id() == 160
            && self.state_id() >= Self::WhiteStainedGlassPaneWaterlogged.state_id())
            || (self.launch_id() == 4387 && self.state_id() >= Self::WetIceCrystal.state_id())
            || (self.launch_id() == 4388 && self.state_id() >= Self::WetIcicle.state_id())
            || (self.launch_id() == 4249 && self.state_id() >= Self::WetSulfurSpike.state_id())
            || (self.launch_id() == 4252 && self.state_id() >= Self::WetPointedDripstone.state_id())
            || (self.launch_id() == 4308 && self.state_id() >= Self::WetResinClump.state_id())
            || matches!(self.scaffolding(), Some((_, _, true)))
            || matches!(self.dried_ghast_state(), Some((_, _, true)))
            || matches!(
                self,
                Self::WetHeavyCore | Self::WetBarrier | Self::WetConduit
            )
            || (self.launch_id() == 4390 && self.state_id() >= Self::WetLight.state_id())
            || self.wet_pot()
            || self.wet_wood_shelf()
            || self.wet_activator()
            || self.wet_rail()
            || self.wet_sculk()
            || self.wet_rod()
            || self.wet_amethyst()
            || self.wet_lantern()
            || self.wet_candle()
            || self.wet_campfire()
            || matches!(self.copper_statue(), Some(s) if s.wet)
            || self.wet_lattice()
            || self.wet_board_or_chain()
            || self.wet_coral()
            || self.wet_aquatic()
            || self.wet_fixture()
            || self.wet_wall()
            || self.wet_root()
            || self.wet_garden()
            || self.wet_slab()
            || matches!(self.stair(), Some(s) if s.wet)
    }

    /// Only liquid consumers use this projection. Selection, support,
    /// collision and mining still see the solid geometry at this position.
    pub const fn water_material(self) -> Self {
        if self.is_waterlogged() || self.is_bubble_column() {
            Self::Water
        } else {
            self
        }
    }

    /// Full roots and grates seal every face. A bottom slab or stair
    /// holds its source above a solid floor. Lava
    /// contact still uses water_material even through that closed face.
    pub const fn downward_fluid(self) -> Self {
        if self.is_lower_slab()
            || self.is_lower_stair()
            || matches!(self.launch_id(), 154 | 227 | 4329 | 4332 | 4333 | 4389)
            || (matches!(self.launch_id(), 96 | 229 | 4275)
                && !self.is_upper_hatch()
                && !self.is_open_trapdoor())
        {
            self
        } else {
            self.water_material()
        }
    }

    pub const fn is_water(self) -> bool {
        matches!(self.launch_id(), 8 | 9 | 4229)
    }

    pub const fn is_bubble_column(self) -> bool {
        matches!(self, Self::BubbleColumn | Self::BubbleColumnDown)
    }

    pub const fn is_water_source(self) -> bool {
        matches!(self, Self::Water) || self.is_bubble_column()
    }

    /// Source water above this block carries the same current.
    pub const fn bubbles_above(self) -> Option<Self> {
        match self {
            Self::MagmaBlock | Self::BubbleColumnDown => Some(Self::BubbleColumnDown),
            Self::SoulSand | Self::BubbleColumn => Some(Self::BubbleColumn),
            _ => None,
        }
    }

    pub const fn water(level: u8) -> Self {
        LEVELS[level as usize]
    }

    pub const fn water_level(self) -> Option<u8> {
        match self.water_material() {
            Self::Water => Some(0),
            Self::FlowingWater => Some(1),
            Self::WaterFlow2 => Some(2),
            Self::WaterFlow3 => Some(3),
            Self::WaterFlow4 => Some(4),
            Self::WaterFlow5 => Some(5),
            Self::WaterFlow6 => Some(6),
            Self::WaterFlow7 => Some(7),
            Self::FallingWater => Some(8),
            _ => None,
        }
    }
}

/// A side is sealed when both touching quadrants of the partial
/// layer are solid. Lava contact still reads water_material directly.
pub fn side_open(w: &mut World, p: [i32; 3], direction: [i32; 3]) -> bool {
    side_open_at(p, direction, |[x, y, z]| w.get(x, y, z))
}

pub fn side_open_at(
    p: [i32; 3],
    direction: [i32; 3],
    mut read: impl FnMut([i32; 3]) -> Block,
) -> bool {
    let b = read(p);
    if matches!(b.launch_id(), 154 | 227 | 4389) {
        return false;
    }
    if b.is_open_trapdoor() {
        return b.hatch_side() != Some(direction);
    }
    let Some(stair) = b.stair() else {
        return true;
    };
    let face = match direction {
        [1, 0, 0] => 10,
        [-1, 0, 0] => 5,
        [0, 0, 1] => 12,
        [0, 0, -1] => 3,
        _ => return false,
    };
    let around = crate::shape::horizontal(p, read);
    stair.quadrants(around) & face != face
}

// The mesh stores y in 1/256 blocks. Round here so that our waterline agrees
// with it, including right at a chunk boundary or the lip of the last cell.
pub const SOURCE_HEIGHT: f32 = 228. / 256.;

/// Heights in upward-facing quad order, starting at the low x, low z corner.
/// Each corner reads the same four cells regardless of which column draws it.
pub fn corners([x, y, z]: [i32; 3], mut read: impl FnMut([i32; 3]) -> Block) -> [f32; 4] {
    let center = read([x, y, z]);
    if center.is_upper_hatch() && center.is_waterlogged() && !center.is_open_trapdoor() {
        return [13. / 16.; 4];
    }
    if (center.is_upper_slab() || center.is_upper_stair()) && center.is_waterlogged() {
        return [0.5; 4];
    }
    let lava = center.is_lava();
    let mut depth = [0u16; 4];
    let mut weight = [0u16; 4];
    let mut high = [0f32; 4];
    for dz in -1..=1 {
        for dx in -1..=1 {
            let block = read([x + dx, y, z + dz]);
            let level = if lava {
                block.lava_level()
            } else {
                block.water_level()
            };
            if level.is_none() && block != Block::Air {
                continue;
            }
            let above = level.is_some() && {
                let top = read([x + dx, y + 1, z + dz]).downward_fluid();
                if lava { top.is_lava() } else { top.is_water() }
            };
            for (i, [u, v]) in [[0, 0], [0, 1], [1, 1], [1, 0]].into_iter().enumerate() {
                if !(u - 1..=u).contains(&dx) || !(v - 1..=v).contains(&dz) {
                    continue;
                }
                if above || level == Some(8) {
                    high[i] = 1.;
                } else if level == Some(0) {
                    high[i] = high[i].max(SOURCE_HEIGHT);
                } else {
                    // A free edge falls toward the floor. Walls don't lower it.
                    depth[i] += u16::from(8 - level.unwrap_or(8));
                    weight[i] += 1;
                }
            }
        }
    }
    std::array::from_fn(|i| {
        if high[i] > 0. {
            high[i]
        } else {
            (256. * f32::from(depth[i]) / (9. * f32::from(weight[i].max(1)))).round() / 256.
        }
    })
}

/// Interpolate the same two triangles as the shared column index buffer.
pub fn height([a, b, c, d]: [f32; 4], x: f32, z: f32) -> f32 {
    if z >= x {
        a * (1. - z) + b * (z - x) + c * x
    } else {
        a * (1. - x) + d * (x - z) + c * z
    }
}

/// A ray entering a wet cell can hit a side, pass above the water
/// entirely, or cross one of the two sloping triangles inside the cell.
/// Pass the origin relative to the cell and the unscaled direction.
/// Returns the first ray parameter through range and the axis of entry.
pub fn intersection(h: [f32; 4], origin: Vec3, dir: Vec3, range: f32) -> Option<(f32, usize)> {
    let entry = crate::shape::Bounds::FULL.intersection(origin, dir, range)?;
    let start = origin + entry.0 * dir;
    if start.y <= height(h, start.x, start.z) {
        return Some(entry);
    }
    let [a, b, c, d] = h;
    let mut nearest = None;
    for (dx, dz, left) in [(c - b, b - a, true), (d - a, c - d, false)] {
        let normal = Vec3::new(-dx, 1., -dz);
        let rate = normal.dot(dir);
        if rate >= -1e-7 {
            continue;
        }
        let t = (a - normal.dot(origin)) / rate;
        let p = origin + t * dir;
        if (entry.0..=range).contains(&t)
            && (0.0..=1.).contains(&p.x)
            && (0.0..=1.).contains(&p.z)
            && (p.z >= p.x) == left
        {
            nearest = Some(nearest.map_or(t, |prior: f32| prior.min(t)));
        }
    }
    nearest.map(|t| (t, 1))
}

/// Contact with water, including a still pool with no current.
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub flow: [f32; 3],
    /// Vertical bubble currents accelerate independently of flowing water.
    pub bubbles: bool,
    /// The exact waterline at the feet, when the immersion check sampled it.
    /// Near the floor or in water reached only above the feet there is no sample.
    pub surface: Option<f32>,
}

impl World {
    /// Surface Y for a position inside a known water cell.
    pub fn water_surface(&mut self, at: [f32; 3]) -> f32 {
        Self::surface_at(at, |[x, y, z]| self.get(x, y, z))
    }

    /// Resolve a loaded water cell's surface without generating the columns
    /// used by the corner samples. Unknown neighbors are closed to flow.
    pub fn loaded_water_surface(&self, at: [f32; 3]) -> Option<f32> {
        let cell = at.map(|f| f.floor() as i32);
        self.loaded_block(cell)?.water_level()?;
        Some(Self::surface_at(at, |p| {
            self.loaded_block(p).unwrap_or(Block::Stone)
        }))
    }

    fn surface_at([x, y, z]: [f32; 3], read: impl FnMut([i32; 3]) -> Block) -> f32 {
        let cell = [x, y, z].map(|f| f.floor() as i32);
        let h = corners(cell, read);
        y.floor() + height(h, x - x.floor(), z - z.floor())
    }

    /// Use the same triangles as the mesh for the view and currents.
    pub fn medium(&mut self, at: [f32; 3]) -> Block {
        self.sample_medium(at).0
    }

    /// Sample the same surface and waterlogged geometry at a loaded boundary,
    /// treating missing neighbors as solid.
    pub fn loaded_medium(&self, at: [f32; 3]) -> Block {
        Self::medium_at(at, |p| self.loaded_block(p).unwrap_or(Block::Stone)).0
    }

    /// Breathing and starting a dive use the water in the eye's own cell.
    /// The boundary is inclusive. Even a fall reaches only 8/9 unless
    /// there is more water directly above. Preserve the host for bubbles.
    pub fn loaded_water_at_eye(&self, eye: [f32; 3]) -> Option<Block> {
        let [x, y, z] = eye.map(|c| c.floor() as i32);
        let block = self.loaded_block([x, y, z])?;
        let fluid = block.fluid()?;
        if fluid.kind != crate::FluidKind::Water {
            return None;
        }
        if eye[1] > y as f32 + fluid.height(self.loaded_block([x, y + 1, z])?) {
            return None;
        }
        if !block.is_water()
            && Self::in_waterlogged_solid(block, [x, y, z], eye, |p| {
                self.loaded_block(p).unwrap_or(Block::Stone)
            })
        {
            return None;
        }
        Some(block)
    }

    fn sample_medium(&mut self, at: [f32; 3]) -> (Block, Option<f32>) {
        Self::medium_at(at, |[x, y, z]| self.get(x, y, z))
    }

    fn medium_at(at: [f32; 3], mut read: impl FnMut([i32; 3]) -> Block) -> (Block, Option<f32>) {
        let cell = at.map(|f| f.floor() as i32);
        Self::medium_in(at, cell, read(cell), read)
    }

    fn medium_in(
        [x, y, z]: [f32; 3],
        cell: [i32; 3],
        block: Block,
        mut read: impl FnMut([i32; 3]) -> Block,
    ) -> (Block, Option<f32>) {
        if Self::in_waterlogged_solid(block, cell, [x, y, z], &mut read) {
            return (block.with_waterlogged(false), None);
        }
        let b = block.water_material();
        if !b.is_fluid() || y - y.floor() < 1. / 64. {
            return (b, None);
        }
        let surface = Self::surface_at([x, y, z], read);
        if y < surface {
            (b, Some(surface))
        } else {
            (Block::Air, None)
        }
    }

    fn in_waterlogged_solid(
        block: Block,
        cell: [i32; 3],
        [x, y, z]: [f32; 3],
        mut read: impl FnMut([i32; 3]) -> Block,
    ) -> bool {
        if (block.is_wall() || matches!(block.launch_id(), 85 | 96 | 213 | 214 | 229 | 4275 | 254))
            && block.is_waterlogged()
        {
            let solid = crate::shape::resolve(block, cell, block.launch_id() == 213, &mut read);
            let local = [x, y, z].map(|n| ((n - n.floor()) * 16.) as u8);
            if solid
                .parts()
                .iter()
                .any(|b| (0..3).all(|i| (b.min[i]..b.max[i]).contains(&local[i])))
            {
                return true;
            }
        }
        if let Some(stair) = block.stair()
            && stair.wet
        {
            let around = crate::shape::horizontal(cell, &mut read);
            let octant = usize::from(x - x.floor() >= 0.5)
                + 2 * usize::from(z - z.floor() >= 0.5)
                + 4 * usize::from(y - y.floor() >= 0.5);
            if stair.octants(around) & (1 << octant) != 0 {
                return true;
            }
        }
        block.is_waterlogged()
            && if y - y.floor() < 0.5 {
                block.is_lower_slab()
            } else {
                block.is_upper_slab()
            }
    }

    /// A stationary pool still counts as contact. Include the portion above
    /// partial blocks such as farmland, where feet rest below the water cell.
    pub fn water_current(&mut self, feet: [f32; 3], height: f32) -> Option<[f32; 3]> {
        self.water_contact(feet, height).map(|water| water.flow)
    }

    /// Share the immersion sample with callers that also need buoyancy.
    pub fn water_contact(&mut self, feet: [f32; 3], height: f32) -> Option<Contact> {
        Self::water_contact_at(feet, height, |[x, y, z]| self.get(x, y, z))
    }

    /// Passive entities must not generate columns just to measure a current.
    pub fn loaded_water_contact(&self, feet: [f32; 3], height: f32) -> Option<Contact> {
        Self::water_contact_at(feet, height, |p| {
            self.loaded_block(p).unwrap_or(Block::Stone)
        })
    }

    /// Reuse the free water block just read by `self.loaded_block(p)`.
    /// The caller checks immersion. Neighboring shapes use the usual face tests.
    pub fn loaded_free_water_current(&self, p: [i32; 3], block: Block) -> Option<Contact> {
        if !block.is_water() {
            return None;
        }
        Some(Self::current_in(
            p,
            block,
            block.water_level()?,
            None,
            |q| self.loaded_block(q).unwrap_or(Block::Stone),
        ))
    }

    fn water_contact_at(
        feet: [f32; 3],
        height: f32,
        mut read: impl FnMut([i32; 3]) -> Block,
    ) -> Option<Contact> {
        let [x, mut y, z] = feet.map(|f| f.floor() as i32);
        let mut block = read([x, y, z]);
        let (medium, surface) = Self::medium_in(feet, [x, y, z], block, &mut read);
        let level = if let Some(level) = medium.water_level() {
            level
        } else if feet[1] + height > (y + 1) as f32 {
            y += 1;
            block = read([x, y, z]);
            if block.is_lower_slab() && feet[1] + height <= y as f32 + 0.5 {
                return None;
            }
            if block.stair().is_some() {
                let rise = if block.is_lower_stair() { 0.5 } else { 0. };
                if feet[1] + height <= y as f32 + rise {
                    return None;
                }
                Self::medium_in(
                    [feet[0], y as f32 + rise, feet[2]],
                    [x, y, z],
                    block,
                    &mut read,
                )
                .0
                .water_level()?
            } else {
                block.water_level()?
            }
        } else {
            return None;
        };
        Some(Self::current_in([x, y, z], block, level, surface, read))
    }

    fn current_in(
        [x, y, z]: [i32; 3],
        block: Block,
        level: u8,
        surface: Option<f32>,
        mut read: impl FnMut([i32; 3]) -> Block,
    ) -> Contact {
        if block.is_bubble_column() {
            let vertical = if block == Block::BubbleColumn {
                1.
            } else {
                -1.
            };
            return Contact {
                flow: [0., vertical, 0.],
                bubbles: true,
                surface,
            };
        }
        let mut flow = Vec3::ZERO;
        // Every face of free water is open. Only a host shape can close
        // the inner face, so avoid rereading this cell for each direction.
        let free = block.is_water();
        for [dx, dz] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
            let side = read([x + dx, y, z + dz]);
            if (!free && !side_open_at([x, y, z], [dx, 0, dz], &mut read))
                || side.is_waterlogged()
                    && !side_open_at([x + dx, y, z + dz], [-dx, 0, -dz], &mut read)
            {
                continue;
            }
            let slope = if let Some(other) = side.water_level() {
                i32::from(other % 8) - i32::from(level % 8)
            } else if !side.is_solid() && read([x + dx, y - 1, z + dz]).water_material().is_water()
            {
                8 - i32::from(level % 8)
            } else {
                continue;
            };
            flow.x += (dx * slope) as f32;
            flow.z += (dz * slope) as f32;
        }
        let below = read([x, y - 1, z]);
        if (level == 8 && !below.is_solid()) || below == Block::FallingWater {
            flow.y = -6.;
        }
        Contact {
            flow: flow.normalize_or_zero().to_array(),
            bubbles: false,
            surface,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Generator,
        machines::Machines,
        player::Player,
        vehicles::{Fleet, VehicleKind},
    };
    use glam::Vec2;

    fn stream() -> World {
        let mut w = World::with_generator(42, Generator::End);
        for x in -5..5 {
            w.set(x, 109, -1, Block::Stone);
            for z in [-2, 0] {
                w.set(x, 110, z, Block::Stone);
            }
        }
        for level in 0..=7 {
            w.set(level - 4, 110, -1, Block::water(level as u8));
        }
        w
    }

    #[test]
    fn eyes_use_the_inclusive_cell_height_without_loading_the_far_bank() {
        let mut w = World::with_generator(42, Generator::Tall);
        let at = |y| [-0.25, y, -0.25];
        assert_eq!(w.loaded_water_at_eye(at(-20.)), None);
        assert_eq!(w.loaded_count(), 0);
        w.install(
            crate::ChunkPos::at(-1, -1),
            crate::Column::empty_for(w.generator()),
        );
        for y in [-20, 110] {
            for level in 0..=8 {
                let water = Block::water(level);
                w.set(-1, y, -1, water);
                let amount = if level == 8 { 8 } else { 8 - level };
                let top = y as f32 + f32::from(amount) / 9.;
                assert_eq!(w.loaded_water_at_eye(at(top.next_down())), Some(water));
                assert_eq!(w.loaded_water_at_eye(at(top)), Some(water));
                assert_eq!(w.loaded_water_at_eye(at(top.next_up())), None);
            }
        }
        w.set(-1, -20, -1, Block::WaterFlow7);
        for cap in [Block::Water, Block::WaterFlow7, Block::WetSlab] {
            w.set(-1, -19, -1, cap);
            assert_eq!(w.loaded_water_at_eye(at(-19.01)), Some(Block::WaterFlow7));
        }
        w.set(-1, -19, -1, Block::Lava);
        assert_eq!(w.loaded_water_at_eye(at(-19.01)), None);
        assert_eq!(w.loaded_count(), 1);
    }

    #[test]
    fn eyes_exclude_waterlogged_solids_and_keep_the_bubble_host() {
        let mut w = World::with_generator(42, Generator::End);
        for (host, low, high) in [
            (Block::WetSlab, false, true),
            (Block::WetUpperSlab, true, false),
            (Block::WetOakFence, false, false),
            (Block::BubbleColumn, true, true),
            (Block::BubbleColumnDown, true, true),
            (Block::cauldron(3), false, false),
            (Block::Lava, false, false),
        ] {
            w.set(-1, 110, -1, host);
            for (y, wet) in [(110.25, low), (110.75, high)] {
                assert_eq!(w.loaded_water_at_eye([-0.5, y, -0.5]), wet.then_some(host));
            }
        }
        w.set(-1, 110, -1, Block::WetOakFence);
        assert_eq!(
            w.loaded_water_at_eye([-0.18, 110.75, -0.18]),
            Some(Block::WetOakFence)
        );
        assert_eq!(w.loaded_count(), 1);
    }

    #[test]
    fn current_reuses_the_contact_cell_at_and_above_the_feet() {
        for block in [Block::Water, Block::WaterFlow7, Block::BubbleColumn] {
            for y in [109.875, 110.] {
                let mut center_reads = 0;
                let contact = World::water_contact_at([0.5, y, 0.5], 0.25, |p| {
                    if p == [0, 110, 0] {
                        center_reads += 1;
                        block
                    } else {
                        Block::Air
                    }
                })
                .unwrap();
                assert_eq!(contact.bubbles, block.is_bubble_column());
                assert_eq!(center_reads, 1, "{block:?} at {y}");
            }
        }
    }

    #[test]
    fn known_free_water_uses_the_same_current_without_loading_the_far_bank() {
        let mut w = World::with_generator(42, Generator::End);
        let cell = [-1, 110, 6];
        w.set(-2, 110, 6, Block::Water);
        w.set(-1, 110, 5, Block::WetSlab);
        for block in (0..=8)
            .map(Block::water)
            .chain([Block::BubbleColumn, Block::BubbleColumnDown])
        {
            w.set(-1, 110, 6, block);
            let at = w.loaded_block(cell).unwrap();
            let direct = w.loaded_free_water_current(cell, at).unwrap();
            let full = w.loaded_water_contact([-0.5, 110., 6.5], 0.).unwrap();
            assert_eq!(direct.flow, full.flow);
            assert_eq!(direct.bubbles, full.bubbles);
            assert_eq!(direct.surface, None);
        }
        w.set(-1, 110, 6, Block::WetSlab);
        assert!(w.loaded_free_water_current(cell, Block::WetSlab).is_none());
        assert_eq!(w.loaded_count(), 1);
    }

    #[test]
    fn passive_contact_does_not_load_the_far_bank() {
        let mut w = World::with_generator(42, Generator::End);
        assert!(w.loaded_water_contact([-0.5, 110., 0.5], 0.25).is_none());
        assert_eq!(w.loaded_count(), 0);
        w.set(-1, 110, 0, Block::FlowingWater);
        w.set(-2, 110, 0, Block::Water);
        let feet = [-0.5, 110.1, 0.5];
        let contact = w.loaded_water_contact(feet, 0.25).unwrap();
        assert_eq!(contact.flow, [1., 0., 0.]);
        assert!(contact.surface.unwrap() > feet[1]);
        assert_eq!(w.loaded_count(), 1);
        assert_eq!(w.water_current(feet, 0.25), Some(contact.flow));
    }

    #[test]
    fn the_same_sloping_surface_controls_immersion_and_current() {
        let mut w = stream();
        for x in -4..=3 {
            let mut prev = f32::INFINITY;
            for i in 0..16 {
                let x = x as f32 + i as f32 / 16.;
                let h = w.water_surface([x, 110., -0.5]);
                assert!(h <= prev);
                prev = h;
                let foot = [x, h - 0.001, -0.5];
                let air = [x, h + 0.001, -0.5];
                assert!(w.medium(foot).is_water());
                assert_eq!(w.loaded_medium(foot), w.medium(foot));
                assert_eq!(w.loaded_medium(air), w.medium(air));
                assert_eq!(w.water_contact(foot, 0.25).unwrap().surface, Some(h));
                assert_eq!(w.water_current(foot, 0.25), Some([1., 0., 0.]));
                assert_eq!(w.medium(air), Block::Air);
                assert_eq!(w.water_current(air, 0.25), None);
            }
        }
        let lip = w.water_surface([3.999, 110., -0.5]) - 110.;
        assert!((0.02..0.1).contains(&lip));
        assert_eq!(w.water_current([4., 110., -0.5], 0.25), None);
    }

    #[test]
    fn a_surface_sample_belongs_only_to_the_immersed_feet_cell() {
        let mut w = stream();
        let at = |y| [-0.375, y, -0.625];
        w.set(-1, 110, -1, Block::WetSlab);
        assert!(w.water_contact(at(110.25), 0.25).is_none());
        assert_eq!(w.loaded_medium(at(110.25)), w.medium(at(110.25)));
        assert_eq!(w.loaded_medium(at(110.75)), w.medium(at(110.75)));
        let wet = w.water_contact(at(110.75), 0.25).unwrap();
        assert_eq!(wet.surface, Some(110. + SOURCE_HEIGHT));

        w.set(-1, 110, -1, Block::Water);
        let low = w.water_contact(at(110. + 1. / 128.), 0.25).unwrap();
        assert_eq!(low.surface, None);

        w.set(-1, 110, -1, Block::Farmland);
        w.set(-1, 111, -1, Block::FlowingWater);
        let feet = at(110. + 15. / 16.);
        assert_eq!(w.medium(feet), Block::Farmland);
        assert_eq!(w.water_contact(feet, 0.25).unwrap().surface, None);
    }

    #[test]
    fn waterlogged_quadrants_accept_buckets_but_not_solid_picks() {
        let mut w = World::new(64);
        let mut player = Player::in_world(&w);
        player.pitch = -std::f32::consts::FRAC_PI_2;
        w.set(5, 109, 0, Block::Stone);
        for meta in 0..16 {
            let pane = Block::from_item(160, meta).unwrap().with_pane_water(true);
            w.set(5, 110, 0, pane);
            for (x, z) in [
                (5.25, 0.25),
                (5.25, 0.75),
                (5.75, 0.25),
                (5.75, 0.75),
                (5.5, 0.5),
            ] {
                player.relocate([x, 111., z]);
                let post = x == 5.5;
                let expected = if post {
                    111.
                } else {
                    w.water_surface([x, 110., z])
                };
                assert_eq!(
                    player.target(&mut w).unwrap().cell.y,
                    if post { 110 } else { 109 }
                );
                assert_eq!(player.target_with_bucket(&mut w, true).unwrap().cell.y, 110);
                let (cell, distance) = player.sight(&mut w, -Vec3::Y, 5.).unwrap();
                assert_eq!(cell.to_array(), [5, 110, 0]);
                assert!((player.eye().y - distance - expected).abs() < 1e-5);
                w.set(5, 111, 0, Block::Glass);
                assert_eq!(player.target_surface(&mut w).unwrap().cell.y, 111);
                w.set(5, 111, 0, Block::Air);
            }
        }
    }

    #[test]
    fn sight_and_buckets_skip_air_above_a_stream_and_hit_both_surface_triangles() {
        let mut w = stream();
        let mut p = Player::in_world(&w);
        // Sight can see a wall through the dry part of the last wet cell.
        p.relocate([4.5, 109., -0.5]);
        w.set(2, 110, -1, Block::Stone);
        let (cell, _) = p.sight(&mut w, -Vec3::X, 4.).unwrap();
        assert_eq!(cell.to_array(), [2, 110, -1]);
        w.set(2, 110, -1, Block::WaterFlow6);
        w.set(3, 110, 0, Block::WaterFlow5);
        for z in [-0.8, -0.2] {
            p.relocate([3.5, 110., z]);
            let (cell, distance) = p.sight(&mut w, -Vec3::Y, 5.).unwrap();
            assert_eq!(cell.to_array(), [3, 110, -1]);
            assert!((p.eye().y - distance - w.water_surface([3.5, 110., z])).abs() < 0.00001);
            assert_eq!(
                crate::player::surface_distance(
                    &mut w,
                    cell.to_array(),
                    p.eye().to_array(),
                    [0., -1., 0.]
                ),
                Some(distance)
            );
        }
        p.yaw = std::f32::consts::FRAC_PI_2;
        w.set(-3, 110, -1, Block::Stone);
        p.relocate([-5.5, 109.34, -0.5]);
        assert_eq!(p.target_with_bucket(&mut w, true).unwrap().cell.x, -3);
        p.relocate([-5.5, 109.1, -0.5]);
        assert_eq!(p.target_with_bucket(&mut w, true).unwrap().cell.x, -4);
        assert_eq!(p.target(&mut w).unwrap().cell.x, -3);
    }

    #[test]
    fn currents_move_a_player_in_both_directions_without_crossing_a_roof_or_floor() {
        for (column, sign) in [(Block::BubbleColumn, 1.), (Block::BubbleColumnDown, -1.)] {
            let mut w = World::with_generator(42, Generator::Tall);
            let mut p = Player::in_world(&w);
            let start = [1.5, -30., 1.5];
            p.relocate(start);
            for y in -40..=-20 {
                w.set(
                    1,
                    y,
                    1,
                    if y == -40 || y == -20 {
                        Block::Stone
                    } else {
                        column
                    },
                );
            }
            assert_eq!(w.water_current(start, 0.5), Some([0., sign, 0.]));
            assert!(w.medium(start).is_water());
            for _ in 0..20 {
                p.step(&mut w, Vec2::ZERO, false, 0.05);
            }
            assert!(
                (p.feet[1] - start[1]) * sign > 3.,
                "{column:?} {:?}",
                p.feet
            );
            for _ in 0..60 {
                p.step(&mut w, Vec2::ZERO, false, 0.05);
            }
            assert!((-39.0..=-21.79).contains(&p.feet[1]));
        }
    }

    #[test]
    fn currents_turn_cancel_and_fall() {
        let mut w = stream();
        let point = [-1.5, 110., -0.5];
        w.set(-1, 110, -1, Block::Stone);
        w.set(-2, 110, 0, Block::WaterFlow3);
        let flow = Vec3::from(w.water_current(point, 0.25).unwrap());
        assert!(flow.abs_diff_eq(Vec3::new(1., 0., 1.).normalize(), 1e-6));
        w.set(-2, 110, 0, Block::Stone);
        w.set(-1, 110, -1, Block::FlowingWater);
        assert_eq!(w.water_current(point, 0.25), Some([0.; 3]));
        w.set(-2, 109, -1, Block::FallingWater);
        assert_eq!(w.water_current(point, 0.25), Some([0., -1., 0.]));
    }

    #[test]
    fn a_boat_follows_the_waterline_and_a_wading_player_drifts_but_flight_is_free() {
        let mut w = stream();
        let mut p = Player::in_world(&w);
        let feet = [-1.5, 110., -0.5];
        p.relocate(feet);
        p.fly(&mut w, Vec2::ZERO, 0., 0.05);
        assert_eq!(p.feet, feet);
        let mut fleet = Fleet::default();
        let mut machines = Machines::default();
        fleet
            .launch(&mut w, VehicleKind::Boat, [-2, 110, -1], [1., 0., 0.])
            .unwrap();
        let start = fleet.views().next().unwrap().at;
        for t in 1..=20 {
            p.step(&mut w, Vec2::ZERO, false, 0.05);
            fleet.tick(&mut w, &mut machines, &[feet], t);
        }
        let end = fleet.views().next().unwrap().at;
        assert!((p.feet[0] - feet[0] - 1.39).abs() < 0.01);
        assert!(end[0] > start[0] + 1. && end[1] < start[1]);
        assert!((w.water_surface(end) - end[1] - 0.04).abs() < 0.001);
    }
}
