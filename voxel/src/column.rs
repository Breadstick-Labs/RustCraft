use crate::Block;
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
    Dense(Arc<[Block; SECTION_VOLUME]>),
}

impl Section {
    fn cells_mut(&mut self) -> &mut [Block; SECTION_VOLUME] {
        if let Self::Uniform(fill) = self {
            *self = Self::Dense(Arc::new([*fill; SECTION_VOLUME]));
        }
        match self {
            Self::Dense(cells) => Arc::make_mut(cells),
            Self::Uniform(_) => unreachable!(),
        }
    }
}

#[derive(Clone)]
pub struct Column {
    sections: [Section; HEIGHT / WIDTH],
}

impl Column {
    pub(crate) fn empty() -> Self {
        Self {
            sections: std::array::from_fn(|_| Section::Uniform(Block::Air)),
        }
    }

    /// Exclusive upper bound of non-air cells, rounded up to a section boundary.
    pub fn occupied_height(&self) -> usize {
        self.sections
            .iter()
            .rposition(|s| !matches!(s, Section::Uniform(Block::Air)))
            .map_or(0, |last| (last + 1) * WIDTH)
    }

    /// Read a horizontal run with a single section lookup.
    pub(crate) fn row(&self, y: usize, z: usize) -> [Block; WIDTH] {
        match &self.sections[y / WIDTH] {
            Section::Uniform(b) => [*b; WIDTH],
            Section::Dense(cells) => {
                let start = (y % WIDTH * WIDTH + z) * WIDTH;
                cells[start..start + WIDTH].try_into().unwrap()
            }
        }
    }

    /// Local coordinates. Outside the column the result is air.
    pub fn get(&self, x: usize, y: usize, z: usize) -> Block {
        if x >= WIDTH || y >= HEIGHT || z >= WIDTH {
            return Block::Air;
        }
        match &self.sections[y / WIDTH] {
            Section::Uniform(block) => *block,
            Section::Dense(cells) => cells[(y % WIDTH * WIDTH + z) * WIDTH + x],
        }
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
                cells[(dy * WIDTH + z) * WIDTH + x] = block((y0 + dy) as i32);
            }
        }
    }

    pub(crate) fn set(&mut self, x: usize, y: usize, z: usize, block: Block) -> bool {
        let section = &mut self.sections[y / WIDTH];
        if let Section::Uniform(fill) = section {
            if *fill == block {
                return false;
            }
            *section = Section::Dense(Arc::new([*fill; SECTION_VOLUME]));
        }
        let Section::Dense(cells) = section else {
            unreachable!()
        };
        let index = (y % WIDTH * WIDTH + z) * WIDTH + x;
        if cells[index] == block {
            return false;
        }
        Arc::make_mut(cells)[index] = block;
        true
    }

    pub(crate) fn compact(&mut self) {
        for section in &mut self.sections {
            if let Section::Dense(cells) = section
                && cells.iter().all(|b| *b == cells[0])
            {
                *section = Section::Uniform(cells[0]);
            }
        }
    }
}
