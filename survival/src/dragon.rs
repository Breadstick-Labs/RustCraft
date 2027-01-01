//! Server-owned flight, healing crystals and the return to the End.
pub(crate) mod attacks;
mod exit;
mod refight;
pub(crate) use refight::Burst;
use rustcraft_voxel::{Block, World, realms::pillars};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Phase {
    Flying,
    Dying(u16),
    Finished,
}

/// The exact contact determines both the damage criterion and which
/// delayed crystal explosion, if any, belongs to the attacker.
pub(crate) enum Contact {
    Dragon,
    Crystal([f32; 3]),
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
    #[serde(default, deserialize_with = "refight::restore")]
    rematch: Option<refight::Rematch>,
}

#[derive(Debug, Default)]
pub struct Outcome {
    pub changes: Vec<[i32; 3]>,
    /// World-space position and uncollected experience points.
    pub experience: Option<([f32; 3], u32)>,
    /// Indices into the same ordered player slice supplied to tick.
    pub struck: Vec<usize>,
    pub(crate) bursts: Vec<Burst>,
    pub(crate) respawned: bool,
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

impl Dragon {
    // An egg creates a hovering dragon without crystals or a link to
    // the island fight. Persist its anchor and advance only its own clock.
    pub(crate) fn summoned(seed: u64, position: [f32; 3]) -> Self {
        Self {
            position,
            target: position,
            crystals: 0,
            velocity: [0., 0., 0.],
            ..Self::new(seed)
        }
    }

