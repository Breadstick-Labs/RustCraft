//! Camera-facing patches of broken material and expanding blast plumes.
//! Simulate on the game clock and interpolate flight in the shader.
use super::columns::Columns;
use crate::item_art::particles;
use crate::terrain::{BRIGHT, MINIATURE, color, face_tile};
use glam::Vec3;
use rustcraft_voxel::{Block, shape};

const LIFETIME: u64 = 11;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Chip {
    at: [f32; 3],
    step: [f32; 3],
    tint: [f32; 3],
    material: u32,
    size: f32,
    patch: u32,
}

struct Shard {
    start: Vec3,
    velocity: Vec3,
    size: f32,
    life: u64,
    patch: u32,
}

pub(super) struct Burst {
    tick: u64,
    shards: Vec<Shard>,
    material: u32,
    tint: [f32; 3],
}

// Both effects can be reconstructed from the start tick and cell.
fn jitter(origin: Vec3, tick: u64) -> impl FnMut() -> f32 {
    let mut seed = origin
        .to_array()
        .into_iter()
        .fold(tick as u32, |seed, n| seed.rotate_left(7) ^ n.to_bits());
    move || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / 16_777_216.
    }
}
impl Burst {
    pub fn dust(cell: [i32; 3], tick: u64) -> Self {
        let center = Vec3::from(cell.map(|n| n as f32)) + 0.5;
        let mut random = jitter(center, tick);
        let angle = random() * std::f32::consts::TAU;
        // Spread successive puffs around the golden angle so the
        // expanding edge is even without rings at the poles.
        const COUNT: u32 = 36;
        let mut shards = Vec::with_capacity(COUNT as usize);
        for i in 0..COUNT {
            let y = (i as f32 + 0.5) * (2. / COUNT as f32) - 1.;
            let radius = (1. - y * y).sqrt();
            let (sin, cos) = (angle + i as f32 * 2.399_963 + 0.28 * random()).sin_cos();
            let dir = Vec3::new(radius * cos, y, radius * sin);
            let speed = if i % 3 == 0 {
                0.4 + 0.09 * random()
            } else {
                0.14 + 0.21 * random()
            };
            shards.push(Shard {
                start: center + dir * (0.12 + 0.28 * random()),
                velocity: dir * speed + Vec3::Y * 0.045,
                life: LIFETIME - (speed * 8.) as u64,
                size: (0.51 - speed) * 1.26 + 0.28 + random() * 0.3,
                patch: (random() * 16.) as u32,
            });
        }
        Self {
            tick,
            shards,
            material: particles::SPRITE,
            tint: [1.; 3],
        }
    }

    pub fn new(
        cell: [i32; 3],
        block: Block,
        tick: u64,
        impact: Option<[f32; 3]>,
        columns: &Columns,
    ) -> Self {
        Self::with_neighbors(cell, block, tick, impact, columns, [Block::Air; 4])
    }

    pub(super) fn with_neighbors(
        cell: [i32; 3],
        block: Block,
        tick: u64,
        impact: Option<[f32; 3]>,
        columns: &Columns,
        neighbors: [Block; 4],
    ) -> Self {
        let origin = Vec3::from(cell.map(|n| n as f32));
        let center = origin + Vec3::splat(0.5);
        // The old mesh can still contain an opaque block at the edit. Its
        // interior is black even in sunlight. Read the surrounding air once.
        let sample = |p: Vec3| columns.sample(p.to_array());
        let light = impact.and_then(|hit| sample(Vec3::from(hit))).or_else(|| {
            [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z]
                .into_iter()
                .filter_map(|delta| sample(center + delta))
                .reduce(brighter)
        });
        Self::lit(origin, block, tick, impact, light, neighbors)
    }

    fn lit(
        origin: Vec3,
        block: Block,
        tick: u64,
        impact: Option<[f32; 3]>,
        light: Option<u8>,
        neighbors: [Block; 4],
    ) -> Self {
        // A stand breaking throws red glass particles even with no
        // bottles installed. Mining chips still use the touched frame.
        let shards = if impact.is_none() && block.launch_id() == 117 {
            Block::BrewLeft
        } else {
            block
        };
        let mut burst = Self {
            tick,
            shards: Vec::with_capacity(if impact.is_some() { 3 } else { 64 }),
            material: face_tile(shards, 0)
                | MINIATURE
                | light.map_or(BRIGHT, |l| u32::from(l) << 9),
            tint: color(block, 0, true),
        };
        burst.scatter(origin, block, impact, neighbors);
        burst
    }

