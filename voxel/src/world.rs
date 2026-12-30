mod batch;

use crate::{Block, ChunkPos, Column, Snapshot, WIDTH};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, VecDeque},
    io,
    path::Path,
    sync::{Arc, Mutex},
};

pub(crate) type Edits = BTreeMap<ChunkPos, Arc<BTreeMap<u32, Block>>>;

/// Natural designs live on unedited structure cells only. The simulation
/// converts these into portable layers before a mount leaves the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BannerDesign {
    Outpost,
    EndCity,
}

struct CachedLight {
    // Each bit identifies one neighbor present during the solve. A partial
    // field at a streaming boundary must never answer a full terrain query.
    neighbors: u8,
    levels: Box<[u8]>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LightQuery {
    Full,
    Sky,
    Loaded,
}

pub struct World {
    // Only the remote graphical client fills this small overlay. Exact
    // terrain, light, replication, meshing and checkpoints never include it.
    previews: Vec<([i32; 3], Block)>,
    // Socket contents belong to the encounter save. Mirror their positions
    // for collision and picking without editing generated terrain.
    frame_eyes: BTreeSet<[i32; 3]>,
    pub(crate) seed: u64,
    pub(crate) generator: crate::Generator,
    pub(crate) edits: Arc<Edits>,
    pub(crate) wither_roses: usize,
    pub(crate) channels: crate::spawners::Channels,
    pub(crate) spawners: crate::spawners::Index,
    // Original designs only. Rebuilt on column install, never saved.
    site_banners: BTreeSet<[i32; 3]>,
    site_pots: BTreeSet<[i32; 3]>,
    // One notification per resident column, even on a client without a
    // simulation. The host consumes these in bounded batches.
    fresh: BTreeSet<ChunkPos>,
    columns: HashMap<ChunkPos, Column>,
    prepared: HashMap<ChunkPos, Column>,
    // Immutable generator samples, never installed or used for simulation.
    site_samples: Mutex<VecDeque<(ChunkPos, Column)>>,
    light_cache: HashMap<ChunkPos, CachedLight>,
    // Player coordinates belong to the caller. Only keep this step's
    // displacement until all local players have taken their turn.
    pub(crate) pushes: Vec<(crate::player::PlayerBody, [f32; 3])>,
    pub(crate) launches: Vec<([f32; 3], crate::machines::PressureBody, [f32; 3])>,
}

impl World {
    pub fn new(seed: u64) -> Self {
        Self::with_generator(seed, crate::Generator::CURRENT)
    }
    pub fn with_generator(seed: u64, generator: crate::Generator) -> Self {
        Self {
            previews: Vec::new(),
            frame_eyes: BTreeSet::new(),
            seed,
            generator,
            edits: Arc::default(),
            wither_roses: 0,
            channels: Default::default(),
            spawners: Default::default(),
            site_banners: BTreeSet::new(),
            site_pots: BTreeSet::new(),
            fresh: BTreeSet::new(),
            columns: HashMap::new(),
            prepared: HashMap::new(),
            site_samples: Mutex::default(),
            light_cache: Default::default(),
            pushes: Vec::new(),
            launches: Vec::new(),
        }
    }

    pub fn min_y(&self) -> i32 {
        self.generator.min_y()
    }
    pub fn max_y(&self) -> i32 {
        self.generator.max_y()
    }
    pub fn contains_y(&self, y: i32) -> bool {
        self.generator.contains_y(y)
    }
    /// Wither roses only occur in the edit layer. Skip mob contact scans
    /// entirely until one has been placed in this dimension.
    pub fn has_wither_roses(&self) -> bool {
        self.wither_roses != 0
    }

    pub fn generator(&self) -> crate::Generator {
        self.generator
    }

    pub fn surface(&self, x: i32, z: i32) -> crate::climate::Surface {
        let old = self.generator.base_surface(self.seed, x.into(), z.into());
        if self.generator.has_millwater() {
            crate::millwater::surface(self.seed, x, z, old)
        } else {
            old
        }
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn loaded(&self, pos: ChunkPos) -> Option<&Column> {
        self.columns.get(&pos)
    }

    pub fn loaded_positions(&self) -> impl Iterator<Item = ChunkPos> + '_ {
        self.columns.keys().copied()
    }

