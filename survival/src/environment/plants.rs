//! Sample inhabited sections with plants, glowing ore or open vessels. A random tick is
//! a chance for one voxel, independent of frame rate and player count.
use super::*;
use rustcraft_voxel::{ChunkPos, WIDTH};
use std::collections::VecDeque;

const UP: Cell = [0, 1, 0];
const DOWN: Cell = [0, -1, 0];

fn full_support(b: Block) -> bool {
    b.is_solid() && rustcraft_voxel::shape::at(b, [Block::Air; 4], true).full()
}

fn garden_soil(b: Block) -> bool {
    matches!(
        b,
        Block::Grass | Block::Dirt | Block::Farmland | Block::Mycelium
    )
}

pub(crate) fn plant_supported(w: &mut World, p: Cell, b: Block) -> bool {
    let soil = add(p, DOWN);
    match b {
        Block::SugarCane => {
            let ground = get(w, soil);
            ground == b
                || (matches!(
                    ground,
                    Block::Dirt | Block::Grass | Block::Sand | Block::Mycelium
                ) && SIDES
                    .iter()
                    .any(|&d| get(w, add(soil, d)).water_material().is_water()))
        }
        Block::Cactus => {
            matches!(get(w, soil), Block::Sand | Block::Cactus)
                && !get(w, add(p, UP)).is_fluid()
                && SIDES.iter().all(|&d| {
                    let side = get(w, add(p, d));
                    !side.is_solid() && !matches!(side, Block::Lava | Block::FlowingLava)
                })
        }
        Block::Sapling
        | Block::BirchSapling
        | Block::SpruceSapling
        | Block::Flower
        | Block::Rose
        | Block::TallGrass
        | Block::GrassTuft
        | Block::Fern => garden_soil(get(w, soil)),
        Block::DeadBush => get(w, soil) == Block::Sand || garden_soil(get(w, soil)),
        Block::LilyPad => matches!(get(w, soil), Block::Water | Block::Ice),
        Block::Vines => {
            let ceiling = get(w, add(p, UP));
            ceiling == Block::Vines
                || full_support(ceiling)
                || SIDES.iter().any(|&d| full_support(get(w, add(p, d))))
        }
        Block::BrownMushroom | Block::RedMushroom => {
            let floor = get(w, soil);
            let sky = if crate::travel::Dimension::of(w) == crate::travel::Dimension::Overworld {
                15
            } else {
                0
            };
            floor == Block::Mycelium || full_support(floor) && w.light_at(p, sky) < 13
        }
        b if matches!(b.launch_id(), 59 | 104 | 105) => get(w, soil) == Block::Farmland,
        Block::NetherWart => get(w, soil) == Block::SoulSand,
        _ => true,
    }
}

/// Test irrigation on demand when a crop receives a random tick. Water can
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
                let wet = env.growth.contains_key(&soil) || hydrated(w, env.weather, soil);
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
                if get(w, add(p, [dx, dy, dz])) == b {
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
                17 => return true,
                18 if distance < 5 && seen.insert(next) => queue.push_back((next, distance + 1)),
                _ => {}
            }
        }
    }
    false
}

