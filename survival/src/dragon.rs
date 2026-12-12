//! Server-owned flight, healing crystals and the one-time End exit.
use rustcraft_voxel::{Block, World, realms::pillars};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Phase {
    Flying,
    Dying(u16),
    Finished,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Dragon {
    pub health: u16,
    pub phase: Phase,
    pub position: [f32; 3],
    pub velocity: [f32; 3],
    pub crystals: u16,
    target: [f32; 3],
    age: u64,
    rng: u64,
    hurt: u8,
    healing: Option<u8>,
    #[serde(default)]
    shattered: u16,
}

#[derive(Debug, Default)]
pub struct Outcome {
    pub changes: Vec<[i32; 3]>,
    /// World-space position and uncollected experience points.
    pub experience: Option<([f32; 3], u32)>,
    /// Indices into the same ordered player slice supplied to tick.
    pub struck: Vec<usize>,
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

impl Dragon {
    pub fn new(seed: u64) -> Self {
        Self {
            health: 200,
            phase: Phase::Flying,
            position: [0., 89., 0.],
            velocity: [0., 0., 0.4],
            crystals: 0x3ff,
            target: [32., 91., 32.],
            age: 0,
            rng: seed ^ 0x6935ad13,
            hurt: 0,
            healing: None,
            shattered: 0,
        }
    }
    pub fn crystal_positions(seed: u64) -> [[f32; 3]; 10] {
        pillars(seed).map(|[x, y, z, _]| [x as f32 + 0.5, y as f32 + 1.8, z as f32 + 0.5])
    }
    pub fn heading(&self) -> f32 {
        (-self.velocity[0]).atan2(self.velocity[2])
    }
    pub fn head(&self) -> [f32; 3] {
        let (sin, cos) = self.heading().sin_cos();
        [
            self.position[0] - sin * 4.,
            self.position[1] + 0.4,
            self.position[2] + cos * 4.,
        ]
    }
    pub fn beam(&self, seed: u64) -> Option<[f32; 3]> {
        self.healing
            .map(|i| Self::crystal_positions(seed)[usize::from(i)])
    }
    pub fn wing_phase(&self) -> f32 {
        self.age as f32 * 0.24
    }
    pub fn hit_at(&mut self, seed: u64, point: [f32; 3], damage: u16) -> bool {
        if self.phase != Phase::Flying {
            return false;
        }
        for (i, p) in Self::crystal_positions(seed).into_iter().enumerate() {
            if self.crystals & (1 << i) != 0 && dist(p, point) < 1.2 {
                return self.shatter(i);
            }
        }
        let head = dist(point, self.head()) < 2.5;
        if head || dist(point, self.position) < 9. {
            self.hit(damage, head);
            return true;
        }
        false
    }
    fn draw(&mut self) -> u32 {
        self.rng = self
            .rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.rng >> 32) as u32
    }
    pub fn hit(&mut self, amount: u16, head: bool) -> bool {
        if self.phase != Phase::Flying || self.hurt > 0 || amount == 0 {
            return false;
        }
        let damage = if head { amount } else { amount / 4 + 1 };
        self.health = self.health.saturating_sub(damage);
        self.hurt = 10;
        if self.health == 0 {
            self.phase = Phase::Dying(0)
        }
        true
    }
    pub fn take_shattered(&mut self) -> u16 {
        std::mem::take(&mut self.shattered)
    }
    pub fn shatter(&mut self, index: usize) -> bool {
        if index >= 10 || self.crystals & (1 << index) == 0 || self.phase == Phase::Finished {
            return false;
        }
        self.crystals &= !(1 << index);
        self.shattered |= 1 << index;
        if self.healing == Some(index as u8) {
            self.healing = None;
            self.hurt = 0;
            self.hit(10, true);
        }
        true
    }
    /// Alternate patrols with low passes. A wounded dragon diverts toward a
    /// surviving crystal between passes. The existing age, target and RNG are
    /// sufficient to resume a maneuver exactly after a checkpoint.
    fn flight_target(&mut self, seed: u64, players: &[[f32; 3]]) -> [f32; 3] {
        let leg = (self.age / 80) % 4;
        if self.health < 165
            && leg.is_multiple_of(2)
            && let Some(mut crystal) = Self::crystal_positions(seed)
                .into_iter()
                .enumerate()
                .filter(|(i, _)| self.crystals & (1 << i) != 0)
                .map(|(_, p)| p)
                .min_by(|a, b| dist(*a, self.position).total_cmp(&dist(*b, self.position)))
        {
            crystal[1] += 5.;
            return crystal;
        }
        if (leg == 1 || (leg == 3 && self.crystals == 0))
            && let Some(mut target) = players
                .iter()
                .copied()
                .filter(|p| p[0].hypot(p[2]) < 90.)
                .min_by(|a, b| dist(*a, self.position).total_cmp(&dist(*b, self.position)))
        {
            target[1] = (target[1] + 1.8).clamp(50., 115.);
            return target;
        }
        let angle = (self.draw() % 360) as f32 * std::f32::consts::PI / 180.;
        let radius = 35. + (self.draw() % 20) as f32;
        [
            radius * angle.cos(),
            84. + (self.draw() % 18) as f32,
            radius * angle.sin(),
        ]
    }

    pub fn tick(&mut self, world: &mut World, players: &[[f32; 3]]) -> Outcome {
        let mut out = Outcome::default();
        if self.phase == Phase::Finished {
            return out;
        }
        self.age = self.age.wrapping_add(1);
        if let Phase::Dying(t) = self.phase {
            self.position[1] += 0.08;
            if t == 199 {
                let pos = make_exit(world, &mut out.changes);
                out.experience = Some((pos, 20_000));
                self.phase = Phase::Finished;
            } else {
                self.phase = Phase::Dying(t + 1);
            }
            return out;
        }
        self.hurt = self.hurt.saturating_sub(1);
        if self.age.is_multiple_of(10) {
            self.healing = Self::crystal_positions(world.seed())
                .iter()
                .enumerate()
                .filter(|(i, p)| {
                    self.crystals & (1 << i) != 0 && dist(**p, self.position) < 32. * 32.
                })
                .min_by(|a, b| dist(*a.1, self.position).total_cmp(&dist(*b.1, self.position)))
                .map(|(i, _)| i as u8);
            if self.healing.is_some() {
                self.health = (self.health + 1).min(200);
            }
        }
        if self.age == 1 || self.age.is_multiple_of(80) {
            self.target = self.flight_target(world.seed(), players);
        }
        let d = dist(self.position, self.target).sqrt().max(1.);
        for i in 0..3 {
            let desired = 0.82 * (self.target[i] - self.position[i]) / d;
            self.velocity[i] = self.velocity[i] * 0.92 + desired * 0.08;
            self.position[i] += self.velocity[i];
        }
        if self.age.is_multiple_of(5) {
            let [x, y, z] = self.position.map(|n| n.floor() as i32);
            for wx in x - 3..=x + 3 {
                for wy in y - 1..=y + 2 {
                    for wz in z - 3..=z + 3 {
                        if !matches!(
                            world.get(wx, wy, wz),
                            Block::Air | Block::Obsidian | Block::EndStone | Block::Bedrock
                        ) && world.set(wx, wy, wz, Block::Air)
                        {
                            out.changes.push([wx, wy, wz]);
                        }
                    }
                }
            }
            for (i, p) in players.iter().enumerate() {
                if dist(self.position, *p) < 4.5 * 4.5 {
                    out.struck.push(i);
                }
            }
        }
        out
    }
}

/// The launch exit fountain first appears after the fight. An intact egg survives re-entry.
fn make_exit(world: &mut World, changed: &mut Vec<[i32; 3]>) -> [f32; 3] {
    let y = (0..120)
        .rev()
        .find(|&y| world.get(0, y, 0) == Block::EndStone)
        .unwrap_or(64)
        + 1;
    let mut set = |x, y, z, b| {
        if world.set(x, y, z, b) {
            changed.push([x, y, z]);
        }
    };
    for x in -3..=3 {
        for z in -3..=3 {
            let d = x * x + z * z;
            if d > 12 {
                continue;
            }
            set(x, y - 1, z, Block::Bedrock);
            set(
                x,
                y,
                z,
                if d < 7 {
                    Block::EndPortal
                } else {
                    Block::Bedrock
                },
            );
        }
    }
    for dy in 0..4 {
        set(0, y + dy, 0, Block::Bedrock);
    }
    set(0, y + 4, 0, Block::DragonEgg);
    [0.5, y as f32 + 1., 0.5]
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::Generator;
    #[test]
    fn wounded_dragon_seeks_a_live_crystal_and_alternates_patrol_with_low_passes() {
        let mut d = Dragon::new(7);
        let crystals = Dragon::crystal_positions(7);
        d.health = 120;
        d.position = crystals[1];
        let players = [[18., 70., 0.], [110., 60., 0.]];
        let goal = d.flight_target(7, &players);
        assert_eq!(goal, [crystals[1][0], crystals[1][1] + 5., crystals[1][2]]);
        d.shatter(1);
        assert_ne!(d.flight_target(7, &players), goal);
        d.age = 80;
        assert_eq!(d.flight_target(7, &players), [18., 71.8, 0.]);
        assert!(d.flight_target(7, &[])[1] >= 84.);

        d.age = 240;
        assert!(d.flight_target(7, &players)[1] >= 84.);
        d.crystals = 0;
        assert_eq!(d.flight_target(7, &players), [18., 71.8, 0.]);
    }

    #[test]
    fn crystal_damage_death_and_reward_are_authoritative_and_once_only() {
        let mut world = World::with_generator(1, Generator::End);
        let mut d = Dragon::new(1);
        d.position = Dragon::crystal_positions(1)[0];
        d.health = 150;
        for _ in 0..10 {
            d.tick(&mut world, &[[0., 65., 0.]]);
        }
        assert_eq!(d.health, 151);
        assert!(d.shatter(0));
        assert!(!d.shatter(0));
        assert_eq!(d.health, 141);
        for _ in 0..10 {
            d.tick(&mut world, &[[0., 65., 0.]]);
        }
        assert!(d.hit(200, true));
        let mut xp = 0;
        for _ in 0..400 {
            xp += d
                .tick(&mut world, &[[0., 65., 0.]])
                .experience
                .map_or(0, |x| x.1);
        }
        assert_eq!(xp, 20000);
        assert_eq!(d.phase, Phase::Finished);
        assert!((50..100).any(|y| world.get(0, y, 0) == Block::DragonEgg));
    }
}
