//! Translate local plans once per operation, then clip boxes before rasterizing.
use super::{Block, ChestSource, ChunkPos, Column, Kind, Site, WIDTH};

pub(super) struct Brush<'a> {
    site: Site,
    pub(super) submerged: bool,
    col: &'a mut Column,
    offset: [i32; 3],
    turn: u64,
    focus: [i32; 3],
    interior: [i32; 3],
}

// Pick from the complete piece before any clipping. Ranking by a coordinate
// hash avoids a new random stream per column. Ties break by source
// position, so neither rotation nor decode order can change the picks.
fn ruin_picks<const N: usize>(
    piece: crate::templates::Template,
    variant: u64,
    source: &str,
) -> [[i32; 3]; N] {
    let mut best = [(u64::MAX, [i32::MAX; 3]); N];
    piece.source(variant, |p @ [x, y, z], state, _| {
        if state == source {
            let score = crate::climate::hash(variant, x.into(), y.into(), z.into());
            if (score, p) < best[N - 1] {
                best[N - 1] = (score, p);
                best.sort_unstable();
            }
        }
    });
    best.map(|(_, point)| point)
}

impl Brush<'_> {
    pub(super) fn fields(&self) -> bool {
        self.site.generator.has_fields()
    }

    pub(super) fn trials(&self) -> bool {
        self.site.generator.has_trials()
    }

    pub(super) fn configured_cages(&self) -> bool {
        self.site.generator.has_configured_cages()
    }

    pub(super) fn variant(&self) -> u64 {
        self.site.variant.rotate_right(2)
    }

    pub(super) fn rotate(&self, [x, y, z]: [i32; 3]) -> [i32; 3] {
        Self::turn_point([x, y, z], self.turn)
    }

    pub(super) fn turn_point([x, y, z]: [i32; 3], turn: u64) -> [i32; 3] {
        match turn % 4 {
            0 => [x, y, z],
            1 => [-z, y, x],
            2 => [-x, y, -z],
            _ => [z, y, -x],
        }
    }

    fn local(&self, p: [i32; 3]) -> [i32; 3] {
        let profile = self.site.profile();
        debug_assert!(
            p[0].abs().max(p[2].abs()) <= profile.radius
                && (profile.bottom..=profile.top).contains(&p[1]),
            "{:?} {p:?}",
            self.site.kind
        );
        let t = self.rotate(p);
        std::array::from_fn(|i| self.offset[i] + t[i])
    }

    pub(super) fn focus(&mut self, x: i32, y: i32, z: i32) {
        self.focus = self.rotate([x, y, z]);
    }
    pub(super) fn interior(&mut self, x: i32, y: i32, z: i32) {
        self.interior = self.rotate([x, y, z]);
    }

    fn cell(&self, x: i32, y: i32, z: i32) -> Option<(usize, i32, usize)> {
        let [x, y, z] = self.local([x, y, z]);
        let (x, z) = (x as usize, z as usize);
        (x < WIDTH && z < WIDTH && self.col.contains_y(y)).then_some((x, y, z))
    }
    /// Place the lower center of a piece at a local offset. Orient its
    /// states once for the composed turn, independently of chunk clipping.
    pub(super) fn stamp(&mut self, name: &str, center: [i32; 3], turn: u64) {
        self.stamp_with(name, center, turn, |_, block, _| block);
    }

    /// A processor sees the original piece coordinates, independent of
    /// rotation and of which column requested this part of the structure.
    pub(super) fn stamp_with(
        &mut self,
        name: &str,
        center: [i32; 3],
        turn: u64,
        process: impl Fn([i32; 3], Block, &str) -> Block,
    ) {
        let piece =
            crate::templates::get(name).unwrap_or_else(|| panic!("missing template {name}"));
        let [w, h, d] = piece.size();
        let point = |[x, y, z]: [i32; 3]| {
            let v = Self::turn_point([x - w / 2, y, z - d / 2], turn);
            std::array::from_fn(|i| center[i] + v[i])
        };
        // Only decode the template for columns which touch its rotated box.
        let a = self.local(point([0; 3]));
        let b = self.local(point([w - 1, h - 1, d - 1]));
        if [0, 2]
            .into_iter()
            .any(|i| a[i].max(b[i]) < 0 || a[i].min(b[i]) >= WIDTH as i32)
        {
            return;
        }
        let overgrowth = name == "pillager_outpost/watchtower_overgrown";
        let brushable = match (self.trials(), self.site.kind) {
            (true, Kind::WarmOceanRuins) => Some((
                Block::Sand,
                Block::WarmRuinSand,
                ruin_picks::<5>(piece, self.variant(), "rustcraft:sand"),
            )),
            (true, Kind::ColdOceanRuins) => Some((
                Block::Gravel,
                Block::ColdRuinGravel,
                ruin_picks::<5>(piece, self.variant(), "rustcraft:gravel"),
            )),
            _ => None,
        };
        // The tower base and both halls have six ordinary and three rare
        // finds per piece. Road sections and the exposed tower top have
        // two ordinary finds each. Select from the source before clipping.
        let trail = (self.fields() && self.site.kind == Kind::TrailRuins).then(|| {
            let sparse = name.starts_with("trail_ruins/roads/") || name.contains("/tower_top_");
            let cells = ruin_picks::<9>(piece, self.variant(), "rustcraft:gravel");
            (cells, if sparse { 2 } else { 9 })
        });
        let materials = if self.site.generator.has_furnished_landmarks() {
            crate::templates::Materials::Extended
        } else {
            crate::templates::Materials::Historical
        };
        piece.visit_named_for(
            materials,
            self.variant(),
            (self.turn + turn) % 4,
            |p, block, state| {
                let mut block = process(p, block, state);
                let [x, y, z] = point(p);
                if let Some((host, replacement, cells)) = &brushable
                    && block == *host
                    && cells.contains(&p)
                {
                    block = *replacement;
                }
                if block == Block::Gravel
                    && let Some((positions, count)) = &trail
                    && let Some(index) = positions[..*count].iter().position(|q| q == &p)
                {
                    block = if index < 6 {
                        Block::TrailGravel
                    } else {
                        Block::RareTrailGravel
                    };
                }
                if block.configured_spawner() && !self.configured_cages() {
                    block = Block::Spawner;
                }
                // The weathered tower overlays the intact tower at 5% integrity.
                // Sample in site space so clipping cannot restart a random stream.
                if overgrowth
                    && (block == Block::Air
                        || !crate::climate::hash(self.variant(), x.into(), y.into(), z.into())
                            .is_multiple_of(20))
                {
                    return;
                }
                if self.site.kind == Kind::AbandonedVillage {
                    let roll = crate::climate::hash(self.variant(), x.into(), y.into(), z.into());
                    block = super::template_land::abandoned(name, state, block, roll);
                }
                if (self.submerged
                    || matches!(
                        self.site.kind,
                        Kind::WarmOceanRuins | Kind::ColdOceanRuins | Kind::EndCity
                    ))
                    && block == Block::Air
                {
                    // Keep the seabed flooded and preserve intersecting city walls.
                    return;
                }
                if let Some((x, y, z)) = self.cell(x, y, z) {
                    if (block.is_chest() || block.is_barrel())
                        && block.launch_id() != Block::EnderChest.launch_id()
                    {
                        self.col.place_chest_state(
                            x,
                            y,
                            z,
                            block,
                            ChestSource::Landmark(self.site.kind),
                        );
                    } else {
                        self.col.set_signed(x, y, z, block);
                        if matches!(
                            (self.site.generator, self.site.kind, block.launch_id()),
                            (
                                crate::Generator::CopperVeins
                                    | crate::Generator::Trials
                                    | crate::Generator::Watersheds
                                    | crate::Generator::Fields,
                                Kind::PillagerOutpost,
                                4257
                            ) | (
                                crate::Generator::FurnishedEnd | crate::Generator::RegionalEnd,
                                Kind::EndCity,
                                4259
                            )
                        ) {
                            self.col.mark_site_banner(x, y, z);
                        }
                    }
                }
            },
        );
    }

    pub(super) fn door(&mut self, x: i32, y: i32, z: i32, south: bool) {
        use Block::*;
        let facing = (self.turn as usize + if south { 2 } else { 0 }) % 4;
        let block = [WoodDoor, WoodDoorEast, WoodDoorSouth, WoodDoorWest][facing];
        self.set(x, y, z, block);
        self.set(x, y + 1, z, block.door_state(true, false));
    }

    pub(super) fn bed(&mut self, x: i32, y: i32, z: i32) {
        use Block::*;
        let (foot, head) = [
            (BedFootNorth, BedHeadNorth),
            (BedFootEast, BedHeadEast),
            (BedFootSouth, BedHeadSouth),
            (BedFootWest, BedHeadWest),
        ][self.turn as usize];
        self.set(x, y, z, foot);
        self.set(x, y, z - 1, head);
    }

    pub(super) fn chest(&mut self, x: i32, y: i32, z: i32) {
        if let Some((x, y, z)) = self.cell(x, y, z) {
            let origin = match self.site.kind {
                Kind::MonsterRoom => ChestSource::Dungeon,
                kind => ChestSource::Landmark(kind),
            };
            self.col.place_chest(x, y, z, origin);
        }
    }
    pub(super) fn trial_pot(&mut self, x: i32, z: i32) {
        // Face the front sherd toward the chamber, opposite the storage turn.
        let turn = if x < 0 { 3 } else { 1 };
        if self.site.generator.has_fields()
            && let Some((x, y, z)) = self.cell(x, 2, z)
        {
            self.col
                .place_trial_pot(x, y, z, ((self.turn + turn) % 4) as u8);
        }
    }

    pub(super) fn set(&mut self, x: i32, y: i32, z: i32, b: Block) {
        if let Some((x, y, z)) = self.cell(x, y, z) {
            self.col.set_signed(x, y, z, self.orient(b));
        }
    }

    // Local horizontal axes follow the brush through quarter turns.
    fn orient(&self, block: Block) -> Block {
        match (self.turn % 2, block) {
            (1, Block::CalcitePillarX) => Block::CalcitePillarZ,
            (1, Block::CalcitePillarZ) => Block::CalcitePillarX,
            _ => block,
        }
    }

    pub(super) fn fill(&mut self, a: [i32; 3], b: [i32; 3], block: Block) {
        let block = self.orient(block);
        let a = self.local(a);
        let b = self.local(b);
        let span = |i: usize, n: usize| a[i].min(b[i]).max(0)..=a[i].max(b[i]).min(n as i32 - 1);
        for z in span(2, WIDTH) {
            for x in span(0, WIDTH) {
                for y in
                    a[1].min(b[1]).max(self.col.min_y())..=a[1].max(b[1]).min(self.col.max_y() - 1)
                {
                    self.col.set_signed(x as usize, y, z as usize, block);
                }
            }
        }
    }

    pub(super) fn shell(&mut self, a: [i32; 3], b: [i32; 3], block: Block) {
        self.fill(a, b, block);
        if (0..3).all(|i| b[i] - a[i] > 1) {
            self.fill(a.map(|v| v + 1), b.map(|v| v - 1), Block::Air);
        }
    }
}