    fn scatter(
        &mut self,
        origin: Vec3,
        block: Block,
        impact: Option<[f32; 3]>,
        neighbors: [Block; 4],
    ) {
        let mut random = jitter(origin, self.tick);
        let mut emit = |start: Vec3, velocity: Vec3, size: f32| {
            let jitter = Vec3::new(random() - 0.5, random(), random() - 0.5);
            self.shards.push(Shard {
                start,
                velocity: velocity + jitter * 0.075,
                size: size * (0.55 + random() * 0.6),
                life: LIFETIME - (random() * 5.) as u64,
                patch: (random() * 16.) as u32,
            });
        };
        if let Some(hit) = impact {
            for _ in 0..3 {
                emit(Vec3::from(hit), Vec3::Y * 0.025, 0.072);
            }
            return;
        }
        // Distribute fragments through the actual occupied volume. A half
        // slab should leave the space above it clear, even on the first frame.
        for part in shape::at(block, neighbors, false).parts() {
            let min = Vec3::from(part.min.map(f32::from)) / 16.;
            let extent = Vec3::from(part.max.map(f32::from)) / 16. - min;
            let counts = (extent * 4.).ceil().max(Vec3::ONE);
            for z in 0..counts.z as u32 {
                for y in 0..counts.y as u32 {
                    for x in 0..counts.x as u32 {
                        let grid = Vec3::new(x as f32, y as f32, z as f32);
                        let offset = min + extent * (grid + 0.5) / counts;
                        emit(
                            origin + offset,
                            (offset - 0.5) * 0.16 + Vec3::Y * 0.045,
                            0.16,
                        );
                    }
                }
            }
        }
    }

    #[cfg(feature = "item-studio")]
    pub(super) fn capture_bytes(&self) -> (u64, u64) {
        // All live fragments can be visible together immediately after a break.
        let retained =
            std::mem::size_of::<Self>() + self.shards.capacity() * std::mem::size_of::<Shard>();
        let upload = self.shards.len() * std::mem::size_of::<Chip>();
        (retained as u64, upload as u64)
    }

    pub fn active(&self, tick: u64) -> bool {
        (self.tick..self.tick.saturating_add(LIFETIME)).contains(&tick)
    }

    pub fn append(&self, chips: &mut Vec<Chip>, tick: u64) {
        let age = tick.saturating_sub(self.tick);
        let t = age as f32;
        for shard in &self.shards {
            if age >= shard.life {
                continue;
            }
            let remaining = (shard.life - age) as f32;
            let (patch, tint, size, gravity) = if self.material == particles::SPRITE {
                // A warm flash, then pale expanding lobes shedding darker
                // crescents. Faster outer plumes break up first.
                let f = t / shard.life as f32;
                let glow = (1. - 4. * f).max(0.);
                let smoke = 1. - 0.44 * f - 0.145 * (shard.patch as f32 / 15.);
                let tint = [smoke + 0.17 * glow, smoke, smoke - 0.22 * glow];
                (
                    particles::blast_patch(age, shard.life, shard.patch),
                    tint,
                    shard.size * (0.84 + 0.49 * f),
                    // Drag on the initial impulse, with a little buoyancy.
                    shard.velocity * 0.044 - Vec3::Y * 0.004,
                )
            } else {
                (
                    shard.patch,
                    self.tint,
                    shard.size * (remaining * 0.45).min(1.),
                    Vec3::Y * 0.017,
                )
            };
            chips.push(Chip {
                at: (shard.start + t * (shard.velocity - t * gravity)).to_array(),
                step: (shard.velocity - (2. * t + 1.) * gravity).to_array(),
                tint,
                material: self.material,
                size,
                patch,
            });
        }
    }
}

