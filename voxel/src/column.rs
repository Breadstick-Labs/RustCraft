mod currents;
mod deep;
mod honey;
mod sources;
use crate::{Block, ChestSource};
use std::sync::Arc;

pub const WIDTH: usize = 16;
/// Legacy generation height. Use the world's bounds for gameplay.
pub const HEIGHT: usize = 128;
const SECTIONS: usize = crate::Generator::Tall.height() / WIDTH;
const SECTION_VOLUME: usize = WIDTH * WIDTH * WIDTH;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChunkPos {
    pub x: i32,
    pub z: i32,
}

impl ChunkPos {
    pub fn at(x: i32, z: i32) -> Self {
        Self {
            x: x.div_euclid(WIDTH as i32),
            z: z.div_euclid(WIDTH as i32),
        }
    }
}

#[derive(Clone)]
enum Section {
    Uniform(Block),
    // Most generated sections only use the first 256 entries. Keep those
    // at one byte per voxel, even in worlds that also contain wider states.
    Compact(Arc<[u8; SECTION_VOLUME]>),
    Deep(Arc<deep::Packed>),
    Dense(Arc<[Block; SECTION_VOLUME]>),
}

impl Section {
    #[inline]
    fn get(&self, index: usize) -> Block {
        match self {
            Self::Uniform(fill) => *fill,
            Self::Compact(ids) => Block::ALL[usize::from(ids[index])],
            Self::Deep(packed) => packed.get(index),
            Self::Dense(cells) => cells[index],
        }
    }

    fn cells_mut(&mut self) -> &mut [Block; SECTION_VOLUME] {
        match self {
            Self::Uniform(fill) => *self = Self::Dense(Arc::new([*fill; SECTION_VOLUME])),
            Self::Compact(ids) => {
                *self = Self::Dense(Arc::new(std::array::from_fn(|i| {
                    Block::ALL[usize::from(ids[i])]
                })));
            }
            Self::Deep(packed) => {
                *self = Self::Dense(Arc::new(std::array::from_fn(|i| packed.get(i))));
            }
            Self::Dense(cells) => return Arc::make_mut(cells),
        }
        match self {
            Self::Dense(cells) => Arc::make_mut(cells),
            _ => unreachable!(),
        }
    }
}

#[derive(Clone)]
pub struct Column {
    min_y: i32,
    max_y: i32,
    sections: [Section; SECTIONS],
    // Number of blocks needing random ticks per 16³ section. Keeping
    // this beside the voxels covers generation, replayed edits and machines.
    plants: [u16; SECTIONS],
    // Conservative index. Removing the last liquid leaves a harmless extra
    // section to inspect at the next installation, never an omitted outlet.
    liquids: u32,
    sources: sources::Sources,
    // A single optional pointer per column. Sources are rebuilt by the
    // saved generator, while item stacks live in the simulation save.
    chests: Option<Arc<Vec<(u32, ChestSource)>>>,
    // Chest positions reflect live blocks, including edits and unlooted chests.
    chest_cells: Option<Arc<Vec<u32>>>,
    // Generated tower mounts only. A player replacement is always an edit.
    site_banners: Option<Arc<Vec<u32>>>,
    nests: Option<Arc<honey::Nests>>,
    pollen: Option<Arc<Vec<u32>>>,
    // Track only cage cells. Installing terrain must not scan all 32,768 blocks.
    cages: Option<Arc<Vec<u32>>>,
    springs: Option<Arc<Vec<u32>>>,
    hearts: Option<Arc<Vec<u32>>>,
    listeners: Option<Arc<Vec<u32>>>,
}

// Terrain fills visit tens of thousands of cells, mostly inert rock.
// Classify each saved state once, leaving source positions in the column.
static FILL: std::sync::LazyLock<[(u16, bool, bool); Block::ALL.len()]> =
    std::sync::LazyLock::new(|| {
        let mut table = [(0, false, false); Block::ALL.len()];
        for &b in Block::ALL {
            table[b as usize] = (
                ticks(b),
                sources::source(b).is_some(),
                b.water_material().is_fluid(),
            );
        }
        table
    });

