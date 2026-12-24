//! Trials' sulfur and cinnabar line existing lower cavities. Ore and rock
//! deposits take precedence, and landmarks still carve through the result.
use super::{Block, Column, Generator, WIDTH, field, galleries, hash, lower_tunnel, sulfur_cave};
use crate::climate::{Habitat, Surface, watershed};
use Block::{Cinnabar, Deepslate, Stone, Sulfur};

// A signed 3-D gradient lattice in world space. Sample block centers so
// lattice corners do not force the same material at regular intervals.
fn octave(seed: u64, x: i64, y: i64, z: i64, scale: i64) -> f64 {
    let [i, j, k] = [x, y, z].map(|v| v.div_euclid(scale));
    let [a, b, c] = [x, y, z].map(|v| (v.rem_euclid(scale) as f64 + 0.5) / scale as f64);
    let gradient = |dx, dy, dz| {
        let bits = hash(seed, i + dx, j + dy, k + dz);
        let (x, y, z) = (a - dx as f64, b - dy as f64, c - dz as f64);
        let (u, v) = match (bits >> 2) % 3 {
            0 => (x, y),
            1 => (x, z),
            _ => (y, z),
        };
        (if bits & 1 == 0 { u } else { -u }) + if bits & 2 == 0 { v } else { -v }
    };
    let blend =
        |lo: f64, hi: f64, t: f64| lo + (hi - lo) * (t * t * t * (t * (t * 6.0 - 15.0) + 10.0));
    let row = |y, z| blend(gradient(0, y, z), gradient(1, y, z), a);
    let plane = |z| blend(row(0, z), row(1, z), b);
    blend(plane(0), plane(1), c)
}

fn gradient(seed: u64, x: i64, y: i32, z: i64) -> f64 {
    // Octaves -5, -4, -3 with modifiers [1, 0, 1]. Frequency doubles
    // and amplitude halves per octave, including the skipped middle one.
    let coarse = octave(seed ^ 0x6369_6e6e, x, y.into(), z, 32);
    let fine = octave(seed ^ 0x7375_6c66, x, y.into(), z, 8);
    1.181_750_783_395_565_4 * (coarse + 0.25 * fine)
}

fn rock(n: f64) -> Option<Block> {
    // Ordered, inclusive intervals with single-precision endpoints.
    let [lo, mid, hi] = [-0.4_f32, -0.1, 0.4].map(f64::from);
    if (lo..=mid).contains(&n) {
        Some(Cinnabar)
    } else if (0.0..=hi).contains(&n) {
        Some(Sulfur)
    } else if n >= hi {
        Some(Cinnabar)
    } else {
        None
    }
}

// One bit per open height, leaving room for both floor and ceiling. Replay
// the ground rules even across a seam. Out-of-column reads would return air.
const BOTTOM: i32 = -54;
pub(super) fn border(seed: u64, [x0, z0]: [i64; 2], openings: &mut [[u128; WIDTH + 2]; WIDTH + 2]) {
    for (z, row) in openings.iter_mut().enumerate() {
        for (x, mask) in row.iter_mut().enumerate() {
            if (1..=WIDTH).contains(&x) && (1..=WIDTH).contains(&z) {
                continue;
            }
            let (wx, wz) = (x0 + x as i64 - 1, z0 + z as i64 - 1);
            *mask = super::Caverns::sample(seed, wx, wz, &watershed(seed, wx, wz)).openings();
        }
    }
}

fn air(seed: u64, x: i64, z: i64) -> u128 {
    let cave = field(seed ^ 110, x, z, 39).abs();
    let tunnel = 19 + field(seed ^ 113, x, z, 71) / 49;
    let deep = galleries(seed, x, z, cave, tunnel);
    let mut open = 0;
    // Y <= -54 is lava. Lower tunnels top out at 19 + 1023 / 49 + 3.
    for y in BOTTOM + 1..=42 {
        let carved = deep(y) || y > 4 && lower_tunnel(cave, tunnel, y);
        if carved {
            open |= 1_u128 << (y - BOTTOM);
        }
    }
    open
}

