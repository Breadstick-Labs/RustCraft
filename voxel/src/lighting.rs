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
    if matches!(b, Block::SnowLayer8) {
        return 15;
    }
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
        8 | 9 => 3,
        // These materials take one level off a vertical shaft. This is
        // independent of collision, emitted light and signal conduction.
        18
        | 30
        | 52
        | 79
        | 154
        | 181
        | 193
        | 194
        | 238
        | 4178
        | 4301
        | 4302
        | 4318
        | 4319
        | 4333
        | 4337..=4353
        | 4380
        | 4382
        | 4385
        | 4386
        | 4400 => 1,
        185 | 188..=192 | 195..=201 | 4246 | 4247 | 4273 | 4274 | 4317 => 0,
        0
        | 6
        | 20
        | 26..=28
        | 31..=32
        | 34
        | 36..=40
        | 44
        | 50
        | 51
        | 53
        | 54
        | 239..=241
        | 55
        | 59..=60
        | 63..=72
        | 75..=78
        | 81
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
        | 122
        | 124
        | 149..=150
        | 158
        | 160
        | 165
        | 166
        | 170
        | 171
        | 173
        | 176..=179
        | 180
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
        | 4289..=4290
        | 4296..=4299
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
        | 4373..=4376
        | 4379
        | 4381
        | 4387..=4393 => 0,
        _ => 15,
    }
}
// Use a temporary emission to put shaped cells on the existing work
// queue. Side plates leave the vertical shaft open.
const PROFILE: u8 = 2;
// Compute the table once per process. Constant evaluation of shape rules
// for every saved pose would repeat at compile time for each build target.
static OPTICS: std::sync::LazyLock<[u8; Block::ALL.len()]> = std::sync::LazyLock::new(|| {
    let mut table = [0; Block::ALL.len()];
    for &block in Block::ALL {
        table[block as usize] = if profiles::directional(block) {
            if profiles::side_plate(block) {
                (opacity(block) << 4) | PROFILE
            } else {
                0xf0 | PROFILE
            }
        } else {
            (opacity(block) << 4) | block.emission()
        };
    }
    table
});

/// Does a column of full skylight pass straight through this cell?
pub fn passes_sky(b: Block) -> bool {
    OPTICS[b as usize] >> 4 == 0
}

// Stair turns change side openings but never seal the partial vertical face.
fn open_vertical(b: Block, dir: usize) -> bool {
    !profiles::directional(b) || profiles::open(profiles::mask(b, || [Block::Air; 4]), 0, dir)
}

/// Can full skylight enter the cell through its top face?
pub fn receives_sky(b: Block) -> bool {
    opacity(b) == 0 && open_vertical(b, 5)
}

/// Can any light get through the bottom face to the soil underneath?
pub fn lights_soil(b: Block) -> bool {
    opacity(b) < 15 && open_vertical(b, 4)
}

pub(crate) fn changes_occlusion(old: Block, new: Block) -> bool {
    let table = &*OPTICS;
    let a = table[old as usize];
    let b = table[new as usize];
    a >> 4 != b >> 4
        || (a & 15 == PROFILE && profiles::directional(old))
        || (b & 15 == PROFILE && profiles::directional(new))
}

/// Test incoming block light at a snow, ice or precipitation site.
/// Never generate a neighbor for a tick. Use the small five-step flood
/// for common weather thresholds and the larger one for icicles.
///
/// Weather treats water as an ordinary one-step path. Skylight never contributes.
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
    let mask_at = |p: [i32; 3], block| {
        if !profiles::directional(block) {
            return 0;
        }
        profiles::mask(block, || {
            [0, 1, 2, 3].map(|k| {
                let d = DIRS[k];
                world
                    .loaded_block(std::array::from_fn(|j| p[j] + d[j]))
                    .unwrap_or(Block::Air)
            })
        })
    };
    let mut queue = [([0; 3], 0); CAP];
    // A snow drift can already close the receiving face of the first step.
    if let Some(block) = world.loaded_block(origin) {
        queue[0].1 = mask_at(origin, block);
    }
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
                let other = mask_at(p, block);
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
                        sky[x] = sky[x].saturating_sub(absorb);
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
    fn optics_preserve_both_channels_and_every_directional_pose() {
        for &block in Block::ALL {
            let entry = OPTICS[block as usize];
            if profiles::directional(block) {
                assert_eq!(entry & 15, PROFILE, "{block:?}");
                assert_eq!(
                    passes_sky(block),
                    profiles::side_plate(block) && opacity(block) == 0,
                    "{block:?}"
                );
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
    fn material_attenuation_survives_orientation_and_retained_water() {
        for &block in Block::ALL {
            let expected = if block.is_waterlogged() {
                3
            } else if block.is_piston_head() || block.is_lower_slab() || block.is_upper_slab() {
                0
            } else if block.is_shulker_box() {
                1
            } else if block.is_double_slab() {
                15
            } else {
                continue;
            };
            assert_eq!(opacity(block), expected, "{block:?}");
        }
    }

    #[test]
    fn enchanting_tables_light_the_next_column_and_repeaters_stay_dark() {
        use Block::*;
        let mut world = crate::World::with_generator(73, crate::Generator::Void);
        let east = [16, 80, 8];
        world.get(16, 80, 8);
        for (block, emission) in [
            (Repeater, 0u8),
            (PoweredRepeater, 0),
            (EnchantingTable, 7),
            (PoweredRepeater, 0),
        ] {
            world.set(15, 80, 8, block);
            assert_eq!(block.emission(), emission);
            assert_eq!(
                world.loaded_light_at(east, 0),
                Some(emission.saturating_sub(1))
            );
            assert_eq!(receives_block_light(&world, east, 6), emission == 7);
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
