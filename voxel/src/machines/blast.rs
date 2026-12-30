use super::{Cell, Fuse, Machines, offset, read};
use crate::{Block, World};
use std::collections::{BTreeMap, BTreeSet};
mod exposure;
#[cfg(test)]
mod impacts;

/// Terrain present at the moment of the burst. A wall demolished in this tick
/// still shelters the entities on its far side from this particular burst.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Blast {
    pub at: Cell,
    /// Player who lit this charge or caused the burst. Host simulation only.
    pub player: Option<u64>,
    /// Entity bursts need not be centered in their event cell.
    pub center: [f32; 3],
    pub power: f32,
    /// Keep exposure and follow-up edits within streamed terrain when
    /// the original burst was restricted to loaded columns.
    pub loaded_only: bool,
    pub broken: BTreeMap<Cell, Block>,
    /// Original structure cells only. Their inventories may still be lazy.
    pub site_chests: BTreeMap<Cell, crate::ChestSource>,
    pub site_pots: BTreeSet<Cell>,
    pub site_banners: BTreeMap<Cell, crate::BannerDesign>,
    /// Unvisited colonies have no resident record until first activation.
    pub wild_nests: BTreeSet<Cell>,
    /// Natural warnings must finish even when the burst cancels the timer.
    pub interrupted_shrieks: Vec<(Cell, u8)>,
}

/// Use the placed material's resistance. Retained water shields a
/// waterlogged shape, even when its dry form is easy to break.
fn resistance(block: Block) -> f32 {
    if matches!(block.launch_id(), 4389 | 4390) {
        return 3_600_000.0 + 0.75;
    }
    if let Some(properties) = block.copper()
        && !block.is_waterlogged()
    {
        return f32::from(properties.resistance);
    }
    if let Some(properties) = block.garden()
        && !block.is_waterlogged()
    {
        return f32::from(properties.hardness) / 100.;
    }
    if block.launch_id() == 157 {
        return if block.nylium() { 0.4 } else { 1. };
    }
    if block.launch_id() == 158 {
        return 0.;
    }
    if block.launch_id() == 4317 {
        return 1200.;
    }
    if matches!(block.launch_id(), 4318 | 4319) {
        return 50.;
    }
    if block.is_hall_fixture() || Block::is_logic_item(block.launch_id()) {
        return 3_600_000.0;
    }
    if !block.is_waterlogged()
        && let Some((_, resistance)) = block.quarry_strength()
    {
        return resistance;
    }
    if matches!(block.launch_id(), 242..=246) && !block.is_waterlogged() {
        return 3.;
    }
    match block.water_material().launch_id() {
        4288 => return 5.,
        4289 => return 0.6,
        4290 => return 2.5,
        4154..=4158 | 4171 | 4230 | 4231 => return 0.5,
        4159..=4162 | 4232 => return 0.6,
        4172 => return 2.8,
        4178 | 4335 | 4336 => return 0.25,
        4233 | 4281 | 4373 | 4374 | 4379 | 4391..=4393 => return 0.,
        4375 | 4376 | 4385 | 4386 | 4388 => return 0.5,
        4387 => return 1.5,
        4380 | 4381 => return 3.,
        4278 => return 0.2,
        4275 => return 5.,
        4276 => return 6.,
        4277 => return 0.3,
        _ => {}
    }
    if let Some(source) = block.wall_source()
        && !block.is_waterlogged()
    {
        return match source {
            Block::Sandstone => 0.8,
            Block::EndStoneBricks => 9.,
            _ => 6.,
        };
    }
    if let Some(stair) = block.stair()
        && !stair.wet
    {
        return match stair.source() {
            Block::Sandstone => 0.8,
            Block::EndStoneBricks => 9.,
            b if matches!(b.launch_id(), 5 | 35 | 205 | 251) => resistance(b),
            _ => 6.,
        };
    }
    if let Some(slab) = block.slab()
        && !block.is_waterlogged()
    {
        return match slab.source {
            _ if slab.lower == Block::PetrifiedOakSlab => 6.,
            Block::EndStoneBricks => 9.,
            b if matches!(b.launch_id(), 5 | 35 | 205 | 251) => resistance(b),
            _ => 6.,
        };
    }
    match block.water_material().launch_id() {
        1
        | 4
        | 41
        | 42
        | 45
        | 48
        | 57
        | 67
        | 84
        | 98
        | 101
        | 108
        | 109
        | 112
        | 113
        | 114
        | 128
        | 129
        | 131
        | 134..=136
        | 144
        | 214
        | 216
        | 4096
        | 4101
        | 4102
        | 4111..=4113
        | 4122..=4125
        | 4135..=4138
        | 4148
        | 4149
        | 4152
        | 4217
        | 4222
        | 4248 => 6.0,
        4097 | 4246 | 4247 => 2.0,
        4098 => 2.5,
        4284 => 0.,
        4285 => 0.2,
        4286 => 3.,
        4099 | 4287 => 0.5,
        4100 | 4103 => 1200.0,
        4104..=4110 | 4249 | 4252 | 4354..=4366 => 3.0,
        4251 | 4320..=4326 => 1.0,
        4307 => 10.0,
        4305 | 4306 | 4308 => 0.0,
        215 | 217 | 247 | 248 | 4218 => 0.0,
        2 | 13 | 19 | 60 | 82 | 110 => 0.6,
        29 | 33 | 34 => 1.5,
        4254 => 3.,
        3 | 12 | 69 | 70 | 72 | 77 | 79 | 88 | 92 | 117 | 156 | 206..=208 | 252 => 0.5,
        159 | 172 => 4.2,
        210 => 4.8,
        171 => 0.1,
        4329 | 4332 => 1.5,
        4330 | 4334 => 0.2,
        4331 | 4333 => 3.0,
        235 => 1.4,
        251 => 1.8,
        5 | 14 | 15 | 16 | 21 | 22 | 53 | 56 | 64 | 73 | 74 | 85 | 96 | 107 | 142 | 143 | 205 => {
            3.0
        }
        7 | 119 | 120 | 4382 => 3600000.0,
        8..=11 => 100.0,
        17 | 118 | 151..=153 | 204 => 2.0,
        18 | 26 | 80 | 99 | 100 | 106 | 4173 | 4303 => 0.2,
        20 | 89 | 102 | 123 | 126 | 127 | 160 | 253 | 4114 | 4224 | 4225 | 4227 | 4228 => 0.3,
        23 | 4377 | 4378 | 4383 | 61 | 62 | 149 | 4174 | 4175 | 4179..=4186 | 4294 | 4295 => 3.5,
        4296..=4298 | 4384 => 1200.,
        4299 => 6.,
        4300 => 2.5,
        24 | 25 | 35 | 130 | 132 => 0.8,
        27 | 28 | 66 | 154 | 155 | 211 => 0.7,
        30 => 4.0,
        236 => 0.3,
        222 | 237 => 0.6,
        223 | 238 | 249 | 4304 | 4328 => 0.0,
        47 | 4327 | 4234..=4239 => 1.5,
        49 | 116 | 4223 | 4226 => 1200.0,
        52 | 71 => 5.0,
        4337..=4353 => 2.,
        54 | 58 | 125 | 239 | 4250 | 4291..=4293 => 2.5,
        240 => 600.,
        241 => 6.,
        63 | 68 | 86 | 91 | 103 | 203 | 212 | 213 | 4256..=4272 => 1.0,
        65 | 81 | 87 | 4301 | 4302 => 0.4,
        78 | 4200..=4216 => 0.1,
        _ if block.infested_host().is_some() => 0.75,
        121 | 122 | 133 => 9.0,
        _ => 0.,
    }
}