    pub fn loaded_columns(&self) -> impl Iterator<Item = (ChunkPos, &Column)> {
        self.columns.iter().map(|(&pos, col)| (pos, col))
    }

    pub fn loaded_count(&self) -> usize {
        self.columns.len()
    }

    /// Claim nearby installations for fluid simulation. A distant column
    /// stays dormant until approached, without a timer in the save file.
    pub fn take_fresh_column(&mut self, center: ChunkPos, radius: u8) -> Option<ChunkPos> {
        let lo = ChunkPos {
            x: center.x.saturating_sub(radius.into()),
            z: i32::MIN,
        };
        let hi = ChunkPos {
            x: center.x.saturating_add(radius.into()),
            z: i32::MAX,
        };
        let pos = self
            .fresh
            .range(lo..=hi)
            .filter(|p| p.z.abs_diff(center.z) <= radius as u32)
            .min_by_key(|p| p.x.abs_diff(center.x).max(p.z.abs_diff(center.z)))
            .copied()?;
        self.fresh.take(&pos)
    }

    /// Install freshly generated terrain, replaying edits made before or during generation.
    pub fn install(&mut self, pos: ChunkPos, column: Column) {
        self.column_or_insert_with(pos, |_| column);
    }

    fn column_or_insert_with(
        &mut self,
        pos: ChunkPos,
        generate: impl FnOnce(&mut HashMap<ChunkPos, Column>) -> Column,
    ) -> &Column {
        self.columns.entry(pos).or_insert_with(|| {
            let mut column = generate(&mut self.prepared);
            column.fit(self.generator);
            if let Some(edits) = self.edits.get(&pos) {
                for (&index, &block) in edits.iter() {
                    let i = index as usize;
                    column.set_signed(
                        i % WIDTH,
                        column.min_y() + (i / (WIDTH * WIDTH)) as i32,
                        i / WIDTH % WIDTH,
                        block,
                    );
                }
            }
            self.fresh.insert(pos);
            self.site_banners.extend(column.site_banners(pos));
            self.site_pots.extend(column.site_pots(pos));
            // Index final cells only, after replaying any broken or retuned cage.
            for (key, block) in column.cages() {
                if block.indexed_device() {
                    self.spawners.set(pos, key, block);
                }
            }
            column
        })
    }

    pub fn column(&mut self, pos: ChunkPos) -> &Column {
        let generator = self.generator;
        let seed = self.seed;
        self.column_or_insert_with(pos, |ready| {
            ready
                .remove(&pos)
                .unwrap_or_else(|| generator.column(seed, pos))
        })
    }

    pub fn unload(&mut self, pos: ChunkPos) {
        if let Some(column) = self.columns.remove(&pos) {
            self.fresh.remove(&pos);
            for p in column.site_banners(pos) {
                self.site_banners.remove(&p);
            }
            for p in column.site_pots(pos) {
                self.site_pots.remove(&p);
            }
            for (key, block) in column.cages() {
                if block.indexed_device()
                    && !self
                        .edits
                        .get(&pos)
                        .is_some_and(|edits| edits.contains_key(&key))
                {
                    self.spawners.set(pos, key, Block::Air);
                }
            }
            // The column may return with different lighting before the next
            // sample, leaving the same set of neighbors in memory.
            self.invalidate_lighting(pos);
        }
    }

    /// Replace transient collision and targeting hints without dirtying terrain.
    /// An authoritative non-air edit always wins, even before reconciliation.
    pub fn preview_blocks(&mut self, blocks: &[([i32; 3], Block)]) {
        self.previews.clear();
        self.previews.extend_from_slice(blocks);
    }

    #[inline]
    fn displayed(&self, cell: [i32; 3], block: Block) -> Block {
        if !self.previews.is_empty()
            && block == Block::Air
            && let Some((_, b)) = self.previews.iter().find(|(at, _)| *at == cell)
        {
            return *b;
        }
        block
    }

    /// Gameplay reads empty space for every kind of air.
    pub fn get(&mut self, x: i32, y: i32, z: i32) -> Block {
        let block = self.block_state([x, y, z]).effective();
        self.displayed([x, y, z], block)
    }

    /// Exact stored state, loading valid columns on demand. Outside the
    /// build interval no block can be written and no column should be loaded.
    pub fn block_state(&mut self, [x, y, z]: [i32; 3]) -> Block {
        if !self.contains_y(y) {
            return Block::VoidAir;
        }
        self.column(ChunkPos::at(x, z))
            .get_signed(local(x), y, local(z))
    }

