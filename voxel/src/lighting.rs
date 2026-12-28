//! Four-bit block and sky channels. A fifteen-cell halo makes a center column's
//! result independent of mesh order, including emitters around diagonal borders.
mod profiles;

use crate::{Block, Column, WIDTH};
use std::collections::VecDeque;

const PAD: usize = 16;
const SIDE: usize = WIDTH + 2 * PAD;
const PLANE: usize = SIDE * SIDE;
const STEPS: [isize; 6] = [
    -1,
    1,
    -(SIDE as isize),
    SIDE as isize,
    -(PLANE as isize),
    PLANE as isize,
];
pub const fn opacity(b: Block) -> u8 {
    match b.water_material().launch_id() {
        137
        | 138
        | 140
        | 141
        | 145..=148
        | 164
        | 169
        | 175
        | 224
        | 244
        | 4115..=4117
        | 4126..=4128
        | 4139..=4141
        | 4150
        | 4153
        | 4156
        | 4160
        | 4219
            if !b.is_double_slab() =>
        {
            0
        }
        // Both liquids and ordinary ice take one step of light. Lava's
        // emission is independent of the sky channel passing through it.
        8..=11 | 79 => 1,
        4380 | 4381 => 0,
        4385 | 4386 => 1,
        4387 | 4388 => 0,
        // Cage bars diffuse skylight in every occupied state.
        18 | 30 | 52 | 154 | 193 | 194 | 238 | 4318 | 4319 => 1,
        185 | 188..=192 | 195..=201 | 4178 | 4246 | 4247 | 4273 | 4274 | 4317 => 0,
        0
        | 6
        | 20
        | 26..=28
        | 31
        | 32
        | 37..=40
        | 44
        | 50
        | 51
        | 53
        | 54
        | 239..=241
        | 55
        | 59
        | 63..=72
        | 75..=78
        | 83
        | 85
        | 90
        | 4284
        | 4285
        | 92..=94
        | 96
        | 101
        | 102
        | 104..=109
        | 111
        | 113..=120
        | 124
        | 150
        | 158
        | 160
        | 165
        | 166
        | 170
        | 171
        | 173
        | 176..=179
        | 180
        | 181
        | 203
        | 206..=208
        | 210
        | 211
        | 212..=215
        | 217
        | 221
        | 226
        | 227
        | 228
        | 229
        | 223
        | 225
        | 245
        | 246
        | 247
        | 248
        | 249
        | 250
        | 253
        | 254
        | 4118..=4121
        | 4129..=4134
        | 4142..=4147
        | 4151
        | 4157
        | 4158
        | 4161
        | 4162
        | 4173..=4177
        | 4179..=4216
        | 4220
        | 4221
        | 4233
        | 4235
        | 4237..=4239
        | 4249
        | 4252..=4255
        | 4257..=4272
        | 4275
        | 4278
        | 4281
        | 4288
        | 4289
        | 4296..=4299
        | 4301
        | 4302
        | 4304
        | 4305
        | 4306
        | 4308
        | 4309..=4316
        | 4320..=4326
        | 4328
        | 4329
        | 4332
        | 4334
        | 4354..=4371
        | 4373
        | 4374
        | 4376
        | 4379
        | 4389..=4393 => 0,
        _ => 15,
    }
}

// Both arguments are high nibbles. Only direct, full-strength sunlight
// crosses clear air or glass without losing a level. After the first
// filter even a clear cell costs one, as in the lateral sky flood.
fn sky_below(above: u8, opacity: u8) -> u8 {
    above.saturating_sub(opacity.max(u8::from(above < 0xf0) << 4))
}

// During the scan profiles stop direct sky like solid blocks. A temporary
// emission puts them on the existing work queue without another per-cell
// test. Resolve these entries before either channel can spread.
const PROFILE: u8 = 0xf2;
// Compute the table once per process. Constant evaluation of shape rules
// for every saved pose would repeat at compile time for each build target.
static OPTICS: std::sync::LazyLock<[u8; Block::ALL.len()]> = std::sync::LazyLock::new(|| {
    let mut table = [0; Block::ALL.len()];
    for &block in Block::ALL {
        table[block as usize] = if profiles::directional(block) {
            assert!(block.emission() == 0);
            PROFILE
        } else {
            (opacity(block) << 4) | block.emission()
        };
    }
    table
});

