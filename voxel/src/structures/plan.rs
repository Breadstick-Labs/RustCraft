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

    pub(super) fn new(generator: Generator, kind: Kind, origin: [i32; 3], variant: u64) -> Self {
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
    /// Whether a block is inside the generated structure's bounding box.
    /// Site enumeration also includes earthworks in surrounding columns.
    pub fn contains(self, [x, y, z]: [i32; 3]) -> bool {
        let [cx, base, cz] = self.origin;
        let bounds = self.profile();
        let radius = bounds.radius as u32;
        x.abs_diff(cx) <= radius
            && z.abs_diff(cz) <= radius
            && (bounds.bottom..=bounds.top).contains(&y.saturating_sub(base))
    }

    /// The raised room excludes its walls and front landing. The rear row
    /// extends a block farther from the center than the entrance side.
    pub fn in_swamp_hut_room(self, [x, y, z]: [i32; 3]) -> bool {
        let [a, b, c] = self.origin;
        if self.kind != SwampHut || x.abs_diff(a) > 3 || z.abs_diff(c) > 3 {
            return false;
        }
        let [_, _, depth] = super::Brush::turn_point([x - a, 0, z - c], 4 - self.variant % 4);
        (4..=6).contains(&y.saturating_sub(b)) && depth >= -2
    }

    // Blend surface foundations into the surrounding slope, staying
    // within the three blocks reserved between adjacent builds.
    pub(super) fn terrain_radius(self) -> i32 {
        // Keep the step outside any wall in the same reservation as the
        // room. The cave could be across either signed chunk boundary.
        if self.kind == MonsterRoom && self.generator.has_watersheds() {
            return self.radius() + 1;
        }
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
        let rooms = (self.kind >= MonsterRoom).then_some(p.radius + 3);
        candidates(g, seed, [x, z], margin, rooms, |other| {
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
    let margin = 11 + padding;
    candidates(g, seed, [x + 7, z + 7], margin, Some(margin), |s| {
        let [a, _, b] = s.origin;
        let r = s.terrain_radius() + padding;
        let overlaps = a + r >= x && a - r <= x + 15 && b + r >= z && b - r <= z + 15;
        if overlaps && s.accepted(g, seed) {
            result.push(s);
        }
    });
    result
}

fn candidates(
    g: Generator,
    seed: u64,
    [x, z]: [i32; 2],
    margin: i32,
    room_margin: Option<i32>,
    mut visit: impl FnMut(Site),
) {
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
            // RustCraft's structures switch includes dungeon cages, even
            // though their candidate stream is a terrain feature. Wilderness
            // never reaches this pass. A village buffer around an outpost
            // also needn't scan a 320-block square of underground rooms.
            if let Some(radius) = room_margin {
                super::rooms::visit(
                    g,
                    seed,
                    [x, z],
                    radius + k.profile_for(g).radius,
                    &mut visit,
                );
            }
            continue;
        }
        grid_sites(g, seed, k, [x, z], margin, &mut visit);
    }
}

fn grid_sites(
    g: Generator,
    seed: u64,
    k: Kind,
    [x, z]: [i32; 2],
    margin: i32,
    mut visit: impl FnMut(Site),
) {
    let Some((spacing, _, _)) = grid(g, k) else {
        return;
    };
    let reach = margin + k.profile_for(g).radius;
    for j in (z - reach).div_euclid(spacing)..=(z + reach).div_euclid(spacing) {
        for i in (x - reach).div_euclid(spacing)..=(x + reach).div_euclid(spacing) {
            let (a, b, h) = anchor(g, seed, k, i, j);
            if x.abs_diff(a).max(z.abs_diff(b)) <= reach as u32
                && let Some(s) = viable(g, seed, k, a, b, h)
            {
                visit(s)
            }
        }
    }
}

/// The full monster override volume of an accepted watchtower. The planner
/// centers towers on integer cells. For the even footprint, include the low
/// edge and exclude the high edge, independent of tower rotation.
pub fn in_pillager_outpost(g: Generator, seed: u64, [x, y, z]: [i32; 3]) -> bool {
    if !g.has_landmarks() || x.unsigned_abs().max(z.unsigned_abs()) > i32::MAX as u32 - 1024 {
        return false;
    }
    let mut inside = false;
    grid_sites(g, seed, PillagerOutpost, [x, z], 36, |site| {
        let [a, b, c] = site.origin;
        if (a - 36..a + 36).contains(&x)
            && (c - 36..c + 36).contains(&z)
            && (b - 12..b + 42).contains(&y)
            && site.accepted(g, seed)
        {
            inside = true;
        }
    });
    inside
}

/// One camel marker at each inhabited desert meeting point. Follow the
/// template village's center weights (1, 1, 2, 2, 3) and its quarter turn.
/// Pre-template villages had no such meeting point.
pub fn village_camels(g: Generator, seed: u64, center: [i32; 2]) -> Vec<[i32; 3]> {
    let mut markers = Vec::new();
    if g.landmark_layout() == Generator::Natural
        && center
            .iter()
            .all(|n| n.unsigned_abs() <= i32::MAX as u32 - 1024)
    {
        grid_sites(g, seed, Village, center, 64, |site| {
            if site.kind == DesertVillage && site.accepted(g, seed) {
                let dz = [0, 0, -5, -5, 1][(site.variant.rotate_right(2) % 5) as usize];
                let offset = super::Brush::turn_point([0, 1, dz], site.variant);
                markers.push(std::array::from_fn(|i| site.origin[i] + offset[i]));
            }
        });
    }
    markers
}

/// Drowned markers of accepted underwater ruins near the observer. The
/// shared ocean grid selects warm or cold templates after locating the site.
pub fn ruin_residents(g: Generator, seed: u64, center: [i32; 2]) -> Vec<[i32; 3]> {
    let mut residents = Vec::new();
    if g.landmark_layout() == Generator::Natural
        && center
            .iter()
            .all(|n| n.unsigned_abs() <= i32::MAX as u32 - 1024)
    {
        grid_sites(g, seed, WarmOceanRuins, center, 64, |site| {
            if site.accepted(g, seed) {
                site.ruin_residents(&mut residents);
            }
        });
    }
    residents
}

/// Full water-spawn override, including the open spaces between piers.
/// Use the same horizontal extent and vertical span as this layout's planner.
pub fn in_ocean_monument(g: Generator, seed: u64, [x, y, z]: [i32; 3]) -> bool {
    if !g.has_landmarks() || x.unsigned_abs().max(z.unsigned_abs()) > i32::MAX as u32 - 1024 {
        return false;
    }
    let mut inside = false;
    grid_sites(g, seed, OceanMonument, [x, z], 0, |site| {
        let h = site.origin[1];
        let p = site.profile();
        if (h + p.bottom..=h + p.top).contains(&y) && site.accepted(g, seed) {
            inside = true;
        }
    });
    inside
}

/// The two flooded wings and upper chamber turn with the monument.
/// Only consult the planner. No column or template needs to be drawn.
pub fn monument_residents(g: Generator, seed: u64, center: [i32; 2]) -> Vec<[i32; 3]> {
    let mut markers = Vec::new();
    if g.has_landmarks()
        && center
            .iter()
            .all(|n| n.unsigned_abs() <= i32::MAX as u32 - 1024)
    {
        grid_sites(g, seed, OceanMonument, center, 64, |site| {
            if site.accepted(g, seed) {
                for room in [[-9, 1, -6], [9, 1, -6], [0, 6, 0]] {
                    let offset = super::Brush::turn_point(room, site.variant);
                    markers.push(std::array::from_fn(|i| site.origin[i] + offset[i]));
                }
            }
        });
    }
    markers
}

/// Occupant sockets in accepted treasure bastions near a visitor. The
/// pre-template vaults have no sockets, and planning never loads columns.
pub fn bastion_posts(
    g: Generator,
    seed: u64,
    center: [i32; 2],
) -> Vec<([i32; 3], super::BastionPool)> {
    let mut posts = Vec::new();
    if g.landmark_layout() == Generator::NaturalNether
        && center
            .iter()
            .all(|n| n.unsigned_abs() <= i32::MAX as u32 - 1024)
    {
        grid_sites(g, seed, BastionRemnant, center, 64, |site| {
            if site.accepted(g, seed) {
                site.bastion_posts(&mut posts);
            }
        });
    }
    posts
}

/// Fixed markers in the chosen rooms of nearby accepted mansions. Never
/// materializes columns. Older layouts without template rooms have none.
pub fn mansion_residents(g: Generator, seed: u64, center: [i32; 2]) -> Vec<super::MansionResident> {
    let mut residents = Vec::new();
    if g.landmark_layout() == Generator::Natural
        && center
            .iter()
            .all(|n| n.unsigned_abs() <= i32::MAX as u32 - 1024)
    {
        grid_sites(g, seed, WoodlandMansion, center, 64, |site| {
            if site.accepted(g, seed) {
                site.mansion_residents(&mut residents);
            }
        });
    }
    residents
}

/// Captive groups in accepted outposts and mansions within the active
/// neighborhood. Query the same two site grids as generation without
/// materializing columns or scanning unrelated cave features each second.
pub fn allay_homes(g: Generator, seed: u64, center: [i32; 2]) -> Vec<super::AllayHome> {
    captive_groups(g, seed, center).0
}

/// Allay rosters and iron cage markers from a single pass over the site grids.
pub fn captive_groups(
    g: Generator,
    seed: u64,
    center: [i32; 2],
) -> (Vec<super::AllayHome>, Vec<[i32; 3]>) {
    let mut homes = Vec::new();
    let mut cages = Vec::new();
    if !g.has_watershed_structures()
        || center
            .iter()
            .any(|n| n.unsigned_abs() > i32::MAX as u32 - 1024)
    {
        return (homes, cages);
    }
    for kind in [PillagerOutpost, WoodlandMansion] {
        grid_sites(g, seed, kind, center, 64, |site| {
            if site.accepted(g, seed) {
                site.allay_homes(&mut homes);
                if let Some(p) = site.iron_prisoner() {
                    cages.push(p);
                }
            }
        });
    }
    (homes, cages)
}

/// Nearest accepted wreck or ocean ruin within fifty chunks. Both ruin
/// temperatures use one candidate grid, classified by the local climate.
/// Consult the saved planner without opening or populating any columns.
pub fn dolphin_site(g: Generator, seed: u64, center: [i32; 2]) -> Option<Site> {
    const RADIUS: i32 = 50 * 16;
    if !g.has_landmarks()
        || center
            .iter()
            .any(|n| n.unsigned_abs() > i32::MAX as u32 - 2048)
    {
        return None;
    }
    let mut options = Vec::new();
    for kind in [Shipwreck, WarmOceanRuins] {
        grid_sites(g, seed, kind, center, RADIUS, |site| {
            let [x, _, z] = site.origin;
            let d = x.abs_diff(center[0]).pow(2) + z.abs_diff(center[1]).pow(2);
            if d <= (RADIUS as u32).pow(2) {
                options.push((d, site));
            }
        });
    }
    options.sort_unstable_by_key(|&(distance, s)| (distance, s.origin, s.kind));
    options
        .into_iter()
        .map(|(_, s)| s)
        .find(|s| s.accepted(g, seed))
}

/// Resolve a treasure map against the same candidates and exclusions as
/// generation. Search just the requested grid. Visiting anchors in order
/// lets a nearby hit avoid distant terrain and climate sampling entirely.
/// This query never loads columns, generates terrain or advances an RNG.
pub fn explorer_site(g: Generator, seed: u64, center: [i32; 2], wanted: Kind) -> Option<Site> {
    let kind = match wanted {
        DesertVillage | SnowyVillage | SavannaVillage | TaigaVillage => Village,
        Village | Mineshaft | AncientCity | TrialChambers | AbandonedCamp | BuriedTreasure
        | DesertPyramid | JunglePyramid | OceanMonument | SwampHut | WarmOceanRuins
        | WoodlandMansion => wanted,
        _ => return None,
    };
    let (step, _, _) = grid(g, kind)?;
    // About 1,260 starts at most. Keep even the largest reservation's
    // neighborhood safely inside world coordinates at either edge.
    let reach = (20 * step).min(12_288);
    if !g.has_landmarks() || center.iter().any(|v| v.unsigned_abs() >= 16_000_000) {
        return None;
    }
    let [x, z] = center;
    let mut options = Vec::new();
    for j in (z - reach).div_euclid(step)..=(z + reach).div_euclid(step) {
        for i in (x - reach).div_euclid(step)..=(x + reach).div_euclid(step) {
            let (a, b, h) = anchor(g, seed, kind, i, j);
            let distance = a.abs_diff(x).pow(2) + b.abs_diff(z).pow(2);
            if distance <= (reach as u32).pow(2)
                && a.unsigned_abs().max(b.unsigned_abs()) < 16_000_000
            {
                options.push((distance, a, b, h));
            }
        }
    }
    options.sort_unstable();
    options.into_iter().find_map(|(_, a, b, h)| {
        viable(g, seed, kind, a, b, h).filter(|s| s.kind == wanted && s.accepted(g, seed))
    })
}

// The original underworld and gallery coordinates are part of existing
// gameplay routes. The other rows express spacing in chunks in the catalog.
fn grid(g: Generator, k: Kind) -> Option<(i32, i32, u64)> {
    match k {
        DesertWell if g.has_watersheds() => Some((16, 0, 4103)),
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
        DesertWell if g.has_watersheds() => (((h >> 32) & 15) as i32, ((h >> 36) & 15) as i32),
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
    // Fresh wells roll once per chunk. Wilderness disables landmarks,
    // so this feature still goes through the structure planner.
    if k == DesertWell && g.has_watersheds() && !h.is_multiple_of(1000) {
        return None;
    }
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
            DesertWell => h == H::Desert,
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
            // Only the starting room's biome can veto this underground
            // anchor in a watershed, including under deep ocean shelves.
            return if !deep && (g.has_watersheds() || y > 45) {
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
        Shipwreck if y >= SEA_LEVEL && key.is_some_and(Habitat::is_beach) => {
            // A beach extends offshore. Strand a hull across the actual
            // waterline, with a dry anchor and a gentle slope to the surf.
            let r = k.profile_for(g).radius;
            let mut coast = false;
            for dx in [-r, 0, r] {
                for dz in [-r, 0, r] {
                    let edge = sample(dx, dz);
                    if (edge.height - y).abs() > 5 {
                        return None;
                    }
                    coast |= edge.height < SEA_LEVEL;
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
    if k == DesertWell && g.has_watersheds() {
        use crate::launch_terrain::Caverns;
        // Require two intact courses under the five-by-five basin. The
        // projecting apron only needs bearing within two blocks. Keep
        // another solid block beneath each possible lower deposit.
        let center = Caverns::footing(seed, a, y, b);
        if y <= SEA_LEVEL || center.contains(&false) {
            return None;
        }
        for dx in -r..=r {
            for dz in -r..=r {
                let [_, upper, lower, foot] =
                    Caverns::footing(seed, a + i64::from(dx), y, b + i64::from(dz));
                let core = dx.abs().max(dz.abs()) <= 2;
                let supported = if core { upper && lower } else { upper || lower };
                if !supported || (dx.abs() + dz.abs() <= 1 && !foot) {
                    return None;
                }
            }
        }
    } else if g.has_watersheds() {
        // The slope test cannot see a cave under a level plain. Survey the
        // first untouched layer under prepare()'s two foundation courses,
        // allowing small arches but rejecting mostly suspended platforms.
        // Place one point near the center of each fifth along both axes.
        let offsets = [-2, -1, 0, 1, 2].map(|i: i32| i.signum() * ((i.abs() * 2 * r + 2) / 5));
        let mut counts = [0u8; 2];
        for dx in offsets {
            for dz in offsets {
                let base = sample(dx, dz).height.min(y);
                let firm = crate::launch_terrain::Caverns::footing(
                    seed,
                    a + i64::from(dx),
                    base,
                    b + i64::from(dz),
                )[3];
                let count = &mut counts[usize::from(firm)];
                *count += 1;
                if *count == 13 {
                    return if firm { make(k, y) } else { None };
                }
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
        Stronghold => [-2472, -616],
        AncientCity => [-1752, -552],
        // Chamber 4 shows both kinds of reward pedestal in a single visit.
        TrialChambers => [792, -1368],
        MonsterRoom => [-42, 39],
        Mineshaft => [-182, -24],
        WoodlandMansion => [-8520, 30152],
        Village => [1672, 2808],
        DesertVillage => [-1336, 40],
        SavannaVillage => [-1336, 856],
        TaigaVillage => [888, 1432],
        SnowyVillage => [-3448, 3832],
        AbandonedVillage => [-4216, 10696],
        PillagerOutpost => [-1336, -2536],
        DesertPyramid => [-392, 760],
        JunglePyramid => [2856, -3240],
        Igloo => [2056, -792],
        SwampHut => [-2024, -408],
        TrailRuins => [-408, -1768],
        AbandonedCamp => [-1064, -232],
        RuinedPortal => [-312, 232],
        OceanMonument => [600, 216],
        Shipwreck => [280, 24],
        WarmOceanRuins => [376, -1208],
        ColdOceanRuins => [184, 184],
        BuriedTreasure => [1289, -1623],
        DesertWell => [1208, 1191],
        Fossil => [-232, 536],
        Geode => [-120, 184],
        Iceberg => [520, 360],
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
fn dolphin_site_matches_materialized_hulls_and_both_ruin_temperatures() {
    let seed = 3905553;
    use Generator::{Trials, Watersheds, WatershedsWilderness};
    for (g, kind, x, z) in [
        (Watersheds, Shipwreck, -4568, -4456),
        (Watersheds, Shipwreck, 2728, -3960),
        (Watersheds, WarmOceanRuins, -3832, -3816),
        (Watersheds, ColdOceanRuins, -3656, -632),
        (Trials, Shipwreck, -456, 856),
        (Trials, WarmOceanRuins, 1000, 1624),
        (Trials, ColdOceanRuins, -904, 1368),
    ] {
        let site = dolphin_site(g, seed, [x + 8, z + 8]).unwrap();
        assert_eq!((site.kind, site.origin[0], site.origin[2]), (kind, x, z));
        assert!(sites_in(g, seed, ChunkPos::at(x, z)).contains(&site));
        let mut w = crate::World::with_generator(seed, g);
        let frame = super::preview_at(seed, site);
        let (p, expected) = frame
            .blocks
            .iter()
            .find(|(_, block)| block.is_chest())
            .unwrap();
        assert_eq!(w.get(x + p[0], site.origin[1] + p[1], z + p[2]), *expected);
        assert!(dolphin_site(WatershedsWilderness, seed, [x, z]).is_none());
    }
    for x in [i32::MIN, i32::MAX] {
        assert!(dolphin_site(Watersheds, seed, [x, 0]).is_none());
        assert!(dolphin_site(Watersheds, seed, [0, x]).is_none());
    }
}

#[test]
fn a_low_ocean_shelf_allows_trials_but_a_deep_dark_start_does_not() {
    let seed = 3_905_553;
    let g = Generator::Watersheds;
    for (i, j, eligible) in [(-4, 4, true), (-6, 5, false)] {
        let (x, z, h) = anchor(g, seed, TrialChambers, i, j);
        let y = -40 + (h % 21) as i32;
        let habitat = g.habitat(seed, x, y, z);
        if eligible {
            assert_eq!(habitat, Habitat::DeepOcean);
            assert!(g.base_surface(seed, x.into(), z.into()).height <= 45);
        } else {
            assert_eq!(habitat, Habitat::DeepDark);
        }
        let start = viable(g, seed, TrialChambers, x, z, h);
        assert_eq!(start.map(|s| s.origin), eligible.then_some([x, y, z]));
        if eligible {
            let mut world = crate::World::with_generator(seed, g);
            assert_eq!(world.get(x, y + 2, z), crate::Block::BreezeTrialReady);
        }
    }
}

#[test]
fn iron_prisoners_follow_their_cages() {
    use crate::{Block::*, World};
    let g = Generator::Watersheds;
    let seed = 3905553;
    for (turn, (origin, marker)) in [
        ([-3224, 107, -2936], [-3235, 109, -2942]),
        ([2696, 65, 1656], [2701, 67, 1645]),
        ([-8104, 74, 4904], [-8094, 76, 4909]),
        ([-1944, 65, 4184], [-1950, 67, 4194]),
    ]
    .into_iter()
    .enumerate()
    {
        let center = [origin[0], origin[2]];
        let (homes, cages) = captive_groups(g, seed, center);
        assert!(homes.is_empty());
        assert_eq!(cages, [marker]);
        let site = sites_in(g, seed, ChunkPos::at(center[0], center[1]))
            .into_iter()
            .find(|s| s.kind == PillagerOutpost && s.origin == origin)
            .unwrap();
        assert_eq!(site.variant % 4, turn as u64);
        assert_eq!(site.iron_prisoner(), Some(marker));
        for model in 0..3 {
            let s = Site {
                variant: model << 4,
                ..site
            };
            assert_eq!(s.iron_prisoner().is_some(), model == 0);
            let old = Site {
                generator: Generator::Trials,
                ..s
            };
            assert_eq!(old.iron_prisoner(), None);
        }
        let [x, y, z] = marker;
        for initial in [[x - 1, y, z], [x + 2, y, z]] {
            let mut w = World::with_generator(seed, g);
            assert_eq!(w.block_state(initial), DarkOakFence);
            for a in x..=x + 1 {
                for b in z..=z + 1 {
                    for h in y..=y + 2 {
                        assert_eq!(w.block_state([a, h, b]), Air, "pocket {marker:?}");
                    }
                }
            }
        }
        for old in [Generator::WILDERNESS, Generator::Trials, Generator::Void] {
            assert!(captive_groups(old, seed, center).1.is_empty());
        }
    }
    for edge in [i32::MIN, i32::MAX] {
        assert!(captive_groups(g, seed, [edge, edge]).1.is_empty());
    }
}

#[test]
fn captive_markers_follow_rotations_and_produce_open_cells_in_either_load_order() {
    use crate::{Block::*, World};
    let g = Generator::Watersheds;
    let seed = 3905553;
    for (kind, origins) in [
        (
            PillagerOutpost,
            [
                [-1336, 66, -2536],
                [-5528, 70, 1560],
                [344, 97, 5208],
                [-5112, 66, -4376],
            ],
        ),
        (
            WoodlandMansion,
            [
                [-2952, 74, -29000],
                [23400, 66, -60040],
                [-15992, 65, -1224],
                [49016, 77, 8216],
            ],
        ),
    ] {
        for (turn, origin) in origins.into_iter().enumerate() {
            let [x, _, z] = origin;
            let site = sites_in(g, seed, ChunkPos::at(x, z))
                .into_iter()
                .find(|s| s.origin == origin && s.kind == kind)
                .unwrap();
            assert_eq!(site.variant % 4, turn as u64);
            let homes = allay_homes(g, seed, [x, z]);
            assert!(captive_groups(g, seed, [x, z]).1.is_empty());
            let post = kind == PillagerOutpost;
            let expected = if post {
                &[[-10, 2, -6]][..]
            } else {
                &[[14, 2, 13], [16, 2, 7], [13, 2, 3], [6, 2, 3]][..]
            };
            assert_eq!(homes.len(), expected.len());
            let coord = |[a, h, b]: [i32; 3]| {
                let (a, b) = [(a, b), (-b, a), (-a, -b), (b, -a)][turn];
                [x + a, origin[1] + h, z + b]
            };
            let mut forward = World::with_generator(seed, g);
            let mut reverse = World::with_generator(seed, g);
            for home in homes.iter().rev() {
                reverse.block_state(home.cell);
            }
            for (h, offset) in homes.iter().zip(expected) {
                assert_eq!(h.cell, coord(*offset));
                assert!(if post {
                    h.count == 2
                } else {
                    (1..=3).contains(&h.count)
                });
                let [a, y, b] = h.cell;
                for w in [&mut forward, &mut reverse] {
                    assert_eq!(w.block_state([a, y, b]), Air);
                    assert_eq!(w.block_state([a, y + 1, b]), Air);
                    if post {
                        assert_eq!(w.block_state([a, y + 2, b]), DarkOakFence);
                    } else {
                        assert_eq!(w.block_state([a, y - 1, b]), Cobblestone);
                    }
                }
            }
            if !post {
                for i in 2..=7 {
                    for j in 1..=3 {
                        assert_eq!(
                            forward.block_state(coord([i, j, 10])),
                            if (i, j) == (2, 1) { WhiteCarpet } else { Air },
                            "{origin:?} path {i}, {j}"
                        );
                    }
                }
            }
            for old in [
                Generator::Trials,
                Generator::WILDERNESS,
                Generator::Void,
                Generator::NaturalNether,
                Generator::FurnishedEnd,
            ] {
                assert!(allay_homes(old, seed, [x, z]).is_empty());
            }
        }
    }
    for edge in [i32::MIN, i32::MAX] {
        assert!(allay_homes(g, seed, [edge, edge]).is_empty());
    }
}

#[test]
fn ruin_markers_follow_accepted_warm_and_cold_templates_after_rotation() {
    use Generator::{Trials, Watersheds, WatershedsWilderness};
    let seed = 3_905_553;
    for (g, x, z, relative) in [
        (Watersheds, -3832, -3816, &[[-1, 1, 5]][..]),
        (Watersheds, -3656, -632, &[[5, 1, 0]]),
        (Trials, 1000, 1624, &[[-1, 1, 6]]),
        (Trials, -904, 1368, &[[-1, 6, 6], [1, 1, -7]]),
    ] {
        let site = dolphin_site(g, seed, [x, z]).unwrap();
        let markers: Vec<[i32; 3]> = relative
            .iter()
            .map(|delta| std::array::from_fn(|i| site.origin[i] + delta[i]))
            .collect();
        assert_eq!(ruin_residents(g, seed, [x, z]), markers);
        assert_eq!(ruin_residents(g, seed, [x - 32, z + 32]), markers);
        assert!(ruin_residents(WatershedsWilderness, seed, [x, z]).is_empty());
    }
    assert!(ruin_residents(Trials, seed, [i32::MAX, i32::MIN]).is_empty());
}

#[test]
fn monument_reservations() {
    use Generator::{Trials, WatershedsWilderness};
    let seed = super::view::SEED;
    let (x, z, h) = anchor(Trials, seed, OceanMonument, 14, -70);
    let site = viable(Trials, seed, OceanMonument, x, z, h).unwrap();
    assert!(!site.accepted(Trials, seed));
    assert!(monument_residents(Trials, seed, [x, z]).is_empty());
    assert!(!in_ocean_monument(Trials, seed, site.origin));
    assert!(monument_residents(WatershedsWilderness, seed, [712, -2360]).is_empty());
    assert!(monument_residents(Trials, seed, [i32::MIN, i32::MAX]).is_empty());
}

#[test]
fn monument_volume_tracks_the_accepted_layout_in_three_axes() {
    for site in [example(OceanMonument), legacy_example(OceanMonument)] {
        let [x, y, z] = site.origin;
        let has = |dx, dy, dz| {
            in_ocean_monument(site.generator, super::view::SEED, [x + dx, y + dy, z + dz])
        };
        for dx in [-14, 14] {
            for dz in [-14, 14] {
                assert!(has(dx, -6, dz) && has(dx, 11, dz));
                assert!(!has(dx, -7, dz) && !has(dx, 12, dz));
                assert!(!has(dx + dx.signum(), 0, dz));
                assert!(!has(dx, 0, dz + dz.signum()));
            }
        }
        assert!(!in_ocean_monument(
            Generator::WatershedsWilderness,
            super::view::SEED,
            site.origin
        ));
    }
    assert!(!in_ocean_monument(
        Generator::Trials,
        0,
        [i32::MIN, 0, i32::MAX]
    ));
}

#[cfg(test)]
#[test]
fn swamp_hut_workroom_rotates_with_the_floor() {
    for (turn, (dx, dz)) in [(0, 3), (-3, 0), (0, -3), (3, 0)].into_iter().enumerate() {
        let hut = Site::new(Generator::Watersheds, SwampHut, [-8, 62, 8], turn as u64);
        for y in [66, 68] {
            assert!(hut.in_swamp_hut_room([-8 + dx, y, 8 + dz]));
            assert!(!hut.in_swamp_hut_room([-8 - dx, y, 8 - dz]));
            assert!(hut.in_swamp_hut_room([-8 + dz, y, 8 - dx]));
        }
        for y in [65, 69] {
            assert!(!hut.in_swamp_hut_room([-8, y, 8]));
        }
        assert!(
            !Site {
                kind: RuinedPortal,
                ..hut
            }
            .in_swamp_hut_room([-8, 66, 8])
        );
    }
}

#[test]
fn explorer_maps_match_the_generated_site_and_do_not_fall_back_to_other_villages() {
    let g = Generator::Fields;
    for kind in [
        AbandonedCamp,
        AncientCity,
        Mineshaft,
        BuriedTreasure,
        TrialChambers,
        DesertPyramid,
        DesertVillage,
        JunglePyramid,
        OceanMonument,
        Village,
        SavannaVillage,
        SnowyVillage,
        SwampHut,
        TaigaVillage,
        WarmOceanRuins,
        WoodlandMansion,
    ] {
        let (seed, found) = (0..24)
            .find_map(|seed| explorer_site(g, seed, [-521, 870], kind).map(|s| (seed, s)))
            .unwrap_or_else(|| panic!("unreachable explorer destination {kind:?}"));
        assert_eq!(found.kind, kind);
        let [x, _, z] = found.origin;
        assert!(
            sites_in(g, seed, ChunkPos::at(x, z)).contains(&found),
            "{found:?}"
        );
        assert_eq!(explorer_site(g, seed, [x, z], kind), Some(found));
        for bad in [
            Generator::FieldsWilderness,
            Generator::Launch,
            Generator::Nether,
            Generator::End,
        ] {
            assert_eq!(explorer_site(bad, seed, [x, z], kind), None);
        }
    }
    for center in [[i32::MAX, 0], [0, i32::MIN]] {
        assert!(explorer_site(g, 0, center, Mineshaft).is_none());
    }
    assert!(explorer_site(g, 0, [0, 0], BastionRemnant).is_none());
}
