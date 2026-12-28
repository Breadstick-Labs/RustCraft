//! Cosmetic precipitation, leaks and nearby liquids. Only inspect resident
//! cells. No block updates, collision, audio queues or saved particle state.
use super::{RenderState, Vec3, upload_mesh};
use rustcraft_survival::environment::{Precipitation, Weather};
use rustcraft_voxel::{Block, ChunkPos, Column, WIDTH, World, shape};

const REACH: i32 = 10;
const NEAR: i32 = 5;
const SPAN: i32 = 2 * REACH + 1;

#[derive(Default, Clone, Copy)]
pub(crate) struct Surroundings {
    pub rain: f32,
    pub stream: f32,
    pub lava: Option<[i32; 3]>,
}

#[derive(Clone, Copy)]
struct Shaft {
    x: f32,
    z: f32,
    floor: f32,
    snow: bool,
    seed: u32,
}

struct Leak {
    source: [i32; 3],
    floor: f32,
    seed: u32,
    lava: bool,
}

struct Climate {
    x: i32,
    z: i32,
    kind: Option<Precipitation>,
}

#[derive(Default)]
pub(super) struct WeatherFx {
    sampled: Option<([i32; 3], Weather, u64)>,
    climate: Vec<Option<Climate>>,
    shafts: Vec<Shaft>,
    leaks: Vec<Leak>,
    sound: Surroundings,
    lava_distance_squared: i32,
    particles: Vec<[[f32; 4]; 2]>,
    pub mesh: Option<(wgpu::Buffer, u32)>,
}

fn hash(x: i32, y: i32, z: i32) -> u32 {
    let v = (x as u32).wrapping_mul(0x9e37_79b9)
        ^ (z as u32).wrapping_mul(0x85eb_ca6b)
        ^ (y as u32).wrapping_mul(0xc2b2_ae35);
    let n = (v ^ (v >> 16)).wrapping_mul(0x7feb_352d);
    (n ^ (n >> 15)).wrapping_mul(0x846c_a68b)
}

fn jitter(seed: u32) -> f32 {
    0.12 + (seed & 255) as f32 * (0.76 / 255.)
}

fn block(col: &Column, x: i32, y: i32, z: i32) -> Block {
    col.get_signed(x as usize % WIDTH, y, z as usize % WIDTH)
        .effective()
}

fn roof(col: &Column, x: i32, z: i32, min: i32) -> f32 {
    let end = col.min_y() + col.occupied_height() as i32;
    for y in (min.max(col.min_y())..end).rev() {
        let b = block(col, x, y, z);
        if b == Block::Air {
            continue;
        }
        if b.is_fluid()
            && let Some(liquid) = b.fluid()
        {
            return y as f32 + liquid.height(Block::Air);
        }
        if b.is_solid() {
            return y as f32
                + shape::at(b, [Block::Air; 4], true)
                    .bounds()
                    .map_or(1., |b| f32::from(b.max[1]) / 16.);
        }
    }
    min as f32
}

impl WeatherFx {
    // The sliding window has one slot for each column in range. Moving
    // across a block boundary only samples climate along the new edge.
    fn climate(
        &mut self,
        world: &World,
        x: i32,
        z: i32,
        weather: Weather,
    ) -> Option<Precipitation> {
        self.climate.resize_with((SPAN * SPAN) as usize, || None);
        let slot = &mut self.climate[(z.rem_euclid(SPAN) * SPAN + x.rem_euclid(SPAN)) as usize];
        if let Some(c) = slot
            && (c.x, c.z) == (x, z)
        {
            return c.kind;
        }
        let kind = weather.local(world, x, z);
        *slot = Some(Climate { x, z, kind });
        kind
    }