// The open-sky shortcut and cache invalidation must also consider
// directionality, including turns induced by adjacent stair placements.
pub(crate) fn passes_sky(b: Block) -> bool {
    OPTICS[b as usize] >> 4 == 0
}

pub(crate) fn changes_occlusion(old: Block, new: Block) -> bool {
    let table = &*OPTICS;
    let a = table[old as usize];
    let b = table[new as usize];
    a >> 4 != b >> 4
        || (a == PROFILE && profiles::directional(old))
        || (b == PROFILE && profiles::directional(new))
}

/// Test incoming block light at a snow, ice or precipitation site.
/// Never generate a neighbor for a tick. Use the small five-step flood
/// for common weather thresholds and the larger one for icicles.
///
/// Weather counts every traversable cell, including ice, as one step.
/// Skylight never contributes.
pub fn receives_block_light(world: &crate::World, origin: [i32; 3], minimum: u8) -> bool {
    match minimum {
        10..=15 => incoming::<11, 129>(world, origin, minimum),
        5..=9 => incoming::<21, 1159>(world, origin, minimum),
        _ => panic!("unsupported light threshold"),
    }
}

// A radius r search queues through shell r-1, then just inspects shell r.
// The number of cells through shell n is (4n³ + 6n² + 8n + 3) / 3.
fn incoming<const WIDTH: usize, const CAP: usize>(
    world: &crate::World,
    origin: [i32; 3],
    minimum: u8,
) -> bool {
    const DIRS: [[i32; 3]; 6] = [
        [-1, 0, 0],
        [1, 0, 0],
        [0, 0, -1],
        [0, 0, 1],
        [0, -1, 0],
        [0, 1, 0],
    ];
    let r = WIDTH / 2;
    let mut seen = [[[false; WIDTH]; WIDTH]; WIDTH];
    seen[r][r][r] = true;
    let mut queue = [([0; 3], 0); CAP];
    let (mut start, mut end) = (0, 1);
    for required in minimum + 1..=15 {
        let frontier = end;
        for i in start..frontier {
            let (offset, mask) = queue[i];
            for (dir, delta) in DIRS.into_iter().enumerate() {
                let next = std::array::from_fn(|j| offset[j] + delta[j]);
                let [x, y, z] = next.map(|v| (v + r as i32) as usize);
                if seen[x][y][z] {
                    continue;
                }
                let p = std::array::from_fn(|j| origin[j] + next[j]);
                if !world.contains_y(p[1]) {
                    continue;
                }
                let Some(block) = world.loaded_block(p) else {
                    continue;
                };
                let other = if profiles::directional(block) {
                    profiles::octants(block, || {
                        [0, 1, 2, 3].map(|k| {
                            let d = DIRS[k];
                            world
                                .loaded_block(std::array::from_fn(|j| p[j] + d[j]))
                                .unwrap_or(Block::Air)
                        })
                    })
                } else {
                    0
                };
                if !profiles::open(mask, other, dir) {
                    continue;
                }
                seen[x][y][z] = true;
                // Opaque sources can still illuminate this face.
                if block.emission() >= required {
                    return true;
                }
                if required < 15 && opacity(block) < 15 {
                    queue[end] = (next, other);
                    end += 1;
                }
            }
        }
        start = frontier;
    }
    false
}

