//! World-space habitat sampling. Keep the saved surface palettes separate:
//! a single palette may cover multiple climate regions and cave layers.
use super::{Biome, SEA_LEVEL, Surface};
use crate::{Block, Generator, World};

macro_rules! habitats {
    ($($name:ident => $key:literal),+ $(,)?) => {
        /// Public environment keys. Discriminants are neither save nor wire IDs.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Habitat { $($name),+ }

        impl Habitat {
            pub const ALL: &[Self] = &[$(Self::$name),+];

            pub const fn key(self) -> &'static str {
                match self { $(Self::$name => $key),+ }
            }
        }
    }
}

habitats! {
    Plains => "plains",
    SunflowerPlains => "sunflower_plains",
    Meadow => "meadow",
    CherryGrove => "cherry_grove",
    Forest => "forest",
    FlowerForest => "flower_forest",
    BirchForest => "birch_forest",
    OldGrowthBirchForest => "old_growth_birch_forest",
    DarkForest => "dark_forest",
    DappledForest => "dappled_forest",
    PaleGarden => "pale_garden",
    Taiga => "taiga",
    OldGrowthPineTaiga => "old_growth_pine_taiga",
    OldGrowthSpruceTaiga => "old_growth_spruce_taiga",
    Jungle => "jungle",
    SparseJungle => "sparse_jungle",
    BambooJungle => "bamboo_jungle",
    Savanna => "savanna",
    SavannaPlateau => "savanna_plateau",
    WindsweptSavanna => "windswept_savanna",
    Desert => "desert",
    Badlands => "badlands",
    WoodedBadlands => "wooded_badlands",
    ErodedBadlands => "eroded_badlands",
    WindsweptHills => "windswept_hills",
    WindsweptGravellyHills => "windswept_gravelly_hills",
    WindsweptForest => "windswept_forest",
    SnowyTaiga => "snowy_taiga",
    SnowyPlains => "snowy_plains",
    IceSpikes => "ice_spikes",
    SnowySlopes => "snowy_slopes",
    Grove => "grove",
    JaggedPeaks => "jagged_peaks",
    StonyPeaks => "stony_peaks",
    FrozenPeaks => "frozen_peaks",
    Swamp => "swamp",
    MangroveSwamp => "mangrove_swamp",
    MushroomFields => "mushroom_fields",
    River => "river",
    FrozenRiver => "frozen_river",
    Beach => "beach",
    SnowyBeach => "snowy_beach",
    StonyShore => "stony_shore",
    WarmOcean => "warm_ocean",
    LukewarmOcean => "lukewarm_ocean",
    Ocean => "ocean",
    ColdOcean => "cold_ocean",
    FrozenOcean => "frozen_ocean",
    DeepLukewarmOcean => "deep_lukewarm_ocean",
    DeepOcean => "deep_ocean",
    DeepColdOcean => "deep_cold_ocean",
    DeepFrozenOcean => "deep_frozen_ocean",
    LushCaves => "lush_caves",
    DripstoneCaves => "dripstone_caves",
    SulfurCaves => "sulfur_caves",
    IceCaves => "ice_caves",
    DeepDark => "deep_dark",
    NetherWastes => "nether_wastes",
    CrimsonForest => "crimson_forest",
    WarpedForest => "warped_forest",
    BasaltDeltas => "basalt_deltas",
    SoulSandValley => "soul_sand_valley",
    TheEnd => "the_end",
    EndHighlands => "end_highlands",
    EndMidlands => "end_midlands",
    EndBarrens => "end_barrens",
    SmallEndIslands => "small_end_islands",
    TheVoid => "the_void",
}

impl Habitat {
    pub const fn is_ocean(self) -> bool {
        use Habitat::*;
        matches!(
            self,
            Ocean
                | WarmOcean
                | LukewarmOcean
                | ColdOcean
                | FrozenOcean
                | DeepOcean
                | DeepLukewarmOcean
                | DeepColdOcean
                | DeepFrozenOcean
        )
    }

    pub const fn is_river(self) -> bool {
        matches!(self, Self::River | Self::FrozenRiver)
    }

    pub const fn is_beach(self) -> bool {
        matches!(self, Self::Beach | Self::SnowyBeach)
    }

    pub const fn is_cave(self) -> bool {
        use Habitat::*;
        matches!(
            self,
            LushCaves | DripstoneCaves | IceCaves | SulfurCaves | DeepDark
        )
    }
}

fn legacy(s: Surface) -> Habitat {
    use Biome::*;
    match s.biome {
        Ocean => Habitat::Ocean,
        WarmOcean => Habitat::WarmOcean,
        Plains => Habitat::Plains,
        Desert => Habitat::Desert,
        ExtremeHills => Habitat::WindsweptHills,
        Forest => Habitat::Forest,
        Taiga => Habitat::Taiga,
        Swamp => Habitat::Swamp,
        River => Habitat::River,
        FrozenRiver => Habitat::FrozenRiver,
        IcePlains => Habitat::SnowyPlains,
        MushroomIsland | MushroomShore => Habitat::MushroomFields,
        BirchGrove => Habitat::BirchForest,
        SandstoneBluffs => Habitat::Badlands,
        HighPeaks => Habitat::FrozenPeaks,
        Jungle => Habitat::Jungle,
        Savanna => Habitat::Savanna,
        DarkForest => Habitat::DarkForest,
        MangroveSwamp => Habitat::MangroveSwamp,
        CherryGrove => Habitat::CherryGrove,
        PaleGarden => Habitat::PaleGarden,
        DappledForest => Habitat::DappledForest,
    }
}