    /// Inspect state without causing generation. Unloaded and out-of-bounds
    /// cells both read as void air. Use loaded_block to defer simulation.
    pub fn loaded_state(&self, p: [i32; 3]) -> Block {
        self.loaded_cell(p).unwrap_or(Block::VoidAir)
    }

    /// A stored cell, preserving air variants. Palette guards must distinguish
    /// an explicit void-air edit from a missing or out-of-bounds cell.
    pub fn loaded_cell(&self, [x, y, z]: [i32; 3]) -> Option<Block> {
        if !self.contains_y(y) {
            return None;
        }
        self.loaded(ChunkPos::at(x, z))
            .map(|col| col.get_signed(local(x), y, local(z)))
    }

    /// Read across an old structure boundary without activating its neighbor.
    /// A missing column may require generation. Keep a few pristine samples
    /// so repeated previews never need to replay edits or poll a terrain job.
    pub fn site_cell(&self, p @ [x, y, z]: [i32; 3]) -> Block {
        if !self.contains_y(y) {
            return Block::VoidAir;
        }
        if let Some(block) = self.loaded_cell(p).or_else(|| self.edited_block(p)) {
            return block;
        }
        let pos = ChunkPos::at(x, z);
        let read = |c: &Column| c.get_signed(local(x), y, local(z));
        if let Some(column) = self.prepared.get(&pos) {
            return read(column);
        }
        let mut samples = self.site_samples.lock().unwrap();
        if let Some((_, column)) = samples.iter().find(|(at, _)| *at == pos) {
            return read(column);
        }
        let column = self.generator.column(self.seed, pos);
        let block = read(&column);
        if samples.len() == 4 {
            samples.pop_front();
        }
        samples.push_back((pos, column));
        block
    }

    /// Read a cell without generating a column for an inactive simulation.
    /// Outside the vertical bounds the value is known even without a column.
    pub fn loaded_block(&self, [x, y, z]: [i32; 3]) -> Option<Block> {
        if !self.contains_y(y) {
            return Some(Block::Air);
        }
        self.loaded(ChunkPos::at(x, z)).map(|column| {
            self.displayed(
                [x, y, z],
                column.get_signed(local(x), y, local(z)).effective(),
            )
        })
    }

    /// Query before removal, while the source column is still live.
    pub fn site_banner(&self, p: [i32; 3]) -> Option<BannerDesign> {
        if !self.site_banners.contains(&p) {
            return None;
        }
        self.original_design(p)
    }

    fn original_design(&self, p: [i32; 3]) -> Option<BannerDesign> {
        let pose = self.loaded_block(p)?.banner()?;
        if !pose.wall || self.edited_block(p).is_some() {
            return None;
        }
        match (self.generator, pose.color) {
            (g, 0) if g.has_furnished_overworld() => Some(BannerDesign::Outpost),
            (crate::Generator::FurnishedEnd | crate::Generator::RegionalEnd, 2) => {
                Some(BannerDesign::EndCity)
            }
            _ => None,
        }
    }

    /// Visit only resident markers. A player edit can replace even a banner
    /// with the same pose, so resolve the design against live cells.
    pub fn site_banners_near(
        &self,
        center: [i32; 3],
        radius: u8,
    ) -> impl Iterator<Item = ([i32; 3], BannerDesign)> + '_ {
        Self::site_cells(&self.site_banners, center, radius)
            .filter_map(|p| self.original_design(p).map(|design| (p, design)))
    }

