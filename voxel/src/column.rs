mod honey;
mod sources;
use crate::{Block, ChestSource};
use std::sync::Arc;

pub const WIDTH: usize = 16;
pub const HEIGHT: usize = 128;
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
    Dense(Arc<[Block; SECTION_VOLUME]>),
}

impl Section {
    #[inline]
    fn get(&self, index: usize) -> Block {
        match self {
            Self::Uniform(fill) => *fill,
            Self::Compact(ids) => Block::ALL[usize::from(ids[index])],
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
    sections: [Section; HEIGHT / WIDTH],
    // Number of blocks needing random ticks per 16³ section. Keeping
    // this beside the voxels covers generation, replayed edits and machines.
    plants: [u16; HEIGHT / WIDTH],
    sources: sources::Sources,
    // A single optional pointer per column. Sources are rebuilt by the
    // saved generator, while item stacks live in the simulation save.
    chests: Option<Arc<Vec<(u16, ChestSource)>>>,
    nests: Option<Arc<honey::Nests>>,
    pollen: Option<Arc<Vec<u16>>>,
    // Track only cage cells. Installing terrain must not scan all 32,768 blocks.
    cages: Option<Arc<Vec<u16>>>,
}

fn ticks(block: Block) -> u16 {
    u16::from(block.ticks_randomly())
}

impl Column {
    /// Construct an empty column for terrain generation or isolated Studio scenes.
    pub fn empty() -> Self {
        Self {
            sections: std::array::from_fn(|_| Section::Uniform(Block::Air)),
            plants: [0; HEIGHT / WIDTH],
            sources: Default::default(),
            chests: None,
            nests: None,
            pollen: None,
            cages: None,
        }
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
        assert!(y < HEIGHT && z < WIDTH);
        let start = (y % WIDTH * WIDTH + z) * WIDTH;
        match &self.sections[y / WIDTH] {
            Section::Uniform(b) => [table[*b as usize]; WIDTH],
            Section::Compact(ids) => std::array::from_fn(|i| table[usize::from(ids[start + i])]),
            Section::Dense(cells) => std::array::from_fn(|i| table[cells[start + i] as usize]),
        }
    }

    /// Local coordinates. Outside the column the result is air.
    #[inline]
    pub fn get(&self, x: usize, y: usize, z: usize) -> Block {
        if x >= WIDTH || y >= HEIGHT || z >= WIDTH {
            return Block::Air;
        }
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
        for (section, y0) in self.sections.iter_mut().zip((0..height).step_by(WIDTH)) {
            let cells = section.cells_mut();
            for dy in 0..WIDTH.min(height - y0) {
                let cell = &mut cells[(dy * WIDTH + z) * WIDTH + x];
                let next = block((y0 + dy) as i32);
                self.plants[y0 / WIDTH] = self.plants[y0 / WIDTH] - ticks(*cell) + ticks(next);
                self.sources.update(x, y0 + dy, z, *cell, next);
                *cell = next;
            }
        }
    }

    /// A search visits flowering cells, never a prism of solid voxels.
    pub fn flowers(&self, pos: ChunkPos) -> impl Iterator<Item = [i32; 3]> + '_ {
        self.pollen.iter().flat_map(|v| v.iter()).map(move |&cell| {
            let index = usize::from(cell);
            [
                pos.x * WIDTH as i32 + (index % WIDTH) as i32,
                (index / (WIDTH * WIDTH)) as i32,
                pos.z * WIDTH as i32 + (index / WIDTH) as i32 % WIDTH as i32,
            ]
        })
    }

    /// Only the tree generator creates this marker. Save edits take
    /// precedence, even when a player replaces the original with a new nest.
    pub(crate) fn place_nest(&mut self, x: usize, y: usize, z: usize) {
        if self.set(x, y, z, Block::BeeNestSouth) {
            let local = ((y * WIDTH + z) * WIDTH + x) as u16;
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
                let index = usize::from(cell);
                [
                    pos.x * WIDTH as i32 + (index % WIDTH) as i32,
                    (index / (WIDTH * WIDTH)) as i32,
                    pos.z * WIDTH as i32 + (index / WIDTH % WIDTH) as i32,
                ]
            })
    }

