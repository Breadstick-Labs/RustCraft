//! Sample inhabited sections with randomly ticking blocks. A random tick is
//! a chance for one voxel, independent of frame rate and player count.
use super::*;
use rustcraft_voxel::{ChunkPos, WIDTH};
use std::collections::VecDeque;
mod amethyst;
mod bamboo;
mod flowers;
mod fungi;
mod garden;
mod meadow;
mod moss;
mod spreading;
mod vines;
mod wild_growth;
pub(crate) use vines::attach_vine;

const UP: Cell = [0, 1, 0];
const DOWN: Cell = [0, -1, 0];

fn full_support(b: Block) -> bool {
    b.is_solid() && rustcraft_voxel::shape::at(b, [Block::Air; 4], true).full()
}

fn garden_soil(b: Block) -> bool {
    matches!(
        b,
        Block::Grass
            | Block::Dirt
            | Block::Farmland
            | Block::Mycelium
            | Block::Podzol
            | Block::RootedDirt
            | Block::CoarseDirt
            | Block::MossBlock
            | Block::PaleMossBlock
    )
}

// Untilled overworld substrates also include mud and muddy mangrove roots.
fn overworld_soil(b: Block) -> bool {
    (garden_soil(b) && b != Block::Farmland) || b == Block::Mud || b.root_axis().is_some()
}

pub(crate) fn plant_supported(w: &mut World, p: Cell, b: Block) -> bool {
    let soil = add(p, DOWN);
    match b {
        b if b.launch_id() == 203 => {
            let ground = get(w, soil);
            ground.bamboo_soil() || ground.launch_id() == 203
        }
        _ if matches!(b.launch_id(), 4301 | 4302) => wild_growth::supported(w, p, b),
        _ if b.is_garden() => garden::supported(w, p, b),
        _ if b.is_meadow()
            || matches!(b.launch_id(), 4369 | 4370)
            || b.meadow_half() == Some(true) =>
        {
            meadow::supported(w, p, b)
        }
        _ if b.sweet_berry_age().is_some() => {
            let ground = get(w, soil);
            garden_soil(ground) || ground == Block::Mud || ground.root_axis().is_some()
        }
        _ if b.cocoa_age().is_some() => {
            let anchor = get(w, add(p, b.support().unwrap()));
            matches!(anchor.launch_id(), 17 | 151..=153) && anchor.variant() == 3
        }
        Block::SugarCane => {
            let ground = get(w, soil);
            ground == b
                || (overworld_soil(ground)
                    || matches!(ground, Block::Sand | Block::RedSand)
                    || ground.brush_host() == Some(Block::Sand))
                    && SIDES.iter().any(|&d| {
                        let b = get(w, add(soil, d));
                        b.water_material().is_water() || b.frosted_age().is_some()
                    })
        }
        Block::Cactus => {
            matches!(get(w, soil), Block::Sand | Block::RedSand | Block::Cactus)
                && !get(w, add(p, UP)).is_fluid()
                && SIDES.iter().all(|&d| {
                    let side = get(w, add(p, d));
                    !side.is_solid() && !side.is_lava()
                })
        }
        b if b.nether_vine() != 0 => {
            let anchor = get(w, add(p, [0, -b.nether_vine(), 0]));
            anchor.nether_vine() == b.nether_vine()
                || (full_support(anchor) && rustcraft_voxel::lighting::opacity(anchor) == 15)
        }
        b if b.launch_id() == 158 => {
            let ground = get(w, soil);
            ground.nylium()
                || garden_soil(ground)
                || ground == Block::Mud
                || ground.root_axis().is_some()
        }
        b if b.hanging_propagule().is_some() => matches!(
            get(w, add(p, UP)),
            Block::MangroveLeaves | Block::PlacedMangroveLeaves
        ),
        b if b.launch_id() == 6 => {
            let ground = get(w, soil);
            garden_soil(ground)
                || b.propagule()
                    && (matches!(ground, Block::Clay | Block::Mud) || ground.root_axis().is_some())
        }
        b if matches!(b.launch_id(), 250 | 4305 | 4306) => {
            let ground = get(w, soil);
            garden_soil(ground)
                || ground == Block::Mud
                || ground.root_axis().is_some()
                || b == Block::WitherRose
                    && matches!(
                        ground,
                        Block::Netherrack | Block::SoulSand | Block::SoulSoil
                    )
        }
        Block::Flower | Block::Rose | Block::TallGrass | Block::GrassTuft | Block::Fern => {
            garden_soil(get(w, soil))
        }
        Block::DeadBush => {
            matches!(get(w, soil), Block::Sand | Block::RedSand) || garden_soil(get(w, soil))
        }
        Block::Frogspawn => get(w, soil).water_material().is_water_source(),
        Block::LilyPad => get(w, soil).is_water_source() || get(w, soil) == Block::Ice,
        Block::Vines => {
            let ceiling = get(w, add(p, UP));
            ceiling.launch_id() == 106
                || full_support(ceiling)
                || SIDES.iter().any(|&d| full_support(get(w, add(p, d))))
        }
        b if b.vine_faces() != 0 => vines::intact(w, p, b),
        Block::BrownMushroom | Block::RedMushroom => crate::placement::supports(w, soil, b, DOWN),
        b if matches!(
            b.launch_id(),
            59 | 104 | 105 | 180 | 4255 | 4273 | 4274 | 4367 | 4368 | 4371
        ) =>
        {
            get(w, soil) == Block::Farmland
        }
        Block::NetherWart => get(w, soil) == Block::SoulSand,
        _ => true,
    }
}

/// Field crops and mushroom spread use skylight before time and weather darken it.
pub(super) fn crop_light(w: &mut World, p: Cell) -> u8 {
    use crate::travel::Dimension;
    let sky = if Dimension::of(w) == Dimension::Overworld {
        15
    } else {
        0
    };
    w.light_at(p, sky)
}

