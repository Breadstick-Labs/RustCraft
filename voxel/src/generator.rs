use crate::{Block, ChunkPos, Column, WIDTH, climate, generation, launch_column};

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[repr(u16)]
pub enum Generator {
    Preview = 1,
    Launch = 2,
    LaunchWilderness = 5,
    Nether = 3,
    End = 4,
    Millwater = 6,
    Riverbanks = 7,
    RiverbanksWilderness = 8,
}

impl Generator {
    /// Selecting a generator is a creation decision. Saves always use from_version.
    pub const CURRENT: Self = Self::Riverbanks;
    pub const WILDERNESS: Self = Self::RiverbanksWilderness;
    pub const fn has_millwater(self) -> bool {
        matches!(self, Self::Millwater | Self::Riverbanks)
    }
    pub const fn legacy_overworld(self) -> bool {
        matches!(
            self,
            Self::Preview | Self::Launch | Self::LaunchWilderness | Self::Millwater
        )
    }
    pub const fn structures(self) -> bool {
        self.has_millwater() || matches!(self, Self::Launch)
    }
    pub fn from_version(v: u16) -> Option<Self> {
        match v {
            1 => Some(Self::Preview),
            2 => Some(Self::Launch),
            5 => Some(Self::LaunchWilderness),
            3 => Some(Self::Nether),
            4 => Some(Self::End),
            6 => Some(Self::Millwater),
            7 => Some(Self::Riverbanks),
            8 => Some(Self::RiverbanksWilderness),
            _ => None,
        }
    }
    pub fn column(self, seed: u64, pos: ChunkPos) -> Column {
        match self {
            Self::Preview => Column::preview(seed, pos),
            Self::Launch => launch_column(seed, pos),
            Self::Millwater => crate::millwater::column(seed, pos),
            Self::Riverbanks | Self::RiverbanksWilderness => {
                riverbanks(seed, pos, self.has_millwater())
            }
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
            Self::Launch
            | Self::LaunchWilderness
            | Self::Millwater
            | Self::Riverbanks
            | Self::RiverbanksWilderness => [0, climate::surface(seed, 0, 0).height + 1, 0],
        }
    }
}

/// Keep released landscapes reproducible. New worlds add small, harvestable
/// stands along the two possible waterlines after structures have been built.
fn riverbanks(seed: u64, pos: ChunkPos, mill: bool) -> Column {
    let mut column = if mill {
        crate::millwater::column(seed, pos)
    } else {
        crate::launch_terrain::column(seed, pos, false)
    };
    let reach = mill && (1..=2).contains(&pos.x) && (-2..=1).contains(&pos.z);
    let river = reach
        .then(|| crate::millwater::deck(seed))
        .filter(|&h| h != climate::SEA_LEVEL);
    for y in [climate::SEA_LEVEL].into_iter().chain(river) {
        for z in 0..WIDTH {
            for x in 0..WIDTH {
                let wx = i64::from(pos.x) * WIDTH as i64 + x as i64;
                let wz = i64::from(pos.z) * WIDTH as i64 + z as i64;
                // Keep the spawn clearing, wharf, footpaths and Sunreed field clear.
                if wx.abs().max(wz.abs()) <= 4 || (reach && (wx < 33 || wz.abs() < 9)) {
                    continue;
                }
                let patch = climate::hash(seed ^ 0x117a, wx, y.into(), wz);
                if !patch.is_multiple_of(if reach { 4 } else { 9 }) {
                    continue;
                }
                let y = y as usize;
                if !matches!(
                    column.get(x, y, z),
                    Block::Grass | Block::Dirt | Block::Sand | Block::Mycelium
                ) || ![
                    (x.wrapping_sub(1), z),
                    (x + 1, z),
                    (x, z.wrapping_sub(1)),
                    (x, z + 1),
                ]
                .into_iter()
                .any(|(u, v)| column.get(u, y, v).is_water())
                {
                    continue;
                }
                for dy in 1..=1 + ((patch >> 20) % 3) as usize {
                    if column.get(x, y + dy, z) != Block::Air {
                        break;
                    }
                    column.set(x, y + dy, z, Block::SugarCane);
                }
            }
        }
    }
    column
}

pub fn spawn(seed: u64) -> [i32; 3] {
    Generator::CURRENT.spawn(seed)
}

impl Column {
    pub fn generate(seed: u64, pos: ChunkPos) -> Self {
        Generator::CURRENT.column(seed, pos)
    }
}
