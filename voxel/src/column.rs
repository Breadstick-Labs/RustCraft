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
    // A single optional pointer per column. Sources are rebuilt by the
    // saved generator, while item stacks live in the simulation save.
    chests: Option<Arc<Vec<(u16, ChestSource)>>>,
}

fn ticks(block: Block) -> u16 {
    u16::from(block.ticks_randomly())
}

impl Column {
    pub(crate) fn empty() -> Self {
        Self {
            sections: std::array::from_fn(|_| Section::Uniform(Block::Air)),
            plants: [0; HEIGHT / WIDTH],
            chests: None,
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
                *cell = next;
            }
        }
    }

    pub(crate) fn place_chest(&mut self, x: usize, y: usize, z: usize, source: ChestSource) {
        self.set(x, y, z, Block::Chest);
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

    pub(crate) fn set(&mut self, x: usize, y: usize, z: usize, block: Block) -> bool {
        let section = &mut self.sections[y / WIDTH];
        let index = (y % WIDTH * WIDTH + z) * WIDTH + x;
        let old = section.get(index);
        if old == block {
            return false;
        }
        if old == Block::Chest
            && let Some(slots) = &mut self.chests
        {
            let key = ((y * WIDTH + z) * WIDTH + x) as u16;
            Arc::make_mut(slots).retain(|&(at, _)| at != key);
        }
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