/// Both open and closed gates protect the soil, as do moving pistons.
pub(super) fn maintains_farmland(cover: Block) -> bool {
    matches!(
        cover.launch_id(),
        36 | 59 | 104 | 105 | 107 | 180 | 4255 | 4273 | 4274 | 4367 | 4368 | 4370 | 4371
    )
}

/// Check irrigation when the soil receives a random tick. Water can
/// be level with the soil or one cell higher and need not have a clear path.
fn hydrated(w: &mut World, weather: Weather, [x, y, z]: Cell) -> bool {
    if weather.precipitation(w, [x as f32, y as f32, z as f32]) == Some(Precipitation::Rain) {
        return true;
    }
    for dz in -4..=4 {
        for dx in -4..=4 {
            if w.get(x + dx, y, z + dz).water_material().is_water()
                || w.get(x + dx, y + 1, z + dz).water_material().is_water()
            {
                return true;
            }
        }
    }
    false
}

/// Growth points in eighths to preserve quarter contributions even when
/// same-crop crowding halves the score. The result is a one-in-N chance.
fn crop_chance(w: &mut World, env: &Environment, p: Cell) -> u64 {
    let crop = get(w, p).launch_id();
    let mut score = 8;
    let (mut row, mut column, mut diagonal) = (false, false, false);
    for dz in -1..=1 {
        for dx in -1..=1 {
            let q = add(p, [dx, 0, dz]);
            let soil = add(q, DOWN);
            if get(w, soil) == Block::Farmland {
                // Each plot hydrates independently on its own soil tick.
                let wet = env.growth.contains_key(&soil);
                let points = if wet { 6 } else { 2 };
                score += if q == p { 4 * points } else { points };
            }
            if q != p && get(w, q).launch_id() == crop {
                if dz == 0 {
                    row = true;
                } else if dx == 0 {
                    column = true;
                } else {
                    diagonal = true;
                }
            }
        }
    }
    if diagonal || row && column {
        score /= 2;
    }
    200 / score + 1
}

