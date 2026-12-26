use crate::{Block, ChunkPos, Column, WIDTH, climate, generation, launch_column};

mod aquatic;
mod arid;
mod dripstone;
mod rings;
#[cfg(test)]
mod scatter_tests;
mod void;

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
    Uplands = 9,
    UplandsWilderness = 10,
    EmeraldHighlands = 11,
    EmeraldHighlandsWilderness = 12,
    MasonVillages = 13,
    Woodlands = 14,
    WoodlandsWilderness = 15,
    NetherGroves = 16,
    Quarry = 17,
    QuarryWilderness = 18,
    NetherQuarry = 19,
    Bamboo = 20,
    BambooWilderness = 21,
    LushCaves = 22,
    LushCavesWilderness = 23,
    Reefs = 24,
    ReefsWilderness = 25,
    Apiaries = 26,
    ApiariesWilderness = 27,
    Landmarks = 28,
    NetherLandmarks = 29,
    EndIslands = 30,
    Natural = 31,
    NaturalWilderness = 32,
    NaturalNether = 33,
    NaturalEnd = 34,
    Cages = 35,
    CagesNether = 36,
    Tall = 37,
    TallWilderness = 38,
    TallNether = 39,
    TallEnd = 40,
    CopperVeins = 41,
    CopperVeinsWilderness = 42,
    NetherOres = 43,
    NetherOresWilderness = 44,
    FurnishedEnd = 45,
    Trials = 46,
    Watersheds = 47,
    WatershedsWilderness = 48,
    /// Explicit flat preset. Never part of natural biome selection.
    Void = 49,
    RegionalNether = 50,
    RegionalNetherWilderness = 51,
    RegionalEnd = 52,
    RegionalEndWilderness = 53,
    Fields = 54,
    FieldsWilderness = 55,
}