    // Final landmark pass can clear a tree after the forest has tagged it.
    // Preserve the old generator and the separate runtime edit semantics.
    pub(crate) fn prune_generated_nests(&mut self) {
        if let Some(mut nests) = self.nests.take() {
            Arc::make_mut(&mut nests).wild.retain(|&index| {
                let i = usize::from(index);
                self.get(i % WIDTH, i / (WIDTH * WIDTH), i / WIDTH % WIDTH)
                    .bee_home()
            });
            self.nests = Some(nests);
        }
    }

    pub(crate) fn place_chest(&mut self, x: usize, y: usize, z: usize, source: ChestSource) {
        self.place_chest_state(x, y, z, Block::Chest, source);
    }

    pub(crate) fn place_chest_state(
        &mut self,
        x: usize,
        y: usize,
        z: usize,
        state: Block,
        source: ChestSource,
    ) {
        debug_assert!(state.is_chest() && state.launch_id() != Block::EnderChest.launch_id());
        self.set(x, y, z, state);
        let slots = Arc::make_mut(self.chests.get_or_insert_with(Arc::default));
        let key = ((y * WIDTH + z) * WIDTH + x) as u16;
        // An overlapping room can put a second chest in the same cell.
        slots.retain(|&(at, _)| at != key);
        slots.push((key, source));
    }

    pub(crate) fn chest_source(&self, x: usize, y: usize, z: usize) -> Option<ChestSource> {
        let key = ((y * WIDTH + z) * WIDTH + x) as u16;
        self.chests
            .as_ref()?
            .iter()
            .find_map(|&(at, source)| (at == key).then_some(source))
    }

    pub(crate) fn cages(&self) -> impl Iterator<Item = (u16, Block)> + '_ {
        self.cages.iter().flat_map(|v| v.iter()).map(|&key| {
            let i = usize::from(key);
            (
                key,
                self.get(i % WIDTH, i / (WIDTH * WIDTH), i / WIDTH % WIDTH),
            )
        })
    }

    pub(crate) fn set(&mut self, x: usize, y: usize, z: usize, block: Block) -> bool {
        let section = &mut self.sections[y / WIDTH];
        let index = (y % WIDTH * WIDTH + z) * WIDTH + x;
        let old = section.get(index);
        if old == block {
            return false;
        }
        if (old.launch_id() == 52) != (block.launch_id() == 52) {
            let key = ((y * WIDTH + z) * WIDTH + x) as u16;
            if block.launch_id() == 52 {
                Arc::make_mut(self.cages.get_or_insert_with(Arc::default)).push(key);
            } else if let Some(cages) = &mut self.cages {
                Arc::make_mut(cages).retain(|&at| at != key);
            }
        }
        if old.is_chest()
            && let Some(slots) = &mut self.chests
        {
            let key = ((y * WIDTH + z) * WIDTH + x) as u16;
            Arc::make_mut(slots).retain(|&(at, _)| at != key);
        }
        if old.bee_home() || block.bee_home() {
            honey::update(
                &mut self.nests,
                ((y * WIDTH + z) * WIDTH + x) as u16,
                old,
                block,
            );
        }
        if old.bee_plant() != block.bee_plant() {
            let local = ((y * WIDTH + z) * WIDTH + x) as u16;
            if block.bee_plant() {
                Arc::make_mut(self.pollen.get_or_insert_with(Arc::default)).push(local);
            } else if let Some(cells) = &mut self.pollen {
                Arc::make_mut(cells).retain(|&v| v != local);
            }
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
        for section in &mut self.sections {
            match section {
                Section::Dense(cells) if cells.iter().all(|b| *b == cells[0]) => {
                    *section = Section::Uniform(cells[0]);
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
        c.place_chest(3, y, 0, ChestSource::Mine);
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