    fn nearby(&mut self, col: &Column, [x, y, z]: [i32; 3], distance: i32) {
        let bottom = (y - 5).max(col.min_y());
        let top = y + 9;
        if !col.liquid_sections().any(|section| {
            let base = col.min_y() + (section * WIDTH) as i32;
            base <= top && base + WIDTH as i32 > bottom
        }) {
            return;
        }
        for h in bottom..=top {
            let b = block(col, x, h, z);
            if !b.is_fluid() {
                continue;
            }
            let lava = b.is_lava();
            if !b.is_water_source() && block(col, x, h + 1, z) == Block::Air {
                let d = distance + (h - y).pow(2);
                if lava {
                    // The listener only needs the nearest exposed surface.
                    // Keep the first cell in scan order on ties.
                    if d < self.lava_distance_squared {
                        self.lava_distance_squared = d;
                        self.sound.lava = Some([x, h, z]);
                    }
                } else {
                    self.sound.stream = self.sound.stream.max(1. - (d as f32).sqrt() / 6.);
                }
            }
            let stone = block(col, x, h - 1, z);
            if !stone.is_solid()
                || block(col, x, h - 2, z) != Block::Air
                || !shape::at(stone, [Block::Air; 4], true).full()
            {
                continue;
            }
            let seed = hash(x, h, z);
            let floor = (h - 10..h - 2)
                .rev()
                .find(|&v| block(col, x, v, z) != Block::Air)
                .map_or(h - 10, |v| v + 1) as f32;
            self.leaks.push(Leak {
                source: [x, h, z],
                floor,
                seed,
                lava,
            });
        }
    }

    fn sample(&mut self, world: &World, center: [i32; 3], weather: Weather, tick: u64) {
        let key = (center, weather, tick / 4);
        if self.sampled == Some(key) {
            return;
        }
        self.sampled = Some(key);
        self.shafts.clear();
        self.leaks.clear();
        self.sound = Surroundings::default();
        self.lava_distance_squared = (NEAR + 1).pow(2);
        let [cx, y, cz] = center;
        let r = if weather == Weather::Clear {
            NEAR
        } else {
            REACH
        };
        for dz in -r..=r {
            for dx in -r..=r {
                let distance = dx * dx + dz * dz;
                if distance > r * r {
                    continue;
                }
                let (x, z) = (cx + dx, cz + dz);
                let Some(col) = world.loaded(ChunkPos::at(x, z)) else {
                    continue;
                };
                if distance <= NEAR * NEAR {
                    self.nearby(col, [x, y, z], distance);
                }
                if weather == Weather::Clear {
                    continue;
                }
                let Some(kind) = self.climate(world, x, z, weather) else {
                    continue;
                };
                let floor = roof(col, x, z, y - 12);
                if floor > (y + 12) as f32 {
                    continue;
                }
                let snow = kind == Precipitation::Snow;
                if !snow && floor <= y as f32 + 0.5 {
                    self.sound.rain = self.sound.rain.max(1. - (distance as f32).sqrt() / 6.);
                }
                let seed = hash(x, 73, z);
                self.shafts.push(Shaft {
                    x: x as f32 + jitter(seed),
                    z: z as f32 + jitter(seed >> 8),
                    floor,
                    snow,
                    seed,
                });
            }
        }
    }

