//! Authoritative site queries. A candidate is accepted or rejected as a
//! whole, even if only its furthest wall touches the requested column.
use super::{ChunkPos, Generator, Kind, Kind::*, catalog};
use crate::climate::Habitat;
use crate::climate::{Biome, SEA_LEVEL, field, hash};
use crate::realms;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Site {
    pub kind: Kind,
    pub origin: [i32; 3],
    pub(super) generator: Generator,
    pub(super) variant: u64,
}

impl Site {
    pub(super) fn submerged_portal(self, seed: u64) -> bool {
        let [x, y, z] = self.origin;
        self.kind == RuinedPortal
            && self.generator.has_watersheds()
            && y < SEA_LEVEL
            && self.generator.habitat(seed, x, y, z).is_ocean()
    }

    fn new(generator: Generator, kind: Kind, origin: [i32; 3], variant: u64) -> Self {
        Self {
            generator,
            kind,
            origin,
            variant,
        }
    }
    pub(super) fn profile(self) -> super::Profile {
        self.kind.profile_for(self.generator)
    }
    pub fn radius(self) -> i32 {
        self.profile().radius
    }
    // Blend surface foundations into the surrounding slope, staying
    // within the three blocks reserved between adjacent builds.
    pub(super) fn terrain_radius(self) -> i32 {
        let blend = self.kind.generator().is_overworld()
            && self.origin[1] >= SEA_LEVEL
            && !matches!(self.kind, SwampHut | Iceberg | Shipwreck | BuriedTreasure);
        self.radius() + if blend { 3 } else { 0 }
    }
    pub(super) fn accepted(self, g: Generator, seed: u64) -> bool {
        let [x, y, z] = self.origin;
        let p = self.profile();
        // A fixed priority and a coordinate tie-break make this decision
        // independent of who asks first. A rejected site's reservation may
        // leave a gap, but cannot start an unbounded chain of chunk reads.
        let margin = if self.kind == PillagerOutpost {
            160
        } else {
            p.radius + 3
        };
        let mut ok = true;
        candidates(g, seed, [x, z], margin, |other| {
            let [ox, oy, oz] = other.origin;
            if (other.kind, other.origin) >= (self.kind, self.origin) {
                return;
            }
            let d = (x - ox).abs().max((z - oz).abs());
            if self.kind == PillagerOutpost && other.kind.village() && d <= 160 {
                ok = false;
            }
            let q = other.profile();
            if d <= p.radius + q.radius + 3
                && y + p.top + 2 >= oy + q.bottom
                && oy + q.top + 2 >= y + p.bottom
            {
                ok = false;
            }
        });
        ok
    }
}

/// Return every reserved footprint touching a column, including cross-border
/// starts. Old save versions deliberately never enter the new planning pass.
pub fn sites_in(g: Generator, seed: u64, pos: ChunkPos) -> Vec<Site> {
    sites_near(g, seed, pos, 0)
}

// A buried deposit must also account for excavations across a column edge.
pub(crate) fn sites_near(g: Generator, seed: u64, pos: ChunkPos, padding: i32) -> Vec<Site> {
    let mut result = Vec::new();
    let (x, z) = (i64::from(pos.x) * 16, i64::from(pos.z) * 16);
    if x.abs().max(z.abs()) > i64::from(i32::MAX) - 1024 {
        return result;
    }
    let (x, z) = (x as i32, z as i32);
    candidates(g, seed, [x + 7, z + 7], 11 + padding, |s| {
        let [a, _, b] = s.origin;
        let r = s.terrain_radius() + padding;
        let overlaps = a + r >= x && a - r <= x + 15 && b + r >= z && b - r <= z + 15;
        // The north approach tested by chamber_fits lies one cell beyond
        // the four-block wall. Keep late decorations off that step even
        // across a column seam, without increasing the collision radius.
        let entrance = g.has_watersheds()
            && s.kind == MonsterRoom
            && (x - padding..=x + 15 + padding).contains(&a)
            && (z - padding..=z + 15 + padding).contains(&(b - 5));
        if (overlaps || entrance) && s.accepted(g, seed) {
            result.push(s);
        }
    });
    result
}