    pub(crate) fn hover(&mut self) -> bool {
        self.age = self.age.wrapping_add(1);
        self.hurt = self.hurt.saturating_sub(1);
        match self.phase {
            Phase::Dying(t) if t >= 199 => false,
            Phase::Dying(t) => {
                self.position[1] += 0.1;
                self.phase = Phase::Dying(t + 1);
                true
            }
            Phase::Flying => {
                // Small horizontal corrections around the original hover point.
                let angle = (self.age % 160) as f32 * std::f32::consts::TAU / 160.;
                let (x, z) = angle.sin_cos();
                self.velocity = [x * 0.032, 0., z * 0.032];
                self.position = [
                    self.target[0] + 0.8 * (1. - z),
                    self.target[1],
                    self.target[2] + x * 0.8,
                ];
                true
            }
            Phase::Finished => false,
        }
    }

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
            rematch: None,
        }
    }
    /// Render a scripted flying pose without advancing a live encounter,
    /// choosing targets, breaking terrain or placing island crystals.
    #[cfg(feature = "studio")]
    pub fn staged(seed: u64, position: [f32; 3], velocity: [f32; 3], age: u64) -> Self {
        Self {
            position,
            velocity,
            age,
            crystals: 0,
            ..Self::new(seed)
        }
    }

    pub fn crystal_positions(seed: u64) -> [[f32; 3]; 10] {
        pillars(seed).map(|[x, y, z, _]| [x as f32 + 0.5, y as f32 + 1.8, z as f32 + 0.5])
    }
    const PERCH: [f32; 3] = [0.5, rustcraft_voxel::realms::EXIT[1] as f32 + 3., 0.5];

    /// Reuse the saved flight clock and target. A dragon still approaching
    /// the fountain remains vulnerable to arrows until it actually lands.
    fn landing(&self) -> bool {
        self.target[1] == Self::PERCH[1] && dist(self.target, Self::PERCH) < 0.0625
    }

    pub(crate) fn perched(&self) -> bool {
        self.phase == Phase::Flying && self.landing() && dist(self.position, Self::PERCH) < 1.
    }

    pub fn heading(&self) -> f32 {
        if self.perched() && self.target != Self::PERCH {
            // The last eighth-block of the landing waypoint records which
            // way the stationary head is facing, without moving the body.
            return (Self::PERCH[0] - self.target[0]).atan2(self.target[2] - Self::PERCH[2]);
        }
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
    pub fn hurt_flash(&self) -> bool {
        match self.phase {
            Phase::Flying => self.hurt > 0,
            // Flight timers stop during the longer ascent.
            Phase::Dying(t) => t < u16::from(self.hurt),
            Phase::Finished => false,
        }
    }

    pub fn wing_phase(&self) -> f32 {
        self.age as f32 * 0.24
    }
    pub fn hit_at(&mut self, seed: u64, point: [f32; 3], damage: u16) -> bool {
        self.strike(seed, point, damage).is_some()
    }

    pub(crate) fn strike(&mut self, seed: u64, point: [f32; 3], damage: u16) -> Option<Contact> {
        if self.phase == Phase::Finished
            && let Some(at) = self.break_summoner(point)
        {
            return Some(Contact::Crystal(at));
        }
        if matches!(self.phase, Phase::Dying(_))
            || self.phase == Phase::Finished && self.crystals == 0
        {
            return None;
        }
        for (i, p) in Self::crystal_positions(seed).into_iter().enumerate() {
            if self.crystals & (1 << i) != 0 && dist(p, point) < 1.2 {
                return self.shatter(i).then_some(Contact::Crystal(p));
            }
        }
        if self.phase != Phase::Flying {
            return None;
        }
        let head = dist(point, self.head()) < 2.5;
        if head || dist(point, self.position) < 9. {
            self.hit(damage, head);
            return Some(Contact::Dragon);
        }
        None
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
        if index >= 10 || self.crystals & (1 << index) == 0 || self.restoring_spike(index) {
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
    fn flight_target(&mut self, world: &World, players: &[[f32; 3]]) -> [f32; 3] {
        let leg = (self.age / 80) % 4;
        if self.health < 165
            && leg.is_multiple_of(2)
            && let Some(mut crystal) = Self::crystal_positions(world.seed())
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
            target[1] = (target[1] + 1.8).clamp(50., (world.max_y() - 13) as f32);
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
        self.tick_with_griefing(world, players, true)
    }

    pub(crate) fn tick_with_griefing(
        &mut self,
        world: &mut World,
        players: &[[f32; 3]],
        mob_griefing: bool,
    ) -> Outcome {
        let mut out = Outcome::default();
        if self.phase == Phase::Finished {
            self.renew(world, players, &mut out);
            return out;
        }
        self.age = self.age.wrapping_add(1);
        if let Phase::Dying(t) = self.phase {
            if t < 200 {
                self.position[1] += 0.08;
            }
            if t < 199 {
                self.phase = Phase::Dying(t + 1);
            } else if t == 199 || self.age.is_multiple_of(20) {
                if let Some(reward) = self.victory(world, players, &mut out) {
                    out.experience = Some(reward);
                    self.phase = Phase::Finished;
                } else {
                    // Even an entirely obstructed island must not destroy
                    // storage. Retry once per second until a site is free.
                    self.phase = Phase::Dying(200);
                }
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
            self.target = if matches!((self.age / 80) % 10, 7 | 8) && !players.is_empty() {
                if self.perched() {
                    self.target
                } else {
                    Self::PERCH
                }
            } else {
                self.flight_target(world, players)
            };
        }
        if self.perched() {
            self.velocity = [0.; 3];
        } else {
            let d = dist(self.position, self.target).sqrt().max(1.);
            for i in 0..3 {
                let desired = 0.82 * (self.target[i] - self.position[i]) / d;
                self.velocity[i] = self.velocity[i] * 0.92 + desired * 0.08;
                self.position[i] += self.velocity[i];
            }
        }
        if self.age.is_multiple_of(5) && mob_griefing {
            let [x, y, z] = self.position.map(|n| n.floor() as i32);
            for wx in x - 3..=x + 3 {
                for wy in y - 1..=y + 2 {
                    for wz in z - 3..=z + 3 {
                        let block = world.get(wx, wy, wz);
                        if !block.is_air()
                            && !crate::encounter::boss_immune(block)
                            && !matches!(
                                block,
                                Block::Obsidian
                                    | Block::CryingObsidian
                                    | Block::EndStone
                                    | Block::IronBars
                            )
                            && block.anchor_charges().is_none()
                            && world.set(wx, wy, wz, Block::Air)
                        {
                            out.changes.push([wx, wy, wz]);
                        }
                    }
                }
            }
        }
        if self.age.is_multiple_of(5) {
            for (i, p) in players.iter().enumerate() {
                if self.contact(*p).is_some() {
                    out.struck.push(i);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::Generator;

    #[test]
    fn dragon_contact_still_hits_players_and_spares_protected_terrain() {
        use Block::*;
        let protected = [
            Bedrock,
            MovingPiston,
            EndPortal,
            EndPortalFrameWest,
            EndGateway,
            ReinforcedDeepslate,
            Barrier,
            Light6,
            CommandBlock2,
            ChainCommandBlock,
            RepeatingCommandBlock,
            Jigsaw5,
            StructureLoad,
            TestAccept,
            TestRunning,
            Obsidian,
            CryingObsidian,
            EndStone,
            IronBars,
            RespawnAnchor4,
        ];
        for enabled in [false, true] {
            let mut w = World::with_generator(73, Generator::Void);
            let mut dragon = Dragon::new(w.seed());
            dragon.position = [8.5, 89.5, 8.5];
            dragon.target = dragon.position;
            dragon.age = 4;
            let cell = |i: usize| (5 + i as i32 % 7, 5 + i as i32 / 7);
            for (i, block) in protected.into_iter().enumerate() {
                let (x, z) = cell(i);
                w.set(x, 89, z, block);
            }
            w.set(8, 89, 8, Stone);
            let result = dragon.tick_with_griefing(&mut w, &[[8.5, 88.5, 8.5]], enabled);
            assert_eq!(result.struck, [0]);
            assert_eq!(
                result.changes.as_slice(),
                enabled.then_some([8, 89, 8]).as_slice()
            );
            for (i, block) in protected.into_iter().enumerate() {
                let (x, z) = cell(i);
                assert_eq!(w.get(x, 89, z), block);
            }
        }
    }

    #[test]
    fn wounded_dragon_seeks_a_live_crystal_and_alternates_patrol_with_low_passes() {
        let world = World::with_generator(7, Generator::End);
        let mut d = Dragon::new(7);
        let crystals = Dragon::crystal_positions(7);
        d.health = 120;
        d.position = crystals[1];
        let players = [[18., 70., 0.], [110., 60., 0.]];
        let goal = d.flight_target(&world, &players);
        assert_eq!(goal, [crystals[1][0], crystals[1][1] + 5., crystals[1][2]]);
        d.shatter(1);
        assert_ne!(d.flight_target(&world, &players), goal);
        d.age = 80;
        assert_eq!(d.flight_target(&world, &players), [18., 71.8, 0.]);
        assert!(d.flight_target(&world, &[])[1] >= 84.);

        let tower = [[0., 245., 0.]];
        assert_eq!(d.flight_target(&world, &tower)[1], 115.);
        let tall = World::with_generator(7, Generator::TallEnd);
        assert_eq!(d.flight_target(&tall, &tower)[1], 243.);

        d.age = 240;
        assert!(d.flight_target(&world, &players)[1] >= 84.);
        d.crystals = 0;
        assert_eq!(d.flight_target(&world, &players), [18., 71.8, 0.]);
    }

    #[test]
    fn dragon_lands_at_the_fountain_and_resumes_flight_across_a_save() {
        let mut world = World::with_generator(1, Generator::End);
        let mut d = Dragon::new(1);
        d.age = 559;
        d.position = Dragon::PERCH;
        let players = [[10., 66., 0.]];
        d.tick(&mut world, &players);
        assert!(d.perched());
        let mut d: Dragon = serde_json::from_slice(&serde_json::to_vec(&d).unwrap()).unwrap();
        assert!(d.perched());
        assert!(d.hit_at(1, d.position, 0));
        assert_eq!(d.health, 200);
        assert!(d.hit_at(1, d.position, 8));
        assert!(d.health < 200);
        d.age = 719;
        d.tick(&mut world, &players);
        assert!(!d.perched());
        assert_ne!(d.position, Dragon::PERCH);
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
        let mut rewards = Vec::new();
        for _ in 0..400 {
            if let Some(reward) = d.tick(&mut world, &[[0., 65., 0.]]).experience {
                rewards.push(reward);
            }
        }
        assert_eq!(rewards.len(), 1);
        let ([x, y, z], xp) = rewards[0];
        assert_eq!(xp, 12_000);
        assert_eq!(d.phase, Phase::Finished);
        assert!((50.0..100.0).contains(&y));
        assert_eq!(
            world.get(x.floor() as i32, y as i32 + 3, z.floor() as i32),
            Block::DragonEgg
        );
    }
}