pub struct ColumnLight {
    min_y: i32,
    max_y: i32,
    solved: usize,
    levels: Vec<u8>,
}
impl ColumnLight {
    pub fn min_y(&self) -> i32 {
        self.min_y
    }
    pub fn max_y(&self) -> i32 {
        self.max_y
    }
    /// Ring order is west, east, north, south, northwest, northeast, southwest, southeast.
    pub fn build(center: &Column, ring: [Option<&Column>; 8]) -> Self {
        let columns = [
            ring[4],
            ring[2],
            ring[5],
            ring[0],
            Some(center),
            ring[1],
            ring[6],
            ring[3],
            ring[7],
        ];
        let min_y = center.min_y();
        let max_y = center.max_y();
        // A block source cannot reach more than 14 rows above the highest
        // occupied section. The remaining sky is implicit, even in tall worlds.
        let highest = columns
            .iter()
            .flatten()
            .map(|c| c.occupied_height())
            .max()
            .unwrap_or(0);
        let solved = (highest + 14).min((max_y - min_y) as usize);
        let count = PLANE * (solved + 2);
        let mut levels = vec![0; count];
        let mut attenuation = vec![15; count];
        let mut light_sources = VecDeque::new();
        let table = &*OPTICS;
        for (slot, column) in columns.into_iter().enumerate() {
            let x0 = slot % 3 * WIDTH;
            let z0 = slot / 3 * WIDTH;
            let xs = usize::from(x0 == 0)..WIDTH - usize::from(x0 + WIDTH == SIDE);
            let zs = usize::from(z0 == 0)..WIDTH - usize::from(z0 + WIDTH == SIDE);
            let top = column.map_or(0, Column::occupied_height);
            debug_assert!(column.is_none_or(|c| c.min_y() == min_y && c.max_y() == max_y));
            for z in zs {
                let mut sky = [0xf0u8; WIDTH];
                let row_start = (z0 + z) * SIDE + x0;
                for y in top..solved {
                    let start = (y + 1) * PLANE + row_start;
                    let row = start + xs.start..start + xs.end;
                    levels[row.clone()].fill(0xf0);
                    attenuation[row].fill(1);
                }
                let Some(column) = column else { continue };
                for y in (0..top).rev() {
                    let start = (y + 1) * PLANE + row_start;
                    // Keep the sky in its high nibble. A fixed width, branch-free
                    // row lets the compiler process all sixteen lanes together.
                    let mut optics = column.map_row(y, z, table);
                    if optics == [0xf0; WIDTH] {
                        // Both output buffers already describe an opaque wall.
                        sky.fill(0);
                        continue;
                    }
                    if x0 == 0 {
                        optics[0] = 0xf0;
                    } else if x0 + WIDTH == SIDE {
                        optics[WIDTH - 1] = 0xf0;
                    }
                    let mut cells = [0; WIDTH];
                    let mut costs = [0; WIDTH];
                    let mut sources = 0;
                    for x in 0..WIDTH {
                        let absorb = optics[x] & 0xf0;
                        let emission = optics[x] & 15;
                        sky[x] = sky_below(sky[x], absorb);
                        cells[x] = sky[x] | emission;
                        costs[x] = (absorb >> 4).max(1);
                        sources |= emission;
                    }
                    levels[start..start + WIDTH].copy_from_slice(&cells);
                    attenuation[start..start + WIDTH].copy_from_slice(&costs);
                    if sources > 1 {
                        for (x, cell) in cells.into_iter().enumerate() {
                            if cell & 15 > 1 {
                                light_sources.push_back(start + x);
                            }
                        }
                    }
                }
            }
        }
        let masks = profiles::resolve(&mut light_sources, &columns, &mut levels, &mut attenuation);
        // Keep both floods free of face checks on ordinary terrain.
        if masks.is_empty() {
            Self::propagate::<false>(&mut levels, &attenuation, &masks, highest, light_sources);
        } else {
            Self::propagate::<true>(&mut levels, &attenuation, &masks, highest, light_sources);
        }
        Self {
            levels,
            min_y,
            max_y,
            solved,
        }
    }