fn candidates(g: Generator, seed: u64, [x, z]: [i32; 2], margin: i32, mut visit: impl FnMut(Site)) {
    let nearby = |kind: Kind, ax: i32, az: i32| {
        x.abs_diff(ax).max(z.abs_diff(az)) <= (margin + kind.profile_for(g).radius) as u32
    };
    let mut fixed = |kind, ax, y, az| {
        if nearby(kind, ax, az) {
            visit(Site::new(g, kind, [ax, y, az], 0))
        }
    };
    let layout = g.landmark_layout();
    match layout {
        Generator::Landmarks | Generator::Natural => {
            for [a, b] in g.nearby_strongholds(
                seed,
                Some(([x, z], margin + Stronghold.profile_for(g).radius)),
            ) {
                fixed(Stronghold, a, 24, b);
            }
        }
        Generator::EndIslands | Generator::NaturalEnd => {
            fixed(EndPlatform, 100, 49, 0);
            for [a, _, b, _] in realms::pillars(seed) {
                fixed(EndSpike, a, 55, b);
            }
            for [a, y, b] in super::terrain::GATES {
                fixed(EndGateway, a, y, b);
            }
            // The dragon arena and travel pads remain usable without cities.
            if g == Generator::RegionalEndWilderness {
                return;
            }
        }
        Generator::NetherLandmarks | Generator::NaturalNether => {}
        _ => return,
    }
    // All landmark generations share the catalog. Keep using the saved
    // generator for terrain, reservations and competing candidates.
    let realm = match layout {
        Generator::Landmarks => Generator::Natural,
        Generator::NetherLandmarks => Generator::NaturalNether,
        Generator::EndIslands => Generator::NaturalEnd,
        _ => layout,
    };
    for &k in catalog() {
        if k.profile().generator != realm {
            continue;
        }
        if k == MonsterRoom && g.has_watersheds() {
            let reach = margin + k.profile_for(g).radius;
            for j in (z - reach).div_euclid(16)..=(z + reach).div_euclid(16) {
                for i in (x - reach).div_euclid(16)..=(x + reach).div_euclid(16) {
                    for (a, y, b, bits) in chamber_draws(seed, i, j) {
                        if nearby(k, a, b)
                            && crate::launch_terrain::chamber_fits(seed, a.into(), y, b.into())
                        {
                            visit(Site::new(g, k, [a, y, b], bits));
                        }
                    }
                }
            }
            continue;
        }
        let Some((spacing, _, _)) = grid(g, k) else {
            continue;
        };
        let reach = margin + k.profile_for(g).radius;
        for j in (z - reach).div_euclid(spacing)..=(z + reach).div_euclid(spacing) {
            for i in (x - reach).div_euclid(spacing)..=(x + reach).div_euclid(spacing) {
                let (a, b, h) = anchor(g, seed, k, i, j);
                if nearby(k, a, b)
                    && let Some(s) = viable(g, seed, k, a, b, h)
                {
                    visit(s)
                }
            }
        }
    }
}

// Every originating column has an independent upper and lower stream.
// A failed draw consumes its slot. Reservation conflicts come afterwards.
fn chamber_draws(seed: u64, cx: i32, cz: i32) -> impl Iterator<Item = (i32, i32, i32, u64)> {
    (0..14).map(move |i| {
        let bits = hash(seed ^ 0x716f_6f6d, cx.into(), i, cz.into());
        let x = cx * 16 + (bits & 15) as i32;
        let z = cz * 16 + ((bits >> 4) & 15) as i32;
        let y = if i < 10 {
            ((bits >> 8) % 320) as i32
        } else {
            -58 + ((bits >> 8) % 58) as i32
        };
        let variant = hash(seed ^ 0x4c41_594f_5554, x.into(), y.into(), z.into());
        (x, y, z, variant)
    })
}

// The original underworld and gallery coordinates are part of existing
// gameplay routes. The other rows express spacing in chunks in the catalog.
fn grid(g: Generator, k: Kind) -> Option<(i32, i32, u64)> {
    match k {
        MonsterRoom => Some((96, 0, 41)),
        Mineshaft => Some((224, 0, 56)),
        NetherFortress => Some((240, 0, 890)),
        NetherFossil if g.landmark_layout() == Generator::NaturalNether => Some((32, 16, 14357921)),
        _ => k
            .profile()
            .grid
            .map(|(step, sep, salt)| (step * 16, sep * 16, salt)),
    }
}