pub(super) fn draw(seed: u64, site: Site, pos: ChunkPos, col: &mut Column) -> ([i32; 3], [i32; 3]) {
    use Kind::*;
    let [x, y, z] = site.origin;
    let mut b = Brush {
        site,
        submerged: site.submerged_portal(seed),
        col,
        offset: [x - pos.x * 16, y, z - pos.z * 16],
        turn: if matches!(site.kind, EndGateway | Mineshaft) {
            0
        } else {
            site.variant % 4
        },
        focus: [0; 3],
        interior: [0; 3],
    };
    let built = match site.generator.landmark_layout() {
        crate::Generator::Natural => super::template_land::build(&mut b, site, seed),
        crate::Generator::NaturalNether | crate::Generator::NaturalEnd => {
            super::template_realms::build(&mut b, site.kind)
        }
        _ => false,
    };
    if built {
        return (b.interior, b.focus);
    }
    match site.kind {
        MonsterRoom if site.generator.has_watersheds() => {
            super::rooms::paint(&mut b, site.variant);
            return ([1, 1, 0], [0, 1, 0]);
        }
        MonsterRoom | Mineshaft | Stronghold => {
            use crate::climate::Habitat::{Badlands, ErodedBadlands, WoodedBadlands};
            let timber = if site.kind == Mineshaft
                && site.generator.has_watersheds()
                && matches!(
                    site.generator.habitat(seed, x, y, z),
                    Badlands | ErodedBadlands | WoodedBadlands
                ) {
                [Block::DarkOakPlanks, Block::DarkOakFence]
            } else {
                [Block::Planks, Block::Fence]
            };
            if site.kind == Mineshaft {
                b.fill([-1, -1, -20], [1, -1, 20], timber[0]);
            }
            let cage = if b.configured_cages() {
                match site.kind {
                    MonsterRoom => super::room_cage(b.variant()),
                    Mineshaft => Block::CaveSpiderSpawner,
                    _ => Block::SilverfishSpawner,
                }
            } else {
                Block::Spawner
            };
            crate::sites::draw_room(pos, b.col, site.origin, site.kind, cage, timber);
            return match site.kind {
                MonsterRoom => ([1, 1, 0], [0, 1, 0]),
                Mineshaft => ([0, 1, 0], [0, 0, 15]),
                _ => ([8, 2, 17], [0, 1, -1]),
            };
        }
        NetherFortress => {
            for z in 0..WIDTH {
                for x in 0..WIDTH {
                    crate::realms::fortress(
                        b.col,
                        x,
                        z,
                        i64::from(pos.x) * 16 + x as i64,
                        i64::from(pos.z) * 16 + z as i64,
                        seed,
                    );
                }
            }
            if b.configured_cages() {
                b.col.configure_fortress();
            }
            return ([0, 2, 0], [39, 1, 0]);
        }
        DesertPyramid | JunglePyramid | Igloo | SwampHut | PillagerOutpost | WoodlandMansion
        | AbandonedCamp | AncientCity | TrailRuins | TrialChambers => {
            super::land::build(&mut b, site.kind)
        }
        BastionRemnant | NetherFossil | RuinedPortal | NetherRuinedPortal | EndCity
        | EndGateway | Shipwreck | OceanMonument | WarmOceanRuins | ColdOceanRuins
        | BuriedTreasure => super::realms::build(&mut b, site.kind),
        _ => super::features::build(&mut b, site.kind),
    }
    (b.interior, b.focus)
}