#[test]
fn blast_strength_follows_piston_parts_cocoa_and_cut_slab_finishes() {
    let mut counts = [0; 4];
    for &b in Block::ALL {
        let (group, strength) = match b.launch_id() {
            29 | 33 => (0, 1.5),
            34 => (1, 1.5),
            4254 => (2, 3.0),
            _ if b.slab().is_some_and(|s| {
                matches!(
                    s.lower,
                    Block::QuartzSlab | Block::RedSandstoneSlab | Block::CutRedSandstoneSlab
                )
            }) =>
            {
                (3, if b.is_waterlogged() { 100. } else { 0.8 })
            }
            _ => continue,
        };
        assert_eq!(resistance(b), strength, "{b:?}");
        counts[group] += 1;
    }
    assert!(counts.iter().all(|&n| n >= 6));
    assert_eq!(counts[3], 15);
    for b in [
        Block::SmoothQuartzSlab,
        Block::SmoothRedSandstoneSlab,
        Block::CutSandstoneSlab,
    ] {
        assert_eq!(resistance(b), 6.);
    }
}

#[test]
fn resin_is_fragile_until_fired_into_brickwork() {
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4217..=4222))
    {
        let expected = if b == Block::ResinBlock {
            0.
        } else if b.is_waterlogged() {
            100.
        } else {
            6.
        };
        assert_eq!(resistance(b), expected, "{b:?}");
    }
}

#[test]
fn amethyst_resistance_includes_retained_water() {
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4234..=4239))
    {
        assert_eq!(
            resistance(b),
            if b.is_waterlogged() { 100. } else { 1.5 },
            "{b:?}"
        );
    }
}

#[test]
fn purpur_soulshale_and_petrified_oak_use_stone_resistance_when_dry() {
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4148..=4153))
    {
        assert_eq!(
            resistance(b),
            if b.is_waterlogged() { 100. } else { 6. },
            "{b:?}"
        );
    }
}