fn anchor(g: Generator, seed: u64, k: Kind, i: i32, j: i32) -> (i32, i32, u64) {
    let (step, sep, salt) = grid(g, k).unwrap();
    let h = hash(seed ^ salt, i.into(), 0, j.into());
    let (x, z) = (
        i64::from(i) * i64::from(step),
        i64::from(j) * i64::from(step),
    );
    let (dx, dz) = match k {
        NetherFortress => (80 + (h % 61) as i32, 80 + ((h >> 8) % 61) as i32),
        MonsterRoom | Mineshaft => (
            (h as u32 % step as u32) as i32,
            ((h >> 32) % step as u64) as i32,
        ),
        _ => {
            let range = ((step - sep) / 16) as u32;
            let offset = |r: u32| {
                let chunk = if matches!(k, WoodlandMansion | OceanMonument | EndCity) {
                    ((r & 65535) % range + (r >> 16) % range) / 2
                } else {
                    r % range
                };
                chunk as i32 * 16 + if k == BuriedTreasure { 9 } else { 8 }
            };
            (offset(h as u32), offset((h >> 32) as u32))
        }
    };
    ((x + i64::from(dx)) as i32, (z + i64::from(dz)) as i32, h)
}

pub(super) fn camp_habitat(h: Habitat) -> bool {
    use Habitat as H;
    // Camps use individual tent pools. A broad woodland or
    // savanna palette does not imply that a pool exists.
    matches!(
        h,
        H::BambooJungle
            | H::BirchForest
            | H::CherryGrove
            | H::DappledForest
            | H::FlowerForest
            | H::Forest
            | H::Meadow
            | H::OldGrowthBirchForest
            | H::OldGrowthPineTaiga
            | H::OldGrowthSpruceTaiga
            | H::PaleGarden
            | H::Savanna
            | H::SnowyTaiga
            | H::SparseJungle
            | H::Swamp
            | H::Taiga
            | H::WindsweptForest
            | H::WoodedBadlands
    )
}

