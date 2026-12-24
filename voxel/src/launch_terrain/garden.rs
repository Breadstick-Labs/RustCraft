//! Dress existing caves, canopies and soil without loading adjacent columns.
//! Slopes and caves use the same climate samples as the original ground.
use super::{Biome, Block, Column, Generator, WIDTH, field, hash};
use crate::{Tilt, climate::Surface};
use Block::*;

pub(super) fn place(
    generator: Generator,
    seed: u64,
    column: &mut Column,
    [x0, z0]: [i64; 2],
    surfaces: &[[Surface; WIDTH]; WIDTH],
    openings: &[[u128; WIDTH + 2]; WIDTH + 2],
) {
    let mut nearby = None;
    for (z, row) in surfaces.iter().enumerate() {
        for (x, ground) in row.iter().enumerate() {
            let (wx, wz) = (x0 + x as i64, z0 + z as i64);
            if wx.abs().max(wz.abs()) < generator.spawn_reserve()
                || (generator.has_millwater() && crate::millwater::reshapes(wx, wz))
            {
                continue;
            }
            let y = ground.height as usize;
            let bits = hash(seed ^ 0x4f1b, wx, 0, wz);
            let location = [x, y, z];
            if y + 1 < column.max_y() as usize {
                undergrowth(column, location, ground.biome, bits);
                if generator.has_copper_veins()
                    && ground.biome == Biome::PaleGarden
                    && let Some(bloom) =
                        Block::pale_bloom(column.get(x, y, z), column.get(x, y + 1, z), bits)
                {
                    column.set(x, y + 1, z, bloom);
                }
            }
            let [floor, roof] = if generator.has_watersheds() {
                let Some(span) = garden_span(openings[z + 1][x + 1], ground.height) else {
                    continue;
                };
                let r = crate::climate::watershed(seed, wx, wz);
                if !span
                    .iter()
                    .all(|y| r.at(*y) == crate::climate::Habitat::LushCaves)
                {
                    continue;
                }
                span
            } else {
                if !lush(seed, wx, wz, ground.biome) {
                    continue;
                }
                let cave = field(seed ^ 110, wx, wz, 39).abs();
                let middle = if cave < 145 {
                    19 + field(seed ^ 113, wx, wz, 71) / 49
                } else if cave > 665 {
                    43 + field(seed ^ 114, wx, wz, 52) / 73
                } else {
                    continue;
                };
                if middle < 14 || middle + 5 >= ground.height {
                    continue;
                }
                [middle - 4, middle + 4]
            };
            // Gardens precede the landmark painter. Avoid growing
            // plants or pooling water on a room's approach
            // before the reservations block the later cave passes.
            if generator == Generator::Watersheds {
                let sites = nearby.get_or_insert_with(|| {
                    let pos = crate::ChunkPos {
                        x: (x0 / WIDTH as i64) as i32,
                        z: (z0 / WIDTH as i64) as i32,
                    };
                    crate::structures::sites_in(generator, seed, pos)
                });
                if sites.iter().any(|s| {
                    let [a, b, c] = s.origin;
                    s.kind == crate::structures::Kind::MonsterRoom
                        && i64::from(a).abs_diff(wx) <= 5
                        && i64::from(c).abs_diff(wz) <= 5
                        && b < roof
                        && b + 2 >= floor
                }) {
                    continue;
                }
            }
            let pool = field(seed ^ 0xcd81, wx, wz, 6) > 380;
            cave_plants(
                column,
                location,
                [floor as usize, roof as usize],
                pool,
                bits,
                generator,
            );
        }
    }
}

/// Find a complete dry chamber above the transition to deep gardens.
/// Bit zero corresponds to Y = -54. Do not truncate long openings at
/// either limit, or a garden could grow in mid-air.
fn garden_span(mask: u128, height: i32) -> Option<[i32; 2]> {
    let mut starts = mask & !(mask << 1) & (u128::MAX << 57);
    while starts != 0 {
        let offset = starts.trailing_zeros();
        let first = offset as i32 - 54;
        let gap = (mask >> offset).trailing_ones() as i32;
        let roof = first + gap;
        if gap >= 7 && roof < height - 1 && roof <= 62 {
            return Some([first - 1, roof]);
        }
        starts &= starts - 1;
    }
    None
}

pub(crate) fn lush(seed: u64, wx: i64, wz: i64, biome: Biome) -> bool {
    let moisture = match biome {
        Biome::DarkForest | Biome::Jungle | Biome::Swamp | Biome::MangroveSwamp => 320,
        Biome::Taiga | Biome::Forest | Biome::DappledForest => 155,
        _ => 0,
    };
    field(seed ^ 0x465c, wx, wz, 63) + moisture >= 460
}

fn undergrowth(c: &mut Column, [x, y, z]: [usize; 3], biome: Biome, bits: u64) {
    use Biome::*;
    let free = c.get(x, y, z) == Grass && c.get(x, y + 1, z) == Air;
    if biome == PaleGarden {
        if free && bits & 3 != 0 {
            c.set(x, y, z, PaleMossBlock);
            if bits & 4 == 0 {
                c.set(x, y + 1, z, PaleMossCarpet);
            }
        }
        if (bits >> 4).is_multiple_of(4)
            && let Some(roof) =
                (y + 2..c.occupied_height()).find(|&i| c.get(x, i, z) == PaleOakLeaves)
        {
            let len = (1..=1 + ((bits >> 8) % 4) as usize)
                .take_while(|&i| i < roof - y && c.get(x, roof - i, z) == Air)
                .count();
            for i in 1..=len {
                c.set(
                    x,
                    roof - i,
                    z,
                    if i == len {
                        PaleHangingMoss
                    } else {
                        PaleHangingMossPlant
                    },
                );
            }
        }
        return;
    }
    if !free {
        return;
    }
    if matches!(biome, Forest | DarkForest | DappledForest)
        && bits.is_multiple_of(4)
        && (y + 2..c.occupied_height()).any(|i| c.get(x, i, z).natural_leaves())
    {
        c.set(
            x,
            y + 1,
            z,
            Block::litter((bits >> 8) as u8, 1 + ((bits >> 24) % 4) as u8),
        );
    } else if matches!(
        biome,
        River | FrozenRiver | BirchGrove | Forest | Plains | ExtremeHills
    ) && bits.is_multiple_of(41)
    {
        c.set(x, y + 1, z, Bush);
    }
}