#[test]
fn wooden_slab_resistance_tracks_planks_and_water_across_all_species() {
    let mut count = 0;
    for &b in Block::ALL {
        if b.launch_id() != 138 {
            continue;
        }
        let source = b.slab().unwrap().source;
        assert_eq!(
            source.launch_id(),
            if b.variant() == 13 { 205 } else { 5 },
            "{b:?}"
        );
        assert_eq!(resistance(source), 3., "{b:?}");
        assert_eq!(
            resistance(b),
            if b.is_waterlogged() { 100. } else { 3. },
            "{b:?}"
        );
        count += 1;
    }
    assert_eq!(count, 14 * 5);
}

#[test]
fn stair_resistance_covers_water_wood_and_every_masonry_finish() {
    for &b in Block::ALL {
        let Some(step) = b.stair() else {
            continue;
        };
        let dry = match b.launch_id() {
            53 | 141 | 245 => 3.,
            146 => 1.8,
            148 => 0.8,
            140 if b.variant() == 3 => 0.8,
            140 if b.variant() == 5 => 9.,
            165 if matches!(b.variant(), 6 | 8) => 0.8,
            170 if b.variant() >= 7 => 0.75,
            4157 => 0.5,
            4161 => 0.6,
            _ => 6.,
        };
        assert_eq!(resistance(b), if step.wet { 100. } else { dry }, "{b:?}");
    }
}

#[test]
fn wall_resistance_tracks_material_or_the_contained_source() {
    for (i, dry) in [6., 6., 9., 6., 6., 6., 6., 0.8, 6.]
        .into_iter()
        .enumerate()
    {
        let b = Block::from_item(150, i as u64).unwrap();
        assert_eq!(resistance(b), dry);
        assert_eq!(
            resistance(b.with_waterlogged(true)),
            resistance(Block::Water)
        );
    }
}

#[test]
fn masonry_resists_blasts_according_to_its_finish() {
    for (id, expected) in [
        (128, 6.),
        (129, 6.),
        (130, 0.8),
        (131, 6.),
        (132, 0.8),
        (133, 9.),
        (134, 6.),
        (135, 6.),
        (142, 3.),
        (143, 3.),
        (144, 6.),
    ] {
        assert_eq!(resistance(Block::from_item(id, 0).unwrap()), expected);
    }
}

fn sample_terrain(world: &mut World, p: Cell, loaded_only: bool) -> Block {
    if loaded_only {
        world.loaded_block(p).unwrap_or(Block::Bedrock)
    } else {
        read(world, p)
    }
}

// Keep terrain and body rays in separate caches. The burst can destroy
// blocks between those phases, and later impacts need the original cover.
fn nearby(origin: Cell, cell: Cell) -> Option<usize> {
    let [x, y, z] =
        std::array::from_fn(|i| cell[i].wrapping_sub(origin[i]).wrapping_add(8) as usize);
    ((x | y | z) < 16).then(|| (y * 16 + z) * 16 + x)
}

impl Blast {
    fn original(&self, world: &mut World, p: Cell) -> Block {
        self.broken
            .get(&p)
            .copied()
            .unwrap_or_else(|| sample_terrain(world, p, self.loaded_only))
    }

    pub fn origin(&self) -> [f32; 3] {
        self.center
    }

    pub fn damage(&self, world: &mut World, feet: [f32; 3]) -> u8 {
        self.impact(world, feet).0
    }

    /// Damage and impulse share one exposure test against the original
    /// cover. A defender can block the damage and still be thrown back.
    pub fn impact(&self, world: &mut World, feet: [f32; 3]) -> (u8, f32) {
        self.impact_with(feet, |cell| self.original(world, cell).is_solid())
    }

    /// Can testing a finite body position load a column? Keep testing even
    /// destroyed bodies if the answer is uncertain. Recheck after unloading.
    pub fn body_rays_may_generate(&self, world: &World) -> bool {
        use crate::ChunkPos;
        if self.loaded_only {
            return false;
        }
        if !(self.power <= 4. && self.center.iter().all(|n| n.abs() <= 65_536.)) {
            return true;
        }
        // Any point reached by a ray stays within the eight-block radius
        // plus the 0.28 body offset horizontally. A whole extra block more
        // than covers rounding at this coordinate scale.
        let [x, _, z] = self.center.map(|v| v.floor() as i32);
        let lo = ChunkPos::at(x - 9, z - 9);
        let hi = ChunkPos::at(x + 9, z + 9);
        (lo.z..=hi.z).any(|z| (lo.x..=hi.x).any(|x| world.loaded(ChunkPos { x, z }).is_none()))
    }

    /// Resolve several bodies against one blast. Borrow the terrain for
    /// the whole batch so a cached answer cannot outlive an edit. Fill
    /// on first use to preserve generation order and cover behind walls.
    pub fn impact_sampler(&self, world: &mut World) -> impl FnMut([f32; 3]) -> (u8, f32) {
        let mut solid = [None; 16 * 16 * 16];
        move |feet| {
            self.impact_with(feet, |cell| {
                let mut read = || self.original(world, cell).is_solid();
                if let Some(i) = nearby(self.at, cell) {
                    *solid[i].get_or_insert_with(read)
                } else {
                    read()
                }
            })
        }
    }