pub(super) fn place(
    g: Generator,
    seed: u64,
    [x0, z0]: [i64; 2],
    column: &mut Column,
    surfaces: &[[Surface; WIDTH]; WIDTH],
    openings: &mut [[u128; WIDTH + 2]; WIDTH + 2],
) {
    use std::array::from_fn;
    let selected: [[bool; WIDTH]; WIDTH] = from_fn(|z| {
        from_fn(|x| {
            let (wx, wz) = (x0 + x as i64, z0 + z as i64);
            g.has_watersheds()
                || wx.abs().max(wz.abs()) > Generator::Trials.spawn_reserve()
                    && !crate::millwater::reshapes(wx, wz)
                    && sulfur_cave(seed, wx, wz)
        })
    });
    if !selected.iter().flatten().any(|&yes| yes) {
        return;
    }

    if !g.has_watersheds() {
        *openings = from_fn(|z| from_fn(|x| air(seed, x0 + x as i64 - 1, z0 + z as i64 - 1)));
    }
    for (z, row) in selected.iter().enumerate() {
        for (x, &eligible) in row.iter().enumerate() {
            if !eligible {
                continue;
            }
            let (wx, wz) = (x0 + x as i64, z0 + z as i64);
            let here = openings[z + 1][x + 1];
            let sides = openings[z][x + 1]
                | openings[z + 2][x + 1]
                | openings[z + 1][x]
                | openings[z + 1][x + 2];
            let mut faces = (sides | (here << 1) | (here >> 1)) & !here;
            let region = (g.has_watersheds() && faces != 0).then(|| watershed(seed, wx, wz));
            while faces != 0 {
                let y = BOTTOM + faces.trailing_zeros() as i32;
                faces &= faces - 1;
                if y + 4 <= surfaces[z][x].height
                    && matches!(column.get_signed(x, y, z), Stone | Deepslate)
                {
                    let material = match region.as_ref().map(|r| r.at(y)) {
                        None | Some(Habitat::SulfurCaves) => rock(gradient(seed, wx, y, wz)),
                        Some(Habitat::LushCaves) => Some(Block::MossBlock),
                        Some(Habitat::DripstoneCaves) => Some(Block::DripstoneBlock),
                        Some(Habitat::IceCaves) => {
                            Some(if y < -25 && gradient(seed, wx, y, wz) > 0.25 {
                                Block::BlueIce
                            } else {
                                Block::PackedIce
                            })
                        }
                        Some(Habitat::DeepDark) if gradient(seed, wx, y, wz) > -0.12 => {
                            Some(Block::Sculk)
                        }
                        _ => None,
                    };
                    if let Some(material) = material {
                        column.set_signed(x, y, z, material);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Block::Air, ChunkPos, World};

    #[test]
    fn ordered_material_bands_keep_the_unpainted_gaps() {
        let [a, b, c] = [-0.4_f32, -0.1, 0.4].map(f64::from);
        assert_eq!(rock(a.next_down()), None);
        assert_eq!(rock(a), Some(Cinnabar));
        assert_eq!(rock(b), Some(Cinnabar));
        assert_eq!(rock(b.next_up()), None);
        assert_eq!(rock(-0.001), None);
        assert_eq!(rock(0.0), Some(Sulfur));
        assert_eq!(rock(c), Some(Sulfur));
        assert_eq!(rock(c.next_up()), Some(Cinnabar));
    }

    #[test]
    fn lower_faces_preserve_ores_and_unexposed_rock() {
        let pos = ChunkPos { x: -17, z: -20 };
        let base = super::super::column(64, pos, Generator::CopperVeins);
        let next = super::super::column(64, pos, Generator::Trials);
        let mut deep = [0; 2];
        let mut stone = false;
        for y in -64..44 {
            for z in 0..WIDTH {
                for x in 0..WIDTH {
                    let old = base.get_signed(x, y, z);
                    let new = next.get_signed(x, y, z);
                    // Legacy cave vines can differ on wasm32 above Y0.
                    if old == new || y >= 0 && !matches!(new, Cinnabar | Sulfur) {
                        continue;
                    }
                    assert!(matches!(old, Stone | Deepslate), "{old:?} at {x}/{y}/{z}");
                    assert!(matches!(new, Sulfur | Cinnabar));
                    stone |= old == Stone;
                    if y < -16 {
                        deep[usize::from(new == Cinnabar)] += 1;
                    }
                }
            }
        }
        // Independent replay below the lowest copper deposit.
        assert_eq!(deep, [239, 63]);
        assert!(stone);
        // This corner falls in the sulfur band, but neither edge is open.
        assert_eq!(rock(gradient(64, -272, -21, -320)), Some(Sulfur));
        assert_eq!(next.get_signed(0, -21, 0), Deepslate);
    }

    #[test]
    fn eligible_noise_alone_cannot_replace_lava_or_cross_the_region_boundary() {
        for (x, y, z, eligible, expected) in [
            (-1192, -54, -312, true, Block::Lava),
            (-234, -50, -241, false, Deepslate),
        ] {
            assert_eq!(rock(gradient(64, x, y, z)), Some(Sulfur));
            assert_eq!(sulfur_cave(64, x, z), eligible);
            let pos = ChunkPos::at(x as i32, z as i32);
            let col = super::super::column(64, pos, Generator::Trials);
            let (u, v) = (x.rem_euclid(16) as usize, z.rem_euclid(16) as usize);
            assert_eq!(col.get_signed(u, y + 1, v), Air);
            assert_eq!(col.get_signed(u, y, v), expected);
        }
    }

    #[test]
    fn seams_floors_and_mined_cells_survive_real_generation_and_reload() {
        let mut world = World::with_generator(64, Generator::Trials);
        // Only the adjacent column exposes these two walls. Generate the
        // host first, then reverse that order when replaying it.
        let owner = ChunkPos::at(-272, -310);
        for _ in 0..2 {
            assert_eq!(world.get(-272, -38, -310), Sulfur);
            assert_eq!(world.get(-257, -25, -305), Cinnabar);
            assert_eq!(world.get(-273, -38, -310), Air);
            assert_eq!(world.get(-257, -25, -304), Air);
            world.unload(owner);
        }
        // Both materials form floors with space to stand above them.
        let floors = [(-36, -319, Sulfur), (-39, -307, Cinnabar)];
        for (y, z, expected) in floors {
            assert_eq!(world.get(-272, y, z), expected);
            assert_eq!(world.get(-272, y + 1, z), Air);
            assert_eq!(world.get(-272, y + 2, z), Air);
            assert!(world.set(-272, y, z, Air));
        }
        world.unload(owner);
        let mut bytes = Vec::new();
        world.snapshot().write_to(&mut bytes).unwrap();
        let mut restored = World::from_bytes(&bytes).unwrap();
        assert_eq!(restored.generator(), Generator::Trials);
        for (y, z, _) in floors {
            assert_eq!(restored.get(-272, y, z), Air);
        }
        assert_eq!(restored.get(-272, -38, -310), Sulfur);
        assert_eq!(restored.get(-257, -25, -305), Cinnabar);
    }
}
