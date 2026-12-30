//! Landmark terrain. Planning never reads a loaded neighbor. Generation and
//! Studio share the same clipped layout pass, including container ownership.
use crate::{Block, ChestSource, ChunkPos, Column, Generator, WIDTH};
// Independent of the tick, player, generation order and the orientation bits.
fn room_cage(variant: u64) -> Block {
    match variant % 4 {
        0 | 1 => Block::ZombieSpawner,
        2 => Block::SkeletonSpawner,
        _ => Block::SpiderSpawner,
    }
}

mod brush;
mod features;
mod land;
mod plan;
mod realms;
mod rooms;
mod template_land;
mod template_realms;
mod terrain;
pub(crate) use terrain::island;
mod view;

use brush::Brush;
pub(crate) use plan::sites_near;
pub use plan::{
    Site, allay_homes, bastion_posts, captive_groups, dolphin_site, explorer_site,
    in_ocean_monument, in_pillager_outpost, mansion_residents, monument_residents, ruin_residents,
    sites_in, village_camels,
};
pub use template_land::{AllayHome, MansionResident};
pub use template_realms::BastionPool;
pub use terrain::{
    gateway_cells, gateway_destination, gateway_destination_for, gateway_index, gateway_pair,
    gateway_sites, uses_gateway_blocks,
};
pub use view::{Preview, preview, preview_at};

#[derive(Clone, Copy)]
struct Profile {
    name: &'static str,
    special: &'static str,
    generator: Generator,
    radius: i32,
    bottom: i32,
    top: i32,
    // Region spacing, minimum separation (chunks), and distinct seed stream.
    grid: Option<(i32, i32, u64)>,
}

// Declaration order also breaks ties between overlapping candidates.
// Keep the constants in one place for the column pass, lookup and previews.
macro_rules! profiles {
    ($($key:ident $realm:ident $name:literal $special:literal [$r:literal,$lo:literal,$hi:literal] $grid:expr;)+) => {
        #[derive(Clone,Copy,Debug,Eq,PartialEq,Hash,Ord,PartialOrd,serde::Serialize,serde::Deserialize)]
        pub enum Kind { $($key,)+ }
        pub fn catalog() -> &'static [Kind] { &[$(Kind::$key,)+] }
        impl Kind {
            const fn profile(self) -> Profile {
                match self { $(Self::$key => Profile {name:$name,special:$special,generator:Generator::$realm,
                    radius:$r,bottom:$lo,top:$hi,grid:$grid},)+ }
            }
        }
    }
}

profiles! {
    Stronghold Natural "Stronghold" "Portal frames" [29,0,6] None;
    AncientCity Natural "Ancient City" "Echo arch" [22,-2,18] Some((24,8,20083232));
    TrialChambers Natural "Trial Chambers" "Copper arena" [19,-2,12] Some((34,12,94251327));
    MonsterRoom Natural "Monster Room" "Spawner" [4,0,5] None;
    Mineshaft Natural "Mineshaft" "Spider gallery" [32,-1,3] None;
    WoodlandMansion Natural "Woodland Mansion" "Hidden library" [20,-5,23] Some((80,20,10387319));
    Village Natural "Plains Village" "Mason's workshop" [23,-4,9] Some((34,8,10387312));
    DesertVillage Natural "Desert Village" "Mason's workshop" [23,-4,9] None;
    SavannaVillage Natural "Savanna Village" "Mason's workshop" [23,-4,9] None;
    TaigaVillage Natural "Taiga Village" "Mason's workshop" [23,-4,9] None;
    SnowyVillage Natural "Snowy Village" "Mason's workshop" [23,-4,9] None;
    AbandonedVillage Natural "Abandoned Village" "Webbed workshop" [23,-4,9] None;
    PillagerOutpost Natural "Pillager Outpost" "Signal deck" [13,-4,20] Some((32,8,165745296));
    DesertPyramid Natural "Desert Pyramid" "Buried vault" [12,-9,12] Some((32,8,14357617));
    JunglePyramid Natural "Jungle Pyramid" "Mossy undercroft" [11,-6,11] Some((32,8,14357619));
    Igloo Natural "Igloo" "Ice workshop" [8,-10,5] Some((32,8,14357618));
    SwampHut Natural "Swamp Hut" "Brewing loft" [9,-6,10] Some((32,8,14357620));
    TrailRuins Natural "Trail Ruins" "Buried kiln" [14,-11,5] Some((34,8,83469867));
    AbandonedCamp Natural "Abandoned Camp" "Campfire cache" [10,-3,7] Some((37,8,91231127));
    RuinedPortal Natural "Ruined Portal" "Broken frame" [6,-3,7] Some((40,15,34222645));
    OceanMonument Natural "Ocean Monument" "Gold vault" [14,-6,11] Some((32,5,10387313));
    Shipwreck Natural "Shipwreck" "Captain's cabin" [11,-4,10] Some((24,4,165745295));
    WarmOceanRuins Natural "Warm Ocean Ruins" "Sandstone court" [9,-3,6] Some((20,8,14357621));
    ColdOceanRuins Natural "Cold Ocean Ruins" "Sunken belfry" [9,-3,6] None;
    BuriedTreasure Natural "Buried Treasure" "Hidden cache" [2,-4,0] Some((8,2,4102));
    DesertWell Natural "Desert Well" "Spring" [3,-2,5] Some((30,6,4103));
    Fossil Natural "Fossil" "Exposed spine" [8,-1,5] Some((8,3,4104));
    Geode Natural "Crystal Geode" "Crystal heart" [6,-6,6] Some((8,3,4105));
    Iceberg Natural "Iceberg" "Ice chimney" [10,-5,20] Some((16,4,4106));
    NetherFortress NaturalNether "Nether Fortress" "Blaze cage" [44,-47,6] None;
    BastionRemnant NaturalNether "Bastion Remnant" "Lava vault" [15,-8,16] Some((27,4,30084232));
    NetherRuinedPortal NaturalNether "Nether Ruined Portal" "Broken frame" [6,-3,7] Some((40,15,34222645));
    NetherFossil NaturalNether "Nether Fossil" "Rib cage" [8,-2,7] Some((6,2,14357921));
    EndPlatform NaturalEnd "End Platform" "Arrival" [2,0,3] None;
    EndSpike NaturalEnd "End Spike" "Crystal seat" [5,0,50] None;
    EndGateway NaturalEnd "End Gateway" "Gateway core" [3,-2,5] None;
    EndFountain NaturalEnd "End Fountain" "Dragon egg" [3,-1,4] None;
    EndCity NaturalEnd "End City" "Sky dock" [21,-6,32] Some((20,11,10387313));
}

