//! Local fireflies survive between actor uploads, independent of terrain meshes.
use super::{ActorFrame, Columns, motes::Dust};
use crate::item_art::particles::Particle;
use glam::Vec3;
use rustcraft_voxel::{Block, World};

const LIMIT: usize = 1024;

#[derive(Default)]
pub(super) struct Swarm {
    tick: Option<u64>,
    flies: Vec<Fly>,
}

struct Fly {
    at: Vec3,
    velocity: Vec3,
    random: u32,
    age: u16,
    life: u16,
}

fn air(world: &World, p: [i32; 3]) -> bool {
    world.contains_y(p[1]) && world.loaded_block(p) == Some(Block::Air)
}

impl Fly {
    fn step(&mut self, world: &World) {
        // Change heading every half second. Reverse at cell boundaries
        // instead of passing through walls or entering unloaded columns.
        if self.age.is_multiple_of(10) {
            self.random = self.random.wrapping_mul(1664525).wrapping_add(1013904223);
            let [_, x, y, z] = self.random.to_le_bytes();
            let drift = Vec3::from([x, y, z].map(|v| (v as f32 - 127.5) / 3200.));
            self.velocity = self.velocity * 0.4 + drift;
        }
        let next = self.at + self.velocity;
        if self.at.floor() == next.floor() || air(world, next.floor().as_ivec3().into()) {
            self.at = next;
        } else {
            self.velocity = -self.velocity;
        }
        self.age += 1;
    }

    fn fade(&self) -> f32 {
        // The shared bright mote pass is opaque. Fade its projected area
        // at both ends of the flight, retaining the pale yellow center.
        (self.age.min(self.life - self.age) as f32 / 40.).min(1.)
    }
}

impl Swarm {
    pub(super) fn update(&mut self, frame: &ActorFrame<'_>, columns: &Columns) {
        self.advance(
            frame.world,
            frame.listener,
            frame.tick,
            frame.daylight,
            |p| columns.sample(p),
        );
    }

    fn advance(
        &mut self,
        world: &World,
        feet: [f32; 3],
        tick: u64,
        daylight: f32,
        mut sample: impl FnMut([f32; 3]) -> Option<u8>,
    ) {
        // Repeated render passes share a tick. Catch up short gaps between
        // network snapshots without simulating an entire unloaded night.
        let elapsed = match self.tick.replace(tick) {
            Some(t) if t == tick => return,
            Some(t) if t < tick => tick - t,
            _ => {
                self.flies.clear();
                1
            }
        };
        let steps = elapsed.min(8);
        let listener = Vec3::from(feet);
        self.flies.retain_mut(|fly| {
            if elapsed >= u64::from(fly.life - fly.age)
                || fly.at.distance_squared(listener) > 32. * 32.
                || !air(world, fly.at.floor().as_ivec3().into())
            {
                return false;
            }
            fly.age += (elapsed - steps) as u16;
            for _ in 0..steps {
                fly.step(world);
            }
            true
        });
        if self.flies.len() == LIMIT {
            return;
        }
        let sky = if world.generator().is_end() || world.generator().is_nether() {
            0
        } else {
            (daylight * 15.).round().min(15.) as u8
        };
        for p in world.firefly_bushes_near(feet) {
            let center = p.map(|v| v as f32 + 0.5);
            if Vec3::from(center).distance_squared(listener) > 16. * 16. {
                continue;
            }
            // Same attenuation as World::light_at, using the resident mesh
            // light field rather than generating or solving adjacent terrain.
            let Some(light) = sample(center) else {
                continue;
            };
            let internal = (light & 15).max((light >> 4).saturating_sub(15 - sky));
            for age in 0..steps {
                let birth = tick - age;
                let Some((cell, life)) = Block::FireflyBush.firefly_spawn(birth, p, internal)
                else {
                    continue;
                };
                if !air(world, cell) {
                    continue;
                }
                let mut fly = Fly {
                    at: Vec3::from(cell.map(|n| n as f32 + 0.5)),
                    velocity: Vec3::ZERO,
                    random: (birth as u32) ^ (life as u32).rotate_left(16),
                    age: 0,
                    life,
                };
                for _ in 0..age {
                    fly.step(world);
                }
                self.flies.push(fly);
                if self.flies.len() == LIMIT {
                    return;
                }
            }
        }
    }