fn ticks(block: Block) -> u16 {
    u16::from(block.ticks_randomly())
}

impl Column {
    /// Construct an empty column for terrain generation or isolated Studio scenes.
    pub fn empty() -> Self {
        Self::empty_for(crate::Generator::Launch)
    }
    pub fn min_y(&self) -> i32 {
        self.min_y
    }
    pub fn max_y(&self) -> i32 {
        self.max_y
    }
    pub fn contains_y(&self, y: i32) -> bool {
        y >= self.min_y && y < self.max_y
    }
    /// Section zero starts at min_y. None means a mixed or unavailable section.
    pub fn uniform_section(&self, index: usize) -> Option<Block> {
        if index >= (self.max_y - self.min_y) as usize / WIDTH {
            return None;
        }
        if let Section::Uniform(b) = self.sections[index] {
            Some(b)
        } else {
            None
        }
    }
    pub fn empty_for(generator: crate::Generator) -> Self {
        Self {
            min_y: generator.min_y(),
            max_y: generator.max_y(),
            sections: std::array::from_fn(|_| Section::Uniform(Block::Air)),
            plants: [0; SECTIONS],
            liquids: 0,
            sources: Default::default(),
            chests: None,
            chest_cells: None,
            site_banners: None,
            nests: None,
            pollen: None,
            cages: None,
            springs: None,
            hearts: None,
            listeners: None,
        }
    }

    // Most columns are born with the right bounds. The old realm generators
    // only need extra air above their roofs. Isolated scenes may be installed
    // into a world with a different floor, so translate their sparse keys too.
    pub(crate) fn fit(&mut self, g: crate::Generator) {
        if self.min_y == g.min_y() && self.max_y == g.max_y() {
            return;
        }
        if self.min_y == g.min_y() && self.max_y < g.max_y() {
            self.max_y = g.max_y();
            return;
        }
        let mut dest = Self::empty_for(g);
        for y in self.min_y.max(g.min_y())..self.max_y.min(g.max_y()) {
            for z in 0..WIDTH {
                for x in 0..WIDTH {
                    let b = self.get_signed(x, y, z);
                    if b != Block::Air {
                        dest.set_signed(x, y, z, b);
                    }
                }
            }
        }
        let translate = |i: u32| {
            let delta = (self.min_y - g.min_y()) * (WIDTH * WIDTH) as i32;
            let j = i.checked_add_signed(delta)?;
            ((j as usize) < g.height() * WIDTH * WIDTH).then_some(j)
        };
        if let Some(chests) = &self.chests {
            dest.chests = Some(Arc::new(
                chests
                    .iter()
                    .filter_map(|&(i, c)| Some((translate(i)?, c)))
                    .collect(),
            ));
        }
        if let Some(banners) = &self.site_banners {
            dest.site_banners = Some(Arc::new(
                banners.iter().copied().filter_map(translate).collect(),
            ));
        }
        if let Some(nests) = &self.nests {
            Arc::make_mut(dest.nests.get_or_insert_with(Arc::default)).wild =
                nests.wild.iter().copied().filter_map(translate).collect();
        }
        *self = dest;
    }

    /// Sections that may supply liquid, including waterlogged fittings.
    pub fn liquid_sections(&self) -> impl Iterator<Item = usize> {
        const { assert!(SECTIONS <= u32::BITS as usize) };
        let mask = self.liquids;
        (0..SECTIONS).filter(move |i| mask & (1 << i) != 0)
    }