impl World {
    /// Resolve the natural habitat at a block without loading columns or
    /// consulting edits. Open sky inherits the local surface, including
    /// above water. Empty space in the End is never the special void preset.
    pub fn habitat(&self, x: i32, y: i32, z: i32) -> Habitat {
        self.generator().habitat(self.seed(), x, y, z)
    }
}

impl Generator {
    /// Versioned climate sample for map, lighting and atmosphere queries.
    pub fn habitat(self, seed: u64, x: i32, y: i32, z: i32) -> Habitat {
        use Habitat::*;
        let g = self;
        if g == Generator::Void {
            return TheVoid;
        }
        let (wx, wz) = (i64::from(x), i64::from(z));
        if g.is_nether() {
            // Regional climate precedes the fortress mask. Toggling
            // structures must not cut corridors through a habitat.
            let legacy = !matches!(
                g,
                Generator::RegionalNether | Generator::RegionalNetherWilderness
            );
            if g != Generator::Nether
                && let Some((_, soil)) = crate::realms::grove_surface(seed, wx, wz, legacy)
            {
                return if soil == Block::CrimsonNylium {
                    CrimsonForest
                } else {
                    WarpedForest
                };
            }
            if crate::realms::soul_sand(seed, wx, wz) {
                return SoulSandValley;
            }
            if g.has_quarry() && crate::quarry::delta(seed, wx.div_euclid(16), wz.div_euclid(16)) {
                return BasaltDeltas;
            }
            return NetherWastes;
        }
        if g.is_end() {
            if g == Generator::End || wx.abs().max(wz.abs()) < 1008 {
                return TheEnd;
            }
            return match crate::structures::island(seed, wx, wz) {
                None | Some((_, ..=2)) => SmallEndIslands,
                Some((_, ..=5)) => EndBarrens,
                Some((_, 6..=14)) => EndMidlands,
                Some(_) => EndHighlands,
            };
        }

        if g.has_watersheds() {
            return super::watershed(seed, wx, wz).at(y);
        }
        let base = g.base_surface(seed, wx, wz);
        let s = if g.has_millwater() {
            crate::millwater::surface(seed, x, z, base)
        } else {
            base
        };
        let surface = legacy(s);
        // Released palettes have no beach key. Locate the sand line against
        // actual ocean neighbors rather than treating every lowland as coast.
        if s.height == SEA_LEVEL
            && !matches!(
                surface,
                Swamp | MangroveSwamp | MushroomFields | River | FrozenRiver
            )
            && [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .into_iter()
                .any(|(dx, dz)| {
                    let n = g.base_surface(seed, wx + dx, wz + dz);
                    n.height < SEA_LEVEL && legacy(n).is_ocean()
                })
            && y >= SEA_LEVEL - 3
        {
            return if matches!(surface, SnowyPlains | Taiga) {
                SnowyBeach
            } else {
                Beach
            };
        }
        if g == Generator::Trials
            && (-53..=42).contains(&y)
            && y + 4 <= s.height
            && wx.abs().max(wz.abs()) > g.spawn_reserve()
            && !crate::millwater::reshapes(wx, wz)
            && crate::launch_terrain::sulfur_cave(seed, wx, wz)
        {
            return SulfurCaves;
        }
        if g.has_gardens()
            && (11..=60).contains(&y)
            && y + 4 < s.height
            && wx.abs().max(wz.abs()) >= g.spawn_reserve()
            && crate::launch_terrain::lush(seed, wx, wz, s.biome)
        {
            return LushCaves;
        }
        surface
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    #[test]
    fn distinct_habitats_and_groups() {
        let keys: HashSet<_> = Habitat::ALL.iter().map(|v| v.key()).collect();
        assert_eq!(keys.len(), 68);
        assert!(keys.contains("the_void"));
        assert_eq!(Habitat::ALL.iter().filter(|v| v.is_ocean()).count(), 9);
        assert_eq!(Habitat::ALL.iter().filter(|v| v.is_beach()).count(), 2);
        assert_eq!(Habitat::ALL.iter().filter(|v| v.is_river()).count(), 2);
        assert_eq!(Habitat::ALL.iter().filter(|v| v.is_cave()).count(), 5);
        assert!(!Habitat::StonyShore.is_beach());
    }
    #[test]
    fn realm_queries_do_not_load_columns_or_create_void_presets() {
        for g in [Generator::NetherOres, Generator::FurnishedEnd] {
            let w = World::with_generator(64, g);
            let mut found = HashSet::new();
            for x in (-2048..2048).step_by(13) {
                for z in (-2048..2048).step_by(19) {
                    found.insert(w.habitat(x, 64, z));
                }
            }
            assert_eq!(found.len(), 5);
            assert!(!found.contains(&Habitat::TheVoid));
            assert_eq!(w.loaded_positions().count(), 0);
        }
    }
    #[test]
    fn historical_profiles_do_not_gain_new_palettes() {
        let ancient = World::with_generator(64, Generator::Launch);
        let old = World::with_generator(64, Generator::Trials);
        for x in [i32::MIN, -112, -16, -1, 0, 16, 432, i32::MAX] {
            assert!(!ancient.habitat(x, 16, 0).is_cave());
            assert!(!old.habitat(x, 319, 0).is_cave());
            assert!(!old.habitat(x, 64, 0).is_cave());
        }
        assert_eq!(ancient.habitat(0, 64, 0), Habitat::Plains);
    }
}