impl Generator {
    /// Selecting a generator is a creation decision. Saves always use from_version.
    pub const CURRENT: Self = Self::Fields;
    pub const WILDERNESS: Self = Self::FieldsWilderness;
    /// New crop generation is opt-in by save version. Existing worlds
    /// reconstruct unedited terrain from their original generator.
    pub const fn has_fields(self) -> bool {
        matches!(self, Self::Fields | Self::FieldsWilderness)
    }
    /// Regional terrain, with the same climate on both structures settings.
    pub const fn has_watersheds(self) -> bool {
        self.has_fields() || matches!(self, Self::Watersheds | Self::WatershedsWilderness)
    }
    pub const fn has_watershed_structures(self) -> bool {
        matches!(self, Self::Watersheds | Self::Fields)
    }
    pub const fn has_trials(self) -> bool {
        self.has_watershed_structures() || matches!(self, Self::Trials)
    }
    /// Vertical bounds belong to the saved generator, including on first travel.
    pub const fn min_y(self) -> i32 {
        if matches!(
            self,
            Self::Tall
                | Self::TallWilderness
                | Self::CopperVeins
                | Self::Trials
                | Self::Watersheds
                | Self::Fields
                | Self::CopperVeinsWilderness
                | Self::WatershedsWilderness
                | Self::FieldsWilderness
                | Self::Void
        ) {
            -64
        } else {
            0
        }
    }
    pub const fn max_y(self) -> i32 {
        match self {
            Self::Tall
            | Self::TallWilderness
            | Self::CopperVeins
            | Self::Trials
            | Self::Watersheds
            | Self::Fields
            | Self::CopperVeinsWilderness
            | Self::WatershedsWilderness
            | Self::FieldsWilderness
            | Self::Void => 320,
            Self::TallNether
            | Self::TallEnd
            | Self::NetherOres
            | Self::NetherOresWilderness
            | Self::FurnishedEnd
            | Self::RegionalNether
            | Self::RegionalNetherWilderness
            | Self::RegionalEnd
            | Self::RegionalEndWilderness => 256,
            _ => crate::HEIGHT as i32,
        }
    }
    /// Automatic portal placement in the Nether must stay below its roof
    /// even when the build limit is higher.
    pub const fn logical_max_y(self) -> i32 {
        if self.is_nether() { 128 } else { self.max_y() }
    }
    pub const fn contains_y(self, y: i32) -> bool {
        y >= self.min_y() && y < self.max_y()
    }
    pub const fn height(self) -> usize {
        (self.max_y() - self.min_y()) as usize
    }
    pub const fn has_configured_cages(self) -> bool {
        matches!(
            self,
            Self::Cages
                | Self::CagesNether
                | Self::Tall
                | Self::TallNether
                | Self::CopperVeins
                | Self::Trials
                | Self::Watersheds
                | Self::Fields
                | Self::NetherOres
                | Self::NetherOresWilderness
                | Self::RegionalNether
        )
    }
    pub const fn is_nether(self) -> bool {
        matches!(
            self,
            Self::Nether
                | Self::NetherGroves
                | Self::NetherQuarry
                | Self::NetherLandmarks
                | Self::NaturalNether
                | Self::CagesNether
                | Self::TallNether
                | Self::NetherOres
                | Self::NetherOresWilderness
                | Self::RegionalNether
                | Self::RegionalNetherWilderness
        )
    }
    /// Version 44 inherited fortresses in the base terrain even with
    /// additional landmarks disabled. Preserve those saved routes.
    pub const fn has_fortresses(self) -> bool {
        self.is_nether() && !matches!(self, Self::RegionalNetherWilderness)
    }
    pub const fn is_overworld(self) -> bool {
        !self.is_nether() && !self.is_end()
    }
    pub const fn is_end(self) -> bool {
        matches!(
            self,
            Self::End
                | Self::EndIslands
                | Self::NaturalEnd
                | Self::TallEnd
                | Self::FurnishedEnd
                | Self::RegionalEnd
                | Self::RegionalEndWilderness
        )
    }
    pub const fn has_furnished_end(self) -> bool {
        matches!(
            self,
            Self::FurnishedEnd | Self::RegionalEnd | Self::RegionalEndWilderness
        )
    }
    // Routing follows the saved home and is idempotent for either destination.
    const fn regional_realms(self) -> Option<(Self, Self)> {
        match self {
            Self::Watersheds | Self::Fields | Self::RegionalNether | Self::RegionalEnd => {
                Some((Self::RegionalNether, Self::RegionalEnd))
            }
            Self::WatershedsWilderness
            | Self::FieldsWilderness
            | Self::Void
            | Self::RegionalNetherWilderness
            | Self::RegionalEndWilderness => {
                Some((Self::RegionalNetherWilderness, Self::RegionalEndWilderness))
            }
            _ => None,
        }
    }
    pub const fn end(self) -> Self {
        if let Some((_, end)) = self.regional_realms() {
            end
        } else if self.has_furnished_landmarks() {
            Self::FurnishedEnd
        } else if self.height() > crate::HEIGHT {
            Self::TallEnd
        } else if matches!(self, Self::Natural | Self::Cages) {
            Self::NaturalEnd
        } else if self.has_landmarks() {
            Self::EndIslands
        } else {
            Self::End
        }
    }
    /// New realms follow the saved home terrain, even on a first visit
    /// made many versions after the overworld was created.
    pub const fn nether(self) -> Self {
        if let Some((nether, _)) = self.regional_realms() {
            nether
        } else if self.has_furnished_landmarks() {
            Self::NetherOres
        } else if matches!(
            self,
            Self::CopperVeinsWilderness | Self::NetherOresWilderness
        ) {
            Self::NetherOresWilderness
        } else if self.height() > crate::HEIGHT {
            Self::TallNether
        } else if matches!(self, Self::Cages) {
            Self::CagesNether
        } else if matches!(self, Self::Natural) {
            Self::NaturalNether
        } else if self.has_landmarks() {
            Self::NetherLandmarks
        } else if self.has_quarry() {
            Self::NetherQuarry
        } else if self.has_woodlands() {
            Self::NetherGroves
        } else {
            Self::Nether
        }
    }
    pub const fn has_copper_veins(self) -> bool {
        matches!(
            self,
            Self::CopperVeins
                | Self::Trials
                | Self::Watersheds
                | Self::Fields
                | Self::CopperVeinsWilderness
                | Self::WatershedsWilderness
                | Self::FieldsWilderness
        )
    }
    /// Structured surface generators with portable landmark furnishings.
    pub const fn has_furnished_overworld(self) -> bool {
        self.has_trials() || matches!(self, Self::CopperVeins)
    }
    pub const fn has_furnished_landmarks(self) -> bool {
        matches!(
            self,
            Self::CopperVeins
                | Self::Trials
                | Self::Watersheds
                | Self::Fields
                | Self::NetherOres
                | Self::FurnishedEnd
                | Self::RegionalNether
                | Self::RegionalEnd
        )
    }
    /// Share reservations and geometry, retaining the saved generator on each site.
    pub(crate) const fn landmark_layout(self) -> Self {
        match self {
            Self::Cages
            | Self::Tall
            | Self::CopperVeins
            | Self::Trials
            | Self::Watersheds
            | Self::Fields => Self::Natural,
            Self::CagesNether | Self::TallNether | Self::NetherOres | Self::RegionalNether => {
                Self::NaturalNether
            }
            Self::TallEnd
            | Self::FurnishedEnd
            | Self::RegionalEnd
            | Self::RegionalEndWilderness => Self::NaturalEnd,
            _ => self,
        }
    }
    /// Overworld versions using the shared landmark planner.
    pub const fn has_landmarks(self) -> bool {
        matches!(self.landmark_layout(), Self::Landmarks | Self::Natural)
    }
    // Earlier landscapes kept the whole introductory area clear, even
    // without structures. New terrain protects only the spawn clearing.
    pub(crate) const fn spawn_reserve(self) -> i64 {
        match self {
            Self::Natural
            | Self::Cages
            | Self::Tall
            | Self::TallWilderness
            | Self::NaturalWilderness
            | Self::CopperVeins
            | Self::Trials
            | Self::Watersheds
            | Self::Fields
            | Self::CopperVeinsWilderness
            | Self::WatershedsWilderness
            | Self::FieldsWilderness => 16,
            _ => 104,
        }
    }
    pub const fn has_apiaries(self) -> bool {
        matches!(
            self,
            Self::Apiaries
                | Self::ApiariesWilderness
                | Self::Landmarks
                | Self::Natural
                | Self::Cages
                | Self::Tall
                | Self::NaturalWilderness
                | Self::TallWilderness
                | Self::CopperVeins
                | Self::Trials
                | Self::Watersheds
                | Self::Fields
                | Self::CopperVeinsWilderness
                | Self::WatershedsWilderness
                | Self::FieldsWilderness
        )
    }
    pub const fn has_reefs(self) -> bool {
        self.has_apiaries() || matches!(self, Self::Reefs | Self::ReefsWilderness)
    }
    pub const fn has_gardens(self) -> bool {
        self.has_reefs() || matches!(self, Self::LushCaves | Self::LushCavesWilderness)
    }
    pub const fn has_bamboo(self) -> bool {
        self.has_gardens() || matches!(self, Self::Bamboo | Self::BambooWilderness)
    }
    pub const fn has_woodlands(self) -> bool {
        self.has_bamboo()
            || matches!(
                self,
                Self::Woodlands | Self::WoodlandsWilderness | Self::Quarry | Self::QuarryWilderness
            )
    }
    pub const fn has_quarry(self) -> bool {
        self.has_bamboo()
            || matches!(
                self,
                Self::Quarry
                    | Self::QuarryWilderness
                    | Self::NetherQuarry
                    | Self::NetherLandmarks
                    | Self::NaturalNether
                    | Self::CagesNether
                    | Self::TallNether
                    | Self::NetherOres
                    | Self::NetherOresWilderness
                    | Self::RegionalNether
                    | Self::RegionalNetherWilderness
            )
    }
    pub const fn has_mason_houses(self) -> bool {
        self.structures() && (self.has_woodlands() || matches!(self, Self::MasonVillages))
    }
    pub const fn has_emeralds(self) -> bool {
        self.has_woodlands()
            || matches!(
                self,
                Self::EmeraldHighlands | Self::EmeraldHighlandsWilderness | Self::MasonVillages
            )
    }
    /// Compatibility only. These saved generator IDs include the authored route.
    pub const fn has_millwater(self) -> bool {
        matches!(
            self,
            Self::Millwater
                | Self::Riverbanks
                | Self::Uplands
                | Self::EmeraldHighlands
                | Self::MasonVillages
                | Self::Woodlands
                | Self::Quarry
                | Self::Bamboo
                | Self::LushCaves
                | Self::Reefs
                | Self::Apiaries
                | Self::Landmarks
        )
    }
    pub(crate) const fn uplands(self) -> bool {
        self.has_emeralds() || matches!(self, Self::Uplands | Self::UplandsWilderness)
    }
    pub(crate) fn base_surface(self, seed: u64, x: i64, z: i64) -> climate::Surface {
        if self == Self::Void {
            void::surface(x, z)
        } else if self.has_watersheds() {
            climate::watershed(seed, x, z).surface
        } else if self.has_woodlands() {
            let mut base = crate::launch_terrain::woodlands::surface(self, seed, x, z);
            if self.has_reefs()
                && base.biome == climate::Biome::Ocean
                && x.abs().max(z.abs()) >= self.spawn_reserve()
                && climate::ocean_zone(seed, x, z) == 3
            {
                base.biome = climate::Biome::WarmOcean;
            }
            base
        } else if self.uplands() {
            crate::uplands::surface(seed, x, z)
        } else {
            climate::surface(seed, x, z)
        }
    }
    pub const fn legacy_overworld(self) -> bool {
        matches!(
            self,
            Self::Preview | Self::Launch | Self::LaunchWilderness | Self::Millwater
        )
    }
    pub const fn structures(self) -> bool {
        matches!(
            self,
            Self::Launch
                | Self::Millwater
                | Self::Riverbanks
                | Self::Uplands
                | Self::EmeraldHighlands
                | Self::MasonVillages
                | Self::Woodlands
                | Self::Quarry
                | Self::Bamboo
                | Self::LushCaves
                | Self::Reefs
                | Self::Apiaries
                | Self::Landmarks
                | Self::Natural
                | Self::Cages
                | Self::Tall
                | Self::CopperVeins
                | Self::Trials
                | Self::Watersheds
                | Self::Fields
        )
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
            9 => Some(Self::Uplands),
            10 => Some(Self::UplandsWilderness),
            11 => Some(Self::EmeraldHighlands),
            12 => Some(Self::EmeraldHighlandsWilderness),
            13 => Some(Self::MasonVillages),
            14 => Some(Self::Woodlands),
            15 => Some(Self::WoodlandsWilderness),
            16 => Some(Self::NetherGroves),
            17 => Some(Self::Quarry),
            18 => Some(Self::QuarryWilderness),
            19 => Some(Self::NetherQuarry),
            20 => Some(Self::Bamboo),
            21 => Some(Self::BambooWilderness),
            22 => Some(Self::LushCaves),
            23 => Some(Self::LushCavesWilderness),
            24 => Some(Self::Reefs),
            25 => Some(Self::ReefsWilderness),
            26 => Some(Self::Apiaries),
            27 => Some(Self::ApiariesWilderness),
            28 => Some(Self::Landmarks),
            29 => Some(Self::NetherLandmarks),
            30 => Some(Self::EndIslands),
            31 => Some(Self::Natural),
            32 => Some(Self::NaturalWilderness),
            33 => Some(Self::NaturalNether),
            34 => Some(Self::NaturalEnd),
            35 => Some(Self::Cages),
            36 => Some(Self::CagesNether),
            37 => Some(Self::Tall),
            38 => Some(Self::TallWilderness),
            39 => Some(Self::TallNether),
            40 => Some(Self::TallEnd),
            41 => Some(Self::CopperVeins),
            42 => Some(Self::CopperVeinsWilderness),
            43 => Some(Self::NetherOres),
            44 => Some(Self::NetherOresWilderness),
            45 => Some(Self::FurnishedEnd),
            46 => Some(Self::Trials),
            47 => Some(Self::Watersheds),
            48 => Some(Self::WatershedsWilderness),
            49 => Some(Self::Void),
            50 => Some(Self::RegionalNether),
            51 => Some(Self::RegionalNetherWilderness),
            52 => Some(Self::RegionalEnd),
            53 => Some(Self::RegionalEndWilderness),
            54 => Some(Self::Fields),
            55 => Some(Self::FieldsWilderness),
            _ => None,
        }
    }
    fn scatter(self, seed: u64, pos: ChunkPos, col: &mut Column) {
        aquatic::place(self, seed, pos, col);
        dripstone::place(self, seed, pos, col);
        crate::launch_terrain::spring::place(self, seed, pos, col);
        arid::place(self, seed, pos, col, None);
    }
    pub fn column(self, seed: u64, pos: ChunkPos) -> Column {
        match self {
            Self::Landmarks
            | Self::Natural
            | Self::Cages
            | Self::Tall
            | Self::NetherLandmarks
            | Self::EndIslands
            | Self::NaturalNether
            | Self::CagesNether
            | Self::TallNether
            | Self::NaturalEnd
            | Self::TallEnd
            | Self::CopperVeins
            | Self::Trials
            | Self::Watersheds
            | Self::Fields
            | Self::FurnishedEnd
            | Self::RegionalEnd
            | Self::RegionalEndWilderness => {
                let mut col = match self {
                    Self::Landmarks
                    | Self::Natural
                    | Self::Cages
                    | Self::Tall
                    | Self::CopperVeins
                    | Self::Trials
                    | Self::Watersheds
                    | Self::Fields => riverbanks(seed, pos, self),
                    Self::NetherLandmarks
                    | Self::NaturalNether
                    | Self::CagesNether
                    | Self::TallNether => Self::NetherQuarry.column(seed, pos),
                    _ => crate::realms::end_column(seed, pos),
                };
                // Fortresses come from the shared Nether base, before reservations.
                col.fit(self);
                if self.is_nether() && self.has_configured_cages() {
                    col.configure_fortress();
                }
                let roof = crate::structures::place(self, seed, pos, &mut col);
                if self.has_furnished_overworld() {
                    col.configure_currents(seed, pos, false);
                }
                if self.has_trials() {
                    match roof {
                        None => self.scatter(seed, pos, &mut col),
                        Some(y) if self.has_watersheds() && y < climate::SEA_LEVEL => {
                            aquatic::beds(self, seed, pos, &mut col, y);
                            if self.has_fields() {
                                arid::place(self, seed, pos, &mut col, Some(y));
                            }
                        }
                        _ => {}
                    }
                }
                if self.has_fields() {
                    crate::launch_terrain::woodlands::cocoa::place(seed, pos, &mut col);
                }
                col
            }
            Self::Void => void::column(pos),
            Self::Preview => Column::preview(seed, pos),
            Self::Launch => launch_column(seed, pos),
            Self::Millwater => crate::millwater::column(seed, pos, self),
            Self::Riverbanks
            | Self::RiverbanksWilderness
            | Self::Uplands
            | Self::UplandsWilderness
            | Self::EmeraldHighlands
            | Self::EmeraldHighlandsWilderness
            | Self::MasonVillages
            | Self::Woodlands
            | Self::WoodlandsWilderness
            | Self::Quarry
            | Self::QuarryWilderness
            | Self::Bamboo
            | Self::BambooWilderness
            | Self::LushCaves
            | Self::LushCavesWilderness
            | Self::Reefs
            | Self::ReefsWilderness
            | Self::Apiaries
            | Self::ApiariesWilderness
            | Self::TallWilderness
            | Self::NaturalWilderness => riverbanks(seed, pos, self),
            Self::CopperVeinsWilderness | Self::WatershedsWilderness | Self::FieldsWilderness => {
                let mut col = riverbanks(seed, pos, self);
                col.configure_currents(seed, pos, false);
                if self.has_watersheds() {
                    self.scatter(seed, pos, &mut col);
                }
                if self.has_fields() {
                    crate::launch_terrain::woodlands::cocoa::place(seed, pos, &mut col);
                }
                col
            }
            Self::LaunchWilderness => crate::launch_terrain::column(seed, pos, self),
            Self::Nether => crate::realms::nether_column(seed, pos),
            Self::NetherGroves => crate::realms::groves(seed, pos),
            Self::NetherOres
            | Self::NetherOresWilderness
            | Self::RegionalNether
            | Self::RegionalNetherWilderness => {
                let mut column = crate::realms::groves_for(self, seed, pos);
                crate::quarry::nether(self, seed, pos, &mut column);
                column.fit(self);
                crate::quarry::ores::nether(self, seed, pos, &mut column);
                column.nether_currents(seed, pos, self.has_fortresses());
                if self.has_fortresses() {
                    column.configure_fortress();
                }
                if matches!(self, Self::NetherOres | Self::RegionalNether) {
                    crate::structures::place(self, seed, pos, &mut column);
                }
                column
            }
            Self::NetherQuarry => {
                let mut column = crate::realms::groves(seed, pos);
                crate::quarry::nether(self, seed, pos, &mut column);
                column
            }
            Self::End => crate::realms::end_column(seed, pos),
        }
    }
    pub fn spawn(self, seed: u64) -> [i32; 3] {
        match self {
            Self::Void => void::SPAWN,
            Self::RegionalNetherWilderness => crate::realms::wilderness_spawn(seed),
            Self::Nether
            | Self::NetherGroves
            | Self::NetherQuarry
            | Self::NetherLandmarks
            | Self::NaturalNether
            | Self::CagesNether
            | Self::TallNether
            | Self::NetherOres
            | Self::NetherOresWilderness
            | Self::RegionalNether => {
                let h = climate::hash(seed ^ 890, 0, 0, 0);
                [80 + (h % 61) as i32, 63, 80 + ((h >> 8) % 61) as i32]
            }
            Self::End
            | Self::EndIslands
            | Self::NaturalEnd
            | Self::TallEnd
            | Self::FurnishedEnd
            | Self::RegionalEnd
            | Self::RegionalEndWilderness => crate::realms::END_ARRIVAL,
            Self::Preview => generation::preview_spawn(seed),
            Self::Launch
            | Self::LaunchWilderness
            | Self::Millwater
            | Self::Riverbanks
            | Self::RiverbanksWilderness
            | Self::Uplands
            | Self::UplandsWilderness
            | Self::EmeraldHighlands
            | Self::EmeraldHighlandsWilderness
            | Self::MasonVillages
            | Self::Woodlands
            | Self::WoodlandsWilderness
            | Self::Quarry
            | Self::QuarryWilderness
            | Self::Bamboo
            | Self::BambooWilderness
            | Self::LushCaves
            | Self::LushCavesWilderness
            | Self::Reefs
            | Self::ReefsWilderness
            | Self::Apiaries
            | Self::ApiariesWilderness
            | Self::Landmarks
            | Self::Natural
            | Self::Cages
            | Self::Tall
            | Self::TallWilderness
            | Self::NaturalWilderness
            | Self::CopperVeins
            | Self::Trials
            | Self::Watersheds
            | Self::Fields
            | Self::CopperVeinsWilderness
            | Self::WatershedsWilderness
            | Self::FieldsWilderness => [0, self.base_surface(seed, 0, 0).height + 1, 0],
        }
    }
}

