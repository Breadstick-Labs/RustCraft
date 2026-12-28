//! Shared End progression. Each dimension owns one encounter, including its in-flight projectiles.
use crate::{
    Stack,
    dragon::{
        Dragon, Phase,
        attacks::{Attack, Battle},
    },
    eyes::{FlyingEye, InsertResult, PortalEyes},
    life::{Aim, Cell, Collected, Command, Creature, Explorer, Life, Point},
};
use rustcraft_voxel::{Block, World, shape};
use serde::{Deserialize, Serialize};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ending {
    #[default]
    Unseen,
    Reading,
    Seen,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Reward {
    pub at: Point,
    pub xp: u32,
    #[serde(default)]
    expires: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    victim: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    current_velocity: Option<Point>,
}

// Half-block orbs lose buoyancy when the current no longer reaches
// eye height. Use the cell's own volume and require a full floor.
fn shallow_bed(world: &World, at: Point) -> Option<f32> {
    let [x, y, z] = at.map(|a| a.floor() as i32);
    let water = world.loaded_block([x, y, z])?;
    if !water.is_water() || water.is_bubble_column() {
        return None;
    }
    let height = water.fluid()?.height(world.loaded_block([x, y + 1, z])?);
    let below = world.loaded_block([x, y - 1, z])?;
    (y as f32 + height <= at[1] + 0.425 && shape::full_face(below, [0, -1, 0])).then_some(y as f32)
}

// A rolling orb at the mouth of the stream can still overlap the last
// wet cell. Only follow a loaded, level exit while the trailing edge is wet.
fn trailing_edge(world: &World, at: Point, velocity: Point) -> Option<Point> {
    if velocity[1] != 0. || (velocity[0] == 0. && velocity[2] == 0.) {
        return None;
    }
    let [x, y, z] = at.map(|a| a.floor() as i32);
    if at[1] != y as f32
        || world.loaded_block([x, y, z])? != Block::Air
        || !shape::full_face(world.loaded_block([x, y - 1, z])?, [0, -1, 0])
    {
        return None;
    }
    let speed = velocity[0].hypot(velocity[2]);
    let edge = [
        at[0] - 0.25 * (velocity[0] / speed),
        at[1],
        at[2] - 0.25 * (velocity[2] / speed),
    ];
    shallow_bed(world, edge).map(|_| edge)
}

impl Reward {
    /// An orb is positioned at its center. Follow the loaded current or
    /// rise through still water until that center reaches the waterline.
    /// Keep the same reward, expiry and victim throughout the movement.
    fn drift(&mut self, world: &World) {
        let mut velocity = self.current_velocity.unwrap_or_default();
        let sample = trailing_edge(world, self.at, velocity).unwrap_or(self.at);
        let Some(water) = world.loaded_water_contact(sample, 0.) else {
            if self.current_velocity.is_some()
                && world
                    .loaded_block(self.at.map(|v| v.floor() as i32))
                    .is_some()
            {
                self.current_velocity = None;
            }
            return;
        };
        // Measured from rest at 20 Hz. Current acts before horizontal drag
        // and motion. The remaining momentum decays after each step.
        for (speed, flow) in velocity.iter_mut().zip(water.flow) {
            *speed += flow * 0.014;
        }
        let bed = if water.flow[1] == 0. && water.flow != [0.; 3] {
            shallow_bed(world, sample)
        } else {
            None
        };
        let mut grounded = false;
        if let Some(floor) = bed {
            velocity[1] -= 0.03;
            if self.at[1] + velocity[1] < floor {
                // Rebound on arrival, then stay on the bed under gravity.
                velocity[1] = if self.at[1] > floor {
                    -0.4 * velocity[1]
                } else {
                    0.
                };
                self.at[1] = floor;
                grounded = true;
            }
        } else {
            velocity[1] += 0.0005;
            velocity[0] *= 0.99;
            velocity[2] *= 0.99;
        }
        let direction = velocity;
        for (axis, speed) in velocity.iter_mut().enumerate() {
            if *speed == 0. || (grounded && axis == 1) {
                continue;
            }
            // A blocked axis must not prevent motion along the waterline.
            let mut next = self.at;
            next[axis] += *speed;
            if world.loaded_medium(next).is_water()
                || (grounded && trailing_edge(world, next, direction).is_some())
            {
                self.at = next;
                *speed *= if grounded { 0.98 * 0.6 } else { 0.98 };
            } else {
                *speed = 0.;
            }
        }
        self.current_velocity = (velocity != [0.; 3]).then_some(velocity);
    }
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct Encounter {
    pub dragon: Option<Dragon>,
    portal: Option<PortalEyes>,
    eyes: Vec<FlyingEye>,
    rewards: Vec<Reward>,
    sequence: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    battle: Option<Battle>,
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "load_summons"
    )]
    pub(crate) summons: Vec<Dragon>,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct View {
    pub dragon: Option<Dragon>,
    pub eyes: Vec<Point>,
    pub filled: Vec<Cell>,
    pub rewards: Vec<Point>,
    #[serde(default)]
    pub raid: Option<RaidView>,
    #[serde(default, deserialize_with = "load_summons")]
    pub summons: Vec<Dragon>,
}

/// The entire u16 range represents an empty to full meter. A win
/// always has an empty meter and carries no additional data.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum RaidView {
    Ongoing(u16),
    TwoLeft(u16),
    OneLeft(u16),
    Victory,
    Defeat(u16),
}

impl RaidView {
    pub fn fraction(self) -> f32 {
        let fill = match self {
            Self::Ongoing(n) | Self::TwoLeft(n) | Self::OneLeft(n) | Self::Defeat(n) => n,
            Self::Victory => 0,
        };
        f32::from(fill) / f32::from(u16::MAX)
    }
}

fn distance(a: Point, b: Point) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum()
}

