//! Camera-facing particles shared by gameplay and decorative vegetation.
use super::{ActorFrame, Vertex, fireflies::Swarm};
use crate::item_art::particles::Particle;
use glam::Vec3;
use rustcraft_voxel::{Block, ChunkPos, WIDTH, World};
use std::f32::consts::TAU;

pub(super) use crate::item_art::particles::SPRITE;

pub(super) struct Dust<'a> {
    pub(super) vertices: &'a mut Vec<Vertex>,
    pub(super) eye: Vec3,
    pub(super) tick: u64,
    pub(super) left: usize,
}
impl<'a> Dust<'a> {
    pub(super) fn new(vertices: &'a mut Vec<Vertex>, frame: &ActorFrame<'_>) -> Self {
        let eye = Vec3::from(frame.listener) + Vec3::Y * 1.62;
        // A film has no local player. Its listener is already at the
        // camera, including for a passenger or a first-person shot.
        #[cfg(feature = "item-studio")]
        let eye = if frame.shot_seats.is_some() {
            Vec3::from(frame.listener)
        } else {
            eye
        };
        Self {
            vertices,
            eye,
            tick: frame.tick,
            left: 4096,
        }
    }

    pub(super) fn mote(
        &mut self,
        kind: Particle,
        frame: u64,
        position: Vec3,
        size: f32,
        rgb: [u8; 3],
        light: f32,
    ) {
        if self.left == 0 || size <= 0. {
            return;
        }
        let ray = self.eye - position;
        let d = ray.length_squared();
        if !(0.12..64. * 64.).contains(&d) {
            return;
        }
        let right = Vec3::Y.cross(ray).try_normalize().unwrap_or(Vec3::X);
        let up = ray.cross(right).normalize_or_zero();
        let hue = rgb.map(|c| f32::from(c) / 255.);
        let pale = hue.map(|c| c + (1. - c) * light);
        let right = right * size;
        let up = up * size;
        let [x, y] = kind.origin(frame);
        let corner = |pos: Vec3, color, u: f32, v: f32| {
            let mut vertex = Vertex {
                pos: (position + pos).into(),
                color,
                tile: SPRITE,
            };
            vertex.set_uv([x + u, y + v]);
            vertex
        };
        // The opposite corners share a diagonal. Keep both triangles
        // on one plane so the outlines have no overlap at the center.
        let a = corner(right - up, hue, 7.99, 7.99);
        let b = corner(right + up, pale, 7.99, 0.01);
        let c = corner(-right + up, pale, 0.01, 0.01);
        let d = corner(-right - up, hue, 0.01, 7.99);
        self.vertices.extend([a, b, c, c, d, a]);

        self.left -= 1;
    }

    // Keep local dust attached to the loaded world, including on clients
    // and in Studio. It never consumes simulation entities or network slots.
    fn bubbles(&mut self, world: &World) {
        // Follow a continuous path through adjacent cells. A column shares
        // its phase and horizontal drift, even across a signed section seam.
        let floor = self.left.saturating_sub(256);
        for p @ [x, y, z] in world.bubble_columns_near(self.eye.into()).take(4096) {
            if self.left == floor {
                break;
            }
            let center = Vec3::from(p.map(|n| n as f32 + 0.5));
            if center.distance_squared(self.eye) > 16. * 16. {
                continue;
            }
            let down = world.loaded_block(p) == Some(Block::BubbleColumnDown);
            let seed = world.seed()
                ^ (x as u64).wrapping_mul(0x9e37_79b9)
                ^ (z as u64).wrapping_mul(0x85eb_ca6b);
            let phase = (self.tick.wrapping_add(seed) % 80) as f32;
            let swirl = phase * (TAU / 40.);
            // Stagger three lanes, each with a different speed and
            // radius. Lane phase is common across vertical cell seams.
            for (i, (period, offset, radius, size)) in [
                (10., 0., 0.18, 0.062),
                (8., 0.29, 0.31, 0.038),
                (16., 0.68, 0.24, 0.049),
            ]
            .into_iter()
            .enumerate()
            {
                if self.left == floor {
                    break;
                }
                let course = ((phase + 0.5) / period + offset).fract();
                let rise = if down { 0.5 - course } else { course - 0.5 };
                let angle = swirl + 2.4 * i as f32 + (y as f32 + rise) * 0.65;
                let drift = Vec3::new(radius * angle.cos(), rise, radius * angle.sin());
                let (kind, color) = if down {
                    (Particle::Vortex, [115, 187, 245])
                } else {
                    (Particle::Bubble, [170, 226, 255])
                };
                let frame = phase as u64 / 3 + i as u64;
                self.mote(kind, frame, center + drift, size, color, 0.85);
            }
        }
    }