fn cave_plants(
    c: &mut Column,
    [x, y, z]: [usize; 3],
    [bottom, top]: [usize; 2],
    pool: bool,
    bits: u64,
    generator: Generator,
) {
    if !(bottom + 1..top).all(|i| c.get(x, i, z) == Air) {
        return;
    }
    // Retain exposed ores and never excavate a pocket beside an open edge.
    let stone = |b| matches!(b, Stone | Dirt | Diorite | Andesite | Granite | Deepslate);
    if stone(c.get(x, bottom, z)) {
        let turn = (bits >> 33) as u8;
        if pool
            && x > 0
            && z > 0
            && x + 1 < WIDTH
            && z + 1 < WIDTH
            && stone(c.get(x, bottom - 1, z))
            && [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)]
                .iter()
                .all(|&(a, b)| {
                    let next = c.get(a, bottom, b);
                    next.is_solid() || next.is_water() || next.is_waterlogged()
                })
        {
            c.set(x, bottom - 1, z, Clay);
            let (base, leaf) = match (bits >> 40) % 6 {
                0 => (
                    Block::small_leaf(turn, false, true),
                    Block::small_leaf(turn, true, false),
                ),
                1 => (
                    Block::big_leaf(turn, Tilt::Stem, true),
                    Block::big_leaf(turn, Tilt::Flat, false),
                ),
                _ => (Water, Air),
            };
            c.set(x, bottom, z, base);
            c.set(x, bottom + 1, z, leaf);
        } else if bits & 7 != 0 {
            c.set(x, bottom, z, MossBlock);
            let plant = match (bits >> 12) % 35 {
                0 => FloweringAzalea,
                1..=2 => Azalea,
                3..=10 => MossCarpet,
                11..=15 => TallGrass,
                16 => Block::big_leaf(turn, Tilt::Flat, false),
                _ => Air,
            };
            c.set(x, bottom + 1, z, plant);
        }
    }
    if !stone(c.get(x, top, z)) {
        return;
    }
    if (bits >> 24).is_multiple_of(23) && tree(c, [x, y, z], top, bits) {
        return;
    }
    c.set(x, top, z, MossBlock);
    match (bits >> 18) % 24 {
        0 => {
            c.set(x, top - 1, z, SporeBlossom);
        }
        1..=6 => {
            // Older saves keep their original target-width draw. Trials
            // terrain uses the same vine length on desktop and wasm32.
            let n = 1 + if generator.has_trials() || generator.has_watersheds() {
                (bits % 5) as usize
            } else {
                bits as usize % 5
            };
            for i in 1..=n {
                let age = (i == n).then_some(((bits >> 47) % 26) as u8);
                let fruit = (bits >> (i * 3 + 30)) & 3 == 0;
                c.set(x, top - i, z, Block::cave_vine(age, fruit));
            }
        }
        _ => {}
    }
}

#[test]
fn trials_vine_length_matches_across_host_and_browser() {
    // The high word changes the remainder from 0 to 1 at this cave mouth.
    let bits = hash(2935 ^ 0x4f1b, -16, 0, 0);
    assert_eq!((bits % 5, bits as u32 % 5), (1, 0));
    for g in [Generator::CopperVeins, Generator::Trials] {
        let c = g.column(2935, crate::ChunkPos::at(-16, 0));
        let tip = Block::cave_vine(Some(9), true);
        let expected = if g == Generator::CopperVeins && cfg!(target_pointer_width = "32") {
            [tip, Air]
        } else {
            [Block::cave_vine(None, true), tip]
        };
        assert_eq!([c.get(0, 18, 0), c.get(0, 17, 0)], expected, "{g:?}");
    }
}

fn tree(c: &mut Column, [x, y, z]: [usize; 3], roof: usize, bits: u64) -> bool {
    // Only root a tree where the whole crown and the root reaching this
    // particular ceiling fit. Test the entire footprint before writing.
    if x < 2
        || z < 2
        || x + 2 >= WIDTH
        || z + 2 >= WIDTH
        || y + 6 >= c.max_y() as usize
        || !matches!(c.get(x, y, z), Grass | Dirt | Podzol)
        || !(roof..y).all(|i| {
            matches!(
                c.get(x, i, z),
                Stone | Dirt | Granite | Andesite | Diorite | Deepslate | Gravel
            )
        })
        || !(y + 1..c.occupied_height()).all(|i| c.get(x, i, z) == Air)
    {
        return false;
    }
    let local = |[a, b, d]: [i32; 3]| {
        (
            (x as i32 + a) as usize,
            y + 1 + b as usize,
            (z as i32 + d) as usize,
        )
    };
    let mut clear = true;
    crate::trees::azalea(bits, |p, _| {
        let (a, b, d) = local(p);
        clear &= c.get(a, b, d) == Air;
    });
    if !clear {
        return false;
    }
    for i in roof..=y {
        c.set(x, i, z, RootedDirt);
    }
    c.set(x, roof - 1, z, HangingRoots);
    crate::trees::azalea(bits, |p, block| {
        let (a, b, d) = local(p);
        c.set(a, b, d, block);
    });
    true
}
