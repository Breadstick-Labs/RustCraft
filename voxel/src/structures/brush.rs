//! Translate local plans once per operation, then clip boxes before rasterizing.
use super::{Block, ChestSource, ChunkPos, Column, HEIGHT, Kind, Site, WIDTH};

pub(super) struct Brush<'a> {
    site: Site,
    col: &'a mut Column,
    offset: [i32; 3],
    turn: u64,
    focus: [i32; 3],
    interior: [i32; 3],
}

impl Brush<'_> {
    pub(super) fn variant(&self) -> u64 {
        self.site.variant.rotate_right(2)
    }

    fn rotate(&self, [x, y, z]: [i32; 3]) -> [i32; 3] {
        match self.turn {
            0 => [x, y, z],
            1 => [-z, y, x],
            2 => [-x, y, -z],
            _ => [z, y, -x],
        }
    }

    fn local(&self, p: [i32; 3]) -> [i32; 3] {
        let profile = self.site.kind.profile();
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

    fn cell(&self, x: i32, y: i32, z: i32) -> Option<[usize; 3]> {
        let [x, y, z] = self.local([x, y, z]).map(|a| a as usize);
        (x < WIDTH && z < WIDTH && y < HEIGHT).then_some([x, y, z])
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
        if let Some([x, y, z]) = self.cell(x, y, z) {
            self.col
                .place_chest(x, y, z, ChestSource::Landmark(self.site.kind));
        }
    }
    pub(super) fn set(&mut self, x: i32, y: i32, z: i32, b: Block) {
        if let Some([x, y, z]) = self.cell(x, y, z) {
            self.col.set(x, y, z, self.orient(b));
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
                for y in span(1, HEIGHT) {
                    self.col.set(x as usize, y as usize, z as usize, block);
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
    match site.kind {
        MonsterRoom | Mineshaft | Stronghold => {
            if site.kind == Mineshaft {
                b.fill([-1, -1, -20], [1, -1, 20], Block::Planks);
            }
            crate::sites::draw_room(pos, b.col, site.origin, site.kind);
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