const SUMMON_LIMIT: usize = 16;

fn load_summons<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Vec<Dragon>, D::Error> {
    let v = Vec::<Dragon>::deserialize(de)?;
    if v.len() > SUMMON_LIMIT
        || v.iter().any(|d| {
            d.crystals != 0
                || d.health > 200
                || d.position.iter().any(|v| !v.is_finite())
                || !matches!(
                    (d.phase, d.health),
                    (Phase::Flying, 1..=200) | (Phase::Dying(0..=199), 0)
                )
        })
    {
        return Err(serde::de::Error::custom("invalid summoned dragon"));
    }
    Ok(v)
}

impl Encounter {
    pub(crate) fn dragons(&self) -> impl Iterator<Item = &Dragon> {
        self.dragon.iter().chain(&self.summons)
    }

    pub(crate) fn strike_dragon(
        &mut self,
        seed: u64,
        point: Point,
        damage: u16,
        arrow: bool,
    ) -> bool {
        // Only the island boss can land. A summoned dragon can hover
        // at the same coordinates, even in another dimension.
        self.dragon.as_mut().is_some_and(|d| {
            let n = if arrow && d.perched() { 0 } else { damage };
            d.hit_at(seed, point, n)
        }) || self
            .summons
            .iter_mut()
            .any(|d| d.hit_at(seed, point, damage))
    }

    pub(crate) fn summon(&mut self, seed: u64, pos: Point) -> bool {
        if self.summons.len() >= SUMMON_LIMIT {
            return false;
        }
        self.summons.push(Dragon::summoned(seed, pos));
        true
    }

    fn tick_summons(&mut self, players: &[Point], time: u64) {
        self.summons.retain_mut(|d| {
            if !players.iter().any(|&p| distance(p, d.position) < 96. * 96.) || d.hover() {
                return true;
            }
            // A non-island dragon never owns the exit, trophy or first-clear bonus.
            self.rewards.push(Reward {
                at: d.position,
                xp: 500,
                expires: Some(time.saturating_add(6000)),
                victim: None,
                current_velocity: None,
            });
            false
        });
    }

    pub(crate) fn filled_frame(&self, p: Cell) -> bool {
        self.portal.as_ref().is_some_and(|portal| portal.filled(p))
    }

    pub(crate) fn creature_xp(kind: Creature, seed: u64) -> u32 {
        use Creature::*;
        match kind {
            Villager | WanderingTrader | SnowGolem | IronGolem | CopperGolem | Creaking | Allay
            | Bat => 0,
            SulfurCube => 1 + (crate::environment::mix(seed) & 1) as u32,
            Endermite | Vex => 3,
            Blaze | Breeze | ElderGuardian | Evoker | Guardian => 10,
            PiglinBrute | Ravager => 20,
            Wither => 50,
            k if k.monster() && !matches!(k, CamelHusk | ZombieHorse | ZombieNautilus) => 5,
            _ => 1 + (crate::environment::mix(seed) % 3) as u32,
        }
    }

    pub(crate) fn creature_reward(&mut self, id: u64, xp: u32, at: Point, time: u64) {
        if xp > 0 {
            self.drop_experience(xp, at, time);
            self.rewards.last_mut().unwrap().victim = Some(id);
        }
    }

    /// A death may share a cell and tick with other deaths and mined ore.
    pub(crate) fn consume_creature_reward(&mut self, id: u64) -> Option<u32> {
        let index = self.rewards.iter().position(|r| r.victim == Some(id))?;
        Some(self.rewards.remove(index).xp)
    }

    pub(crate) fn drop_experience(&mut self, xp: u32, at: Point, time: u64) {
        if xp > 0 {
            self.rewards.push(Reward {
                at,
                xp,
                expires: Some(time.saturating_add(6000)),
                victim: None,
                current_velocity: None,
            });
        }
    }
    pub fn view(&self, feet: Point) -> View {
        let close = |p: Point| distance(p, feet) < 96.0_f32.powi(2);
        View {
            dragon: self.dragon.clone(),
            summons: self
                .summons
                .iter()
                .filter(|d| close(d.position))
                .cloned()
                .collect(),
            raid: None,
            eyes: self
                .eyes
                .iter()
                .map(|e| e.position)
                .filter(|p| close(*p))
                .collect(),
            filled: self
                .portal
                .iter()
                .flat_map(PortalEyes::positions)
                .copied()
                .filter(|p| close(p.map(|v| v as f32)))
                .take(128)
                .collect(),
            rewards: self
                .rewards
                .iter()
                .map(|r| r.at)
                .filter(|p| close(*p))
                .collect(),
        }
    }
}

impl Life {
    pub(super) fn forget_frame(&mut self, p: Cell) {
        if let Some(portal) = &mut self.encounter.portal {
            portal.forget(p);
        }
    }

    pub(crate) fn encounter_tick(&mut self, w: &mut World, players: &[Point], targets: &[Point]) {
        self.encounter_players(w, players, targets, &[]);
    }