    pub fn plant_sections(&self) -> impl Iterator<Item = usize> + '_ {
        self.plants
            .iter()
            .enumerate()
            .filter_map(|(i, &count)| (count > 0).then_some(i))
    }

    /// Exclusive upper bound of non-air cells, rounded up to a section boundary.
    pub fn occupied_height(&self) -> usize {
        self.sections
            .iter()
            .rposition(|s| !matches!(s, Section::Uniform(Block::Air)))
            .map_or(0, |last| (last + 1) * WIDTH)
    }

    /// Read one property per block with a single section lookup. Compact
    /// rows index the table directly, without first decoding sixteen blocks.
    #[inline]
    pub fn map_row<T: Copy>(
        &self,
        y: usize,
        z: usize,
        table: &[T; Block::ALL.len()],
    ) -> [T; WIDTH] {
        assert!(y < (self.max_y - self.min_y) as usize && z < WIDTH);
        let start = (y % WIDTH * WIDTH + z) * WIDTH;
        match &self.sections[y / WIDTH] {
            Section::Uniform(b) => [table[*b as usize]; WIDTH],
            Section::Compact(ids) => std::array::from_fn(|i| table[usize::from(ids[start + i])]),
            Section::Deep(packed) => std::array::from_fn(|i| table[packed.get(start + i) as usize]),
            Section::Dense(cells) => std::array::from_fn(|i| table[cells[start + i] as usize]),
        }
    }

    /// Local coordinates. Outside the column the result is air.
    #[inline]
    pub fn get(&self, x: usize, y: usize, z: usize) -> Block {
        if y >= self.max_y as usize {
            return Block::Air;
        }
        self.get_signed(x, y as i32, z)
    }

    #[inline]
    pub fn get_signed(&self, x: usize, y: i32, z: usize) -> Block {
        if x >= WIDTH || !self.contains_y(y) || z >= WIDTH {
            return Block::Air;
        }
        let y = (y - self.min_y) as usize;
        self.sections[y / WIDTH].get((y % WIDTH * WIDTH + z) * WIDTH + x)
    }

    /// Generate one vertical run, taking writable ownership once per section.
    pub(crate) fn fill_vertical(
        &mut self,
        x: usize,
        z: usize,
        height: usize,
        mut block: impl FnMut(i32) -> Block,
    ) {
        let height = (height as i32 - self.min_y) as usize;
        let table = &*FILL;
        for (section, y0) in self.sections.iter_mut().zip((0..height).step_by(WIDTH)) {
            let cells = section.cells_mut();
            for dy in 0..WIDTH.min(height - y0) {
                let cell = &mut cells[(dy * WIDTH + z) * WIDTH + x];
                let next = block(self.min_y + (y0 + dy) as i32);
                let (before, old_source, _) = table[*cell as usize];
                let (after, new_source, liquid) = table[next as usize];
                if liquid {
                    self.liquids |= 1 << (y0 / WIDTH);
                }
                self.plants[y0 / WIDTH] = self.plants[y0 / WIDTH] - before + after;
                if old_source || new_source {
                    self.sources.update(x, y0 + dy, z, *cell, next);
                }
                *cell = next;
            }
        }
    }

    /// A search visits flowering cells, never a prism of solid voxels.
    pub fn flowers(&self, pos: ChunkPos) -> impl Iterator<Item = [i32; 3]> + '_ {
        self.pollen.iter().flat_map(|v| v.iter()).map(move |&cell| {
            let index = cell as usize;
            [
                pos.x * WIDTH as i32 + (index % WIDTH) as i32,
                self.min_y + (index / (WIDTH * WIDTH)) as i32,
                pos.z * WIDTH as i32 + (index / WIDTH) as i32 % WIDTH as i32,
            ]
        })
    }

    /// Only the tree generator creates this marker. Save edits take
    /// precedence, even when a player replaces the original with a new nest.
    pub(crate) fn place_nest(&mut self, x: usize, y: usize, z: usize) {
        if self.set(x, y, z, Block::BeeNestSouth) {
            let local = ((((y as i32 - self.min_y) as usize) * WIDTH + z) * WIDTH + x) as u32;
            Arc::make_mut(self.nests.get_or_insert_with(Arc::default))
                .wild
                .push(local);
        }
    }

    pub fn bee_nests(&self, pos: ChunkPos) -> impl Iterator<Item = [i32; 3]> + '_ {
        self.nests
            .iter()
            .flat_map(|v| v.wild.iter())
            .map(move |&cell| {
                let index = cell as usize;
                [
                    pos.x * WIDTH as i32 + (index % WIDTH) as i32,
                    self.min_y + (index / (WIDTH * WIDTH)) as i32,
                    pos.z * WIDTH as i32 + (index / WIDTH % WIDTH) as i32,
                ]
            })
    }

    // Final landmark pass can clear a tree after the forest has tagged it.
    // Preserve the old generator and the separate runtime edit semantics.
    pub(crate) fn prune_generated_nests(&mut self) {
        if let Some(mut nests) = self.nests.take() {
            Arc::make_mut(&mut nests).wild.retain(|&index| {
                let i = index as usize;
                self.get_signed(
                    i % WIDTH,
                    self.min_y + (i / (WIDTH * WIDTH)) as i32,
                    i / WIDTH % WIDTH,
                )
                .bee_home()
            });
            self.nests = Some(nests);
        }
    }

    pub(crate) fn place_chest(&mut self, x: usize, y: i32, z: usize, source: ChestSource) {
        self.place_chest_state(x, y, z, Block::Chest, source);
    }

    pub(crate) fn place_chest_state(
        &mut self,
        x: usize,
        y: i32,
        z: usize,
        state: Block,
        source: ChestSource,
    ) {
        debug_assert!(
            (state.is_chest() || state.is_barrel())
                && state.launch_id() != Block::EnderChest.launch_id()
        );
        if !self.contains_y(y) {
            return;
        }
        self.set_signed(x, y, z, state);
        let slots = Arc::make_mut(self.chests.get_or_insert_with(Arc::default));
        let key = ((((y - self.min_y) as usize) * WIDTH + z) * WIDTH + x) as u32;
        // An overlapping room can put a second chest in the same cell.
        slots.retain(|&(at, _)| at != key);
        slots.push((key, source));
    }

    pub(crate) fn chest_source(&self, x: usize, y: i32, z: usize) -> Option<ChestSource> {
        if !self.contains_y(y) {
            return None;
        }
        let key = ((((y - self.min_y) as usize) * WIDTH + z) * WIDTH + x) as u32;
        self.chests
            .as_ref()?
            .iter()
            .find_map(|&(at, source)| (at == key).then_some(source))
    }

    pub(crate) fn sculk_cells(&self, pos: ChunkPos) -> impl Iterator<Item = [i32; 3]> + '_ {
        self.listeners
            .iter()
            .flat_map(|v| v.iter())
            .map(move |&key| {
                let i = key as usize;
                [
                    pos.x * WIDTH as i32 + (i % WIDTH) as i32,
                    self.min_y + (i / (WIDTH * WIDTH)) as i32,
                    pos.z * WIDTH as i32 + (i / WIDTH % WIDTH) as i32,
                ]
            })
    }

    pub(crate) fn cages(&self) -> impl Iterator<Item = (u32, Block)> + '_ {
        self.cages.iter().flat_map(|v| v.iter()).map(|&key| {
            let i = key as usize;
            (
                key,
                self.get_signed(
                    i % WIDTH,
                    self.min_y + (i / (WIDTH * WIDTH)) as i32,
                    i / WIDTH % WIDTH,
                ),
            )
        })
    }

    /// Positions of potential geysers, including generated and dormant springs.
    pub fn potent_sulfur(&self, pos: ChunkPos) -> impl Iterator<Item = [i32; 3]> + '_ {
        self.indexed_positions(pos, &self.springs)
    }

    pub(crate) fn mark_site_banner(&mut self, x: usize, y: i32, z: usize) {
        let key = (((y - self.min_y) as usize * WIDTH + z) * WIDTH + x) as u32;
        let cells = Arc::make_mut(self.site_banners.get_or_insert_with(Arc::default));
        // The weathered overlay can repeat an intact mount.
        if !cells.contains(&key) {
            cells.push(key);
        }
    }

    pub fn site_banners(&self, pos: ChunkPos) -> impl Iterator<Item = [i32; 3]> + '_ {
        self.indexed_positions(pos, &self.site_banners)
    }

    pub fn creaking_hearts(&self, pos: ChunkPos) -> impl Iterator<Item = [i32; 3]> + '_ {
        self.indexed_positions(pos, &self.hearts)
    }

    /// Positions of chest blocks, independent of whether loot was initialized.
    pub fn chest_cells(&self, pos: ChunkPos) -> impl Iterator<Item = [i32; 3]> + '_ {
        self.indexed_positions(pos, &self.chest_cells)
    }

    fn indexed_positions<'a>(
        &'a self,
        pos: ChunkPos,
        cells: &'a Option<Arc<Vec<u32>>>,
    ) -> impl Iterator<Item = [i32; 3]> + 'a {
        cells.iter().flat_map(|cells| cells.iter()).map(move |&i| {
            let i = i as i32;
            let w = WIDTH as i32;
            [
                pos.x * w + i % w,
                self.min_y + i / (w * w),
                pos.z * w + i / w % w,
            ]
        })
    }

    pub(crate) fn set(&mut self, x: usize, y: usize, z: usize, block: Block) -> bool {
        if y >= self.max_y as usize {
            return false;
        }
        self.set_signed(x, y as i32, z, block)
    }
    pub(crate) fn set_signed(&mut self, x: usize, y: i32, z: usize, block: Block) -> bool {
        if !self.contains_y(y) {
            return false;
        }
        let y = (y - self.min_y) as usize;
        let section = &mut self.sections[y / WIDTH];
        let index = (y % WIDTH * WIDTH + z) * WIDTH + x;
        let old = section.get(index);
        if old == block {
            return false;
        }
        if old.sculk_listener() != block.sculk_listener() {
            let key = ((y * WIDTH + z) * WIDTH + x) as u32;
            if block.sculk_listener() {
                Arc::make_mut(self.listeners.get_or_insert_with(Arc::default)).push(key);
            } else if let Some(keys) = &mut self.listeners {
                Arc::make_mut(keys).retain(|&at| at != key);
            }
        }
        if old.heart().is_some() != block.heart().is_some() {
            let key = ((y * WIDTH + z) * WIDTH + x) as u32;
            if block.heart().is_some() {
                Arc::make_mut(self.hearts.get_or_insert_with(Arc::default)).push(key);
            } else if let Some(hearts) = &mut self.hearts {
                Arc::make_mut(hearts).retain(|&at| at != key);
            }
        }
        if (old.launch_id() == 4248) != (block.launch_id() == 4248) {
            let key = ((y * WIDTH + z) * WIDTH + x) as u32;
            if block.launch_id() == 4248 {
                Arc::make_mut(self.springs.get_or_insert_with(Arc::default)).push(key);
            } else if let Some(springs) = &mut self.springs {
                Arc::make_mut(springs).retain(|&at| at != key);
            }
        }
        if old.cage_or_vault() != block.cage_or_vault() {
            let key = ((y * WIDTH + z) * WIDTH + x) as u32;
            if block.cage_or_vault() {
                Arc::make_mut(self.cages.get_or_insert_with(Arc::default)).push(key);
            } else if let Some(cages) = &mut self.cages {
                Arc::make_mut(cages).retain(|&at| at != key);
            }
        }
        if old.is_chest() != block.is_chest() {
            let key = ((y * WIDTH + z) * WIDTH + x) as u32;
            if block.is_chest() {
                Arc::make_mut(self.chest_cells.get_or_insert_with(Arc::default)).push(key);
            } else if let Some(cells) = &mut self.chest_cells {
                Arc::make_mut(cells).retain(|&at| at != key);
            }
        }
        if (old.is_chest() || old.is_barrel())
            && let Some(slots) = &mut self.chests
        {
            let key = ((y * WIDTH + z) * WIDTH + x) as u32;
            Arc::make_mut(slots).retain(|&(at, _)| at != key);
        }
        if old.bee_home() || block.bee_home() {
            honey::update(
                &mut self.nests,
                ((y * WIDTH + z) * WIDTH + x) as u32,
                old,
                block,
            );
        }
        if old.bee_plant() != block.bee_plant() {
            let local = ((y * WIDTH + z) * WIDTH + x) as u32;
            if block.bee_plant() {
                Arc::make_mut(self.pollen.get_or_insert_with(Arc::default)).push(local);
            } else if let Some(cells) = &mut self.pollen {
                Arc::make_mut(cells).retain(|&v| v != local);
            }
        }
        if FILL[block as usize].2 {
            self.liquids |= 1 << (y / WIDTH);
        }
        self.sources.update(x, y, z, old, block);
        self.plants[y / WIDTH] = self.plants[y / WIDTH] - ticks(old) + ticks(block);
        if let Section::Compact(ids) = section
            && let Ok(id) = u8::try_from(block.state_id())
        {
            Arc::make_mut(ids)[index] = id;
        } else {
            section.cells_mut()[index] = block;
        }
        true
    }

    /// For the quarry pass only. The first eligible write opens a section for
    /// the rest of that pass, leaving untouched compact sections shared. Neither
    /// the source nor the replacement can be a plant or a chest.
    pub(crate) fn rock_painter(&mut self) -> impl FnMut(usize, usize, usize, Block) + '_ {
        use Block::*;
        let offset = (-self.min_y) as usize;
        let mut layers = self
            .sections
            .each_mut()
            .map(|section| (Some(section), None::<&mut [Block; SECTION_VOLUME]>));
        move |x, y, z, rock| {
            let accepts = |old| match rock {
                Basalt | Blackstone | NetherQuartzOre => old == Netherrack,
                Deepslate => old == Stone,
                Granite | Diorite | Andesite | Tuff | SmoothBasalt | Calcite => {
                    matches!(old, Stone | Deepslate | Granite | Diorite | Andesite | Tuff)
                }
                _ => panic!("invalid quarry rock {rock:?}"),
            };
            assert!(x < WIDTH && z < WIDTH);
            let y = y + offset;
            let (source, open) = &mut layers[y / WIDTH];
            let i = (y % WIDTH * WIDTH + z) * WIDTH + x;
            if let Some(section) = source.as_ref() {
                if !accepts(section.get(i)) {
                    return;
                }
                *open = Some(source.take().unwrap().cells_mut());
            }
            let cell = &mut open.as_mut().unwrap()[i];
            if accepts(*cell) {
                *cell = rock;
            }
        }
    }

    pub(crate) fn compact(&mut self) {
        for (i, section) in self.sections.iter_mut().enumerate() {
            match section {
                Section::Dense(cells) if cells.iter().all(|b| *b == cells[0]) => {
                    *section = Section::Uniform(cells[0]);
                }
                Section::Dense(cells) if self.min_y + ((i * WIDTH) as i32) < 0 => {
                    if let Some(packed) = deep::Packed::new(cells) {
                        *section = Section::Deep(Arc::new(packed));
                    }
                }
                Section::Compact(ids) if ids.iter().all(|id| *id == ids[0]) => {
                    *section = Section::Uniform(Block::ALL[usize::from(ids[0])]);
                }
                Section::Dense(cells) if cells.iter().all(|b| b.state_id() <= u8::MAX.into()) => {
                    *section = Section::Compact(Arc::new(std::array::from_fn(|i| {
                        cells[i].state_id() as u8
                    })));
                }
                _ => {}
            }
        }
    }
}