fn viable(g: Generator, seed: u64, mut k: Kind, x: i32, z: i32, h: u64) -> Option<Site> {
    let (a, b) = (i64::from(x), i64::from(z));
    let variant = hash(seed ^ 0x4c41_594f_5554, a, 1, b);
    let make = |kind, y| Some(Site::new(g, kind, [x, y, z], variant));
    match k {
        // Retain the original horizontal anchors. Allocate a deterministic
        // share of room starts to the deep placement band (4 of 14 attempts).
        MonsterRoom if g.min_y() < 0 && (h >> 32) % 14 < 4 => {
            return make(k, -58 + (h % 58) as i32);
        }
        MonsterRoom => return make(k, 9 + (h % 32) as i32),
        Mineshaft => {
            let y = if g.min_y() < 0 && (h >> 32) & 1 == 1 {
                -48 + (h % 40) as i32
            } else {
                16 + (h % 24) as i32
            };
            if g.has_watersheds() && g.habitat(seed, x, y, z) == Habitat::DeepDark {
                return None;
            }
            return make(k, y);
        }
        NetherFortress => return make(k, 62),
        BastionRemnant | NetherFossil | NetherRuinedPortal => {
            let floor = realms::nether_floor(seed, a, b);
            if k == NetherFossil && (floor < 33 || field(seed ^ 154, a, b, 23) <= 372) {
                return None;
            }
            let y = floor.max(34);
            if g == Generator::RegionalNether
                && k == BastionRemnant
                && g.habitat(seed, x, y, z) == Habitat::BasaltDeltas
            {
                return None;
            }
            return make(k, y);
        }
        EndCity => {
            return (a.abs().max(b.abs()) > 1060
                && field(seed ^ 32003, a, b, 96) > 0
                && (g != Generator::RegionalEnd
                    || matches!(
                        g.habitat(seed, x, 64, z),
                        Habitat::EndHighlands | Habitat::EndMidlands
                    )))
            .then_some(Site::new(g, k, [x, 64, z], variant));
        }
        _ => {}
    }
    // Older saves reserved the full introductory area.
    if a.abs().max(b.abs()) < g.spawn_reserve() + i64::from(k.profile_for(g).radius) {
        return None;
    }
    let sample = |dx: i32, dz: i32| g.base_surface(seed, a + i64::from(dx), b + i64::from(dz));
    let region = g
        .has_watersheds()
        .then(|| crate::climate::watershed(seed, a, b));
    let key = region.as_ref().map(|r| r.habitat);
    if let Some(h) = key {
        use Habitat as H;
        let eligible = match k {
            Village => matches!(
                h,
                H::Plains | H::Meadow | H::Savanna | H::Taiga | H::SnowyPlains | H::Desert
            ),
            Igloo => matches!(h, H::SnowyTaiga | H::SnowyPlains | H::SnowySlopes),
            TrailRuins => matches!(
                h,
                H::Taiga
                    | H::SnowyTaiga
                    | H::OldGrowthPineTaiga
                    | H::OldGrowthSpruceTaiga
                    | H::OldGrowthBirchForest
                    | H::Jungle
            ),
            JunglePyramid => matches!(h, H::Jungle | H::BambooJungle),
            AbandonedCamp => camp_habitat(h),
            OceanMonument => matches!(
                h,
                H::DeepOcean | H::DeepColdOcean | H::DeepFrozenOcean | H::DeepLukewarmOcean
            ),
            BuriedTreasure => h.is_beach(),
            PillagerOutpost => matches!(
                h,
                H::Desert
                    | H::Plains
                    | H::Savanna
                    | H::SnowyPlains
                    | H::Taiga
                    | H::Grove
                    | H::Meadow
                    | H::FrozenPeaks
                    | H::JaggedPeaks
                    | H::StonyPeaks
                    | H::SnowySlopes
                    | H::CherryGrove
            ),
            _ => true,
        };
        if !eligible {
            return None;
        }
    }
    let s = region.as_ref().map_or_else(|| sample(0, 0), |r| r.surface);
    let y = s.height;
    use Biome::*;
    let ocean = matches!(s.biome, Ocean | WarmOcean);
    let trial_level = -40 + (h % 21) as i32;
    let deep = region.as_ref().map_or_else(
        || field(seed ^ 0xdee9, a, b, 112) > 320,
        |r| r.at(if k == TrialChambers { trial_level } else { -27 }) == Habitat::DeepDark,
    );
    match k {
        AncientCity => {
            return if deep && y > 48 {
                make(k, if g.min_y() < 0 { -27 } else { 9 })
            } else {
                None
            };
        }
        TrialChambers => {
            return if !deep && y > 45 {
                make(
                    k,
                    if g.min_y() < 0 {
                        trial_level
                    } else {
                        15 + (h % 11) as i32
                    },
                )
            } else {
                None
            };
        }
        Fossil => {
            return if matches!(s.biome, Swamp | MangroveSwamp | Desert) {
                make(k, 12 + (h % 24) as i32)
            } else {
                None
            };
        }
        Geode => return make(k, 12 + (h % 16) as i32),
        Village => {
            k = match s.biome {
                Plains => Village,
                Desert => DesertVillage,
                Savanna => SavannaVillage,
                Taiga => TaigaVillage,
                IcePlains => SnowyVillage,
                _ => return None,
            };
            if variant.is_multiple_of(50) {
                k = AbandonedVillage;
            }
        }
        PillagerOutpost
            if matches!(
                s.biome,
                Plains | Savanna | Desert | IcePlains | Taiga | CherryGrove | HighPeaks
            ) && (h >> 24).is_multiple_of(5) => {}
        DesertPyramid | DesertWell if s.biome == Desert => {}
        JunglePyramid if s.biome == Jungle => {}
        SwampHut if s.biome == Swamp => return make(k, y.max(SEA_LEVEL)),
        Igloo if matches!(s.biome, IcePlains | Taiga) => {}
        WoodlandMansion if matches!(s.biome, DarkForest | PaleGarden) => {}
        TrailRuins if matches!(s.biome, Taiga | BirchGrove | Jungle) => {}
        AbandonedCamp
            if key.is_some()
                || matches!(
                    s.biome,
                    Taiga
                        | BirchGrove
                        | Jungle
                        | Forest
                        | DarkForest
                        | CherryGrove
                        | PaleGarden
                        | DappledForest
                        | Savanna
                ) => {}
        BuriedTreasure
            if (SEA_LEVEL - 1..=SEA_LEVEL + 2).contains(&y)
                && [(6, 0), (-6, 0), (0, 6), (0, -6)]
                    .iter()
                    .any(|&(dx, dz)| matches!(sample(dx, dz).biome, Ocean | WarmOcean)) =>
        {
            return make(k, y);
        }
        Iceberg
            if s.biome == Ocean
                && key.map_or_else(
                    || field(seed ^ 0x1ce, a, b, 184) < -390,
                    |h| matches!(h, Habitat::FrozenOcean | Habitat::DeepFrozenOcean),
                )
                && y <= SEA_LEVEL - 6 =>
        {
            return make(k, SEA_LEVEL);
        }
        Shipwreck if ocean && y <= SEA_LEVEL - 4 => return make(k, SEA_LEVEL),
        Shipwreck if key.is_some_and(Habitat::is_beach) => {
            // Embed the keel in a gradual strand facing the water. A
            // beach inland of the surf or at a cliff cannot carry a hull.
            let r = k.profile_for(g).radius;
            let mut coast = false;
            for dx in [-r, 0, r] {
                for dz in [-r, 0, r] {
                    let edge = sample(dx, dz);
                    if (edge.height - y).abs() > 5 {
                        return None;
                    }
                    coast |= matches!(edge.biome, Ocean | WarmOcean);
                }
            }
            return coast.then_some(Site::new(g, k, [x, y, z], variant));
        }
        RuinedPortal if ocean && key.is_some() => {
            // Use the actual seabed. Keep the whole frame below the
            // surface, and avoid cutting into a bank for its foundation.
            let p = k.profile_for(g);
            if y + p.top >= SEA_LEVEL {
                return None;
            }
            for dx in [-p.radius, 0, p.radius] {
                for dz in [-p.radius, 0, p.radius] {
                    let edge = sample(dx, dz);
                    if !matches!(edge.biome, Ocean | WarmOcean) || (edge.height - y).abs() > 4 {
                        return None;
                    }
                }
            }
            return make(k, y);
        }
        OceanMonument | WarmOceanRuins if ocean => {
            let r = k.profile_for(g).radius;
            if k == WarmOceanRuins
                && s.biome == Ocean
                && !matches!(
                    key,
                    Some(Habitat::LukewarmOcean | Habitat::DeepLukewarmOcean)
                )
            {
                k = ColdOceanRuins;
            }
            // The larger reservations allow tall ruins in deeper water.
            // Shallower starts select pieces fitting the original depth.
            let depth = k.profile().top + 1;
            if y > SEA_LEVEL - depth {
                return None;
            }
            for dx in [-r, 0, r] {
                for dz in [-r, 0, r] {
                    let edge = sample(dx, dz);
                    if !matches!(edge.biome, Ocean | WarmOcean)
                        || edge.height > SEA_LEVEL - 3
                        || (edge.height - y).abs() > 6
                    {
                        return None;
                    }
                }
            }
            return make(k, y);
        }
        RuinedPortal if !ocean => {
            if variant & 2 != 0 {
                let level = 18 + (h % 13) as i32;
                if region.is_some_and(|r| r.at(level) == Habitat::DeepDark) {
                    return None;
                }
                return make(k, level);
            }
        }
        _ => return None,
    }
    let p = k.profile_for(g);
    if y < SEA_LEVEL || y + p.top >= g.max_y() - 1 {
        return None;
    }
    let r = p.radius;
    for dx in [-r, 0, r] {
        for dz in [-r, 0, r] {
            let edge = sample(dx, dz);
            if edge.height < SEA_LEVEL || (edge.height - y).abs() > 5 {
                return None;
            }
        }
    }
    make(k, y)
}