    pub(crate) fn encounter_players(
        &mut self,
        w: &mut World,
        players: &[Point],
        targets: &[Point],
        owners: &[u64],
    ) {
        if players.is_empty() {
            self.encounter.battle = None;
            self.exhale(None);
            return;
        }
        self.encounter.tick_summons(players, self.time);
        if let Some(portal) = &mut self.encounter.portal {
            portal.reconcile(w);
        } else if w.generator().structures() {
            self.encounter.portal = Some(PortalEyes::for_world(w));
        }
        if w.generator().is_end() {
            let dragon = self
                .encounter
                .dragon
                .get_or_insert_with(|| Dragon::new(w.seed()));
            let shattered = dragon.take_shattered();
            let observers = if dragon.phase != Phase::Flying {
                players
            } else {
                targets
            };
            let outcome = dragon.tick(w, observers);
            let victory = dragon.victories();
            if dragon.phase != Phase::Flying
                || self.rules.difficulty == crate::Difficulty::Peaceful
                || targets.is_empty()
            {
                self.encounter.battle = None;
                self.exhale(None);
            } else {
                let attack = self
                    .encounter
                    .battle
                    .get_or_insert_with(Battle::default)
                    .step(
                        dragon,
                        w,
                        self.time,
                        targets,
                        owners,
                        shattered.count_ones() as u8,
                    );
                match attack {
                    Attack::Wait => (),
                    Attack::Fire(from, to) => self.cast_dragon_fireball(from, to),
                    Attack::Breath(p) => self.exhale(p),
                }
            }
            if shattered != 0 {
                for (i, p) in Dragon::crystal_positions(w.seed()).into_iter().enumerate() {
                    if shattered & (1 << i) != 0 {
                        self.crystal_blast(w, p);
                    }
                }
            }
            for burst in outcome.bursts {
                self.ritual_blast(w, burst);
            }
            for cell in outcome.changes {
                self.reconcile_cell(w, cell);
                self.environment.mark(cell);
            }
            if let Some((at, xp)) = outcome.experience {
                self.open_gateway(w, victory, players);
                for i in 0..20 {
                    let angle = i as f32 * std::f32::consts::TAU / 20.;
                    self.encounter.rewards.push(Reward {
                        at: [at[0] + angle.cos() * 4., at[1], at[2] + angle.sin() * 4.],
                        xp: xp / 20,
                        expires: None,
                        victim: None,
                        current_velocity: None,
                    });
                }
            }
        }
        self.encounter.rewards.retain_mut(|orb| {
            if orb.expires.is_some_and(|t| self.time >= t) {
                return false;
            }
            if let Some(target) = players
                .iter()
                .min_by(|a, b| distance(**a, orb.at).total_cmp(&distance(**b, orb.at)))
            {
                let d = distance(*target, orb.at).sqrt();
                if (0.1..8.).contains(&d) {
                    orb.current_velocity = None;
                    for (coordinate, goal) in orb.at.iter_mut().zip(target) {
                        *coordinate += (goal - *coordinate) * (1. - d / 8.) * 0.2 / d;
                    }
                } else if d >= 8. {
                    // Existing player attraction takes priority near a collector.
                    orb.drift(w);
                }
            }
            true
        });
        let mut drops = Vec::new();
        self.encounter.eyes.retain_mut(|e| {
            if !e.tick() {
                return true;
            }
            if e.recoverable {
                drops.push((e.position, 381));
            }
            false
        });
        for (p, id) in drops {
            self.drop_stack(p, Stack::one(id));
        }
    }
    pub(crate) fn encounter_actor(&mut self, actor: &mut Explorer, feet: Point) {
        if actor.vitals.health == 0 {
            return;
        }
        self.collect_experience(actor, feet);
    }