#[test]
fn generated_barrel_source_survives_compaction_but_not_a_replacement() {
    let mut col = Column::empty_for(crate::Generator::Tall);
    for (turn, y) in [-64, -1, 0, 127, 128, 319].into_iter().enumerate() {
        col.place_chest_state(
            15,
            y,
            0,
            Block::Barrel.barrel_pose(turn as u8, false),
            ChestSource::Mine,
        );
    }
    col.compact();
    let saved = col.clone();
    for y in [-64, -1, 0, 127, 128, 319] {
        assert_eq!(col.chest_source(15, y, 0), Some(ChestSource::Mine));
        col.set_signed(15, y, 0, Block::Air);
        col.set_signed(15, y, 0, Block::Barrel);
        assert_eq!(col.chest_source(15, y, 0), None);
        assert_eq!(saved.chest_source(15, y, 0), Some(ChestSource::Mine));
    }
}

#[test]
fn compact_sections_promote_without_truncating_or_changing_a_snapshot() {
    let mut col = Column::empty();
    for id in 0..=255 {
        col.set(id % WIDTH, 31, id / WIDTH, Block::ALL[id]);
    }
    col.compact();
    assert!(matches!(col.sections[1], Section::Compact(_)));
    let states = std::array::from_fn(|i| Block::ALL[i]);
    let old = col.clone();
    assert!(col.set(1, 31, 0, Block::Water));
    assert!(matches!(col.sections[1], Section::Compact(_)));
    assert!(col.set(0, 30, 0, Block::ALL[256]));
    col.compact();
    assert!(matches!(col.sections[1], Section::Dense(_)));
    assert_eq!(old.get(0, 30, 0), Block::Air);
    assert_eq!(col.get(0, 30, 0), Block::ALL[256]);
    for id in 0..=255 {
        let (x, z) = (id % WIDTH, id / WIDTH);
        assert_eq!(old.map_row(31, z, &states)[x], Block::ALL[id]);
        assert_eq!(
            col.map_row(31, z, &states)[x],
            if id == 1 {
                Block::Water
            } else {
                Block::ALL[id]
            }
        );
    }
    col.set(0, 30, 0, Block::Air);
    col.compact();
    assert!(matches!(col.sections[1], Section::Compact(_)));
}