    fn impact_with(&self, feet: [f32; 3], mut solid: impl FnMut(Cell) -> bool) -> (u8, f32) {
        let center = self.origin();
        let radius = self.power * 2.;
        let distance = (0..3)
            .map(|i| (feet[i] - center[i]).powi(2))
            .sum::<f32>()
            .sqrt();
        if distance >= radius {
            return (0, 0.);
        }
        let mut exposed = 0;
        for x in [-0.28, 0., 0.28] {
            for y in [0.1, 0.9, 1.7] {
                for z in [-0.28, 0., 0.28] {
                    let point = [feet[0] + x, feet[1] + y, feet[2] + z];
                    let steps = (0..3)
                        .map(|i| (point[i] - center[i]).abs())
                        .fold(0., f32::max)
                        .mul_add(4., 1.) as usize;
                    let visible = (1..steps).all(|s| {
                        let ratio = s as f32 / steps as f32;
                        let cell = std::array::from_fn(|i| {
                            (center[i] + (point[i] - center[i]) * ratio).floor() as i32
                        });
                        !solid(cell)
                    });
                    exposed += u16::from(visible);
                }
            }
        }
        if exposed == 0 {
            return (0, 0.);
        }
        let impact = (1. - distance / radius) * f32::from(exposed) / 27.;
        (
            ((impact * impact + impact) * 0.5 * 7. * radius + 1.) as u8,
            impact,
        )
    }
}

// The direction cube is identical for every explosion. Preserve the ray
// order because each step through the list consumes one random sample.
static STEPS: std::sync::LazyLock<Vec<glam::Vec3A>> = std::sync::LazyLock::new(|| {
    let mut steps = Vec::with_capacity(16 * 16 * 16 - 14 * 14 * 14);
    for x in 0..16 {
        for y in 0..16 {
            for z in 0..16 {
                if [x, y, z].iter().all(|n| (1..15).contains(n)) {
                    continue;
                }
                let direction =
                    glam::Vec3::new(x as f32, y as f32, z as f32) / 7.5 - glam::Vec3::ONE;
                steps.push(glam::Vec3A::from(direction.normalize() * 0.3));
            }
        }
    }
    steps
});

// A power-four ray starts with at most 5.2 energy and spends at least
// 0.225 per sample. Its last sample follows at most 23 additions. Within
// this coordinate range the center is exact and even rounding by 1/128
// per step leaves 23 * (0.301 + 1/128) < 7.5 on each axis.
//
// Each half includes the center plane. A grazing ray can stay on it until
// exhausted. Unknown terrain must still be visited in normal ray order.
fn empty_half(w: &World, [x, y, z]: Cell, power: u8, up: bool) -> bool {
    use crate::{ChunkPos, WIDTH};
    if power > 4 || [x, y, z].iter().any(|n| n.unsigned_abs() > 65_536) {
        return false;
    }
    let lo = ChunkPos::at(x - 7, z - 7);
    let hi = ChunkPos::at(x + 7, z + 7);
    let local = |n: i32, chunk: i32| {
        let begin = n - chunk * WIDTH as i32;
        (begin - 7).max(0) as usize..=(begin + 7).min(WIDTH as i32 - 1) as usize
    };
    for cz in lo.z..=hi.z {
        for cx in lo.x..=hi.x {
            let Some(column) = w.loaded(ChunkPos { x: cx, z: cz }) else {
                return false;
            };
            for dy in 0..=7 {
                let row = if up { y + dy } else { y - dy };
                if !w.contains_y(row) {
                    continue;
                }
                for lz in local(z, cz) {
                    for lx in local(x, cx) {
                        if !column.get_signed(lx, row, lz).is_air() {
                            return false;
                        }
                    }
                }
            }
        }
    }
    true
}

#[test]
fn skipping_air_requires_both_sides_of_seams_and_the_origin_plane() {
    use crate::{ChunkPos, Column};
    let mut w = World::new(3);
    for x in -1..=0 {
        for z in -1..=0 {
            w.install(ChunkPos { x, z }, Column::empty());
        }
    }
    let p = [-1, 120, 0];
    assert!(empty_half(&w, p, 4, true));
    assert!(empty_half(&w, p, 4, false));
    assert!(!empty_half(&w, p, 6, true));
    assert!(!empty_half(&w, [i32::MIN, 120, 0], 4, true));
    w.set(6, 127, -7, Block::Water);
    assert!(!empty_half(&w, p, 4, true));
    assert!(empty_half(&w, p, 4, false));
    w.set(6, 127, -7, Block::Air);
    w.set(-8, 113, 7, Block::Glass);
    assert!(empty_half(&w, p, 4, true));
    assert!(!empty_half(&w, p, 4, false));
    w.set(-8, 113, 7, Block::Air);
    w.set(0, 120, 0, Block::Tnt);
    assert!(!empty_half(&w, p, 4, true));
    assert!(!empty_half(&w, p, 4, false));
    w.set(0, 120, 0, Block::Air);
    w.unload(ChunkPos { x: 0, z: 0 });
    assert!(!empty_half(&w, p, 4, true));
    assert!(!empty_half(&w, p, 4, false));
    assert_eq!(w.loaded_count(), 3);
}