    fn propagate<const SHAPED: bool>(
        levels: &mut [u8],
        attenuation: &[u8],
        masks: &[u8],
        highest: usize,
        mut light_sources: VecDeque<usize>,
    ) {
        Self::spread::<SHAPED>(levels, attenuation, masks, &mut light_sources, 0);
        let mut edges = VecDeque::new();
        // Direct sunlight already accounts for vertical attenuation. Only a
        // horizontal neighbor can start a brighter path into a shaded cell.
        for start in (PLANE..(highest + 1) * PLANE).step_by(WIDTH) {
            // Skip solid rock and full sun a row at a time. Sentinels stay
            // opaque even when the adjacent column is absent.
            let row = start..start + WIDTH;
            if attenuation[row.clone()] == [15; WIDTH] || levels[row.clone()] == [0xf0; WIDTH] {
                continue;
            }
            for i in row {
                let sky = levels[i] >> 4;
                if sky == 15 || attenuation[i] == 15 {
                    continue;
                }
                let neighbor = levels[i - 1]
                    .max(levels[i + 1])
                    .max(levels[i - SIDE])
                    .max(levels[i + SIDE])
                    >> 4;
                let mut incoming = neighbor.saturating_sub(attenuation[i]);
                if incoming > sky && SHAPED {
                    // A blocked brightest side can hide a dimmer open path.
                    incoming = 0;
                    for (dir, off) in STEPS[..4].iter().enumerate() {
                        let next = i.wrapping_add_signed(*off);
                        if profiles::open(masks[i], masks[next], dir) {
                            incoming =
                                incoming.max((levels[next] >> 4).saturating_sub(attenuation[i]));
                        }
                    }
                }
                if incoming > sky {
                    levels[i] = (levels[i] & 15) | (incoming << 4);
                    if incoming > 1 {
                        edges.push_back(i);
                    }
                }
            }
        }
        Self::spread::<SHAPED>(levels, attenuation, masks, &mut edges, 4);
    }
    fn spread<const SHAPED: bool>(
        levels: &mut [u8],
        attenuation: &[u8],
        masks: &[u8],
        queue: &mut VecDeque<usize>,
        shift: u32,
    ) {
        let keep = !(15 << shift);
        while let Some(i) = queue.pop_front() {
            let current = (levels[i] >> shift) & 15;
            if current <= 1 {
                continue;
            }
            for (dir, off) in STEPS.into_iter().enumerate() {
                let next = i.wrapping_add_signed(off);
                let proposed = current.saturating_sub(attenuation[next]);
                if proposed > ((levels[next] >> shift) & 15)
                    && (!SHAPED || profiles::open(masks[i], masks[next], dir))
                {
                    levels[next] = (levels[next] & keep) | (proposed << shift);
                    if proposed > 1 {
                        queue.push_back(next);
                    }
                }
            }
        }
    }
    /// Compact only the center column for the simulation or on-screen creatures.
    pub fn center(&self) -> Box<[u8]> {
        let len = (self.max_y - self.min_y) as usize * WIDTH * WIDTH;
        let mut cells = self.center_rows(len);
        cells.resize(len, 0xf0);
        cells.into_boxed_slice()
    }