    fn hydration(&mut self, world: &World) {
        let floor = self.left.saturating_sub(128);
        for cell in world.hydrating_ghasts_near(self.eye.into()).take(1024) {
            if self.left == floor {
                break;
            }
            let origin = Vec3::from(cell.map(|n| n as f32)) + Vec3::new(0.5, 0.25, 0.5);
            if origin.distance_squared(self.eye) > 16. * 16. {
                continue;
            }
            let seed = cell
                .into_iter()
                .fold(world.seed(), |n, axis| n.rotate_left(7) ^ axis as u64);
            for i in 0..2 {
                let age = (self.tick.wrapping_add(seed).wrapping_add(i * 23) % 48) as f32 / 48.;
                let angle = (seed % 64) as f32 + i as f32 * 3. + age;
                let position =
                    origin + Vec3::new(0.43 * angle.cos(), age * 0.62, 0.43 * angle.sin());
                let size = 0.041 * (age * TAU * 0.5).sin();
                self.mote(
                    Particle::Hydrate,
                    (age * 12.) as u64,
                    position,
                    size * 1.48,
                    [96, 215, 81],
                    0.8,
                );
            }
        }
    }

    fn blossoms(&mut self, world: &World) {
        for p @ [x, y, z] in world.blossoms_near(self.eye.into()) {
            if self.left == 0 {
                break;
            }
            let origin = Vec3::from(p.map(|n| n as f32 + 0.5));
            let delta = origin - self.eye;
            if delta.x * delta.x + delta.z * delta.z > 16. * 16. {
                continue;
            }
            let seed = p.into_iter().fold(world.seed(), |state, n| {
                state
                    .rotate_left(21)
                    .wrapping_add(n as u64)
                    .wrapping_mul(0x9e37_79b9_7f4a_7c15)
            });
            // The animated calyx covers the first block. Follow the straight
            // falling stream only to the first obstruction, at most 70 blocks.
            let Some(c) = world.loaded(ChunkPos::at(x, z)) else {
                continue;
            };
            let local = |n: i32| n.rem_euclid(WIDTH as i32) as usize;
            let (u, v) = (local(x), local(z));
            let first = ((self.tick.wrapping_add(seed) % 40) as f32) * 0.125;
            let mut fall = 1. + first;
            for depth in 1..=(y - c.min_y()).min(70) {
                if c.get_signed(u, y - depth, v) != Block::Air {
                    break;
                }
                if fall < depth as f32 {
                    let at = origin - Vec3::Y * (fall + 0.5);
                    self.mote(
                        Particle::Spore,
                        (fall * 2.) as u64,
                        at,
                        0.056,
                        [107, 191, 90],
                        0.2,
                    );
                    fall += 5.;
                }
            }
            // Disperse a second set throughout the 21 by 12 by 21 space
            // under the flower. Each mote fades in and drifts while settling.
            if !(-16. ..=28.).contains(&delta.y) {
                continue;
            }
            for n in 0u64..12 {
                let age = self.tick.wrapping_add(seed).wrapping_add(n * 13);
                let bits = (age / 160)
                    .wrapping_add(seed)
                    .wrapping_add(n.wrapping_mul(0x9e37_79b9_7f4a_7c15))
                    .wrapping_mul(0xd134_2543_de82_ef95);
                let bits = (bits ^ (bits >> 31)).wrapping_mul(0x94d0_49bb_1331_11eb);
                let fraction = |shift: u32| ((bits >> shift) & 0xffff) as f32 / 65536.;
                let t = (age % 160) as f32 / 160.;
                let (a, b) = (TAU * (t * 0.65 + fraction(48))).sin_cos();
                let offset = Vec3::new(
                    21. * (fraction(0) - 0.5) + a * t,
                    -0.5 - fraction(16) * 12. - t * 1.65,
                    21. * (fraction(32) - 0.5) + b * t,
                );
                let at = origin + offset;
                if world.loaded_block(at.floor().as_ivec3().into()) == Some(Block::Air) {
                    let fade = 4. * t * (1. - t);
                    self.mote(
                        Particle::Spore,
                        age / 5,
                        at,
                        0.054 * fade,
                        [86, 170, 71],
                        0.19 * fade,
                    );
                }
            }
        }
    }
}

pub(super) fn append(
    mesh: &mut Vec<Vertex>,
    frame: &ActorFrame<'_>,
    swarm: &Swarm,
    motion: &super::HashMap<u64, super::Motion>,
) {
    let mut dust = Dust::new(mesh, frame);
    // Gameplay effects have priority within the existing particle budget.
    super::elixirs::append(&mut dust, frame);
    super::hearth::append(&mut dust, frame);
    dust.hydration(frame.world);
    dust.blossoms(frame.world);
    dust.bubbles(frame.world);
    super::bees::append(&mut dust, frame);
    swarm.draw(&mut dust);
    super::auras::append(&mut dust, frame, motion);
}

