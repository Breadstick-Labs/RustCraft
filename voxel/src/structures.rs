//! Landmark terrain. Planning never reads a loaded neighbor. Generation and
//! Studio share the same clipped layout pass, including container ownership.
use crate::{Block, ChestSource, ChunkPos, Column, Generator, HEIGHT, WIDTH};
mod brush;
mod features;
mod land;
mod plan;
mod realms;
mod terrain;
mod view;

use brush::Brush;
pub use plan::{Site, sites_in};
pub use terrain::gateway_destination;
pub use view::{Preview, preview};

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
        #[derive(Clone,Copy,Debug,Eq,PartialEq,Hash,Ord,PartialOrd)]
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
    Wharf Landmarks "Millwater Wharf" "Market counter" [10,0,6] None;
    Hall Landmarks "Millwater Hall" "Sealed coffer" [9,-1,9] None;
    Stronghold Landmarks "Stronghold" "Portal frames" [29,0,6] None;
    AncientCity Landmarks "Ancient City" "Echo arch" [22,-2,18] Some((24,8,20083232));
    TrialChambers Landmarks "Trial Chambers" "Copper arena" [19,-2,12] Some((34,12,94251327));
    MonsterRoom Landmarks "Monster Room" "Spawner" [4,0,5] None;
    Mineshaft Landmarks "Mineshaft" "Spider gallery" [32,-1,3] None;
    WoodlandMansion Landmarks "Woodland Mansion" "Hidden library" [20,-5,23] Some((80,20,10387319));
    Village Landmarks "Plains Village" "Mason's workshop" [23,-4,9] Some((34,8,10387312));
    DesertVillage Landmarks "Desert Village" "Mason's workshop" [23,-4,9] None;
    SavannaVillage Landmarks "Savanna Village" "Mason's workshop" [23,-4,9] None;
    TaigaVillage Landmarks "Taiga Village" "Mason's workshop" [23,-4,9] None;
    SnowyVillage Landmarks "Snowy Village" "Mason's workshop" [23,-4,9] None;
    AbandonedVillage Landmarks "Abandoned Village" "Webbed workshop" [23,-4,9] None;
    PillagerOutpost Landmarks "Pillager Outpost" "Signal deck" [13,-4,20] Some((32,8,165745296));
    DesertPyramid Landmarks "Desert Pyramid" "Buried vault" [12,-9,12] Some((32,8,14357617));
    JunglePyramid Landmarks "Jungle Pyramid" "Mossy undercroft" [11,-6,11] Some((32,8,14357619));
    Igloo Landmarks "Igloo" "Ice workshop" [8,-10,5] Some((32,8,14357618));
    SwampHut Landmarks "Swamp Hut" "Brewing loft" [9,-6,10] Some((32,8,14357620));
    TrailRuins Landmarks "Trail Ruins" "Buried kiln" [14,-11,5] Some((34,8,83469867));
    AbandonedCamp Landmarks "Abandoned Camp" "Campfire cache" [10,-3,7] Some((37,8,91231127));
    RuinedPortal Landmarks "Ruined Portal" "Broken frame" [6,-3,7] Some((40,15,34222645));
    OceanMonument Landmarks "Ocean Monument" "Gold vault" [14,-6,11] Some((32,5,10387313));
    Shipwreck Landmarks "Shipwreck" "Captain's cabin" [11,-4,10] Some((24,4,165745295));
    WarmOceanRuins Landmarks "Warm Ocean Ruins" "Sandstone court" [9,-3,6] Some((20,8,14357621));
    ColdOceanRuins Landmarks "Cold Ocean Ruins" "Sunken belfry" [9,-3,6] None;
    BuriedTreasure Landmarks "Buried Treasure" "Hidden cache" [2,-4,0] Some((8,2,4102));
    DesertWell Landmarks "Desert Well" "Spring" [3,-2,5] Some((30,6,4103));
    Fossil Landmarks "Fossil" "Exposed spine" [8,-1,5] Some((8,3,4104));
    Geode Landmarks "Crystal Geode" "Crystal heart" [6,-6,6] Some((8,3,4105));
    Iceberg Landmarks "Iceberg" "Ice chimney" [10,-5,20] Some((16,4,4106));
    NetherFortress NetherLandmarks "Nether Fortress" "Blaze cage" [44,-47,6] None;
    BastionRemnant NetherLandmarks "Bastion Remnant" "Lava vault" [15,-8,16] Some((27,4,30084232));
    NetherRuinedPortal NetherLandmarks "Nether Ruined Portal" "Broken frame" [6,-3,7] Some((40,15,34222645));
    NetherFossil NetherLandmarks "Nether Fossil" "Rib cage" [8,-2,7] Some((6,2,14357921));
    EndPlatform EndIslands "End Platform" "Arrival" [2,0,3] None;
    EndSpike EndIslands "End Spike" "Crystal seat" [5,0,50] None;
    EndGateway EndIslands "End Gateway" "Gateway core" [3,-2,5] None;
    EndFountain EndIslands "End Fountain" "Dragon egg" [3,-1,4] None;
    EndCity EndIslands "End City" "Sky dock" [21,-6,32] Some((20,11,10387313));
}

impl Kind {
    pub fn name(self) -> &'static str {
        self.profile().name
    }
    pub fn special(self) -> &'static str {
        self.profile().special
    }
    pub fn generator(self) -> Generator {
        self.profile().generator
    }
    pub fn realm(self) -> &'static str {
        match self.generator() {
            Generator::NetherLandmarks => "Nether",
            Generator::EndIslands => "End",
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

pub(crate) fn place(g: Generator, seed: u64, pos: ChunkPos, col: &mut Column) {
    let sites = sites_in(g, seed, pos);
    if sites.is_empty() && !g.is_end() {
        return;
    }
    if g.is_end() {
        terrain::islands(seed, pos, col);
    }
    for site in sites {
        use Kind::*;
        // Already emitted by the protected legacy passes.
        if matches!(
            site.kind,
            Wharf | Hall | NetherFortress | EndSpike | EndPlatform
        ) {
            continue;
        }
        terrain::prepare(seed, site, pos, col);
        brush::draw(seed, site, pos, col);
    }
    col.prune_generated_nests();
    col.compact();
}

#[cfg(test)]
mod tests;