fn roll(seed: u64, t: u64, [x, y, z]: Cell) -> u64 {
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
    let rank = usize::from(fortune.min(3));
    [
        bits.is_multiple_of([20, 16, 12, 10][rank]).then(|| Stack {
            meta: kind.into(),
            ..Stack::one(6)
        }),
        (bits >> 24)
            .is_multiple_of([50, 45, 40, 30][rank])
            .then(|| Stack {
                count: 1 + (bits >> 63) as u8,
                ..Stack::one(280)
            }),
        (kind == 0 && (bits >> 40).is_multiple_of([200, 180, 160, 120][rank]))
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
                let n = usize::from(index);
                let p = [
                    x + (n % WIDTH) as i32,
                    (n / (WIDTH * WIDTH)) as i32,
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
        for (pos, column) in w.loaded_columns() {
            if !nearby(pos) {
                continue;
            }
            let (x, z) = (pos.x * WIDTH as i32, pos.z * WIDTH as i32);
            for section in column.plant_sections() {
                // Three independent 12-bit offsets into a 16x16x16 section.
                let mut r = roll(w.seed(), t, [pos.x, section as i32, pos.z]);
                for _ in 0..3 {
                    let dx = (r & 15) as usize;
                    let dz = (r >> 4 & 15) as usize;
                    let y = section * WIDTH + (r >> 8 & 15) as usize;
                    r >>= 12;
                    let b = column.get(dx, y, dz);
                    if b.ticks_randomly() {
                        chosen.push([x + dx as i32, y as i32, z + dz as i32]);
                    }
                }
            }
        }
        // Hash table order, worker completion and joining a second player
        // must not change which plant wins a contested space.
        chosen.sort_unstable();
        // Sampling is with replacement. Keep independent plant chances
        // but never deposit two levels in one vessel in a single tick.
        chosen.dedup_by(|a, b| a == b && get(w, *a).cauldron_level().is_some());
        for p in chosen {
            self.advance_plant(w, t, hour, p, occupants);
        }
    }

    #[cfg(test)]
    fn plant_tick(&mut self, w: &mut World, t: u64, hour: u64, p: Cell) {
        self.advance_plant(w, t, hour, p, FarmOccupants::default());
    }

    fn advance_plant(
        &mut self,
        w: &mut World,
        t: u64,
        hour: u64,
        p: Cell,
        occupants: FarmOccupants<'_>,
    ) {
        let b = get(w, p);
        if let Some(level) = b.cauldron_level() {
            // Three draws per 4096 cells at 20 Hz. Accept one quarter
            // of sampled wet ticks, about 4.55 minutes of rain per level.
            if level < 3 && roll(w.seed(), t, p) >> 62 == 0 {
                self.catch_rain(w, t, p, level);
            }
            return;
        }
        if b == Block::GlowingOre {
            self.set(w, t, p, Block::RedstoneOre);
            return;
        }
        if b.natural_leaves() {
            if !supported_leaf(w, p) && self.set(w, t, p, Block::Air) {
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
        let bits = roll(w.seed(), t, p);
        if matches!(b, Block::BrownMushroom | Block::RedMushroom) {
            // Generated marshes can have sunlit mushrooms. Only a neighbor
            // update can uproot one. Random ticks just test for spreading.
            if bits.is_multiple_of(25) && plant_supported(w, p, b) && !crowded(w, p, b) {
                self.spread_mushroom(w, t, p, b, bits);
            }
            return;
        }
        if !plant_supported(w, p, b) {
            self.uproot(w, t, p, b);
            return;
        }
        if b == Block::NetherWart {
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
        } else if matches!(b.launch_id(), 6 | 59 | 104 | 105) {
            self.tick_seedling(w, t, hour, p, b, occupants);
        } else if b == Block::Vines && bits.is_multiple_of(4) {
            // Vines have one state per cell. Extend down a strand or onto a
            // neighboring backing, without overwriting another plant.
            let direction = ADJ[(mix(bits) % 6) as usize];
            let q = add(p, direction);
            if (0..HEIGHT as i32).contains(&q[1])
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
            && above[1] < HEIGHT as i32
            && get(w, above) == Block::Air
            && !(get(w, add(p, DOWN)) == b && get(w, add(p, [0, -2, 0])) == b)
        {
            let age = self.growth.entry(p).or_default();
            if *age < 15 {
                *age += 1;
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
        if cover.is_solid() {
            self.compact_plot(w, t, p, occupants);
        } else if hydrated(w, self.weather, p) {
            self.growth.insert(p, 7);
        } else if let Some(age) = self.growth.get_mut(&p) {
            *age = age.saturating_sub(1);
            if *age == 0 {
                self.growth.remove(&p);
            }
        } else if !matches!(cover.launch_id(), 59 | 104 | 105) {
            self.compact_plot(w, t, p, occupants);
        }
    }

    fn tick_seedling(
        &mut self,
        w: &mut World,
        t: u64,
        hour: u64,
        p: Cell,
        b: Block,
        occupants: FarmOccupants<'_>,
    ) {
        let bits = roll(w.seed(), t, p);
        let sky = if crate::travel::Dimension::of(w) == crate::travel::Dimension::Overworld {
            (self.weather.daylight(hour) * 15.).round() as u8
        } else {
            0
        };
        if b.launch_id() == 6 {
            if bits.is_multiple_of(7)
                && w.light_at(add(p, UP), sky) >= 9
                && self.growth.insert(p, 1).is_some()
            {
                self.grow_tree(w, t, p, b, occupants);
            }
        } else if bits.is_multiple_of(crop_chance(w, self, p)) && w.light_at(p, sky) >= 9 {
            if let Some(age) = b.wheat_age() {
                if age < 7 {
                    self.ripen(w, p, age + 1);
                }
            } else if let Some(stage) = self.crops.get_mut(&p)
                && *stage < 7
            {
                *stage += 1;
            } else {
                self.grow_fruit(w, t, p, b, mix(bits), occupants);
            }
        }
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
            if (1..HEIGHT as i32).contains(&q[1])
                && get(w, q) == Block::Air
                && plant_supported(w, q, b)
            {
                if step == 4 {
                    self.set(w, t, q, b);
                }
                from = q;
            }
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
        if SIDES.iter().any(|&d| get(w, add(p, d)) == fruit) {
            return;
        }
        let q = add(p, SIDES[(bits % 4) as usize]);
        if get(w, q) == Block::Air
            && garden_soil(get(w, add(q, DOWN)))
            && !occupants.blocks(q, fruit)
        {
            self.set(w, t, q, fruit);
        }
    }

    // An age change needs a new mesh and a replication patch. Leave the
    // water and gravity queues alone until the crop is actually removed.
    pub(super) fn ripen(&mut self, w: &mut World, p: Cell, age: u8) -> bool {
        if w.set(p[0], p[1], p[2], Block::wheat(age)) {
            self.mark(p);
            return true;
        }
        false
    }

    pub(crate) fn grow_tree(
        &mut self,
        w: &mut World,
        t: u64,
        p: Cell,
        sapling: Block,
        occupants: FarmOccupants<'_>,
    ) -> bool {
        if sapling.launch_id() != 6
            || !(1..HEIGHT as i32).contains(&p[1])
            || get(w, p) != sapling
            || !plant_supported(w, p, sapling)
        {
            return false;
        }
        let kind = u64::from(sapling.variant());
        let (trunk, clearance, radius) = match kind {
            1 => (6, 6, 2),
            2 => (5, 6, 1),
            _ => (4, 5, 1),
        };
        let height = trunk + (roll(w.seed(), t, p) % 2) as i32;
        if p[1] + height.max(clearance) >= HEIGHT as i32 {
            return false;
        }
        // Check room around the trunk as well as the crown. No ground
        // or tree edits until the whole plan, including seams, fits.
        for dy in 1..=clearance {
            for dx in -radius..=radius {
                for dz in -radius..=radius {
                    let old = get(w, add(p, [dx, dy, dz]));
                    if old.is_solid() && !old.natural_leaves() {
                        return false;
                    }
                }
            }
        }
        let wood = Block::from_item(17, kind).unwrap();
        let leaves = Block::from_item(18, kind).unwrap();
        let mut edits = vec![(add(p, DOWN), Block::Dirt)];
        for dy in 0..=height {
            let radius: i32 = match (kind, height - dy) {
                (_, 0) => 1,
                (1, 1 | 3) => 1,
                (1, 2 | 4) | (_, 1..=3) => 2,
                _ => 0,
            };
            for dx in -radius..=radius {
                for dz in -radius..=radius {
                    if radius > 0 && dx.abs() + dz.abs() == radius * 2 {
                        continue;
                    }
                    let q = add(p, [dx, dy, dz]);
                    let old = get(w, q);
                    if q != p && old != Block::Air && !old.natural_leaves() {
                        return false;
                    }
                    edits.push((
                        q,
                        if dx == 0 && dz == 0 && dy < height {
                            wood
                        } else {
                            leaves
                        },
                    ));
                }
            }
        }
        // A grown swamp oak supplies the first vines even in an existing world.
        // Hang from the lowest leaves, stopping at obstacles below the canopy.
        if kind == 0
            && crate::travel::Dimension::of(w) == crate::travel::Dimension::Overworld
            && w.surface(p[0], p[2]).biome == Biome::Swamp
        {
            for [dx, _, dz] in SIDES {
                for dy in (0..=height - 4).rev() {
                    let q = add(p, [dx * 2, dy, dz * 2]);
                    if get(w, q) != Block::Air {
                        break;
                    }
                    edits.push((q, Block::Vines));
                }
            }
        }
        if occupants.blocks_plan(&edits) {
            return false;
        }
        for (q, block) in edits {
            self.set(w, t, q, block);
        }
        true
    }
}

#[cfg(test)]
mod growth;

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
        let mut w = World::new(64);
        let soil = [15, 110, -1];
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
        let chance = |w: &mut World| crop_chance(w, &Environment::default(), p);
        w.set(15, 109, -1, Block::Farmland);
        w.set(15, 110, -1, Block::Wheat0);
        assert_eq!(chance(&mut w), 13);
        for x in 14..=16 {
            for z in -2..=0 {
                w.set(x, 109, z, Block::Farmland);
            }
        }
        assert_eq!(chance(&mut w), 7);
        w.set(18, 109, -1, Block::Water);
        assert_eq!(chance(&mut w), 3);
        w.set(14, 110, -1, Block::Wheat5);
        assert_eq!(chance(&mut w), 3);
        w.set(15, 110, 0, Block::Wheat0);
        assert_eq!(chance(&mut w), 6);
        w.set(15, 110, 0, Block::Air);
        w.set(16, 110, -2, Block::Wheat);
        assert_eq!(chance(&mut w), 6);
    }

    #[test]
    fn wheat_waits_at_light_eight_and_grows_at_nine_under_a_torch() {
        let mut w = World::with_generator(64, rustcraft_voxel::Generator::End);
        let p = [15, 110, 0];
        let mut env = Environment::default();
        w.set(15, 109, 0, Block::Farmland);
        assert!(env.plant(&mut w, 0, p, Block::Wheat));
        for (x, expected) in [(21, 8), (20, 9)] {
            w.set(x, 110, 0, Block::Torch);
            assert_eq!(w.light_at(p, 0), expected);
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