#[test]
fn empty_upper_half_preserves_chain_timing_and_actor_exposure() {
    let mut w = World::new(7);
    w.install(crate::ChunkPos { x: 0, z: 0 }, crate::Column::empty());
    let p = [8, 122, 8];
    let tnt = [8, 121, 8];
    w.set(8, 121, 8, Block::Tnt);
    assert!(empty_half(&w, p, 4, true));
    assert!(!empty_half(&w, p, 4, false));
    let mut m = Machines::default();
    let burst = m.detonate(&mut w, p, 4, 57);
    assert_eq!(burst.broken[&tnt], Block::Tnt);
    assert!(burst.damage(&mut w, [8.5, 124., 8.5]) > 0);
    let seed = 7 ^ 57 ^ 8_u64.rotate_left(17) ^ 8_u64.rotate_left(41);
    let final_rng = (0..1352).fold(seed, |rng, _| {
        rng.wrapping_mul(6364136223846793005).wrapping_add(1)
    });
    assert_eq!(m.fuses[&(57 + 10 + final_rng % 20)][0], Fuse::Unowned(tnt));
}

enum Terrain<'a> {
    Ordinary,
    ProtectTracks,
    Fireball(&'a mut BTreeSet<Cell>),
}

impl Machines {
    /// Sample the surface of the launch simulation's 16³ direction cube.
    /// All rays see the original terrain before any affected block is changed.
    pub fn detonate(&mut self, w: &mut World, p: Cell, power: u8, time: u64) -> Blast {
        self.detonate_from(w, p, power, time, None)
    }

    pub(super) fn detonate_from(
        &mut self,
        w: &mut World,
        p: Cell,
        power: u8,
        time: u64,
        player: Option<u64>,
    ) -> Blast {
        self.burst(
            w,
            (p, p.map(|n| n as f32 + 0.5)),
            f32::from(power),
            time,
            Terrain::Ordinary,
            player,
        )
    }

    /// Keep the block used for event routing and randomness, but cast
    /// terrain rays and measure exposure from the entity itself.
    pub fn detonate_at(&mut self, w: &mut World, point: [f32; 3], power: u8, time: u64) -> Blast {
        self.detonate_at_from(w, point, power, time, None)
    }

    pub fn detonate_at_from(
        &mut self,
        w: &mut World,
        point: [f32; 3],
        power: u8,
        time: u64,
        player: Option<u64>,
    ) -> Blast {
        let p = point.map(|n| n.floor() as i32);
        self.burst(
            w,
            (p, point),
            f32::from(power),
            time,
            Terrain::Ordinary,
            player,
        )
    }

    /// A large fireball can light air reached by its blast, including cells
    /// emptied by the blast itself. Keep the exact impact face for the rays.
    pub fn detonate_fireball(
        &mut self,
        w: &mut World,
        point: [f32; 3],
        time: u64,
    ) -> (Blast, BTreeSet<Cell>) {
        self.detonate_fireball_from(w, point, time, None)
    }

    pub fn detonate_fireball_from(
        &mut self,
        w: &mut World,
        point: [f32; 3],
        time: u64,
        player: Option<u64>,
    ) -> (Blast, BTreeSet<Cell>) {
        let mut reached = BTreeSet::new();
        let p = point.map(|n| n.floor() as i32);
        let blast = self.burst(
            w,
            (p, point),
            1.,
            time,
            Terrain::Fireball(&mut reached),
            player,
        );
        (blast, reached)
    }

    pub fn detonate_cart(
        &mut self,
        w: &mut World,
        burst: crate::vehicles::CartBurst,
        time: u64,
    ) -> Blast {
        self.burst(
            w,
            (burst.at, burst.at.map(|n| n as f32 + 0.5)),
            burst.power,
            time,
            if burst.primed {
                Terrain::ProtectTracks
            } else {
                Terrain::Ordinary
            },
            None,
        )
    }