    fn animate(&mut self, world: &World, eye: Vec3, weather: Weather, seconds: f64) {
        let out = &mut self.particles;
        out.clear();
        for &Shaft {
            x,
            z,
            floor,
            snow,
            seed,
        } in &self.shafts
        {
            let radial = (x - eye.x).hypot(z - eye.z);
            let fade =
                ((9.4 - radial) * 0.45).clamp(0., 1.) * ((radial - 0.35) * 1.8).clamp(0., 1.);
            if fade == 0. {
                continue;
            }
            let variation = (seed >> 16) as f32 / 65535.;
            let speed = if snow {
                1.0 + variation
            } else {
                12. + variation * 5.
            };
            let spacing = if weather == Weather::Thunder {
                3.6
            } else {
                5.3
            } + variation * 1.5;
            // World-height lattice. The phase of a shaft never depends on
            // the camera height or the floor, even on a roof edit.
            let shift =
                (seconds * speed as f64 + (seed >> 8) as f64).rem_euclid(spacing as f64) as f32;
            let low = floor.max(eye.y - 10.);
            let mut y = ((low + shift) / spacing).ceil() * spacing - shift;
            if !snow && floor > eye.y - 9. && seed & 1 == 0 {
                let age = (floor + shift).rem_euclid(spacing) / speed;
                if age < 0.15 {
                    let rise = age * (2.4 - 16. * age);
                    for side in [-1., 1.] {
                        out.push([
                            [
                                x + side * age,
                                floor + rise + 0.026,
                                z + side * age * 0.6,
                                2.,
                            ],
                            [0.043, 0.053, fade * 0.74, 0.],
                        ]);
                    }
                }
            }
            while y < eye.y + 12. {
                let alpha = fade * ((11. - (y - eye.y).abs()) * 0.55).clamp(0., 1.);
                if snow {
                    let drift = (y * 0.91 + variation * 20.).sin() * 0.11;
                    out.push([
                        [x + drift, y + 0.032, z, 1.],
                        [0.063, 0.063, alpha * 0.81, 0.],
                    ]);
                } else {
                    let len = 0.35 + variation * 0.26;
                    out.push([
                        [x, y + len * 0.5, z, 0.],
                        [0.014 + radial * 0.0018, len, alpha * 0.49, 0.],
                    ]);
                }
                y += spacing;
            }
        }
        for &Leak {
            source,
            floor,
            seed,
            lava,
        } in &self.leaks
        {
            let period = 3.6 + f64::from(seed >> 16) / 13107.;
            let age = (seconds + f64::from(seed & 0xffff)).rem_euclid(period) as f32;
            if age > 1.75 {
                continue;
            }
            let size = (age * 3.).min(1.) * 0.065;
            let release = if lava { 0.85 } else { 0.55 };
            let y = (source[1] - 1) as f32 - size * 0.6 - 6. * (age - release).max(0.).powi(2);
            if y > floor + 0.04 {
                // The nearby scan is cached for four ticks. A visible drop
                // must still have a supply, even on the removal frame.
                let b = world.loaded_state(source).effective();
                if !b.is_fluid() || b.is_lava() != lava {
                    continue;
                }
                let x = source[0] as f32 + jitter(seed);
                let z = source[2] as f32 + jitter(seed >> 8);
                let kind = if lava { 4. } else { 3. };
                out.push([[x, y, z, kind], [size, size * 1.14, 0.92, 0.]]);
            }
        }
    }
}