    pub(crate) fn collect_experience(&mut self, actor: &mut Explorer, feet: Point) {
        self.encounter.rewards.retain(|reward| {
            if distance(feet, reward.at) < 9. {
                actor.gear.gain(reward.xp);
                self.receipts.record(
                    self.time,
                    actor.owner,
                    reward.at,
                    feet,
                    Collected::Experience(reward.xp),
                );
                false
            } else {
                true
            }
        });
    }
    pub(crate) fn encounter_act(
        &mut self,
        w: &mut World,
        actor: &mut Explorer,
        aim: Aim,
        cmd: Option<Command>,
    ) -> bool {
        let item = actor.pack.items.belt[aim.slot].map_or(0, |s| s.id);
        let origin = [aim.feet[0], aim.feet[1] + 1.62, aim.feet[2]];
        if matches!(cmd, Some(Command::Use | Command::Attack))
            && let Some((p, _)) = aim.hit
            && w.get(p[0], p[1], p[2]) == Block::DragonEgg
        {
            let mut r = w.seed() ^ self.time ^ self.encounter.sequence;
            for _ in 0..128 {
                r = r.wrapping_mul(6364136223846793005).wrapping_add(1);
                let q = [
                    p[0] + ((r >> 24) % 31) as i32 - 15,
                    p[1] + ((r >> 40) % 15) as i32 - 7,
                    p[2] + ((r >> 8) % 31) as i32 - 15,
                ];
                if (w.min_y() + 1..w.max_y() - 1).contains(&q[1])
                    && w.get(q[0], q[1], q[2]) == Block::Air
                {
                    self.encounter.sequence = self.encounter.sequence.wrapping_add(1);
                    self.change(w, p, Block::Air);
                    self.change(w, q, Block::DragonEgg);
                    break;
                }
            }
            return true;
        }
        match cmd {
            Some(Command::Use) if item == 724 && w.generator().is_end() => {
                self.place_end_crystal(w, actor, aim);
                true
            }
            Some(Command::Use) if item == 381 && w.generator().is_overworld() => {
                if let Some((p, _)) = aim.hit
                    && w.get(p[0], p[1], p[2]) == Block::EndPortalFrame
                {
                    let portal = self
                        .encounter
                        .portal
                        .get_or_insert_with(|| PortalEyes::for_world(w));
                    match portal.insert(w, p) {
                        InsertResult::Invalid | InsertResult::Duplicate => return true,
                        InsertResult::Opened([x, y, z]) => {
                            for dx in -1..=1 {
                                for dz in -1..=1 {
                                    self.environment.mark([x + dx, y, z + dz]);
                                }
                            }
                        }
                        InsertResult::Added => {}
                    }
                } else if w.generator().structures() && self.encounter.eyes.len() < 64 {
                    self.encounter.sequence = self.encounter.sequence.wrapping_add(1);
                    self.encounter.eyes.push(FlyingEye::toward(
                        w.generator(),
                        w.seed(),
                        origin,
                        self.encounter.sequence,
                    ));
                } else {
                    return true;
                }
                actor.journal.use_item(item);
                crate::inventory::take_one(&mut actor.pack.items.belt[aim.slot]);
                true
            }
            Some(Command::Attack)
                if self.encounter.dragon.is_some() || !self.encounter.summons.is_empty() =>
            {
                let damage = u16::from(actor.contact_damage(
                    item,
                    self.time,
                    actor.pack.items.belt[aim.slot].map_or(0, |s| s.spells().level(16)),
                    false,
                ));
                for step in 1..=24 {
                    let p =
                        std::array::from_fn(|i| origin[i] + aim.direction[i] * step as f32 / 6.);
                    let [x, y, z] = p.map(|v| v.floor() as i32);
                    if w.get(x, y, z).is_solid() {
                        break;
                    }
                    if self.encounter.strike_dragon(w.seed(), p, damage, false) {
                        actor.record_attack(self.time);
                        if actor.mode != crate::progress::Mode::Creative {
                            crate::wear_on_hit(&mut actor.pack.items.belt[aim.slot], self.time);
                        }
                        return true;
                    }
                }
                false
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CraftGrid, Inventory, progress::Mode, travel::Dimension};
    use rustcraft_voxel::{Generator, portals};

    #[test]
    fn orb_drift_stops_at_solid_parts_and_does_not_generate_a_neighbor() {
        let mut world = World::new(42);
        world.set(1, 110, 1, Block::WetUpperSlab);
        world.set(14, 110, 0, Block::Water);
        world.set(15, 110, 0, Block::FlowingWater);
        let mut encounter = Encounter::default();
        for at in [[1.5, 110.4999, 1.5], [15.99, 110., 0.5], [16.5, 110., 0.5]] {
            encounter.drop_experience(3, at, 0);
            let orb = encounter.rewards.last_mut().unwrap();
            for _ in 0..20 {
                orb.drift(&world);
            }
            if at[0] == 15.99 {
                assert_eq!(orb.at[0], at[0]);
                assert!(orb.at[1] > at[1]);
            } else {
                assert_eq!(orb.at, at);
            }
            assert_eq!(world.loaded_count(), 1);
        }
    }

    #[test]
    fn a_shallow_current_rolls_an_orb_only_onto_a_loaded_supported_exit() {
        for exit in [
            None,
            Some((Block::Stone, Block::Stone)),
            Some((Block::Air, Block::Air)),
            Some((Block::Air, Block::Stone)),
        ] {
            let mut world = World::new(42);
            for x in 8..16 {
                world.set(x, 109, 2, Block::Stone);
                world.set(x, 110, 2, Block::water((x - 8) as u8));
                for z in [1, 3] {
                    world.set(x, 110, z, Block::Stone);
                }
            }
            if let Some((block, floor)) = exit {
                world.set(16, 110, 2, block);
                world.set(16, 109, 2, floor);
            }
            let mut encounter = Encounter::default();
            encounter.drop_experience(5, [9.5, 110., 2.5], 0);
            let mut orb = encounter.rewards.pop().unwrap();
            let columns = world.loaded_count();
            let open = exit == Some((Block::Air, Block::Stone));
            // Java 26.4. Save both at touchdown and across the mouth.
            for tick in 1..=100 {
                orb.drift(&world);
                if matches!(tick, 24 | 95) {
                    orb = serde_json::from_slice(&serde_json::to_vec(&orb).unwrap()).unwrap();
                }
                let (dx, rise) = match tick {
                    25 => (3.51749, 0.03253),
                    60 => (5.36405, 0.),
                    100 if open => (6.72327, 0.),
                    _ => continue,
                };
                assert!(
                    (orb.at[0] - 9.5 - dx).abs() < 0.001,
                    "{tick} {exit:?} {:?}",
                    orb.at
                );
                assert!(
                    (orb.at[1] - 110. - rise).abs() < 0.001,
                    "{tick} {exit:?} {:?}",
                    orb.at
                );
            }
            assert_eq!(orb.xp, 5);
            assert_eq!(world.loaded_count(), columns);
            if !open {
                assert!((15.9..16.).contains(&orb.at[0]), "{exit:?} {:?}", orb.at);
            }
        }
    }

    #[test]
    fn legacy_rewards_begin_at_rest_and_keep_their_credit_after_drift() {
        let saved = r#"{"at":[1.5,110,1.5],"xp":5,"expires":125,"victim":9}"#;
        let mut orb: Reward = serde_json::from_str(saved).unwrap();
        assert!(orb.current_velocity.is_none());
        let mut world = World::new(42);
        world.set(1, 110, 1, Block::Water);
        orb.drift(&world);
        let mut resumed: Reward =
            serde_json::from_slice(&serde_json::to_vec(&orb).unwrap()).unwrap();
        assert_eq!(resumed.current_velocity, orb.current_velocity);
        assert!(resumed.current_velocity.is_some());
        world.set(1, 110, 1, Block::Air);
        resumed.drift(&world);
        assert!(resumed.current_velocity.is_none());
        assert_eq!(
            (resumed.xp, resumed.expires, resumed.victim),
            (5, Some(125), Some(9))
        );
    }

    #[test]
    fn only_an_orb_transfer_emits_a_collection_even_across_a_level_boundary() {
        let (mut life, mut actor) = (Life::default(), Explorer::default());
        let feet = [0., 100., 0.];
        life.time = 24;
        actor.gear.gain(7);
        assert_eq!(actor.gear.levels, 1);
        assert!(life.collections(&actor, feet).is_empty());
        for xp in [1, 2, 7] {
            life.encounter.drop_experience(xp, feet, life.time);
        }
        life.encounter_actor(&mut actor, [3., 100., 0.]);
        assert!(life.collections(&actor, feet).is_empty());
        life.encounter_actor(&mut actor, feet);
        life.encounter_actor(&mut actor, feet);
        assert_eq!(actor.gear.levels, 2);
        assert_eq!(
            life.collections(&actor, feet)
                .iter()
                .map(|e| e.kind)
                .collect::<Vec<_>>(),
            [1, 2, 7].map(Collected::Experience)
        );
    }

    #[test]
    fn a_saved_crystal_break_bursts_once_beyond_the_old_contact_range() {
        use crate::Difficulty;
        for (difficulty, health) in [
            (Difficulty::Peaceful, 20),
            (Difficulty::Easy, 12),
            (Difficulty::Normal, 6),
            (Difficulty::Hard, 0),
        ] {
            let mut life = Life::default();
            life.rules.difficulty = difficulty;
            let mut world = World::with_generator(64, Generator::End);
            let mut dragon = Dragon::new(64);
            let [x, y, z] = Dragon::crystal_positions(64)[0].map(|v| v.floor() as i32);
            let feet = [x as f32 + 0.5, y as f32 + 0.5, z as f32 + 9.5];
            for dz in 0..=9 {
                for dy in 0..=2 {
                    world.set(x, y + dy, z + dz, Block::Air);
                }
            }
            assert!(dragon.shatter(0));
            assert!(!dragon.shatter(0));
            life.encounter.dragon = Some(dragon);
            life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            life.tick(&mut world, &[feet]);
            assert_eq!(life.blasts().len(), 1);
            let blast = &life.blasts()[0];
            assert_eq!(blast.at, [x, y, z]);
            assert_eq!(blast.origin(), Dragon::crystal_positions(64)[0]);
            assert_eq!(blast.power, 6.);
            assert_eq!(blast.damage(&mut world, feet), 14);
            assert_eq!(world.get(x, y, z), Block::Air);
            let mut actor = Explorer::default();
            life.tick_actor(&mut world, &mut actor, feet, false);
            assert_eq!(actor.vitals.health, health, "{difficulty:?}");
            life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            life.tick(&mut world, &[feet]);
            assert!(life.blasts().is_empty());
        }
    }

    #[test]
    fn a_broken_crystal_starts_one_interruptible_strafe_across_a_save() {
        use crate::life::{Body, ShotKind};
        for scenario in ["open", "owner", "creative", "peaceful", "wall", "dying"] {
            let mut life = Life::default();
            life.rules.difficulty = crate::Difficulty::Normal;
            let mut world = World::with_generator(64, rustcraft_voxel::Generator::End);
            let mut d = Dragon::new(64);
            assert!(d.shatter(0));
            life.encounter.dragon = Some(d);
            let p = [0.5, 105., 14.5];
            for t in 1..=9 {
                if t == 5 {
                    life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
                    match scenario {
                        "wall" => {
                            for y in 105..=108 {
                                world.set(0, y, 8, Block::Obsidian);
                            }
                        }
                        "peaceful" => life.rules.difficulty = crate::Difficulty::Peaceful,
                        "dying" => life.encounter.dragon.as_mut().unwrap().phase = Phase::Dying(0),
                        _ => (),
                    }
                }
                let d = life.encounter.dragon.as_mut().unwrap();
                d.position = [0.5, 105., 0.5];
                d.velocity = [0., 0., 0.82];
                life.time = t;
                if scenario == "creative" && t == 5 {
                    life.encounter_players(&mut world, &[p], &[], &[]);
                } else {
                    let id = if scenario == "owner" && t >= 5 {
                        36
                    } else {
                        35
                    };
                    life.encounter_players(&mut world, &[p], &[p], &[id]);
                }
                let shots: Vec<_> = life
                    .entities
                    .iter()
                    .filter(|e| {
                        matches!(
                            e.body,
                            Body::Shot {
                                kind: ShotKind::DragonFireball,
                                ..
                            }
                        )
                    })
                    .collect();
                assert_eq!(
                    shots.len(),
                    usize::from(scenario == "open" && t >= 5),
                    "{scenario} {t}"
                );
                if t == 5 && scenario == "open" {
                    let mut origin = life.encounter.dragon.as_ref().unwrap().head();
                    origin[1] += 1.;
                    assert_eq!(shots[0].at, origin);
                }
            }
        }
    }

    #[test]
    fn creative_collects_experience_once_without_encounter_damage() {
        let (mut life, mut actor) = (Life::default(), Explorer::default());
        let mut world = World::new(64);
        let feet = [0., 110., 0.];
        actor.mode = Mode::Creative;
        life.crystal_blast(&mut world, feet);
        life.encounter.drop_experience(7, feet, life.time);
        for _ in 0..2 {
            life.tick_actor(&mut world, &mut actor, feet, false);
            assert_eq!(actor.gear.levels, 1);
            assert_eq!(actor.vitals.health, 20);
            assert!(life.encounter.rewards.is_empty());
            assert_eq!(life.collections(&actor, feet).len(), 1);
        }
    }

    fn aim(p: Point, hit: Option<(Cell, Cell)>) -> Aim {
        Aim {
            feet: p,
            direction: [1., 0., 0.],
            slot: 0,
            hit,
            can_place: true,
        }
    }

    #[test]
    fn locator_credit_tracks_launch_and_first_insert_even_when_the_hand_is_restored() {
        let feet = [0.5, 110., 0.5];
        let frame = [2, 111, 0];
        for mode in [Mode::Survival, Mode::Creative, Mode::Hardcore] {
            let mut world = World::new(73);
            world.set(2, 111, 0, Block::EndPortalFrame);
            let mut life = Life::default();
            let mut actor = Explorer::default();
            actor.mode = mode;
            actor.pack.items.belt[0] = Some(Stack {
                count: 3,
                ..Stack::one(381)
            });
            let hit = Some((frame, [1, 111, 0]));
            for (target, uses) in [(None, 1), (hit, 2), (hit, 2)] {
                life.act(
                    &mut world,
                    &mut actor,
                    aim(feet, target),
                    false,
                    Some(Command::Use),
                );
                assert_eq!(life.encounter.eyes.len(), 1);
                if target.is_some() {
                    assert!(life.encounter.portal.as_ref().unwrap().filled(frame));
                }
                let spent = if mode == Mode::Creative {
                    0
                } else {
                    uses as u8
                };
                assert_eq!(actor.pack.items.belt[0].unwrap().count, 3 - spent);
                assert_eq!(
                    actor.journal.used.get(&381),
                    Some(&uses),
                    "{mode:?} {target:?}"
                );
            }
        }
    }

    #[test]
    fn refused_locator_launch_preserves_hand_and_journal() {
        let feet = [0.5, 110., 0.5];
        for generator in [
            Generator::WILDERNESS,
            Generator::Nether,
            Generator::End,
            Generator::CURRENT,
        ] {
            let mut world = World::with_generator(73, generator);
            let mut life = Life::default();
            let count = if generator.structures() { 64 } else { 0 };
            life.encounter
                .eyes
                .resize(count, FlyingEye::throw(73, feet, 1));
            for mode in [Mode::Survival, Mode::Creative] {
                let mut actor = Explorer::default();
                actor.mode = mode;
                actor.pack.items.belt[0] = Some(Stack::one(381));
                life.act(
                    &mut world,
                    &mut actor,
                    aim(feet, None),
                    false,
                    Some(Command::Use),
                );
                assert_eq!(life.encounter.eyes.len(), count);
                assert_eq!(actor.pack.items.belt[0], Some(Stack::one(381)));
                assert!(!actor.journal.used.contains_key(&381));
            }
        }
    }

    #[test]
    fn creative_removal_retires_only_the_old_frame_even_across_reload() {
        use rustcraft_voxel::player::Player;
        let mut world = World::new(73);
        let mut life = Life::default();
        let mut player = Player::new(73);
        player.feet = [-0.5, 110., 2.5];
        player.yaw = 0.;
        player.pitch = 0.;
        let frame = [-1, 111, -1];
        let back = [-1, 111, -2];
        world.set(-1, 109, 2, Block::Stone);
        world.set(-1, 111, -2, Block::Stone);
        world.set(-1, 111, -1, Block::EndPortalFrame);
        let mut builder = Explorer::default();
        builder.mode = Mode::Creative;
        let mut visitor = Explorer::default();
        visitor.owner = 2;
        visitor.pack.items.belt[0] = Some(Stack {
            count: 2,
            ..Stack::one(381)
        });
        let press =
            |w: &mut World, life: &mut Life, actor: &mut Explorer, target, cmd: Option<Command>| {
                let hit = player.target(w).unwrap();
                assert_eq!(hit.cell.to_array(), target);
                let aim = Aim {
                    feet: player.feet,
                    direction: player.forward().to_array(),
                    slot: 0,
                    hit: Some((target, hit.previous.to_array())),
                    can_place: !player.overlaps(hit.previous),
                };
                life.act_from(w, actor, aim, cmd.is_none(), cmd, Some(&player))
            };
        let visible = |l: &Life| l.encounter.view(player.feet).filled.contains(&frame);
        let pick = Some(Command::PickBlock);
        let use_item = Some(Command::Use);
        press(&mut world, &mut life, &mut builder, frame, pick);
        assert_eq!(builder.pack.items.belt[0], Some(Stack::one(120)));
        press(&mut world, &mut life, &mut visitor, frame, use_item);
        assert!(visible(&life));
        press(&mut world, &mut life, &mut visitor, frame, None);
        assert!(visible(&life));
        press(&mut world, &mut life, &mut builder, frame, None);
        assert!(!visible(&life));
        assert_eq!(world.get(-1, 111, -1), Block::Air);

        let mut bytes = Vec::new();
        world.snapshot().write_to(&mut bytes).unwrap();
        world = World::from_bytes(&bytes).unwrap();
        let save = serde_json::to_vec(&(life, builder, visitor)).unwrap();
        (life, builder, visitor) = serde_json::from_slice(&save).unwrap();
        assert!(!visible(&life));
        press(&mut world, &mut life, &mut builder, back, use_item);
        assert_eq!(world.get(-1, 111, -1), Block::EndPortalFrame);
        assert!(!visible(&life));
        assert_eq!(visitor.pack.items.belt[0], Some(Stack::one(381)));
        assert_eq!(visitor.journal.used.get(&381), Some(&1));
        assert!(!builder.journal.used.contains_key(&381));
        assert_eq!(builder.journal.used.get(&120), Some(&1));
        assert_eq!(builder.pack.items.belt[0], Some(Stack::one(120)));
        assert!(life.entities.is_empty());
        for actor in [&visitor, &builder] {
            let items = &actor.pack.items;
            assert!(
                items.belt[1..]
                    .iter()
                    .chain(&items.bag)
                    .all(Option::is_none)
            );
            assert_eq!(actor.journal.bits(), 0);
        }
        press(&mut world, &mut life, &mut visitor, frame, use_item);
        assert_eq!(visitor.pack.items.belt[0], None);
        assert_eq!(visitor.journal.used.get(&381), Some(&2));
        assert!(visible(&life));
    }

    #[test]
    fn legacy_frame_cleanup_preserves_real_fills_without_loading_columns() {
        let mut world = World::new(73);
        let mut life = Life::default();
        let mut portal = PortalEyes::generated(world.seed());
        let natural = *portal.positions().next().unwrap();
        let removed = [-33, 111, -17];
        let kept = [47, 111, 31];
        for [x, y, z] in [removed, kept] {
            world.set(x, y, z, Block::EndPortalFrame);
            assert_eq!(portal.insert(&mut world, [x, y, z]), InsertResult::Added);
        }
        world.set(-33, 111, -17, Block::Air);
        life.encounter.portal = Some(portal);
        let mut bytes = Vec::new();
        world.snapshot().write_to(&mut bytes).unwrap();
        world = World::from_bytes(&bytes).unwrap();
        life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        let columns = world.loaded_count();
        life.encounter_tick(&mut world, &[[0., 110., 0.]], &[]);
        let portal = life.encounter.portal.as_ref().unwrap();
        assert_eq!(world.loaded_count(), columns);
        assert!(!portal.filled(removed));
        assert!(portal.filled(kept));
        assert!(portal.filled(natural));

        // An edit before lazy initialization must also retire a generated fill.
        let mut fresh = Life::default();
        assert!(fresh.change(&mut world, natural, Block::Air));
        assert!(fresh.change(&mut world, natural, Block::EndPortalFrame));
        fresh.encounter_tick(&mut world, &[[0., 110., 0.]], &[]);
        assert!(!fresh.encounter.portal.as_ref().unwrap().filled(natural));
    }

    #[test]
    fn craft_eyes_find_stronghold_and_open_only_after_twelve_frames() {
        let mut world = World::new(73);
        let mut life = Life::default();
        let mut actor = Explorer::default();
        let mut grid = CraftGrid::default();
        let mut ingredients = Inventory::default();
        grid.slots[0] = Some(Stack::one(369));
        assert_eq!(grid.collect(false, &mut ingredients).unwrap().id, 377);
        for _ in 0..7 {
            grid.slots[0] = Some(Stack::one(369));
            grid.collect(false, &mut ingredients).unwrap();
        }
        let mut powder = ingredients.belt[0].take().unwrap();
        for _ in 0..14 {
            powder.count -= 1;
            grid.slots[0] = Some(Stack::one(377));
            grid.slots[1] = Some(Stack::one(368));
            assert_eq!(grid.collect(false, &mut actor.pack.items).unwrap().id, 381);
        }
        assert_eq!(powder.count, 2);
        let home = [0., 70., 0.];
        life.tick(&mut world, &[home]);
        life.act(
            &mut world,
            &mut actor,
            aim(home, None),
            false,
            Some(Command::Use),
        );
        assert_eq!(life.encounter.view(home).eyes.len(), 1);
        let [x, z] = world.generator().strongholds(world.seed()).next().unwrap();
        let (_, frames) = portals::end_frame(&mut world, [x + 2, 25, z]).unwrap();
        let feet = [x as f32 + 0.5, 26., z as f32 + 0.5];
        let count = actor.pack.items.belt[0].unwrap().count;
        let remaining = frames
            .iter()
            .filter(|&&f| !life.encounter.portal.as_ref().unwrap().filled(f))
            .count();
        for cell in frames {
            life.act(
                &mut world,
                &mut actor,
                aim(feet, Some((cell, cell))),
                false,
                Some(Command::Use),
            );
        }
        assert_eq!(
            usize::from(count - actor.pack.items.belt[0].unwrap().count),
            remaining
        );
        assert_eq!(actor.journal.used.get(&381), Some(&(1 + remaining as u32)));
        let travel = actor
            .journey
            .contact(&mut world, [feet[0], 25., feet[2]])
            .unwrap();
        assert_eq!(travel.dest, Dimension::End);
    }
    #[test]
    fn egg_falls_onto_torch_and_becomes_one_collectible_trophy() {
        let mut world = World::with_generator(12, Generator::End);
        let mut life = Life::default();
        let feet = [12.5, 107., 12.5];
        life.change(&mut world, [12, 106, 12], Block::EndStone);
        life.change(&mut world, [12, 107, 12], Block::Torch);
        life.change(&mut world, [12, 110, 12], Block::DragonEgg);
        for _ in 0..30 {
            life.tick(&mut world, &[feet]);
        }
        assert!((107..=110).all(|y| world.get(12, y, 12) != Block::DragonEgg));
        assert_eq!(
            life.entities
                .iter()
                .filter(|e| matches!(e.body,crate::life::Body::Drop(s) if s.id==122))
                .count(),
            1
        );
    }
    #[test]
    fn bow_and_melee_defeat_shared_dragon_and_collect_reward_once() {
        defeat_shared_dragon(Generator::End);
    }

    fn defeat_shared_dragon(generator: Generator) -> (World, Life) {
        let mut world = World::with_generator(124, generator);
        let mut life = Life::default();
        let mut a = Explorer::default();
        let mut b = Explorer::default();
        let far = [120., 65., 0.];
        life.tick(&mut world, &[far]);
        a.pack.items.belt[0] = Some(Stack::one(261));
        a.pack.items.bag[0] = Some(Stack {
            count: 10,
            ..Stack::one(262)
        });
        for p in Dragon::crystal_positions(world.seed()) {
            let feet = [p[0] - 5., p[1] - 1.62, p[2]];
            life.act(
                &mut world,
                &mut a,
                aim(feet, None),
                false,
                Some(Command::Use),
            );
            for _ in 0..20 {
                life.tick(&mut world, &[feet]);
            }
            life.act(
                &mut world,
                &mut a,
                aim(feet, None),
                false,
                Some(Command::ReleaseWeapon),
            );
            for _ in 0..3 {
                life.tick(&mut world, &[feet]);
            }
        }
        assert!(a.pack.items.bag[0].is_none());
        assert_eq!(life.encounter.dragon.as_ref().unwrap().crystals, 0);
        a.pack.items.belt[0] = Some(Stack::one(276));
        for _ in 0..50 {
            if !matches!(life.encounter.dragon.as_ref().unwrap().phase, Phase::Flying) {
                break;
            }
            let p = life.encounter.dragon.as_ref().unwrap().head();
            let feet = [p[0] - 2., p[1] - 1.62, p[2]];
            life.act(
                &mut world,
                &mut a,
                aim(feet, None),
                false,
                Some(Command::Attack),
            );
            for _ in 0..10 {
                life.tick(&mut world, &[far]);
            }
        }
        assert!(matches!(
            life.encounter.dragon.as_ref().unwrap().phase,
            Phase::Dying(_)
        ));
        let persisted = serde_json::to_vec(&life).unwrap();
        life = serde_json::from_slice(&persisted).unwrap();
        for _ in 0..200 {
            life.tick(&mut world, &[far]);
        }
        assert_eq!(
            life.encounter.dragon.as_ref().unwrap().phase,
            Phase::Finished
        );
        assert_eq!(
            life.encounter.rewards.iter().map(|r| r.xp).sum::<u32>(),
            12_000
        );
        let locations: Vec<_> = life.encounter.rewards.iter().map(|r| r.at).collect();
        life.encounter_actor(&mut a, locations[0]);
        for &p in &locations {
            life.encounter_actor(&mut b, p);
        }
        assert!(a.gear.levels > 0 && b.gear.levels > 0 && life.encounter.rewards.is_empty());
        for _ in 0..220 {
            life.tick(&mut world, &[far]);
        }
        assert!(life.encounter.rewards.is_empty());
        assert!((0..125).any(|y| world.get(0, y, 0) == Block::DragonEgg));
        (world, life)
    }

    #[test]
    fn passage_walk_through_a_saved_gateway_after_the_dragon_fight() {
        use rustcraft_voxel::player::Player;
        let (mut world, life) = defeat_shared_dragon(Generator::FurnishedEnd);
        let mut actor = Explorer::default();
        actor.journey.dimension = Dimension::End;
        for blocked in [true, false] {
            world.set(1153, 66, 0, if blocked { Block::Stone } else { Block::Air });
            let mut bytes = Vec::new();
            world.snapshot().write_to(&mut bytes).unwrap();
            let mut w = World::from_bytes(&bytes).unwrap();
            let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            let mut player = Player::new(w.seed());
            player.relocate([59.5, 68., 0.5]);
            player.yaw = std::f32::consts::FRAC_PI_2;
            for _ in 0..20 {
                actor.move_player(&mut w, &mut player, [0., 1.], false, false, false);
                if player.feet[0] >= 60. {
                    break;
                }
            }
            assert_eq!(player.feet.map(|v| v.floor() as i32), [60, 68, 0]);
            assert_eq!(w.loaded_block([1152, 65, 0]), None);
            let out = l.act_from(
                &mut w,
                &mut actor,
                aim(player.feet, None),
                false,
                None,
                Some(&player),
            );
            if blocked {
                assert_eq!(out.teleport, None);
                assert_eq!(w.get(1153, 66, 0), Block::Stone);
                continue;
            }
            assert_eq!(out.teleport, Some([1153.5, 65., 0.5]));
            player.relocate(out.teleport.unwrap());
            for _ in 0..3 {
                for _ in 0..3 {
                    actor.move_player(&mut w, &mut player, [0., 0.], false, false, false);
                }
                l.tick(&mut w, &[player.feet]);
                let out = l.act_from(
                    &mut w,
                    &mut actor,
                    aim(player.feet, None),
                    false,
                    None,
                    Some(&player),
                );
                assert_eq!(out.teleport, None);
                assert_eq!(player.feet, [1153.5, 65., 0.5]);
            }
        }
    }
}

#[cfg(test)]
mod summoned_tests {
    use super::*;

    #[test]
    fn summoned_dragon_hits_save_and_death_never_complete_the_island_fight() {
        let mut e = Encounter {
            dragon: Some(Dragon::new(57)),
            ..Encounter::default()
        };
        let p = [122., 115., 50.];
        assert!(e.summon(57, p));
        assert!(!e.strike_dragon(57, [0., 1., 0.], 3, false));
        let head = e.summons[0].head();
        assert!(e.strike_dragon(57, head, 12, true));
        assert_eq!(e.summons[0].health, 188);
        for _ in 0..10 {
            e.tick_summons(&[p], 30);
        }
        let head = e.summons[0].head();
        assert!(e.strike_dragon(57, head, 188, false));
        for _ in 0..199 {
            e.tick_summons(&[p], 100);
        }
        assert!(e.rewards.is_empty());
        let mut e: Encounter = serde_json::from_slice(&serde_json::to_vec(&e).unwrap()).unwrap();
        e.tick_summons(&[[512., 100., 3.]], 380);
        assert!(e.rewards.is_empty());
        e.tick_summons(&[p], 400);
        e.tick_summons(&[p], 401);
        assert!(e.summons.is_empty());
        assert_eq!(e.rewards.len(), 1);
        assert_eq!(e.rewards[0].xp, 500);
        let original = e.dragon.unwrap();
        assert_eq!(
            (original.health, original.phase, original.crystals),
            (200, Phase::Flying, 1023)
        );
    }

    #[test]
    fn summoned_dragon_limits_and_legacy_saves() {
        let mut e = Encounter::default();
        let old = serde_json::to_value(&e).unwrap();
        assert!(old.get("summons").is_none());
        assert!(
            serde_json::from_value::<Encounter>(old)
                .unwrap()
                .summons
                .is_empty()
        );
        let p = [1., 98., 1.];
        for i in 0..SUMMON_LIMIT {
            assert!(e.summon(i as u64, p));
        }
        assert!(!e.summon(33, p));
        assert!(e.view([98., 98., 1.]).summons.is_empty());
        let mut invalid = serde_json::to_value(e.view(p)).unwrap();
        invalid["summons"][0]["crystals"] = 1.into();
        assert!(serde_json::from_value::<View>(invalid).is_err());
        e.summons.push(Dragon::summoned(15, p));
        assert!(serde_json::from_value::<Encounter>(serde_json::to_value(e).unwrap()).is_err());
    }
}