    fn burst(
        &mut self,
        w: &mut World,
        (p, origin): (Cell, [f32; 3]),
        power: f32,
        time: u64,
        mut terrain: Terrain<'_>,
        player: Option<u64>,
    ) -> Blast {
        let protect_tracks = matches!(terrain, Terrain::ProtectTracks);
        let fireball = matches!(terrain, Terrain::Fireball(_));
        let mut broken = BTreeMap::new();
        let mut rng =
            w.seed() ^ time ^ (p[0] as u64).rotate_left(17) ^ (p[2] as u64).rotate_left(41);
        // A power-four ray travels about seven cells at most. Thousands of
        // rays revisit the same cells before this burst writes anything.
        // Fill lazily to avoid generating terrain behind a wall. Stronger
        // bursts and large-coordinate rounding can go beyond the cache.
        // The empty-half bound assumes a half-cell margin on every side.
        let empty = if !fireball && origin == p.map(|n| n as f32 + 0.5) {
            [false, true].map(|up| empty_half(w, p, power.ceil() as u8, up))
        } else {
            [false; 2]
        };
        let mut cache = [None; 16 * 16 * 16];
        let mut lookup = |cell| sample_terrain(w, cell, fireball);
        let mut sample = |cell: Cell| {
            if let Some(i) = nearby(p, cell) {
                *cache[i].get_or_insert_with(|| lookup(cell))
            } else {
                lookup(cell)
            }
        };
        let center = glam::Vec3A::from_array(origin);
        for &step in STEPS.iter() {
            let mut pos = center;
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
            // Chain fuse delays use the RNG state after every direction.
            if empty[usize::from(step.y > 0.)] {
                continue;
            }
            let mut energy = power * (0.7 + (rng >> 40) as f32 / 16777216. * 0.6);
            while energy > 0. {
                let cell = pos.floor().as_ivec3().to_array();
                let block = sample(cell);
                if block != Block::Air {
                    // Primed TNT carts ignore the resistance of rail and
                    // its supporting block, and leave both in place.
                    if protect_tracks
                        && (crate::vehicles::rail(block)
                            || crate::vehicles::rail(sample([cell[0], cell[1] + 1, cell[2]])))
                    {
                        energy -= 0.315;
                        pos += step;
                        continue;
                    }
                    energy -= (resistance(block) + 0.3) * 0.3;
                    if energy > 0. && !block.is_fluid() {
                        broken.insert(cell, block);
                    }
                }
                if energy > 0.
                    && let Terrain::Fireball(reached) = &mut terrain
                {
                    reached.insert(cell);
                }
                energy -= 0.225;
                pos += step;
            }
        }
        // A ray can graze only one half. Resolve matching pairs against
        // the same snapshot as the rays so the loot-bearing half is
        // counted once and both cells still provide cover for this hit.
        let partners: Vec<_> = broken
            .iter()
            .filter_map(|(&cell, &block)| {
                block
                    .door_partner(cell)
                    .or_else(|| block.bed_partner(cell))
                    .or_else(|| block.meadow_partner(cell))
            })
            .filter(|&(other, expected)| !broken.contains_key(&other) && sample(other) == expected)
            .collect();
        broken.extend(partners);
        let mut site_banners = BTreeMap::new();
        let mut site_pots = BTreeSet::new();
        let mut site_chests = BTreeMap::new();
        let mut wild_nests = BTreeSet::new();
        let mut interrupted_shrieks = Vec::new();
        for (&cell, &block) in &broken {
            if (block.is_chest() || block.is_barrel())
                && let Some(source) = w.chest_source(cell)
            {
                site_chests.insert(cell, source);
            }
            if block.is_banner()
                && let Some(design) = w.site_banner(cell)
            {
                site_banners.insert(cell, design);
            }
            if block.launch_id() == 4328 && w.edited_block(cell).is_none() {
                site_pots.insert(cell);
            }
            if block == Block::BeeNestSouth && w.edited_block(cell).is_none() {
                wild_nests.insert(cell);
            }
            if block.launch_id() == 4333
                && block.sculk_active()
                && let Some(rank @ 1..=4) = self.nodes.get(&cell).and_then(|n| n.warning)
            {
                interrupted_shrieks.push((cell, rank));
            }
            self.write(w, cell, Block::Air);
            self.edit(w, cell, [0., 0., 1.], [0, -1, 0]);
            if block.is_tnt() {
                let delay = 10
                    + (rng ^ u64::from(cell[0].abs_diff(p[0])) ^ u64::from(cell[2].abs_diff(p[2])))
                        % 20;
                self.fuses
                    .entry(time + delay)
                    .or_default()
                    .push_back(Fuse::new(cell, player));
            }
            self.neighbor_change(offset(cell, [0, 1, 0], 1));
        }
        Blast {
            at: p,
            player,
            center: origin,
            loaded_only: fireball,
            power,
            broken,
            site_chests,
            site_pots,
            site_banners,
            wild_nests,
            interrupted_shrieks,
        }
    }
}

#[test]
fn reef_growth_has_no_dry_resistance_and_cubes_match_stone() {
    for &block in Block::ALL.iter().filter(|b| b.coral().is_some()) {
        let expected = if block.is_waterlogged() {
            resistance(Block::Water)
        } else if block.launch_id() == 216 {
            6.
        } else {
            0.
        };
        assert_eq!(resistance(block), expected, "{block:?}");
    }
}

#[test]
fn coal_block_has_the_same_blast_resistance_as_solid_stone() {
    assert_eq!(resistance(Block::CoalBlock), 6.);
    assert_eq!(resistance(Block::CoalBlock), resistance(Block::Stone));
}