impl Kind {
    // Layouts on disk include the *reservation* as well as the drawn cells.
    // An expanded template must never displace an old neighboring candidate.
    fn profile_for(self, g: Generator) -> Profile {
        use Kind::*;
        let mut p = self.profile();
        if matches!(
            g.landmark_layout(),
            Generator::Natural | Generator::NaturalNether | Generator::NaturalEnd
        ) {
            let bounds = match self {
                AncientCity => [22, -2, 30],
                BastionRemnant => [17, -8, 16],
                TrialChambers => [19, -2, 23],
                k if k.village() => [23, -4, 17],
                PillagerOutpost => [15, -4, 22],
                Igloo => [8, -33, 5],
                AbandonedCamp => [15, -3, 13],
                RuinedPortal | NetherRuinedPortal => [11, -4, 13],
                Shipwreck => [14, -4, 16],
                WarmOceanRuins | ColdOceanRuins => [9, -3, 15],
                _ => return p,
            };
            [p.radius, p.bottom, p.top] = bounds;
        }
        p
    }

    pub fn name(self) -> &'static str {
        self.profile().name
    }
    pub fn special(self) -> &'static str {
        self.profile().special
    }
    /// Studio uses the material palette of newly created worlds.
    pub fn generator(self) -> Generator {
        match self.profile().generator {
            Generator::NaturalNether => Generator::CURRENT.nether(),
            Generator::NaturalEnd => Generator::CURRENT.end(),
            _ => Generator::CURRENT,
        }
    }
    pub fn realm(self) -> &'static str {
        match self.profile().generator {
            Generator::NaturalNether => "Nether",
            Generator::NaturalEnd => "End",
            _ => "Overworld",
        }
    }
    fn village(self) -> bool {
        matches!(
            self,
            Self::Village
                | Self::DesertVillage
                | Self::SavannaVillage
                | Self::TaigaVillage
                | Self::SnowyVillage
                | Self::AbandonedVillage
        )
    }
}

/// Return the highest landmark reservation in this column, if any.
pub(crate) fn place(g: Generator, seed: u64, pos: ChunkPos, col: &mut Column) -> Option<i32> {
    let sites = sites_in(g, seed, pos);
    let roof = sites.iter().map(|s| s.origin[1] + s.profile().top).max();
    if roof.is_none() && !g.is_end() {
        return None;
    }
    if g.is_end() {
        terrain::islands(seed, pos, col);
        if g.has_furnished_end() {
            terrain::chorus(g, seed, pos, col);
        }
    }
    for site in sites {
        use Kind::*;
        // Already emitted by the protected legacy passes.
        if matches!(site.kind, NetherFortress | EndSpike | EndPlatform) {
            continue;
        }
        terrain::prepare(g, seed, site, pos, col);
        brush::draw(seed, site, pos, col);
    }
    col.prune_generated_nests();
    col.compact();
    roof
}

#[cfg(test)]
mod tests;
