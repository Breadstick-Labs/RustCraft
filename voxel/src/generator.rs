use crate::{ChunkPos, Column, climate, generation, launch_column};

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[repr(u16)]
pub enum Generator {
    Preview = 1,
    Launch = 2,
    LaunchWilderness = 5,
    Nether = 3,
    End = 4,
    Millwater = 6,
}

impl Generator {
    /// Selecting a generator is a creation decision. Saves always use from_version.
    pub const CURRENT: Self = Self::Millwater;
    pub const fn structures(self) -> bool {
        matches!(self, Self::Launch | Self::Millwater)
    }
    pub fn from_version(v: u16) -> Option<Self> {
        match v {
            1 => Some(Self::Preview),
            2 => Some(Self::Launch),
            5 => Some(Self::LaunchWilderness),
            3 => Some(Self::Nether),
            4 => Some(Self::End),
            6 => Some(Self::Millwater),
            _ => None,
        }
    }
    pub fn column(self, seed: u64, pos: ChunkPos) -> Column {
        match self {
            Self::Preview => Column::preview(seed, pos),
            Self::Launch => launch_column(seed, pos),
            Self::Millwater => crate::millwater::column(seed, pos),
            Self::LaunchWilderness => crate::launch_terrain::column(seed, pos, false),
            Self::Nether => crate::realms::nether_column(seed, pos),
            Self::End => crate::realms::end_column(seed, pos),
        }
    }
    pub fn spawn(self, seed: u64) -> [i32; 3] {
        match self {
            Self::Nether => {
                let h = climate::hash(seed ^ 890, 0, 0, 0);
                [80 + (h % 61) as i32, 63, 80 + ((h >> 8) % 61) as i32]
            }
            Self::End => crate::realms::END_ARRIVAL,
            Self::Preview => generation::preview_spawn(seed),
            Self::Launch | Self::LaunchWilderness | Self::Millwater => {
                [0, climate::surface(seed, 0, 0).height + 1, 0]
            }
        }
    }
}

pub fn spawn(seed: u64) -> [i32; 3] {
    Generator::CURRENT.spawn(seed)
}

impl Column {
    pub fn generate(seed: u64, pos: ChunkPos) -> Self {
        Generator::CURRENT.column(seed, pos)
    }
}