#[test]
fn mud_bricks_resist_blasts_as_masonry_or_as_contained_water() {
    for &block in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 242..=246))
    {
        assert_eq!(
            resistance(block),
            if block.is_waterlogged() { 100. } else { 3. },
            "{block:?}"
        );
    }
}

#[test]
fn copper_lanterns_keep_lantern_resistance_in_every_finish() {
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4179..=4186))
    {
        assert_eq!(
            resistance(b),
            if b.is_waterlogged() { 100. } else { 3.5 },
            "{b:?}"
        );
    }
}

#[test]
fn copper_profiles_use_their_actual_water_resistance() {
    let mut count = [0; 2];
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 221 | 224..=229))
    {
        let wet = b.is_waterlogged();
        count[usize::from(wet)] += 1;
        assert_eq!(
            resistance(b),
            if wet { resistance(Block::Water) } else { 6. },
            "{b:?}"
        );
        if wet {
            assert_eq!(resistance(b.with_waterlogged(false)), 6., "{b:?}");
        }
    }
    assert_eq!(count, [200 + 768, 192 + 256]);
}

#[test]
fn blast_rays_stop_at_sources_currents_and_waterlogged_copper() {
    let shoot = |x: i32, barrier: Block| {
        let mut w = World::new(73);
        let mut machines = Machines::default();
        let p = [x, 114, -1];
        let a = [x + 1, 114, -1];
        let b = [x + 2, 114, -1];
        w.set(x, 114, -1, Block::Air);
        w.set(a[0], 114, -1, barrier);
        w.set(b[0], 114, -1, Block::Glass);
        let burst = machines.detonate(&mut w, p, 8, 71);
        (
            burst.broken.contains_key(&a),
            burst.broken.contains_key(&b),
            w.get(b[0], 114, -1),
        )
    };
    for &b in Block::ALL.iter().filter(|b| b.is_fluid()) {
        assert_eq!(resistance(b), resistance(Block::Water), "{b:?}");
        assert_eq!(
            shoot(15, b),
            (false, false, Block::Glass),
            "shielding behind {b:?}"
        );
    }
    for x in [-17, -1, 15] {
        let dry = shoot(x, Block::CopperBlock);
        assert_eq!(dry, (true, true, Block::Air));
        let source = shoot(x, Block::Water);
        assert_eq!(source, (false, false, Block::Glass));
        for b in [
            Block::LightningRod,
            Block::WeatheredLightningRodWest,
            Block::WaxedOxidizedLightningRodDown,
            Block::UpperWeatheredCutCopperSlab,
            Block::WaxedCutCopperSlab,
            Block::ExposedCutCopperStairsWest,
            Block::UpperWaxedOxidizedCutCopperStairsEast,
            Block::WeatheredCopperBars,
            Block::WaxedCopperBars,
            Block::ExposedCopperGrate,
            Block::WaxedOxidizedCopperGrate,
            Block::CopperTrapdoor,
            Block::PoweredUpperOpenWaxedOxidizedCopperTrapdoorWest,
        ] {
            assert_eq!(shoot(x, b), dry, "{x} {b:?}");
            assert_eq!(shoot(x, b.with_waterlogged(true)), source, "{x} {b:?}");
        }
    }
}

#[test]
fn resource_blocks_retain_blast_resistance_across_poses() {
    for (id, expected) in [
        (4097, 2.),
        (4098, 2.5),
        (4099, 0.5),
        (4100, 1200.),
        (4101, 6.),
        (4102, 6.),
        (4103, 1200.),
        (4104, 3.),
        (4105, 3.),
        (4106, 3.),
        (4107, 3.),
        (4108, 3.),
        (4109, 3.),
        (4110, 3.),
    ] {
        for &b in Block::ALL.iter().filter(|b| b.launch_id() == id) {
            assert_eq!(resistance(b), expected, "{b:?}");
        }
    }
}

#[test]
fn prismarine_profiles_resist_blasts_but_sea_lanterns_shatter_like_glass() {
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4111..=4121))
    {
        let expected = if b == Block::SeaLantern {
            0.3
        } else if b.is_waterlogged() {
            100.
        } else {
            6.
        };
        assert_eq!(resistance(b), expected, "{b:?}");
    }
}

#[test]
fn volcanic_masonry_resists_blasts_in_all_finishes_and_poses() {
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4122..=4147))
    {
        assert_eq!(
            resistance(b),
            if b.is_waterlogged() { 100. } else { 6. },
            "{b:?}"
        );
    }
}

#[test]
fn frost_profiles_preserve_resistance_until_waterlogged() {
    for &b in Block::ALL {
        let expected = match b.launch_id() {
            4154..=4158 | 4171 | 4230 | 4231 => 0.5,
            4159..=4162 | 4232 => 0.6,
            4172 => 2.8,
            4385 | 4386 | 4388 => 0.5,
            4387 => 1.5,
            4178 => 0.25,
            _ => continue,
        };
        assert_eq!(
            resistance(b),
            if b.is_waterlogged() { 100. } else { expected },
            "{b:?}"
        );
    }
}