    pub(super) fn draw(&self, dust: &mut Dust<'_>) {
        for fly in &self.flies {
            if dust.left == 0 {
                break;
            }
            if fly.age > 0 {
                dust.mote(
                    Particle::Firefly,
                    u64::from(fly.age) / 3,
                    fly.at,
                    0.044 * fly.fade(),
                    [255, 249, 163],
                    0.36,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::{ChunkPos, Column, Generator};

    const FEET: [f32; 3] = [8.5, -15.5, 8.5];

    fn meadow() -> World {
        let mut w = World::with_generator(9, Generator::Tall);
        w.install(ChunkPos::at(8, 8), Column::empty_for(w.generator()));
        w.set(8, -16, 8, Block::FireflyBush);
        w
    }

    #[test]
    fn fireflies_use_bush_light_even_under_a_daytime_roof() {
        let mut w = meadow();
        let sample = |packed, daylight| {
            let mut s = Swarm::default();
            let mut probes = 0;
            for tick in 0..60 {
                s.advance(&w, FEET, tick, daylight, |p| {
                    assert_eq!(p, FEET);
                    probes += 1;
                    packed
                });
                s.advance(&w, FEET, tick, daylight, |_| panic!("duplicate probe"));
            }
            assert_eq!(probes, 60);
            s.flies.len()
        };
        assert_eq!(sample(None, 0.), 0);
        assert_eq!(sample(Some(0xf2), 1.), 0);
        assert_eq!(sample(Some(0xe2), 1.), 0);
        assert_eq!(sample(Some(0xfe), 0.16), 0);
        let active = sample(Some(0xd2), 1.);
        assert!(active > 20);
        assert_eq!(sample(Some(0xfd), 0.16), active);
        assert_eq!(sample(Some(0xf2), 0.78), active);
        assert_eq!(w.loaded_count(), 1);
        w.unload(ChunkPos::at(8, 8));
        Swarm::default().advance(&w, FEET, 5, 0., |_| panic!("unloaded source"));
        assert_eq!(w.loaded_count(), 0);
    }

    #[test]
    fn short_snapshot_gaps_keep_flight_and_fade_and_do_not_replay_after_rewind() {
        let mut w = meadow();
        let mut dense = Swarm::default();
        let mut sparse = Swarm::default();
        for tick in 0..=80 {
            dense.advance(&w, FEET, tick, 0., |_| Some(2));
            if tick % 4 == 0 {
                sparse.advance(&w, FEET, tick, 0., |_| Some(2));
            }
        }
        assert!(dense.flies.len() > 35);
        assert_eq!(dense.flies.len(), sparse.flies.len());
        for fly in &sparse.flies {
            let reference = dense.flies.iter().find(|f| f.age == fly.age).unwrap();
            assert_eq!(fly.at, reference.at);
            assert!(fly.at.y < 0.);
        }
        let mut mesh = Vec::new();
        dense.draw(&mut Dust {
            vertices: &mut mesh,
            eye: FEET.into(),
            tick: 80,
            left: 3,
        });
        assert_eq!(mesh.len(), 18);
        assert!(
            mesh.iter()
                .all(|v| v.tile == crate::renderer::actors::motes::SPRITE)
        );
        assert_eq!(
            ((-mesh[0].color[2] - 1.) as u32).to_le_bytes(),
            [255, 249, 163, 0]
        );
        let [x, y] = Particle::Firefly.origin(0);
        assert!(
            mesh.iter()
                .all(|v| (x..x + 32.).contains(&v.color[0]) && (y..y + 8.).contains(&v.color[1]))
        );
        let fly = &dense.flies[0];
        let start = fly.at;
        let expiry = 80 + u64::from(fly.life - fly.age);
        assert_eq!(fly.fade(), 1.);
        w.set(8, -16, 8, Block::Air);
        dense.advance(&w, FEET, 81, 0., |_| panic!("removed bush"));
        assert_ne!(dense.flies[0].at, start);
        dense.flies.truncate(1);
        dense.advance(&w, FEET, expiry - 1, 0., |_| unreachable!());
        assert_eq!(dense.flies[0].fade(), 0.025);
        dense.advance(&w, FEET, expiry, 0., |_| unreachable!());
        assert!(dense.flies.is_empty());
        sparse.advance(&w, FEET, 2, 0., |_| unreachable!());
        assert!(sparse.flies.is_empty());
    }

    #[test]
    fn fireflies_never_enter_a_wall_or_a_missing_column() {
        let mut w = meadow();
        let mut fly = Fly {
            at: Vec3::new(7.99, -15.5, 8.5),
            velocity: Vec3::X * 0.03,
            random: 1,
            age: 1,
            life: 200,
        };
        w.set(8, -16, 8, Block::Stone);
        fly.step(&w);
        assert_eq!(fly.at.x, 7.99);
        assert!(fly.velocity.x < 0.);
        fly.at.x = 0.01;
        fly.step(&w);
        assert_eq!(fly.at.x, 0.01);
        assert!(fly.velocity.x > 0.);
        assert!(!air(&w, [0, w.max_y(), 0]));
        assert!(!air(&w, [0, w.min_y() - 1, 0]));
        w.set(0, -16, 8, Block::FireflyBush);
        let mut swarm = Swarm::default();
        for t in 0..40 {
            swarm.advance(&w, FEET, t, 0., |_| Some(2));
        }
        assert!(!swarm.flies.is_empty());
        assert!(swarm.flies.iter().all(|f| f.at.x >= 0.));
        assert_eq!(w.loaded_count(), 1);
        w.unload(ChunkPos::at(0, 8));
        swarm.advance(&w, FEET, 40, 0., |_| unreachable!());
        assert!(swarm.flies.is_empty());
        assert_eq!(w.loaded_count(), 0);
    }

    #[test]
    fn fireflies_share_a_fixed_budget_even_for_dense_plantings() {
        let mut w = meadow();
        for x in 1..15 {
            for z in 1..15 {
                w.set(x, -16, z, Block::FireflyBush);
            }
        }
        let mut s = Swarm::default();
        for t in 0..40 {
            s.advance(&w, FEET, t, 0., |_| Some(2));
            assert!(s.flies.len() <= LIMIT);
        }
        assert_eq!(s.flies.len(), LIMIT);
        s.advance(&w, [8., 64., 8.], 40, 0., |_| unreachable!());
        assert!(s.flies.is_empty());
    }
}