/// Count only the same species, including the original plant.
fn crowded(w: &mut World, p: Cell, b: Block) -> bool {
    let mut found = 0;
    for dx in -4..=4 {
        for dz in -4..=4 {
            for dy in -1..=1 {
                let near = get(w, add(p, [dx, dy, dz]));
                if near == b || b.launch_id() == 106 && near.launch_id() == 106 {
                    found += 1;
                    if found >= 5 {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// Paths use touching faces, even across column borders. A placed leaf can
/// carry support but never needs support itself. Recheck wood at decay time.
fn supported_leaf(w: &mut World, start: Cell) -> bool {
    let mut seen = BTreeSet::from([start]);
    let mut queue = VecDeque::from([(start, 0)]);
    while let Some((p, distance)) = queue.pop_front() {
        for d in ADJ {
            let next = add(p, d);
            match get(w, next).launch_id() {
                17 | 151..=153 => return true,
                18 | 193 | 194 if distance < 5 && seen.insert(next) => {
                    queue.push_back((next, distance + 1))
                }
                _ => {}
            }
        }
    }
    false
}

pub(crate) fn roll(seed: u64, t: u64, [x, y, z]: Cell) -> u64 {
    // Pack the two signed coordinates without sign extension. Otherwise
    // columns mirrored across both axes can receive identical samples.
    let column = (u64::from(x as u32) << 32) | u64::from(z as u32);
    mix(seed
        ^ t.wrapping_mul(0x9e3779b97f4a7c15)
        ^ mix(column)
        ^ (y as u64).wrapping_mul(0x94d049bb133111eb))
}

pub(crate) fn leaf_drops(seed: u64, t: u64, p: Cell, leaf: Block) -> impl Iterator<Item = Stack> {
    harvest_leaves(seed, t, p, leaf, 0)
}

pub(crate) fn harvest_leaves(
    seed: u64,
    t: u64,
    p: Cell,
    leaf: Block,
    fortune: u8,
) -> impl Iterator<Item = Stack> {
    let bits = roll(seed, t, p);
    let kind = leaf.variant();
    let azalea = matches!(leaf.launch_id(), 193 | 194);
    let rank = usize::from(fortune.min(3));
    let sapling = if kind == 3 {
        [40, 36, 32, 24]
    } else {
        [20, 16, 12, 10]
    };
    [
        // Jungle is rarer, mangroves reproduce via hanging propagules,
        // and all three autumn shades yield the same poplar sapling.
        (kind != 6 && bits.is_multiple_of(sapling[rank])).then(|| Stack {
            meta: kind.min(9).into(),
            ..Stack::one(if azalea { leaf.launch_id() - 2 } else { 6 })
        }),
        (bits >> 24)
            .is_multiple_of([50, 45, 40, 30][rank])
            .then(|| Stack {
                count: 1 + (bits >> 63) as u8,
                ..Stack::one(280)
            }),
        (!azalea
            && matches!(kind, 0 | 5)
            && (bits >> 40).is_multiple_of([200, 180, 160, 120][rank]))
        .then(|| Stack::one(260)),
    ]
    .into_iter()
    .flatten()
}

impl Environment {
    /// Only edits could be player leaves in 1.2. Fold water levels and wheat
    /// stages into the terrain without generating any far-away chunks.
    pub(super) fn upgrade_states(&mut self, w: &mut World) {
        let mut upgraded = Vec::new();
        for pos in w.edited_positions() {
            let (Some(x), Some(z)) = (
                pos.x.checked_mul(WIDTH as i32),
                pos.z.checked_mul(WIDTH as i32),
            ) else {
                continue;
            };
            let mut edits = Vec::new();
            for (index, b) in w.column_edits(pos) {
                if !b.natural_leaves() && !matches!(b, Block::FlowingWater | Block::Wheat) {
                    continue;
                }
                let n = index as usize;
                let p = [
                    x + (n % WIDTH) as i32,
                    w.min_y() + (n / (WIDTH * WIDTH)) as i32,
                    z + (n / WIDTH % WIDTH) as i32,
                ];
                let new = if b == Block::FlowingWater {
                    Block::water(self.flow.remove(&p).unwrap_or(1).clamp(1, 8))
                } else if b == Block::Wheat {
                    Block::wheat(self.crops.remove(&p).unwrap_or(7).min(7))
                } else {
                    b.placed()
                };
                if new != b {
                    edits.push((index, new));
                    self.mark(p);
                }
            }
            if !edits.is_empty() {
                upgraded.push((pos, edits));
            }
        }
        for (pos, edits) in upgraded {
            w.apply_edits(pos, &edits);
        }
        self.migrate_1_2 = false;
    }

    #[cfg(test)]
    pub(super) fn tick_plants(&mut self, w: &mut World, t: u64, hour: u64, players: &[Point]) {
        self.tick_field(
            w,
            t,
            hour,
            players,
            FarmOccupants {
                players,
                ..Default::default()
            },
        );
    }

    pub(super) fn tick_field(
        &mut self,
        w: &mut World,
        t: u64,
        hour: u64,
        players: &[Point],
        occupants: FarmOccupants<'_>,
    ) {
        let nearby = |pos: ChunkPos| {
            let (x, z) = (pos.x as f32 * WIDTH as f32, pos.z as f32 * WIDTH as f32);
            players
                .iter()
                .any(|a| (x + 8. - a[0]).powi(2) + (z + 8. - a[2]).powi(2) < 128. * 128.)
        };
        // A headless host has no renderer to reload a saved farm on approach.
        // Bring edited columns back in small batches, never a whole view at once.
        if t % 5 == 1 {
            let mut pending = BTreeSet::new();
            'players: for a in players {
                let center = ChunkPos::at(a[0].floor() as i32, a[2].floor() as i32);
                for pos in w.edits_near(center, 8) {
                    if w.loaded(pos).is_none() && nearby(pos) {
                        pending.insert(pos);
                        if pending.len() == 2 {
                            break 'players;
                        }
                    }
                }
            }
            for pos in pending {
                w.column(pos);
            }
        }
        let mut chosen = Vec::new();
        let mut minerals = Vec::new();
        let mut springs = Vec::new();
        let mut hearts = Vec::new();
        for (pos, column) in w.loaded_columns() {
            if !nearby(pos) {
                continue;
            }
            let (x, z) = (pos.x * WIDTH as i32, pos.z * WIDTH as i32);
            springs.extend(column.potent_sulfur(pos));
            hearts.extend(column.creaking_hearts(pos));
            for section in column.plant_sections() {
                // Three independent 12-bit offsets into a 16x16x16 section.
                // Seed by the world section, independent of the storage origin.
                let base = column.min_y() + (section * WIDTH) as i32;
                let mut r = roll(w.seed(), t, [pos.x, base.div_euclid(WIDTH as i32), pos.z]);
                for draw in 0..3 {
                    let dx = (r & 15) as usize;
                    let dz = (r >> 4 & 15) as usize;
                    let y = base + (r >> 8 & 15) as i32;
                    r >>= 12;
                    let b = column.get_signed(dx, y, dz);
                    if b.ticks_randomly() {
                        let p = [x + dx as i32, y, z + dz as i32];
                        if b.can_oxidize() || b == Block::BuddingAmethyst {
                            minerals.push((p, draw));
                        } else {
                            chosen.push(p);
                        }
                    }
                }
            }
        }
        hearts.sort_unstable();
        self.heart_calls.clear();
        for p in hearts {
            self.tick_heart(w, t, hour, p);
        }
        springs.sort_unstable();
        for p in springs {
            self.tick_spring(w, t, p);
        }
        minerals.sort_unstable();
        for (p, draw) in minerals {
            if w.loaded_block(p) == Some(Block::BuddingAmethyst) {
                self.grow_amethyst(w, t, p, draw);
            } else {
                self.oxidize(w, t, p, draw);
            }
        }
        // Hash table order, worker completion and joining a second player
        // must not change which plant wins a contested space.
        chosen.sort_unstable();
        // Sampling is with replacement. Keep independent plant chances
        // but never deposit two levels in one vessel in a single tick.
        for draws in chosen.chunk_by(|a, b| a == b) {
            let p = draws[0];
            for repeat in 0..draws.len() {
                if repeat > 0 && get(w, p).launch_id() == 118 {
                    break;
                }
                self.advance_plant(w, t, hour, p, occupants, repeat as u64);
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn plant_tick(&mut self, w: &mut World, t: u64, hour: u64, p: Cell) {
        self.advance_plant(w, t, hour, p, FarmOccupants::default(), 0);
    }

    fn advance_plant(
        &mut self,
        w: &mut World,
        t: u64,
        hour: u64,
        p: Cell,
        occupants: FarmOccupants<'_>,
        repeat: u64,
    ) {
        let b = get(w, p);
        if b.is_eyeblossom() {
            self.tick_blossom(w, t, hour, p, b);
            return;
        }
        if b.icicle().is_some() {
            self.tick_icicle(w, t, p, b);
            return;
        }
        if b == Block::HangingSulfurSpike {
            let random = roll(w.seed(), t, p);
            if random % 5625 < 64 {
                self.grow_spike(w, t, p, random >> 63 == 1);
            }
        }
        if b.pointed_dripstone().is_some_and(|s| s.0) {
            self.tick_dripstone(w, t, p, b);
            return;
        }
        if let Some(level) = b.cauldron_level().or(b.powder_level()) {
            // Three draws per 4096 cells at 20 Hz. Accept one quarter
            // of sampled wet ticks, about 4.55 minutes of rain per level.
            if level < 3 && roll(w.seed(), t, p) >> 62 == 0 {
                self.catch_precipitation(w, t, p, b);
            }
            return;
        }
        if b.snow_layers().is_some() || b == Block::Ice {
            // Snow needs level 12 here. Ice needs 12 on any neighbor,
            // equivalent to 11 incoming here after one step.
            let minimum = if b == Block::Ice { 11 } else { 12 };
            if rustcraft_voxel::lighting::receives_block_light(w, p, minimum) {
                let melted = if b == Block::Ice && !w.generator().is_nether() {
                    Block::Water
                } else {
                    Block::Air
                };
                self.set(w, t, p, melted);
            }
            return;
        }
        if b.is_lit_redstone_ore() {
            self.set(w, t, p, b.mining_state());
            return;
        }
        if b.natural_leaves() {
            let empty = if b.is_waterlogged() {
                Block::Water
            } else {
                Block::Air
            };
            if !supported_leaf(w, p) && self.set(w, t, p, empty) {
                self.detached
                    .extend(leaf_drops(w.seed(), t, p, b).map(|s| (p, s)));
            }
            return;
        }
        if b == Block::Farmland {
            self.tick_soil(w, t, p, occupants);
            return;
        }
        let above = add(p, UP);
        // Preserve the first draw and the simulation clock. A repeated hit
        // gets a fresh growth roll even though its position and tick match.
        let first = roll(w.seed(), t, p);
        let bits = if repeat == 0 {
            first
        } else {
            mix(first.wrapping_add(repeat))
        };
        if matches!(b, Block::Grass | Block::Mycelium) {
            if w.generator().has_fields() {
                self.spread_soil(w, t, hour, p, b, bits);
            }
            return;
        }
        if matches!(b, Block::BrownMushroom | Block::RedMushroom) {
            // Light constrains each candidate, never the parent or manual placement.
            if bits.is_multiple_of(25) && plant_supported(w, p, b) && !crowded(w, p, b) {
                self.spread_mushroom(w, t, p, b, bits);
            }
            return;
        }
        if !plant_supported(w, p, b) {
            self.uproot(w, t, p, b);
            return;
        }
        if let Some(age @ 0..=24) = b.kelp_age() {
            if bits % 100 < 14 {
                self.grow_kelp(w, t, p, age);
            }
        } else if let Some(age @ 0..=4) = b.chorus_age() {
            self.grow_chorus(w, t, p, age, occupants);
        } else if b.launch_id() == 203 {
            self.tick_bamboo(w, t, hour, p, occupants);
        } else if b.nylium() {
            let roof = get(w, above);
            if roof.snow_layers().is_some()
                || (!roof.is_fluid() && rustcraft_voxel::lighting::opacity(roof) == 15)
            {
                self.set(w, t, p, Block::Netherrack);
            }
        } else if b.launch_id() == 199 {
            self.grow_cave_tip(w, t, p, b, bits);
        } else if b.nether_vine() != 0 {
            if bits.is_multiple_of(10) && matches!(b.vine_age(), Some(0..=24)) {
                self.extend_vine(w, t, p, 1);
            }
        } else if b == Block::NetherWart {
            if bits.is_multiple_of(10)
                && let Some(age) = self.crops.get_mut(&p)
                && *age < 7
            {
                // Four stages on the existing save scale. Old intermediate
                // values advance to the next stage and 7 still means ripe.
                *age = match *age {
                    0..=1 => 2,
                    2..=3 => 4,
                    _ => 7,
                };
            }
        } else if let Some(age @ 0..=1) = b.cocoa_age() {
            if bits.is_multiple_of(5) {
                let next = Block::cocoa(b.plant_turn().unwrap(), age + 1);
                if !occupants.blocks(p, next) {
                    self.set(w, t, p, next);
                }
            }
        } else if matches!(b.launch_id(), 4273 | 4274) {
            self.repair_stem(w, t, p, b);
        } else if matches!(
            b.launch_id(),
            6 | 59 | 104 | 105 | 180 | 4253 | 4255 | 4367 | 4368 | 4371
        ) {
            self.tick_seedling(w, t, hour, p, (b, bits), occupants);
        } else if b.vine_faces() != 0 && bits.is_multiple_of(4) {
            self.spread_vine(w, t, p, b, bits);
        } else if b == Block::Vines && bits.is_multiple_of(4) {
            // Preserve free-hanging strands in generated trees and old saves.
            let direction = ADJ[(mix(bits) % 6) as usize];
            let q = add(p, direction);
            if w.contains_y(q[1])
                && get(w, q) == Block::Air
                && plant_supported(w, q, b)
                && if direction == DOWN {
                    bits & 4 == 0
                } else {
                    !crowded(w, p, b)
                }
            {
                self.set(w, t, q, b);
            }
        } else if matches!(b, Block::SugarCane | Block::Cactus)
            && above[1] < w.max_y()
            && get(w, above) == Block::Air
        {
            let capped = get(w, add(p, DOWN)) == b && get(w, add(p, [0, -2, 0])) == b;
            if capped && b == Block::SugarCane {
                return;
            }
            let age = self.growth.entry(p).or_default();
            if *age < 15 {
                *age += 1;
            } else if b == Block::Cactus
                && bits % 100 < if capped { 25 } else { 10 }
                && SIDES.iter().all(|&d| get(w, add(above, d)) == Block::Air)
            {
                self.growth.remove(&p);
                self.set(w, t, above, Block::CactusFlower);
            } else if capped {
                self.growth.remove(&p);
            } else if b != Block::Cactus || !occupants.blocks(above, b) {
                self.growth.remove(&p);
                // A cactus that grows into a side obstruction breaks on its
                // subsequent support update. This is how a cactus farm harvests.
                self.set(w, t, above, b);
            }
        }
    }

    pub(super) fn compact_plot(
        &mut self,
        w: &mut World,
        t: u64,
        p: Cell,
        occupants: FarmOccupants<'_>,
    ) {
        // A standing player occupies the top sixteenth of a tilled plot.
        if !occupants.blocks(p, Block::Dirt) {
            self.set(w, t, p, Block::Dirt);
        }
    }

    fn tick_soil(&mut self, w: &mut World, t: u64, p: Cell, occupants: FarmOccupants<'_>) {
        // Positive moisture uses the existing per-cell growth journal.
        // Empty dry ground reverts one check after the last moisture drains.
        let cover = get(w, add(p, UP));
        if cover.is_solid() && !maintains_farmland(cover) {
            self.compact_plot(w, t, p, occupants);
        } else if hydrated(w, self.weather, p) {
            self.growth.insert(p, 7);
        } else if let Some(age) = self.growth.get_mut(&p) {
            *age = age.saturating_sub(1);
            if *age == 0 {
                self.growth.remove(&p);
            }
        } else if !maintains_farmland(cover) {
            self.compact_plot(w, t, p, occupants);
        }
    }

    fn tick_seedling(
        &mut self,
        w: &mut World,
        t: u64,
        hour: u64,
        p: Cell,
        (b, bits): (Block, u64),
        occupants: FarmOccupants<'_>,
    ) {
        let sky = if crate::travel::Dimension::of(w) == crate::travel::Dimension::Overworld {
            (self.weather.daylight(hour) * 15.).round() as u8
        } else {
            0
        };
        if let Some(age) = b.sweet_berry_age() {
            if age < 3 && bits.is_multiple_of(5) && w.light_at(add(p, UP), sky) >= 10 {
                self.set(w, t, p, Block::sweet_berry_bush(age + 1));
            }
        } else if let Some(age) = b.hanging_propagule() {
            if age < 4 {
                self.set(w, t, p, Block::sprout(age + 1, b.is_waterlogged()));
            }
        } else if b.launch_id() == 6 {
            if bits.is_multiple_of(7)
                && w.light_at(add(p, UP), sky) >= 9
                && self.growth.insert(p, 1).is_some()
            {
                self.grow_tree(w, t, p, b, occupants);
            }
        } else if bits.is_multiple_of(crop_chance(w, self, p)) && crop_light(w, p) >= 9 {
            if matches!(b.launch_id(), 4367 | 4368 | 4371) {
                if b.launch_id() == 4368 || !mix(bits).is_multiple_of(3) {
                    self.advance_short_crop(w, t, p, b);
                }
            } else if let Some(age) = self.growing_age(p, b) {
                self.ripen(w, t, p, age + 1);
            } else if matches!(b, Block::PumpkinStem | Block::MelonStem) {
                self.grow_fruit(w, t, p, b, mix(bits), occupants);
            }
        }
    }

    /// These crops advance one stage per success. A pitcher starts occupying
    /// the cell above at age three. Both halves must match before ripening.
    pub(super) fn advance_short_crop(&mut self, w: &mut World, t: u64, p: Cell, b: Block) -> bool {
        use Block::*;
        let next = match b {
            Beetroots | Beetroots1 | Beetroots2 => Block::beetroots(b.beetroot_age().unwrap() + 1),
            TorchflowerCrop => TorchflowerCrop1,
            TorchflowerCrop1 => Torchflower,
            PitcherCrop => PitcherCrop1,
            PitcherCrop1 => PitcherCrop2,
            PitcherCrop2 => return self.grow_double(w, t, p, PitcherCrop3),
            PitcherCrop3 | PitcherCrop3Upper => {
                let root = if b == PitcherCrop3 { p } else { add(p, DOWN) };
                let top = add(root, UP);
                // Replacing the lower half clears the old upper via set().
                return get(w, root) == PitcherCrop3
                    && get(w, top) == PitcherCrop3Upper
                    && get(w, add(root, DOWN)) == Farmland
                    && self.set(w, t, root, PitcherCrop4)
                    && self.set(w, t, top, PitcherCrop4Upper);
            }
            _ => return false,
        };
        self.set(w, t, p, next)
    }

    /// One successful pollen fleck, independent of bone meal's larger boost.
    pub(crate) fn pollinate(&mut self, w: &mut World, t: u64, p: Cell) -> bool {
        let b = get(w, p);
        if let Some(age @ 0..=2) = b.sweet_berry_age() {
            return self.set(w, t, p, Block::sweet_berry_bush(age + 1));
        }
        if matches!(b.launch_id(), 4367 | 4371) {
            return self.advance_short_crop(w, t, p, b);
        }
        if let Some(age) = self.growing_age(p, b) {
            return self.ripen(w, t, p, age + 1);
        }
        b.launch_id() == 199
            && !b.berries()
            && self.set(w, t, p, Block::cave_vine(b.cave_age(), true))
    }

    fn spread_mushroom(&mut self, w: &mut World, t: u64, p: Cell, b: Block, mut bits: u64) {
        let mut from = p;
        for step in 0..5 {
            bits = mix(bits.wrapping_add(1));
            let offset = [
                (bits % 3) as i32 - 1,
                (bits >> 16 & 1) as i32 - (bits >> 17 & 1) as i32,
                (bits / 3 % 3) as i32 - 1,
            ];
            let q = add(from, offset);
            if (w.min_y() + 1..w.max_y()).contains(&q[1])
                && get(w, q) == Block::Air
                && plant_supported(w, q, b)
                && {
                    let ground = get(w, add(q, DOWN));
                    ground.nylium()
                        || matches!(ground, Block::Podzol | Block::Mycelium)
                        || crop_light(w, q) < 13
                }
            {
                if step == 4 {
                    self.set(w, t, q, b);
                }
                from = q;
            }
        }
    }

    pub(super) fn repair_neighbor_stems(&mut self, w: &mut World, t: u64, p: Cell) {
        for side in SIDES {
            let q = add(p, side);
            let neighbor = get(w, q);
            self.repair_stem(w, t, q, neighbor);
        }
    }

    // An attached stem is always mature. The old save format already
    // treats a stem without a counter as age seven, including after harvest.
    pub(super) fn repair_stem(&mut self, w: &mut World, t: u64, p: Cell, current: Block) {
        let (stem, fruit) = match current.launch_id() {
            104 | 4274 => (Block::PumpkinStem, Block::Pumpkin),
            105 | 4273 => (Block::MelonStem, Block::Melon),
            _ => return,
        };
        if self.crop_age(p, current) < 7 {
            return;
        }
        const TURNS: [Cell; 4] = [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]];
        // Resolve competing fruit east, west, north, then south,
        // independently of placement order and the growth RNG.
        let next = [1, 3, 0, 2]
            .into_iter()
            .find(|&turn| get(w, add(p, TURNS[turn])) == fruit)
            .map_or(stem, |turn| stem.attached_stem(turn as u8));
        if next != current {
            self.set(w, t, p, next);
        }
    }

    fn grow_fruit(
        &mut self,
        w: &mut World,
        t: u64,
        p: Cell,
        stem: Block,
        bits: u64,
        occupants: FarmOccupants<'_>,
    ) {
        let fruit = if stem == Block::PumpkinStem {
            Block::Pumpkin
        } else {
            Block::Melon
        };
        self.repair_stem(w, t, p, stem);
        if get(w, p) != stem {
            return;
        }
        let q = add(p, SIDES[(bits % 4) as usize]);
        if get(w, q) == Block::Air
            && {
                let soil = get(w, add(q, DOWN));
                garden_soil(soil) || soil == Block::Mud || soil.root_axis().is_some()
            }
            && !occupants.blocks(q, fruit)
        {
            self.set(w, t, q, fruit);
        }
    }

    // An age change needs a new mesh and a replication patch. Leave the
    // water and gravity queues alone until the crop is actually removed.
    pub(super) fn ripen(&mut self, w: &mut World, t: u64, p: Cell, age: u8) -> bool {
        let current = get(w, p);
        let stage = match current.launch_id() {
            104 | 105 => current.stem_at(age),
            180 => Block::carrots(age),
            4255 => Block::potatoes(age),
            59 => Block::wheat(age),
            _ => return false,
        };
        // An old counter can reach seven without changing the terrain ID.
        // Retire it before checking neighboring fruit for attachment.
        if w.set(p[0], p[1], p[2], stage) || current == stage && self.crop_age(p, current) < age {
            if matches!(current, Block::MelonStem | Block::PumpkinStem) {
                self.crops.remove(&p);
            }
            self.mark(p);
            if matches!(stage, Block::MelonStem | Block::PumpkinStem) {
                self.repair_stem(w, t, p, stage);
            }
            return true;
        }
        false
    }
}

mod trees;

#[cfg(test)]
mod fields;
#[cfg(test)]
mod growth;
#[cfg(test)]
mod timing;

#[cfg(test)]
mod tests {
    use super::*;

    const NEAR: Point = [15.5, 112., 0.5];
    #[test]
    fn local_rain_and_irrigation_reach_soil_independently() {
        use rustcraft_voxel::Generator::*;
        for (generator, x, z, rains) in [
            (Uplands, 0, 0, true),
            (Uplands, -62, 0, false),
            (Uplands, 0, -62, false),
            (Uplands, -217, 31, false),
            (Nether, 0, 0, false),
            (End, 0, 0, false),
        ] {
            let mut w = World::with_generator(79, generator);
            let p = [x, 116, z];
            for y in 117..128 {
                w.set(x, y, z, Block::Air);
            }
            w.set(x, 116, z, Block::Farmland);
            for weather in [Weather::Clear, Weather::Rain, Weather::Thunder] {
                w.set(x, 118, z, Block::Air);
                assert_eq!(
                    hydrated(&mut w, weather, p),
                    rains && weather != Weather::Clear
                );
                w.set(x, 118, z, Block::Glass);
                assert!(!hydrated(&mut w, weather, p));
                w.set(x + 1, 116, z, Block::Water);
                assert!(hydrated(&mut w, weather, p));
                w.set(x + 1, 116, z, Block::Air);
            }
        }
    }

    #[test]
    fn irrigation_reaches_four_cells_on_both_axes_at_soil_height_or_one_above() {
        let soil = [15, 110, -1];
        // Keep the seam coordinates and select a climate with liquid rain.
        let mut w = (0..64)
            .map(World::new)
            .find(|w| Weather::Rain.local(w, soil[0], soil[2]) == Some(Precipitation::Rain))
            .expect("rainy biome");
        w.set(15, 110, -1, Block::Farmland);
        w.set(16, 110, 0, Block::Stone);
        for (x, y, z, wet) in [
            (19, 110, 3, true),
            (19, 111, 3, true),
            (20, 110, -1, false),
            (15, 109, 0, false),
            (15, 112, 0, false),
            (11, 110, -5, true),
        ] {
            w.set(x, y, z, Block::WaterFlow7);
            assert_eq!(
                hydrated(&mut w, Weather::Clear, soil),
                wet,
                "at {x} {y} {z}"
            );
            w.set(x, y, z, Block::Air);
        }
        assert!(hydrated(&mut w, Weather::Rain, soil));
        w.set(15, 114, -1, Block::Stone);
        assert!(!hydrated(&mut w, Weather::Rain, soil));
    }

    #[test]
    fn wheat_rewards_irrigation_and_rows_and_penalizes_crowding() {
        let mut w = World::with_generator(64, rustcraft_voxel::Generator::End);
        let p = [15, 110, -1];
        let mut env = Environment::default();
        w.set(15, 109, -1, Block::Farmland);
        w.set(15, 110, -1, Block::Wheat0);
        assert_eq!(crop_chance(&mut w, &env, p), 13);
        for x in 14..=16 {
            for z in -2..=0 {
                w.set(x, 109, z, Block::Farmland);
            }
        }
        assert_eq!(crop_chance(&mut w, &env, p), 7);
        w.set(18, 109, -1, Block::Water);
        assert_eq!(crop_chance(&mut w, &env, p), 7);
        env.plant_tick(&mut w, 1, 0, [15, 109, -1]);
        assert_eq!(crop_chance(&mut w, &env, p), 5);
        for x in 14..=16 {
            for z in -2..=0 {
                env.plant_tick(&mut w, 2, 0, [x, 109, z]);
            }
        }
        assert_eq!(crop_chance(&mut w, &env, p), 3);
        w.set(14, 110, -1, Block::Wheat5);
        assert_eq!(crop_chance(&mut w, &env, p), 3);
        w.set(15, 110, 0, Block::Wheat0);
        assert_eq!(crop_chance(&mut w, &env, p), 6);
        w.set(15, 110, 0, Block::Air);
        w.set(16, 110, -2, Block::Wheat);
        assert_eq!(crop_chance(&mut w, &env, p), 6);
    }

    #[test]
    fn wheat_waits_at_light_eight_and_grows_at_nine_under_a_torch() {
        let mut w = World::with_generator(64, rustcraft_voxel::Generator::End);
        let p = [15, 110, 0];
        let mut env = Environment::default();
        w.set(15, 109, 0, Block::Farmland);
        w.set(22, 110, 0, Block::Torch);
        assert_eq!(w.light_at(p, 0), 7);
        assert!(!env.plant(&mut w, 0, p, Block::Wheat));
        for (x, expected) in [(21, 8), (20, 9)] {
            w.set(x, 110, 0, Block::Torch);
            assert_eq!(w.light_at(p, 0), expected);
            if expected == 8 {
                assert!(env.plant(&mut w, 0, p, Block::Wheat));
            }
            for t in 1..=500 {
                env.plant_tick(&mut w, t, 18000, p);
            }
            assert_eq!(
                get(&mut w, p),
                if expected == 8 {
                    Block::Wheat0
                } else {
                    Block::Wheat
                }
            );
        }
    }

    #[test]
    fn wheat_ages_are_saved_mesh_changes_and_only_the_last_stage_yields_grain() {
        let mut w = World::new(64);
        let mut env = Environment::default();
        let p = [15, 110, -1];
        w.set(15, 109, -1, Block::Farmland);
        assert!(env.plant(&mut w, 0, p, Block::Wheat));
        for age in 0..=7 {
            assert_eq!(env.take_changes(), [p]);
            let mut bytes = Vec::new();
            w.snapshot().write_to(&mut bytes).unwrap();
            w = World::from_bytes(&bytes).unwrap();
            let crop = get(&mut w, p);
            assert_eq!(crop.wheat_age(), Some(age));
            assert!(plant_supported(&mut w, p, crop));
            assert!(!crop.is_solid());
            assert_eq!(crop.ticks_as_plant(), age < 7);
            env.harvest(w.seed(), 0, p, crop);
            let drops = std::mem::take(&mut env.detached);
            let seeds = drops
                .iter()
                .find(|(at, s)| *at == p && s.id == 295)
                .unwrap()
                .1;
            assert!((1..=if age == 7 { 4 } else { 1 }).contains(&seeds.count));
            assert_eq!(drops.contains(&(p, Stack::one(296))), age == 7);
            for t in 1..=200 {
                env.plant_tick(&mut w, t, 6000, p);
                if get(&mut w, p) != crop {
                    break;
                }
            }
        }
        assert_eq!(get(&mut w, p), Block::Wheat);
        assert!(env.take_changes().is_empty());
    }

    #[test]
    fn natural_saplings_need_light_and_both_growth_stages_persist() {
        let mut w = World::with_generator(64, rustcraft_voxel::Generator::End);
        let p = [15, 110, 0];
        let mut env = Environment::default();
        w.set(15, 109, 0, Block::Dirt);
        w.set(15, 110, 0, Block::SpruceSapling);
        for t in 1..=200 {
            env.plant_tick(&mut w, t, 0, p);
        }
        assert!(env.growth.is_empty());
        w.set(14, 111, 0, Block::Torch);
        let mut attempts = (201..=400).filter(|&t| roll(64, t, p).is_multiple_of(7));
        env.plant_tick(&mut w, attempts.next().unwrap(), 0, p);
        assert_eq!(env.growth.get(&p), Some(&1));
        assert_eq!(get(&mut w, p), Block::SpruceSapling);
        let mut env: Environment =
            serde_json::from_slice(&serde_json::to_vec(&env).unwrap()).unwrap();
        env.plant_tick(&mut w, attempts.next().unwrap(), 0, p);
        assert_eq!(get(&mut w, p), Block::SpruceLog);
        assert!(env.growth.is_empty());
    }

    #[test]
    fn leaf_loot_has_independent_rolls_and_apples_only_from_oak() {
        for (variant, b) in [Block::Leaves, Block::SpruceLeaves, Block::BirchLeaves]
            .into_iter()
            .enumerate()
        {
            let mut counts = [0; 3];
            let mut combined = 0;
            for t in 1..=100_000 {
                let mut n = 0;
                for stack in leaf_drops(64, t, [15, 115, -6], b) {
                    n += 1;
                    match stack.id {
                        6 => {
                            assert_eq!(stack.meta, variant as u64);
                            counts[0] += 1;
                        }
                        280 => {
                            assert!((1..=2).contains(&stack.count));
                            counts[1] += 1;
                        }
                        260 => counts[2] += 1,
                        _ => panic!("unexpected leaf drop {stack:?}"),
                    }
                }
                combined += usize::from(n > 1);
            }
            assert!((4500..5500).contains(&counts[0]));
            assert!((1700..2300).contains(&counts[1]));
            if variant == 0 {
                assert!((385..615).contains(&counts[2]));
            } else {
                assert_eq!(counts[2], 0);
            }
            assert!(combined > 40);
        }
    }

    #[test]
    fn cane_and_cactus_grow_only_at_the_tip_after_sixteen_ticks_and_stop_at_three() {
        for block in [Block::SugarCane, Block::Cactus] {
            let mut w = World::new(64);
            let mut env = Environment::default();
            w.set(15, 111, 0, Block::Sand);
            w.set(16, 111, 0, Block::WaterFlow5);
            w.set(15, 112, 0, block);
            w.set(15, 113, 0, Block::Stone);
            for t in 1..=50 {
                env.plant_tick(&mut w, t, 18000, [15, 112, 0]);
            }
            assert!(env.growth.is_empty());
            w.set(15, 113, 0, Block::Air);
            for y in [112, 113] {
                for t in 1..16 {
                    env.plant_tick(&mut w, t, 18000, [15, y, 0]);
                }
                assert_eq!(w.get(15, y + 1, 0), Block::Air);
                env = serde_json::from_slice(&serde_json::to_vec(&env).unwrap()).unwrap();
                env.plant_tick(&mut w, 16, 18000, [15, y, 0]);
                assert_eq!(w.get(15, y + 1, 0), block);
            }
            for t in 1..=50 {
                for y in 112..=114 {
                    env.plant_tick(&mut w, t, 18000, [15, y, 0]);
                }
            }
            assert_eq!(w.get(15, 115, 0), Block::Air);
            if block == Block::Cactus {
                assert_eq!(env.growth.remove(&[15, 114, 0]), Some(2));
            }
            assert!(env.growth.is_empty());
        }
    }

    #[test]
    fn duplicate_draws_in_one_section_add_only_one_measure() {
        let mut w = World::new(49);
        let mut env = Environment {
            weather: Weather::Rain,
            ..Default::default()
        };
        w.set(0, 116, -2, Block::Cauldron);
        // Two of the three offsets select (0,116,-2) on this tick.
        env.tick_plants(&mut w, 41_993_422, 6000, &[NEAR, NEAR]);
        assert_eq!(w.get(0, 116, -2), Block::CauldronOne);
    }

    #[test]
    fn loaded_sections_tick_without_a_wake_and_overlapping_players_do_not_speed_growth() {
        let run = |players: &[Point]| {
            let mut w = World::with_generator(24, rustcraft_voxel::Generator::End);
            let mut env = Environment::default();
            w.set(-1, 111, 0, Block::Sand);
            w.set(-1, 112, 0, Block::Cactus);
            w.set(15, 111, 0, Block::Dirt);
            w.set(16, 111, 0, Block::Water);
            w.set(15, 112, 0, Block::SugarCane);
            let mut first = [None; 2];
            for t in 1..=100_000 {
                env.tick(&mut w, t, players);
                for (i, x) in [-1, 15].into_iter().enumerate() {
                    if w.get(x, 113, 0) != Block::Air {
                        first[i].get_or_insert(t);
                    }
                }
            }
            (first, w.get(-1, 114, 0), w.get(15, 114, 0))
        };
        let single = run(&[NEAR]);
        assert!(single.0.into_iter().all(|v| v.is_some()));
        assert_eq!(single.1, Block::Cactus);
        assert_eq!(single.2, Block::SugarCane);
        assert_eq!(single, run(&[NEAR, NEAR]));
        assert_eq!(
            run(&[[400., 112., 0.]]),
            ([None, None], Block::Air, Block::Air)
        );
    }

    #[test]
    fn the_edges_of_millwater_have_no_orphaned_canopies() {
        for seed in [64, 9472, 0, u64::MAX] {
            let mut w = World::new(seed);
            for x in -2..=98 {
                for z in -36..=36 {
                    if (8..=92).contains(&x) && (-30..=30).contains(&z) {
                        continue;
                    }
                    for y in 62..HEIGHT as i32 {
                        let b = w.get(x, y, z);
                        assert!(
                            !b.natural_leaves() || supported_leaf(&mut w, [x, y, z]),
                            "seed {seed} has orphaned {b:?} at {x},{y},{z}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn leaf_support_uses_six_face_steps_across_a_seam_and_is_rechecked_before_decay() {
        let mut w = World::new(64);
        let mut env = Environment::default();
        w.set(12, 117, 0, Block::BirchLog);
        for x in 13..=19 {
            w.set(
                x,
                117,
                0,
                if x == 15 {
                    Block::PlacedSpruceLeaves
                } else {
                    Block::Leaves
                },
            );
        }
        assert!(supported_leaf(&mut w, [18, 117, 0]));
        assert!(!supported_leaf(&mut w, [19, 117, 0]));
        env.plant_tick(&mut w, 1, 0, [19, 117, 0]);
        assert_eq!(w.get(19, 117, 0), Block::Air);
        env.set(&mut w, 2, [12, 117, 0], Block::Air);
        // A different log added before the random tick supports the whole row.
        env.set(&mut w, 3, [18, 118, 0], Block::SpruceLog);
        env.plant_tick(&mut w, 4, 0, [13, 117, 0]);
        assert_eq!(w.get(13, 117, 0), Block::Leaves);
        env.set(&mut w, 5, [18, 118, 0], Block::Air);
        for t in 6..=30_000 {
            env.tick_plants(&mut w, t, 0, &[NEAR]);
        }
        for x in 13..=19 {
            assert_eq!(
                w.get(x, 117, 0),
                if x == 15 {
                    Block::PlacedSpruceLeaves
                } else {
                    Block::Air
                }
            );
        }
    }

    #[test]
    fn an_old_save_upgrades_water_and_placed_foliage_without_loading_far_columns() {
        let mut w = World::new(4);
        w.set(-17, 91, -34, Block::FlowingWater);
        w.set(-18, 91, -34, Block::BirchLeaves);
        w.set(-19, 91, -34, Block::Wheat);
        let mut buf = Vec::new();
        w.snapshot().write_to(&mut buf).unwrap();
        let mut w = World::from_bytes(&buf).unwrap();
        let mut value = serde_json::to_value(Environment::default()).unwrap();
        value.as_object_mut().unwrap().remove("migrate_1_2");
        value.as_object_mut().unwrap().remove("growth");
        value["flow"] = serde_json::json!([[[-17, 91, -34], 7]]);
        value["crops"] = serde_json::json!([[[-19, 91, -34], 4]]);
        let mut env: Environment = serde_json::from_value(value).unwrap();
        env.tick(&mut w, 1, &[]);
        assert_eq!(w.loaded_count(), 0);
        assert_eq!(w.get(-17, 91, -34), Block::WaterFlow7);
        assert_eq!(w.get(-18, 91, -34), Block::PlacedBirchLeaves);
        assert_eq!(w.get(-19, 91, -34), Block::Wheat4);
        assert!(env.crops.is_empty());
        assert!(env.flow.is_empty());
        w.set(-19, 91, -34, Block::Leaves);
        let mut env: Environment =
            serde_json::from_slice(&serde_json::to_vec(&env).unwrap()).unwrap();
        env.tick(&mut w, 2, &[]);
        assert_eq!(w.get(-19, 91, -34), Block::Leaves);
    }
}