/// One accepted start for each kind on the public Studio seed. Pin the
/// coordinates so a planning regression cannot silently change a QA scene.
/// The gameplay planner still supplies height, orientation and variant.
pub(super) fn example(k: Kind) -> Site {
    let [x, z] = match k {
        Stronghold => [0, 877],
        AncientCity => [8, -712],
        // Chamber 4 shows both kinds of reward pedestal in a single visit.
        TrialChambers => [792, -1368],
        MonsterRoom => [-128, -12],
        Mineshaft => [-182, -24],
        WoodlandMansion => [5432, -2360],
        Village => [4696, 2312],
        DesertVillage => [-8104, 2488],
        SavannaVillage => [-264, 392],
        TaigaVillage => [-280, -3624],
        SnowyVillage => [1928, -232],
        AbandonedVillage => [-8024, -408],
        PillagerOutpost => [-1336, -2536],
        DesertPyramid => [-392, 760],
        JunglePyramid => [2856, -3240],
        Igloo => [2056, -792],
        SwampHut => [1176, 3592],
        TrailRuins => [-408, -1768],
        AbandonedCamp => [-152, 280],
        RuinedPortal => [-312, 232],
        OceanMonument => [600, 216],
        Shipwreck => [280, 24],
        WarmOceanRuins => [376, -1208],
        ColdOceanRuins => [184, 184],
        BuriedTreasure => [649, -711],
        DesertWell => [-184, 664],
        Fossil => [-232, 536],
        Geode => [-120, 184],
        Iceberg => [-216, -504],
        NetherFortress => [133, 123],
        BastionRemnant => [-72, -200],
        NetherRuinedPortal => [-424, -488],
        NetherFossil => [-88, -56],
        EndPlatform => [100, 0],
        EndSpike => [41, 2],
        EndGateway => [60, 0],
        EndCity => [-936, -1192],
        EndFountain => return Site::new(k.generator(), k, realms::EXIT, 0),
    };
    sites_in(k.generator(), super::view::SEED, ChunkPos::at(x, z))
        .into_iter()
        .find(|s| s.kind == k && s.origin[0] == x && s.origin[2] == z)
        .expect("Studio fixture must be reachable through the world planner")
}