#[test]
fn quarry_opens_only_writable_rock_and_preserves_shared_sections() {
    use Block::*;
    let mut c = Column::empty();
    for y in [0, 16, 32] {
        c.set(0, y, 0, Netherrack);
        c.set(1, y, 0, Stone);
        c.set(2, y, 0, Sapling);
        c.place_chest(3, y as i32, 0, ChestSource::Mine);
    }
    c.set(0, 48, 0, Deepslate);
    c.compact();
    let saved = c.clone();
    let mut plain = c.clone();
    {
        let mut paint = c.rock_painter();
        for y in [0, 16, 32] {
            for x in 2..5 {
                paint(x, y, 0, Blackstone);
                paint(x, y, 0, Tuff);
            }
            paint(0, y, 0, Calcite);
            paint(1, y, 0, NetherQuartzOre);
        }
        paint(0, 0, 0, Blackstone);
        paint(0, 0, 0, Basalt);
        paint(1, 16, 0, Deepslate);
        paint(1, 16, 0, Granite);
        paint(0, 48, 0, SmoothBasalt);
    }
    plain.set(0, 0, 0, Blackstone);
    plain.set(1, 16, 0, Granite);
    plain.set(0, 48, 0, SmoothBasalt);
    plain.compact();
    c.compact();
    assert_eq!(c.plants, saved.plants);
    assert_eq!(c.plant_sections().collect::<Vec<_>>(), [0, 1, 2]);
    for y in [0, 16, 32] {
        assert_eq!(c.chest_source(3, y, 0), Some(ChestSource::Mine));
    }
    assert_eq!(saved.get(0, 0, 0), Netherrack);
    assert_eq!(saved.get(1, 16, 0), Stone);
    assert_eq!(saved.get(0, 48, 0), Deepslate);
    for (a, b) in c.sections.iter().zip(&plain.sections) {
        assert_eq!(std::mem::discriminant(a), std::mem::discriminant(b));
        for i in 0..SECTION_VOLUME {
            assert_eq!(a.get(i), b.get(i));
        }
    }
    let (Section::Compact(a), Section::Compact(b)) = (&saved.sections[2], &c.sections[2]) else {
        panic!("untouched palette was promoted")
    };
    assert!(Arc::ptr_eq(a, b));
}

#[test]
#[should_panic(expected = "invalid quarry rock")]
fn quarry_cannot_place_a_ticking_block() {
    let mut c = Column::empty();
    c.set(0, 0, 0, Block::Stone);
    c.rock_painter()(0, 0, 0, Block::Wheat0);
}

#[cfg(test)]
mod scale;