impl super::TerrainGpu {
    pub(crate) fn precipitation(
        &mut self,
        state: &RenderState,
        world: &World,
        eye: Vec3,
        weather: Weather,
        seconds: f64,
    ) -> Surroundings {
        let fx = &mut self.weather;
        fx.sample(
            world,
            eye.floor().as_ivec3().to_array(),
            weather,
            (seconds * 20.) as u64,
        );
        fx.animate(world, eye, weather, seconds);
        if fx.particles.is_empty() {
            if let Some((_, count)) = &mut fx.mesh {
                *count = 0;
            }
        } else {
            upload_mesh(&mut fx.mesh, &fx.particles, &state.device, &state.queue);
        }
        fx.sound
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clear_plot(seed: u32) -> World {
        let mut w = World::new(seed.into());
        w.install(ChunkPos { x: 0, z: 0 }, Column::empty_for(w.generator()));
        w
    }

    #[test]
    fn occasional_drips_require_a_full_cover_and_air_and_never_change_the_world() {
        use Block::*;
        for (cover, source, below, wet) in [
            (Stone, Water, Air, true),
            (Stone, FlowingWater, Air, true),
            (Stone, Lava, Air, true),
            (Stone, FlowingLava, Air, true),
            (Stone, LavaFlow7, Air, true),
            (Stone, FallingLava, Air, true),
            (Stone, Air, Air, false),
            (WoodStairs, Water, Air, false),
            (SmoothStoneSlab, Water, Air, false),
            (Fence, Water, Air, false),
            (Stone, Water, Stone, false),
            (Stone, Lava, Stone, false),
            (SmoothStoneSlab, Lava, Air, false),
        ] {
            let mut w = clear_plot(7);
            w.set(8, 110, 8, source);
            w.set(8, 109, 8, cover);
            w.set(8, 108, 8, below);
            w.set(8, 106, 8, Block::cauldron(0));
            let mut fx = WeatherFx::default();
            let eye = Vec3::new(8.2, 108., 6.);
            fx.sample(&w, [8, 108, 6], Weather::Clear, 0);
            assert_eq!(!fx.leaks.is_empty(), wet, "{source:?} over {cover:?}");
            if !source.is_water() {
                assert_eq!(fx.sound.stream, 0.);
            }
            let mut seen = false;
            let mut gap = false;
            let mut falling = false;
            for i in 0..200 {
                fx.animate(&w, eye, Weather::Clear, i as f64 / 20.);
                if let Some(p) = fx.particles.first() {
                    assert!((107.0..109.0).contains(&p[0][1]));
                    assert_eq!(p[0][3], if source.is_water() { 3. } else { 4. });
                    falling |= p[0][1] < 108.;
                    if !seen {
                        w.set(8, 110, 8, Air);
                        fx.animate(&w, eye, Weather::Clear, i as f64 / 20.);
                        assert!(fx.particles.is_empty());
                        w.set(8, 110, 8, source);
                        seen = true;
                    }
                } else {
                    gap = true;
                }
            }
            assert!(gap);
            assert_eq!(seen && falling, wet);
            assert_eq!(w.get(8, 106, 8), Block::cauldron(0));
            w.set(8, 110, 8, Air);
            fx.sample(&w, [8, 108, 6], Weather::Clear, 200);
            fx.animate(&w, eye, Weather::Clear, 10.);
            assert!(fx.leaks.is_empty() && fx.particles.is_empty());
            assert_eq!(w.loaded_count(), 1);
        }
    }

    #[test]
    fn precipitation_reaches_the_local_liquid_depth() {
        use Block::*;
        let mut w = clear_plot(7);
        for (liquid, depth) in [
            (Water, 8. / 9.),
            (WaterFlow7, 1. / 9.),
            (LavaFlow6, 2. / 9.),
            (FallingWater, 8. / 9.),
            (FallingLava, 8. / 9.),
        ] {
            w.set(8, 110, 8, liquid);
            let column = w.loaded(ChunkPos::at(8, 8)).unwrap();
            assert_eq!(roof(column, 8, 8, 100), 110. + depth);
        }
    }

    #[test]
    fn nearby_lava_uses_the_closest_open_surface_and_never_wakes_a_neighbor() {
        use Block::*;
        let mut w = clear_plot(7);
        let mut fx = WeatherFx::default();
        w.set(0, 108, 3, Lava);
        w.set(0, 108, 2, FlowingLava);
        w.set(0, 108, 1, Lava);
        w.set(0, 109, 1, Stone);
        w.set(1, 108, 0, FlowingWater);
        for (tick, expected) in [(0, Some([0, 108, 2])), (4, Some([0, 108, 3])), (8, None)] {
            fx.sample(&w, [0, 108, 0], Weather::Clear, tick);
            assert_eq!(fx.sound.lava, expected);
            assert!(fx.sound.stream > 0.);
            if let Some([x, y, z]) = expected {
                w.set(x, y, z, Air);
            }
        }
        assert_eq!(w.loaded_count(), 1);
    }

    #[test]
    fn drops_stop_above_solid_roofs_and_strike_exposed_surfaces() {
        let mut w = (0..100)
            .map(clear_plot)
            .find(|w| Weather::Rain.local(w, 8, 8) == Some(Precipitation::Rain))
            .unwrap();
        for x in 0..16 {
            for z in 0..16 {
                w.set(x, 105, z, Block::Stone);
                if x < 8 {
                    w.set(x, 111, z, Block::Stone);
                }
            }
        }
        let mut fx = WeatherFx::default();
        fx.sample(&w, [8, 108, 8], Weather::Rain, 0);
        assert!(fx.shafts.len() > 10 && fx.sound.rain > 0.);
        let eye = Vec3::new(8.2, 108., 8.);
        let mut strike = [false; 2];
        for i in 0..50 {
            fx.animate(&w, eye, Weather::Rain, i as f64 / 20.);
            for &[p, size] in &fx.particles {
                let floor = if p[0] < 7.9 { 112. } else { 106. };
                assert!(p[1] - size[1] * 0.5 >= floor - 0.001);
                if p[3] == 2. {
                    strike[usize::from(p[1] > 110.)] = true;
                }
            }
        }
        assert_eq!(strike, [true, true]);
        fx.sample(&w, [8, 108, 8], Weather::Clear, 51);
        fx.animate(&w, eye, Weather::Clear, 2.55);
        assert!(fx.particles.is_empty());
        assert_eq!(fx.sound.rain, 0.);
        assert_eq!(w.loaded_count(), 1);
    }
}