// Test historical loot, rotations and blueprint fingerprints in their own
// generation family. Keep these inputs independent of the Studio selection.
#[cfg(test)]
pub(super) fn legacy_example(k: Kind) -> Site {
    let [x, z] = match k {
        Stronghold => [0, 877],
        AncientCity => [568, -136],
        // Chamber 4 shows both kinds of reward pedestal in a single visit.
        TrialChambers => [792, -1368],
        MonsterRoom => [0, 95],
        Mineshaft => [-182, -24],
        WoodlandMansion => [12232, -11016],
        Village => [1224, 888],
        DesertVillage => [2008, -1608],
        SavannaVillage => [-488, 1320],
        TaigaVillage => [-1576, -424],
        SnowyVillage => [1384, -152],
        AbandonedVillage => [12312, -10696],
        PillagerOutpost => [-648, 152],
        DesertPyramid => [72, 568],
        JunglePyramid => [1672, 1240],
        Igloo => [-824, 648],
        SwampHut => [-776, 1736],
        TrailRuins => [1160, -856],
        AbandonedCamp => [-440, 1352],
        RuinedPortal => [376, 296],
        OceanMonument => [712, -2360],
        Shipwreck => [-456, 856],
        WarmOceanRuins => [1000, 1624],
        ColdOceanRuins => [-904, 1368],
        BuriedTreasure => [-55, 345],
        DesertWell => [808, -696],
        Fossil => [-232, 8],
        Geode => [-120, 184],
        Iceberg => [1128, 648],
        _ => {
            let site = example(k);
            let generator = if site.generator.is_end() {
                Generator::FurnishedEnd
            } else {
                Generator::NetherOres
            };
            return Site { generator, ..site };
        }
    };
    sites_in(Generator::Trials, super::view::SEED, ChunkPos::at(x, z))
        .into_iter()
        .find(|s| s.kind == k && s.origin[0] == x && s.origin[2] == z)
        .expect("Studio fixture must be reachable through the world planner")
}

#[test]
fn upper_and_deep_room_attempts_stay_in_their_source_chunk() {
    for (cx, cz) in [(0, 0), (-17, 16), (i32::MAX / 16, i32::MIN / 16)] {
        let draws = chamber_draws(64, cx, cz).collect::<Vec<_>>();
        assert_eq!(draws.len(), 14);
        for (i, (x, y, z, _)) in draws.into_iter().enumerate() {
            assert_eq!((x.div_euclid(16), z.div_euclid(16)), (cx, cz));
            assert!(if i < 10 {
                (0..320).contains(&y)
            } else {
                (-58..0).contains(&y)
            });
        }
    }
}