#[test]
fn straw_bed_halves_are_equally_fragile() {
    for &b in Block::ALL.iter().filter(|b| b.is_straw_bed()) {
        assert_eq!(resistance(b), 0.2, "{b:?}");
    }
}

#[test]
fn froglights_and_tinted_glass_shatter_while_dark_stones_resist_blasts() {
    use Block::*;
    for block in [CryingObsidian, ReinforcedDeepslate] {
        assert_eq!(resistance(block), resistance(Obsidian));
    }
    for block in [
        OchreFroglight,
        PearlescentFroglightX,
        VerdantFroglightZ,
        TintedGlass,
    ] {
        assert_eq!(resistance(block), resistance(Glass));
    }
}

#[test]
fn infested_masonry_preserves_host_geometry_but_has_low_blast_resistance_and_harp_notes() {
    use super::Instrument;
    let mut count = 0;
    for &block in Block::ALL {
        let Some(host) = block.infested_host() else {
            continue;
        };
        count += 1;
        assert_eq!(resistance(block), 0.75);
        assert_eq!(resistance(host), 6.);
        assert_eq!(Instrument::above(block), Instrument::Harp);
        assert_eq!(Instrument::above(host), Instrument::Drum);
        assert!(block.is_solid());
        assert_eq!(block.emission(), 0);
        for collision in [false, true] {
            assert!(crate::shape::resolve(block, [0; 3], collision, |_| Block::Air).full());
        }
    }
    assert_eq!(count, 9);
}

#[test]
fn large_fireball_rays_keep_the_impact_face_and_respect_loaded_columns() {
    use crate::{ChunkPos, Column};
    let mut m = Machines::default();
    let mut w = World::new(3);
    let near = ChunkPos::at(15, 7);
    let far = ChunkPos::at(16, 7);
    w.install(near, Column::empty());
    let face = [15., 116.5, 7.5];
    let contact = [15, 116, 7];
    w.set(15, 116, 7, Block::Stone);
    let (blast, reached) = m.detonate_fireball(&mut w, face, 1);
    assert_eq!(blast.origin(), face);
    assert_eq!(blast.power, 1.);
    assert!(blast.broken.is_empty() && reached.is_empty());

    let (blast, reached) = m.detonate_fireball(&mut w, [15.99, 117., 7.5], 2);
    assert!(blast.broken.is_empty());
    assert!(reached.contains(&[15, 117, 7]));
    assert!(reached.iter().all(|p| p[0] < 16));
    assert!(w.loaded(far).is_none());

    w.install(far, Column::empty());
    w.set(16, 117, 7, Block::Glass);
    let (blast, reached) = m.detonate_fireball(&mut w, [15.99, 117., 7.5], 2);
    assert!(reached.contains(&[16, 117, 7]));
    assert_eq!(blast.broken[&[16, 117, 7]], Block::Glass);
    assert_eq!(w.get(16, 117, 7), Block::Air);
    assert_eq!(w.get(15, 116, 7), Block::Stone);
    assert!(!reached.contains(&contact));
}

#[test]
fn fireball_body_samples_do_not_generate_adjacent_cover() {
    use crate::{ChunkPos, Column};

    // The entity is in the last loaded column, but part of its body crosses
    // the seam. Unavailable samples should count as covered.
    for player in [false, true] {
        let exposure = |neighbor: Option<Block>, fireball: bool| {
            let mut w = World::new(3);
            let edge = ChunkPos::at(16, 7);
            w.install(ChunkPos::at(15, 7), Column::empty());
            if let Some(b) = neighbor {
                w.install(edge, Column::empty());
                for y in 116..=118 {
                    for z in 7..=9 {
                        w.set(16, y, z, b);
                    }
                }
            }
            let center = [15.9, 116.5, 7.5];
            let mut machines = Machines::default();
            let burst = if fireball {
                machines.detonate_fireball(&mut w, center, 1).0
            } else {
                machines.detonate_at(&mut w, center, 1, 1)
            };
            let feet = [15.95, 116., 8.75];
            let impact = if player {
                burst.player_impact(&mut w, feet)
            } else {
                burst.impact(&mut w, feet)
            };
            assert_eq!(
                w.loaded(edge).is_some(),
                neighbor.is_some() || !fireball,
                "player={player}, neighbor={neighbor:?}, fireball={fireball}"
            );
            impact
        };
        let edge = exposure(None, true);
        let clear = exposure(Some(Block::Air), true);
        assert_eq!(edge, exposure(Some(Block::Bedrock), true));
        assert!(edge.1 > 0. && edge.1 < clear.1);
        assert_eq!(clear, exposure(Some(Block::Air), false));
        exposure(None, false);
    }
}