    /// Omit the uniform sky tail. Consumers must return 0xf0 above this slice.
    pub fn center_solved(&self) -> Box<[u8]> {
        self.center_rows(self.solved * WIDTH * WIDTH)
            .into_boxed_slice()
    }
    fn center_rows(&self, len: usize) -> Vec<u8> {
        let mut cells = Vec::with_capacity(len);
        for y in 0..self.solved {
            for z in 0..WIDTH {
                let begin = (y + 1) * PLANE + (z + PAD) * SIDE + PAD;
                cells.extend_from_slice(&self.levels[begin..begin + WIDTH]);
            }
        }
        cells
    }
    pub fn sample(&self, [x, y, z]: [i32; 3]) -> u8 {
        if y >= self.max_y {
            return 0xf0;
        }
        if y < self.min_y || !(-15..=30).contains(&x) || !(-15..=30).contains(&z) {
            return 0;
        }
        let y = (y - self.min_y) as usize;
        if y >= self.solved {
            return 0xf0;
        }
        self.levels[(y + 1) * PLANE + (z + 16) as usize * SIDE + (x + 16) as usize]
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn liquids_and_ice_filter_the_open_sky_and_submerged_lights_independently() {
        use Block::*;
        // The walls keep lateral light from masking vertical absorption.
        let mut shaft = Column::empty();
        for y in 54..=60 {
            for (x, z) in [(7, 8), (9, 8), (8, 7), (8, 9)] {
                shaft.set(x, y, z, Stone);
            }
        }
        shaft.set(8, 54, 8, Stone);
        for liquid in [
            Ice,
            PackedIce,
            Water,
            WaterFlow7,
            FallingWater,
            BubbleColumn,
            Lava,
            LavaFlow7,
            FallingLava,
        ] {
            let sky = if liquid == PackedIce {
                [0; 5]
            } else {
                [14, 13, 12, 11, 10]
            };
            for y in 55..=59 {
                shaft.set(8, y, 8, liquid);
            }
            for lid in [Air, Stone, Glowstone] {
                shaft.set(8, 60, 8, lid);
                let light = ColumnLight::build(&shaft, [None; 8]);
                let samples: [u8; 5] = std::array::from_fn(|i| light.sample([8, 59 - i as i32, 8]));
                assert_eq!(
                    samples.map(|n| n >> 4),
                    if lid == Air { sky } else { [0; 5] },
                    "{liquid:?} {lid:?}"
                );
                assert_eq!(
                    samples.map(|n| n & 15),
                    if liquid.is_lava() {
                        [15; 5]
                    } else if lid == Glowstone {
                        sky
                    } else {
                        [0; 5]
                    },
                    "{liquid:?} {lid:?}"
                );
            }
        }
    }

    #[test]
    fn dimmed_sky_loses_one_level_per_clear_cell_under_glass() {
        use Block::*;
        let mut shaft = Column::empty();
        for y in 40..=60 {
            for (x, z) in [(7, 8), (9, 8), (8, 7), (8, 9)] {
                shaft.set(x, y, z, Stone);
            }
        }
        shaft.set(8, 40, 8, Stone);
        shaft.set(8, 58, 8, Glass);
        for filter in [Air, Glass, Water, WaterFlow7, Ice, Lava, LavaFlow6, Leaves] {
            shaft.set(8, 59, 8, filter);
            let light = ColumnLight::build(&shaft, [None; 8]);
            for depth in 0..=19 {
                let expected = if matches!(filter, Air | Glass) {
                    15
                } else {
                    (15 - depth).max(0)
                };
                assert_eq!(
                    light.sample([8, 60 - depth, 8]) >> 4,
                    expected as u8,
                    "{filter:?} depth={depth}"
                );
            }
        }
    }

    #[test]
    fn weather_ignores_sky_and_counts_each_layer_of_water_or_ice_once() {
        use crate::{ChunkPos, World};
        use Block::*;
        let mut world = World::new(73);
        world.install(ChunkPos::at(0, 0), Column::empty_for(world.generator()));
        for filter in [Water, WaterFlow7, Ice, Stone] {
            for y in 56..=59 {
                world.set(8, y, 8, filter);
                for (x, z) in [(7, 8), (9, 8), (8, 7), (8, 9)] {
                    world.set(x, y, z, Stone);
                }
            }
            for lid in [Air, Glowstone] {
                world.set(8, 60, 8, lid);
                let site = [8, 55, 8];
                assert_eq!(
                    receives_block_light(&world, site, 10),
                    lid == Glowstone && filter != Stone
                );
                assert!(!receives_block_light(&world, site, 11));
            }
        }
        assert_eq!(world.loaded_count(), 1);
    }

    #[test]
    fn even_the_thinnest_lava_lights_both_sides_of_a_seam_until_drained() {
        use crate::{ChunkPos, Generator, World};
        use Block::*;
        for &b in Block::ALL.iter().filter(|b| b.is_fluid()) {
            assert_eq!(b.emission(), if b.is_lava() { 15 } else { 0 }, "{b:?}");
        }
        let mut world = World::with_generator(64, Generator::Watersheds);
        for x in [-1, 0] {
            world.install(ChunkPos::at(x, 7), Column::empty_for(world.generator()));
        }
        // A sealed cavity straddling the -1/0 border. Exercise the cached
        // gameplay light queries on both sides as the front moves.
        for x in -3..=1 {
            for z in 6..=9 {
                for y in -30..=-28 {
                    if x == -3 || x == 1 || z == 6 || z == 9 || y != -29 {
                        world.set(x, y, z, Stone);
                    }
                }
            }
        }
        for (source, left, right, levels) in [
            (Lava, Air, Air, [14u8, 13]),
            (Lava, LavaFlow6, Air, [15, 14]),
            (Lava, LavaFlow6, LavaFlow7, [15, 15]),
            (Air, Air, LavaFlow7, [14, 15]),
            (Air, Air, Air, [0, 0]),
            (Water, WaterFlow6, WaterFlow7, [0, 0]),
        ] {
            world.set(-2, -29, 7, source);
            world.set(-1, -29, 7, left);
            world.set(0, -29, 7, right);
            for (x, level) in [-1, 0].into_iter().zip(levels) {
                assert_eq!(world.loaded_light_at([x, -29, 7], 15), Some(level));
                assert_eq!(
                    world.loaded_light_at([x, -29, 8], 15),
                    Some(level.saturating_sub(1))
                );
            }
        }
        assert_eq!(world.loaded_count(), 2);
    }

    #[test]
    fn optics_preserve_both_channels_and_every_directional_pose() {
        for &block in Block::ALL {
            let entry = OPTICS[block as usize];
            if profiles::directional(block) {
                assert_eq!((entry, block.emission()), (PROFILE, 0), "{block:?}");
                assert!(!passes_sky(block), "{block:?}");
                assert!(changes_occlusion(block, block), "{block:?}");
            } else {
                assert_eq!(entry >> 4, opacity(block), "{block:?}");
                assert_eq!(entry & 15, block.emission(), "{block:?}");
                assert_eq!(passes_sky(block), opacity(block) == 0, "{block:?}");
                assert!(!changes_occlusion(block, block), "{block:?}");
            }
        }
    }

    #[test]
    fn tinted_glass_seals_both_channels_while_plain_glass_transmits_light() {
        use Block::*;
        let mut column = Column::empty();
        // Enclose the sample on five sides. Only the roof can transmit light.
        for (x, y, z) in [(7, 60, 8), (9, 60, 8), (8, 60, 7), (8, 60, 9), (8, 59, 8)] {
            column.set(x, y, z, Stone);
        }
        for (roof, source, expected) in [
            (Glass, Air, 0xf0),
            (TintedGlass, Air, 0),
            (Glass, OchreFroglightX, 13),
            (TintedGlass, OchreFroglightX, 0),
            (CryingObsidian, Air, 9),
        ] {
            column.set(8, 61, 8, roof);
            column.set(8, 62, 8, source);
            let field = ColumnLight::build(&column, [None; 8]);
            let light = field.sample([8, 60, 8]);
            assert_eq!(
                if source == Air { light } else { light & 15 },
                expected,
                "{roof:?} {source:?}"
            );
        }
    }

    #[test]
    fn solid_rows_reset_sky_and_halo_emitters_stop_at_the_outer_wall() {
        let mut column = Column::empty();
        for z in 0..WIDTH {
            for x in 0..WIDTH {
                column.set(x, 32, z, Block::Stone);
            }
        }
        let mut west = column.clone();
        let mut east = column.clone();
        west.set(0, 31, 7, Block::Glowstone);
        east.set(WIDTH - 1, 31, 7, Block::Glowstone);
        west.set(1, 31, 9, Block::Torch);
        east.set(WIDTH - 2, 31, 9, Block::Torch);
        let mut ring = [Some(&column); 8];
        ring[0] = Some(&west);
        ring[1] = Some(&east);
        let field = ColumnLight::build(&column, ring);
        for x in -15..=30 {
            let level = Block::Torch
                .emission()
                .saturating_sub((x + 15_i32).min(30 - x) as u8);
            assert_eq!(field.sample([x, 33, 9]), 0xf0);
            assert_eq!(field.sample([x, 32, 9]), 0);
            assert_eq!(field.sample([x, 31, 9]), level);
            assert_eq!(field.sample([x, 31, 7]), level.saturating_sub(2));
        }
    }

    #[test]
    fn lateral_skylight_turns_up_a_covered_shaft() {
        let mut column = Column::empty();
        for y in 48..80 {
            for z in 0..WIDTH {
                for x in 0..WIDTH {
                    column.set(x, y, z, Block::Stone);
                }
            }
        }
        for x in 0..=8 {
            column.set(x, 60, 8, Block::Air);
        }
        for y in 61..=67 {
            column.set(8, y, 8, Block::Air);
        }
        let field = ColumnLight::build(&column, [None; 8]);
        assert_eq!(field.sample([-1, 60, 8]), 0xf0);
        assert_eq!(field.sample([0, 60, 8]), 0xe0);
        assert_eq!(field.sample([8, 60, 8]), 0x60);
        assert_eq!(field.sample([8, 65, 8]), 0x10);
        assert_eq!(field.sample([8, 66, 8]), 0);
    }

    #[test]
    fn diagonal_torch_crosses_two_borders_and_opaque_walls_block_skylight() {
        let mut center = Column::empty();
        for x in 0..16 {
            for z in 0..16 {
                for y in 24..40 {
                    center.set(x, y, z, Block::Stone);
                }
            }
        }
        for x in 3..=8 {
            for z in 3..=8 {
                for y in 26..30 {
                    center.set(x, y, z, Block::Air);
                }
            }
        }
        let mut nw = Column::empty();
        nw.set(15, 45, 15, Block::Torch);
        let neighbors = [None, None, None, None, Some(&nw), None, None, None];
        let field = ColumnLight::build(&center, neighbors);
        assert_eq!(field.sample([0, 45, 0]) & 15, 12);
        assert_eq!(field.sample([0, 45, 0]) >> 4, 15);
        assert_eq!(field.sample([5, 27, 5]), 0);
        center.set(3, 27, 5, Block::Glowstone);
        let field = ColumnLight::build(&center, neighbors);
        assert_eq!(field.sample([5, 27, 5]), 13);
    }
}