// Sky and local light occupy independent nibbles.
fn brighter(a: u8, b: u8) -> u8 {
    (a & 0xf0).max(b & 0xf0) | (a & 15).max(b & 15)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn burst(block: Block, hit: Option<[f32; 3]>) -> Burst {
        Burst::lit(Vec3::ZERO, block, 9, hit, Some(0xae), [Block::Air; 4])
    }

    #[test]
    fn breaking_a_stand_uses_glass_fragments_even_when_empty() {
        for mask in 0..8 {
            let block = Block::brewing_stand(mask).unwrap();
            let mut shards = Vec::new();
            burst(block, None).append(&mut shards, 9);
            assert!(!shards.is_empty());
            for chip in shards {
                assert_eq!(crate::terrain::tile_index(chip.material), 1344);
                assert_eq!((chip.material >> 9) & 255, 0xae);
            }
        }
        let mining = burst(Block::BrewingStand, Some([0.5; 3]));
        assert_eq!(crate::terrain::tile_index(mining.material), 351);
    }

    #[test]
    fn stair_fragments_follow_inside_and_outside_turns() {
        for &block in Block::ALL {
            let Some(stair) = block.stair() else {
                continue;
            };
            for which in [stair.facing, stair.facing ^ 2] {
                let mut around = [Block::Air; 4];
                around[[2, 1, 3, 0][which as usize]] =
                    stair.block((stair.facing + 1) % 4, stair.upper, !stair.wet);
                let mask = stair.octants(around);
                let burst = Burst::lit(Vec3::ZERO, block, 9, None, Some(0xae), around);
                assert_eq!(burst.shards.len(), 8 * mask.count_ones() as usize);
                for chip in burst.shards {
                    let [x, y, z] = chip.start.to_array().map(|v| usize::from(v >= 0.5));
                    assert_ne!(mask & (1 << (x + z * 2 + y * 4)), 0);
                }
            }
        }
    }

    #[test]
    fn slab_chips_keep_their_half_material_and_light() {
        for (block, tile, count) in [
            (Block::ChiseledNetherBricks, 512, 64),
            (Block::UpperSmoothStoneSlab, 513, 32),
            (Block::EmeraldOre, 514, 64),
            (Block::DeepslateEmeraldOre, 515, 64),
            (Block::EmeraldBlock, 516, 64),
        ] {
            let mut chips = Vec::new();
            burst(block, None).append(&mut chips, 9);
            assert_eq!(chips.len(), count);
            for chip in chips {
                assert_eq!(crate::terrain::tile_index(chip.material), tile);
                assert_eq!((chip.material >> 9) & 255, 0xae);
                assert_ne!(chip.material & MINIATURE, 0);
                assert!(chip.at[1] >= if block.is_upper_slab() { 0.5 } else { 0. });
            }
        }
    }

    #[test]
    fn fragments_follow_the_shape_and_hit_location() {
        assert_eq!(burst(Block::Stone, None).shards.len(), 64);
        let slab = burst(Block::Slab, None);
        assert_eq!(slab.shards.len(), 32);
        assert!(slab.shards.iter().all(|s| s.start.y < 0.5 && s.patch < 16));
        let hit = [0.3, 0.4, 1.04];
        let impact = burst(Block::Stone, Some(hit));
        assert_eq!(impact.shards.len(), 3);
        assert!(impact.shards.iter().all(|s| s.start.to_array() == hit));
        assert_eq!(brighter(0x21, 0x0d), 0x2d);
    }

    #[test]
    fn dust_expands_then_clears_before_the_next_second() {
        let burst = Burst::dust([0; 3], 10);
        let mut chips = Vec::new();
        burst.append(&mut chips, 15);
        assert!(
            chips
                .iter()
                .any(|c| Vec3::from(c.at).distance(Vec3::splat(0.5)) > 2.)
        );
        chips.clear();
        burst.append(&mut chips, 30);
        assert!(chips.is_empty());
    }

    #[test]
    fn blast_plumes_change_frame_without_flipping_or_jumping() {
        let burst = Burst::dust([1, 2, 3], 100);
        let mut flight = Vec::new();
        burst.append(&mut flight, 100);
        let count = flight.len();
        burst.append(&mut flight, 101);
        assert!((1..=64).contains(&count));
        for (a, b) in flight[..count].iter().zip(&flight[count..]) {
            assert_eq!(a.material, particles::SPRITE);
            assert_eq!(a.patch >> 16, b.patch >> 16);
            assert!(b.size > a.size);
            assert!((Vec3::from(a.at) + Vec3::from(a.step)).abs_diff_eq(b.at.into(), 0.0001));
        }
        flight.clear();
        burst.append(&mut flight, 105);
        for shard in flight {
            assert!(shard.patch & 0xffff >= particles::blast_patch(5, LIFETIME, 0));
        }
    }

    #[test]
    fn interpolated_flight_meets_the_next_tick_and_expires() {
        let burst = burst(Block::Log, None);
        let mut chips = vec![];
        burst.append(&mut chips, 9);
        burst.append(&mut chips, 10);
        let first = Vec3::from(chips[0].at) + Vec3::from(chips[0].step);
        assert!(first.abs_diff_eq(chips[64].at.into(), 0.0001));
        assert!(!burst.active(8) && !burst.active(9 + LIFETIME));
        chips.clear();
        burst.append(&mut chips, 9 + LIFETIME);
        assert!(chips.is_empty());
    }
}