    /// Live, unmodified trial pots. The host can show their designs before
    /// opening a container without generating terrain or revealing loot.
    pub fn site_pots_near(
        &self,
        center: [i32; 3],
        radius: u8,
    ) -> impl Iterator<Item = [i32; 3]> + '_ {
        Self::site_cells(&self.site_pots, center, radius).filter(|&p| {
            self.edited_block(p).is_none()
                && self.loaded_block(p).is_some_and(|b| b.launch_id() == 4328)
        })
    }

    fn site_cells(
        sites: &BTreeSet<[i32; 3]>,
        [x, y, z]: [i32; 3],
        radius: u8,
    ) -> impl Iterator<Item = [i32; 3]> + '_ {
        let r = i32::from(radius);
        let lo = [x.saturating_sub(r), i32::MIN, i32::MIN];
        let hi = [x.saturating_add(r), i32::MAX, i32::MAX];
        sites
            .range(lo..=hi)
            .filter(move |p| {
                p[1].abs_diff(y) <= u32::from(radius) && p[2].abs_diff(z) <= u32::from(radius)
            })
            .copied()
    }

    /// An explicit Chest override is a replacement even if the generated
    /// cell was also a chest. A write to another cell never changes its source.
    pub fn chest_source(&mut self, p: [i32; 3]) -> Option<crate::ChestSource> {
        let [x, y, z] = p;
        // structures() controls overworld navigation. New destination
        // generators also own natural chests without enabling stronghold eyes.
        let loot = self.generator.structures()
            || matches!(
                self.generator.landmark_layout(),
                crate::Generator::NetherLandmarks
                    | crate::Generator::EndIslands
                    | crate::Generator::NaturalNether
                    | crate::Generator::NaturalEnd
            );
        if !loot || !self.contains_y(y) || self.edited_block(p).is_some() {
            return None;
        }
        self.column(ChunkPos::at(x, z))
            .chest_source(local(x), y, local(z))
    }

    /// Check a persisted override without loading or generating its column.
    pub fn edited_block(&self, [x, y, z]: [i32; 3]) -> Option<Block> {
        if !self.contains_y(y) {
            return None;
        }
        let ix = (((y - self.min_y()) as usize * WIDTH + local(z)) * WIDTH + local(x)) as u32;
        self.edits.get(&ChunkPos::at(x, z))?.get(&ix).copied()
    }

    /// A furnace in a generated structure starts without an edit. Once it
    /// has an inventory, keep its kind available to the simulation even
    /// when the source column is unloaded. No geometry has changed.
    pub fn retain_furnace(&mut self, p @ [x, y, z]: [i32; 3]) {
        if self.edited_block(p).is_none()
            && let Some(b) = self.loaded_block(p)
            && b.is_furnace()
        {
            let index =
                (((y - self.min_y()) as usize * WIDTH + local(z)) * WIDTH + local(x)) as u32;
            let edits = Arc::make_mut(&mut self.edits)
                .entry(ChunkPos::at(x, z))
                .or_default();
            Arc::make_mut(edits).insert(index, b);
        }
    }

    /// A far hook or wire can change pose while its column is streamed out.
    /// Reuse the sparse replication path instead of generating the terrain.
    pub(crate) fn set_tripwire_pose(&mut self, [x, y, z]: [i32; 3], block: Block) -> bool {
        debug_assert!(matches!(block.launch_id(), 247 | 248));
        let pos = ChunkPos::at(x, z);
        if self.columns.contains_key(&pos) {
            return self.set(x, y, z, block);
        }
        if !self.contains_y(y) {
            return false;
        }
        let index = (((y - self.min_y()) as usize * WIDTH + local(z)) * WIDTH + local(x)) as u32;
        self.apply_edits(pos, &[(index, block)])
    }

    /// Restore the encounter's socket contents, or the visible subset on
    /// a remote client. A stale entry cannot change a non-frame shape.
    pub fn set_frame_eyes(&mut self, cells: impl IntoIterator<Item = [i32; 3]>) {
        self.frame_eyes.clear();
        self.frame_eyes.extend(cells);
    }

    pub fn insert_frame_eye(&mut self, cell: [i32; 3]) {
        self.frame_eyes.insert(cell);
    }

    pub(crate) fn filled_frame(&self, cell: [i32; 3], block: Block) -> bool {
        block.launch_id() == 120 && self.frame_eyes.contains(&cell)
    }

    pub fn set(&mut self, x: i32, y: i32, z: i32, block: Block) -> bool {
        if !self.contains_y(y) {
            return false;
        }
        let cell = [x, y, z];
        let pos = ChunkPos::at(x, z);
        self.column(pos);
        let (x, z) = (local(x), local(z));
        let index = (((y - self.min_y()) as usize * WIDTH + z) * WIDTH + x) as u32;
        let column = self.columns.get_mut(&pos).expect("column loaded");
        let old = column.get_signed(x, y, z);
        if !column.set_signed(x, y, z, block) {
            return false;
        }
        if old.launch_id() == 120 {
            self.frame_eyes.remove(&cell);
        }
        if !self.light_cache.is_empty() {
            if crate::lighting::changes_occlusion(old, block) {
                self.invalidate_lighting(pos);
            } else if old.emission() != block.emission() {
                self.invalidate_emission(pos, x, z, old.emission().max(block.emission()));
            }
        }
        let edits = Arc::make_mut(&mut self.edits).entry(pos).or_default();
        let prior = Arc::make_mut(edits).insert(index, block);
        if prior == Some(Block::WitherRose) {
            self.wither_roses -= 1;
        }
        if block == Block::WitherRose {
            self.wither_roses += 1;
        }
        if old.indexed_channel() || block.indexed_channel() {
            self.channels.channel(pos, index, block);
        }
        if old.indexed_device() || block.indexed_device() {
            self.spawners.set(pos, index, block);
        }
        true
    }

    // With unchanged occlusion only the emitter can affect the light field.
    // Each step costs at least one, so skip columns where even the stronger
    // of the old and new levels would already have fallen to zero.
    fn invalidate_emission(&mut self, pos: ChunkPos, x: usize, z: usize, level: u8) {
        let distances = |i: usize| [(-1, i + 1), (0, 0), (1, WIDTH - i)];
        for (dz, rows) in distances(z) {
            for (dx, cols) in distances(x) {
                if rows + cols < usize::from(level) {
                    self.light_cache.remove(&ChunkPos {
                        x: pos.x + dx,
                        z: pos.z + dz,
                    });
                }
            }
        }
    }

    fn invalidate_lighting(&mut self, pos: ChunkPos) {
        for dz in -1..=1 {
            for dx in -1..=1 {
                self.light_cache.remove(&ChunkPos {
                    x: pos.x.saturating_add(dx),
                    z: pos.z.saturating_add(dz),
                });
            }
        }
    }

    /// Sky and emitted light at a cell. Cache only the center column of each solve.
    pub fn light_at(&mut self, p: [i32; 3], sky_strength: u8) -> u8 {
        self.sample_light(p, sky_strength, LightQuery::Full)
    }

    /// Light in the resident terrain only, using the same missing neighbors
    /// as the renderer. Do not bring a column into simulation for a sensor.
    pub fn loaded_light_at(&mut self, p: [i32; 3], sky_strength: u8) -> Option<u8> {
        self.loaded(ChunkPos::at(p[0], p[2]))?;
        Some(self.sample_light(p, sky_strength, LightQuery::Loaded))
    }

    /// The daylight detector excludes block emission, including beneath a roof.
    pub(crate) fn sky_at(&mut self, p: [i32; 3]) -> u8 {
        self.sample_light(p, 15, LightQuery::Sky)
    }

    fn sample_light(&mut self, [x, y, z]: [i32; 3], sky_strength: u8, query: LightQuery) -> u8 {
        if y >= self.max_y() {
            return sky_strength.min(15);
        }
        if y < self.min_y() {
            return 0;
        }
        let pos = ChunkPos::at(x, z);
        let ring = [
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
            x: pos.x + dx,
            z: pos.z + dz,
        });
        let neighbors = if query == LightQuery::Loaded {
            ring.iter().enumerate().fold(0u8, |bits, (i, p)| {
                bits | (u8::from(self.columns.contains_key(p)) << i)
            })
        } else {
            u8::MAX
        };
        if self
            .light_cache
            .get(&pos)
            .is_none_or(|entry| entry.neighbors != neighbors)
        {
            // Open-sky crops already have the maximum possible light. Avoid
            // a nine-column solve for each field on the same growth tick.
            if sky_strength >= 15 {
                let column = self.column(pos);
                if (y..column.min_y() + column.occupied_height() as i32)
                    .all(|h| crate::lighting::passes_sky(column.get_signed(local(x), h, local(z))))
                {
                    return 15;
                }
            }
            if query != LightQuery::Loaded {
                self.column(pos);
                for neighbor in ring {
                    self.column(neighbor);
                }
            }
            let field = crate::lighting::ColumnLight::build(
                &self.columns[&pos],
                ring.map(|p| self.columns.get(&p)),
            );
            self.light_cache.insert(
                pos,
                CachedLight {
                    neighbors,
                    levels: field.center_solved(),
                },
            );
        }
        let packed = self.light_cache[&pos]
            .levels
            .get(((y - self.min_y()) as usize * WIDTH + local(z)) * WIDTH + local(x))
            .copied()
            .unwrap_or(0xf0);
        let sky = (packed >> 4).saturating_sub(15u8.saturating_sub(sky_strength));
        if query != LightQuery::Sky {
            (packed & 15).max(sky)
        } else {
            sky
        }
    }

    /// Cheap immutable save input for a serialized background writer.
    pub fn snapshot(&self) -> Snapshot {
        Snapshot::new(self.seed, self.generator, self.edits.clone())
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        self.snapshot().save(path)
    }
    pub fn load(path: &Path) -> io::Result<Self> {
        crate::save::load(path)
    }
}