#[test]
fn bubble_motes_reverse_on_base_changes_and_stop_in_drained_water() {
    use rustcraft_voxel::Generator;
    let mut world = World::with_generator(0, Generator::Tall);
    let eye = Vec3::new(0.5, -30.5, 3.);
    let p = [0, -31, 0];
    let bubbles = |world: &World, tick, left| {
        let mut vertices = Vec::new();
        Dust {
            vertices: &mut vertices,
            eye,
            tick,
            left,
        }
        .bubbles(world);
        vertices
            .as_chunks::<6>()
            .0
            .iter()
            .map(|quad| (Vec3::from(quad[0].pos) + Vec3::from(quad[2].pos)) * 0.5)
            .collect::<Vec<_>>()
    };
    assert!(bubbles(&world, 0, 10).is_empty());
    world.set(0, -31, 0, Block::BubbleColumn);
    assert_eq!(
        world.bubble_columns_near(eye.into()).collect::<Vec<_>>(),
        [p]
    );
    let ascending = bubbles(&world, 0, 2);
    assert_eq!(ascending.len(), 2);
    assert!(bubbles(&world, 1, 2)[0].y > ascending[0].y);
    assert!(bubbles(&world, 1, 0).is_empty());
    world.set(0, -31, 0, Block::BubbleColumnDown);
    let descending = bubbles(&world, 0, 1);
    assert_eq!(descending.len(), 1);
    assert!(bubbles(&world, 1, 1)[0].y < descending[0].y);
    world.set(0, -31, 0, Block::Water);
    assert!(bubbles(&world, 1, 2).is_empty());
}

#[test]
fn falling_spores_stop_at_solid_blocks_and_suspended_motes_drift() {
    use rustcraft_voxel::Generator;
    let mut w = World::with_generator(13, Generator::End);
    for y in 45..115 {
        w.set(15, y, 0, Block::Air);
    }
    w.set(15, 115, 0, Block::SporeBlossom);
    let sample = |w: &World, tick, left| {
        let mut vertices = Vec::new();
        let mut dust = Dust {
            vertices: &mut vertices,
            eye: Vec3::new(16.5, 84., 1.),
            tick,
            left,
        };
        dust.blossoms(w);
        vertices
            .as_chunks::<6>()
            .0
            .iter()
            .map(|q| {
                let a = Vec3::from(q[0].pos);
                let b = Vec3::from(q[2].pos);
                (a + b) * 0.5
            })
            .collect::<Vec<_>>()
    };
    let stream = |at: &Vec3| (at.x - 15.5).abs() < 0.001 && (at.z - 0.5).abs() < 0.001;
    let rain = sample(&w, 168, 4096);
    let falls: Vec<_> = rain.iter().filter(|p| stream(p)).collect();
    assert_eq!(falls.len(), 14);
    assert!(falls.iter().all(|p| (45. ..114.).contains(&p.y)));
    assert_eq!(sample(&w, 168, 3).len(), 3);
    w.set(15, 103, 0, Block::Stone);
    let blocked = sample(&w, 168, 4096);
    assert!(blocked.iter().all(|p| p.y >= 104.));
    assert!(blocked.iter().any(stream));
    w.set(15, 114, 0, Block::Stone);
    assert!(sample(&w, 168, 4096).is_empty());
    let drift = |world: &World, tick| {
        let mut mesh = Vec::new();
        Dust {
            vertices: &mut mesh,
            eye: Vec3::new(16.5, 108., 1.),
            tick,
            left: 4096,
        }
        .blossoms(world);
        mesh.into_iter().map(|v| v.pos).collect::<Vec<_>>()
    };
    for x in [-1, 0, 1] {
        for z in [-1, 0, 1] {
            w.column(ChunkPos { x, z });
        }
    }
    let cloud = drift(&w, 170);
    assert!(!cloud.is_empty());
    assert_eq!(cloud, drift(&w, 170));
    assert_ne!(cloud, drift(&w, 171));
    for [x, y, z] in cloud {
        assert!((x - 15.5).abs() < 11.6 && (z - 0.5).abs() < 11.6);
        assert!((101.2..115.1).contains(&y));
    }
    w.set(15, 115, 0, Block::Air);
    assert!(drift(&w, 170).is_empty());
}

#[test]
fn incubation_motes_follow_the_wet_cell_through_drying_and_hatching() {
    use rustcraft_voxel::Generator;
    let mut world = World::with_generator(0, Generator::Tall);
    let sample = |world: &World, tick| {
        let mut vertices = Vec::new();
        Dust {
            vertices: &mut vertices,
            eye: Vec3::new(0.5, -30.5, 3.),
            tick,
            left: 1,
        }
        .hydration(world);
        vertices.into_iter().map(|v| v.pos).collect::<Vec<_>>()
    };
    for stage in 0..4 {
        world.set(0, -31, 0, Block::dried_ghast(2, stage, true));
        let start = sample(&world, 12);
        assert_eq!(start.len(), 6);
        assert_ne!(start, sample(&world, 14));
        for after in [Block::dried_ghast(2, stage, false), Block::Water] {
            world.set(0, -31, 0, after);
            assert!(sample(&world, 16).is_empty());
        }
    }
}
