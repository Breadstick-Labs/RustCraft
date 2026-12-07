use std::sync::Arc;

pub const WIDTH: usize = 16;
pub const HEIGHT: usize = 128;
const SECTION_VOLUME: usize = WIDTH * WIDTH * WIDTH;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Block {
    #[default]
    Air,
    Stone,
    Dirt,
    Grass,
    Sand,
    Water,
    Bedrock,
    Log,
    Leaves,
    Gravel,
    CoalOre,
}

impl Block {
    pub const ALL: [Self; 11] = [
        Self::Air,
        Self::Stone,
        Self::Dirt,
        Self::Grass,
        Self::Sand,
        Self::Water,
        Self::Bedrock,
        Self::Log,
        Self::Leaves,
        Self::Gravel,
        Self::CoalOre,
    ];

    pub fn is_solid(self) -> bool {
        !matches!(self, Self::Air | Self::Water)
    }
}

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
