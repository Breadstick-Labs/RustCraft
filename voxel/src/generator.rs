use crate::{ChunkPos, Column, climate, generation, launch_column};

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[repr(u16)]
pub enum Generator {
    Preview = 1,
    Launch = 2,
}

impl Generator {
    pub fn from_version(v: u16) -> Option<Self> {
        match v {
            1 => Some(Self::Preview),
            2 => Some(Self::Launch),
            _ => None,
        }
    }
    pub fn column(self, seed: u64, pos: ChunkPos) -> Column {
        match self {
            Self::Preview => Column::preview(seed, pos),
            Self::Launch => launch_column(seed, pos),
        }
    }
    pub fn spawn(self, seed: u64) -> [i32; 3] {
        match self {
            Self::Preview => generation::preview_spawn(seed),
            Self::Launch => [0, climate::surface(seed, 0, 0).height + 1, 0],
        }
    }
}

pub fn spawn(seed: u64) -> [i32; 3] {
    Generator::Launch.spawn(seed)
}

impl Column {
    pub fn generate(seed: u64, pos: ChunkPos) -> Self {
        Generator::Launch.column(seed, pos)
    }
}