/// Keep released landscapes reproducible. New worlds add small, harvestable
/// stands along the two possible waterlines after structures have been built.
fn riverbanks(seed: u64, pos: ChunkPos, generator: Generator) -> Column {
    let mill = generator.has_millwater();
    let mut column = if mill {
        crate::millwater::column(seed, pos, generator)
    } else {
        crate::launch_terrain::column(seed, pos, generator)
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
                    Block::Grass | Block::Dirt | Block::Sand | Block::RedSand | Block::Mycelium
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

impl crate::World {
    /// A saved ocean can support new underwater planting without ever
    /// regenerating its floor. Require both its original tropical habitat
    /// and the corresponding modern terrain, including the spawn reserve.
    pub fn warm_ocean(&self, x: i32, z: i32) -> bool {
        let home = self.generator();
        if !home.is_overworld() {
            return false;
        }
        match self.surface(x, z).biome {
            climate::Biome::WarmOcean => true,
            climate::Biome::Ocean if !home.has_reefs() => {
                let (x, z) = (i64::from(x), i64::from(z));
                let current = if home.structures() {
                    Generator::Reefs
                } else {
                    Generator::ReefsWilderness
                };
                climate::ocean_zone(self.seed(), x, z) == 3
                    && current.base_surface(self.seed(), x, z).biome == climate::Biome::WarmOcean
            }
            _ => false,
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