fn local(coord: i32) -> usize {
    coord.rem_euclid(WIDTH as i32) as usize
}
#[path = "overlay.rs"]
mod overlay;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn predicted_blocks_affect_rays_without_changing_edits_or_overriding_conflicts() {
        use crate::player::Player;
        let mut w = World::with_generator(7, crate::Generator::End);
        let mut player = Player::new(7);
        player.feet = [0.5, 100., 0.5];
        player.pitch = 0.;
        player.yaw = 0.;
        let p = [0, 101, -2];
        let pos = ChunkPos::at(0, -2);
        assert_eq!(w.get(0, 101, -2), Block::Air);
        let light = w.loaded_light_at(p, 15);
        let count = w.column_edit_count(pos);
        w.preview_blocks(&[(p, Block::Dirt)]);
        assert_eq!(player.target(&mut w).unwrap().cell.to_array(), p);
        assert_eq!(w.loaded_block(p), Some(Block::Dirt));
        assert_eq!(w.block_state(p).effective(), Block::Air);
        assert_eq!(w.column_edit_count(pos), count);
        assert_eq!(w.loaded_light_at(p, 15), light);
        w.preview_blocks(&[]);
        assert_eq!(w.get(0, 101, -2), Block::Air);
        w.preview_blocks(&[(p, Block::Dirt)]);
        let index = (((101 - w.min_y()) as usize * WIDTH + local(-2)) * WIDTH) as u32;
        assert!(w.apply_edits(pos, &[(index, Block::Stone)]));
        assert_eq!(w.get(0, 101, -2), Block::Stone);
        w.preview_blocks(&[]);
        assert_eq!(w.get(0, 101, -2), Block::Stone);
    }

    #[test]
    fn specialized_generated_furnaces_retain_their_kind_in_saved_columns() {
        for block in [Block::BlastFurnaceEast, Block::SmokerWest] {
            let mut w = World::new(291);
            let pos = ChunkPos::at(-14, 3);
            let mut column = Column::empty_for(w.generator());
            column.set_signed(2, -48, 3, block);
            w.install(pos, column);
            let p = [-14, -48, 3];
            assert_eq!(w.edited_block(p), None);
            w.retain_furnace(p);
            w.retain_furnace([-13, -48, 3]);
            assert_eq!(w.edited_block([-13, -48, 3]), None);
            w.unload(pos);
            assert_eq!(w.edited_block(p), Some(block));
            let mut bytes = Vec::new();
            w.snapshot().write_to(&mut bytes).unwrap();
            let mut restored = World::from_bytes(&bytes).unwrap();
            assert_eq!(restored.get(-14, -48, 3), block);
        }
    }

    #[test]
    fn loaded_light_never_expands_the_world_or_contaminates_full_solves() {
        let mut world = World::new(9472);
        let center = ChunkPos::at(15, 8);
        let east = ChunkPos::at(16, 8);
        let site = [15, 119, 8];
        assert_eq!(world.loaded_light_at(site, 15), None);
        assert_eq!(world.loaded_positions().count(), 0);
        world.install(center, Column::empty_for(world.generator()));
        assert_eq!(world.loaded_light_at(site, 15), Some(15));
        assert_eq!(world.loaded_light_at(site, 0), Some(0));
        assert_eq!(world.loaded_positions().count(), 1);
        world.install(east, Column::empty_for(world.generator()));
        world.set(16, 119, 8, Block::Glowstone);
        assert_eq!(world.loaded_light_at(site, 0), Some(14));
        assert_eq!(world.loaded_positions().count(), 2);
        world.unload(east);
        assert_eq!(world.loaded_light_at(site, 0), Some(0));
        assert_eq!(world.loaded_positions().count(), 1);
        // Full sampling must regenerate the east column and replay the edit.
        assert_eq!(world.light_at(site, 0), 14);
        assert_eq!(world.loaded_positions().count(), 9);
        world.unload(east);
        assert_eq!(world.loaded_light_at(site, 0), Some(0));
        world.install(east, Column::empty_for(world.generator()));
        assert_eq!(world.loaded_light_at(site, 0), Some(14));
        world.set(16, 119, 8, Block::Air);
        assert_eq!(world.loaded_light_at(site, 0), Some(0));
    }

    #[test]
    fn loaded_light_forgets_a_replaced_neighbor_between_samples() {
        let mut world = World::new(9472);
        let center = ChunkPos::at(15, 8);
        let east = ChunkPos::at(16, 8);
        world.install(center, Column::empty_for(world.generator()));
        let mut lit = Column::empty_for(world.generator());
        lit.set_signed(0, 119, 8, Block::Glowstone);
        world.install(east, lit);
        assert_eq!(world.loaded_light_at([15, 119, 8], 0), Some(14));
        world.unload(east);
        world.install(east, Column::empty_for(world.generator()));
        assert_eq!(world.loaded_light_at([15, 119, 8], 0), Some(0));
    }

    #[test]
    fn switching_a_torch_preserves_light_fields_outside_its_reach() {
        let mut w = World::new(9472);
        w.set(7, 119, 7, Block::UnlitRedstoneTorch);
        for x in [-16, 0, 16] {
            for z in [-16, 0, 16] {
                w.light_at([x, 119, z], 0);
            }
        }
        assert_eq!(w.light_cache.len(), 9);
        for (torch, light) in [(Block::RedstoneTorch, 7), (Block::UnlitRedstoneTorch, 0)] {
            w.set(7, 119, 7, torch);
            assert_eq!(w.light_cache.len(), 8);
            assert_eq!(w.light_at([7, 119, 7], 0), light);
        }
    }

    #[test]
    fn a_diagonal_torch_reaches_six_steps_across_column_edges() {
        let mut w = World::new(9472);
        let p = [0, 119, 0];
        assert_eq!(w.light_at(p, 0), 0);
        // The nearest cell of column (0, 0) is seven or six steps away.
        for (x, light) in [(-6, 0), (-5, 1)] {
            w.set(x, 119, -1, Block::RedstoneTorch);
            assert_eq!(w.light_cache.contains_key(&ChunkPos::at(0, 0)), light == 0);
            assert_eq!(w.light_at(p, 0), light);
            w.set(x, 119, -1, Block::UnlitRedstoneTorch);
            assert_eq!(w.light_at(p, 0), 0);
        }
    }

    #[test]
    fn a_pending_snapshot_detaches_the_index_once_and_only_changed_columns() {
        let mut world = World::new(75);
        world.set(0, 119, 0, Block::Glass);
        world.set(-1, 119, 0, Block::Glass);
        let frozen = world.snapshot();
        let mut before = Vec::new();
        frozen.write_to(&mut before).unwrap();
        let original = Arc::as_ptr(&world.edits);
        let neighbor = ChunkPos::at(-1, 0);
        let column = Arc::as_ptr(&world.edits[&neighbor]);
        world.set(0, 119, 0, Block::Stone);
        let detached = Arc::as_ptr(&world.edits);
        assert_ne!(original, detached);
        world.set(1, 119, 0, Block::Stone);
        assert_eq!(detached, Arc::as_ptr(&world.edits));
        assert_eq!(column, Arc::as_ptr(&world.edits[&neighbor]));
        let mut after = Vec::new();
        frozen.write_to(&mut after).unwrap();
        assert_eq!(before, after);
    }

    #[test]
    fn open_sky_can_skip_a_light_solve_but_shade_and_emitters_still_count() {
        let mut w = World::new(9472);
        let p = [-1, 119, 16];
        w.set(-1, 120, 16, Block::Glass);
        assert_eq!(w.light_at(p, 15), 15);
        assert!(w.light_cache.is_empty());
        w.set(-1, 120, 16, Block::Stone);
        assert_eq!(w.light_at(p, 15), 14);
        assert_eq!(w.light_at(p, 0), 0);
        w.set(-1, 120, 16, Block::Air);
        w.set(0, 119, 16, Block::Glowstone);
        assert_eq!(w.light_at(p, 0), 14);
    }
}
