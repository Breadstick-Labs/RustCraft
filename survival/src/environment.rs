use crate::{
    Stack,
    life::{Cell, Point},
};
use rustcraft_voxel::{
    Block, HEIGHT, World,
    climate::{self, Biome},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

mod motion;

pub(crate) fn get(w: &mut World, [x, y, z]: Cell) -> Block {
    w.get(x, y, z)
}
fn add([x, y, z]: Cell, [dx, dy, dz]: Cell) -> Cell {
    [x + dx, y + dy, z + dz]
}
const SIDES: [Cell; 4] = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]];
const ADJ: [Cell; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 0, 1],
    [0, 0, -1],
    [0, -1, 0],
    [0, 1, 0],
];
pub type Chest = [Option<Stack>; 27];

// Array keys must be serialized as entries so JSON slots and binary servers agree.
pub mod entries {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::BTreeMap;
    pub fn serialize<K: Serialize, V: Serialize, S: Serializer>(
        m: &BTreeMap<K, V>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        s.collect_seq(m.iter())
    }
    pub fn deserialize<
        'de,
        K: Deserialize<'de> + Ord,
        V: Deserialize<'de>,
        D: Deserializer<'de>,
    >(
        d: D,
    ) -> Result<BTreeMap<K, V>, D::Error> {
        Ok(Vec::<(K, V)>::deserialize(d)?.into_iter().collect())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Weather {
    #[default]
    Clear,
    Rain,
    Thunder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Precipitation {
    Rain,
    Snow,
}

impl Weather {
    /// Weather the player can see at their feet, respecting shelter and climate.
    pub fn precipitation(self, world: &mut World, feet: Point) -> Option<Precipitation> {
        if self == Weather::Clear {
            return None;
        }
        let [x, y, z] = feet.map(|n| n.floor() as i32);
        let biome = climate::surface(world.seed(), x.into(), z.into()).biome;
        if biome == Biome::Desert
            || (y.saturating_add(2)..HEIGHT as i32).any(|h| world.get(x, h, z).is_solid())
        {
            return None;
        }
        Some(match biome {
            Biome::IcePlains | Biome::FrozenRiver | Biome::Taiga => Precipitation::Snow,
            _ => Precipitation::Rain,
        })
    }

    pub fn daylight(self, time: u64) -> f32 {
        let t = time % crate::life::DAY;
        let base = match t {
            0..=11999 => 1.,
            12000..=13999 => 1. - (t - 12000) as f32 / 2000. * 0.84,
            14000..=21999 => 0.16,
            _ => 0.16 + (t - 22000) as f32 / 2000. * 0.84,
        };
        base * match self {
            Self::Clear => 1.0,
            Self::Rain => 0.78,
            Self::Thunder => 0.53,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lightning {
    pub at: Cell,
    pub tick: u64,
}
impl Lightning {
    pub(crate) fn hits(self, w: &mut World, feet: Point) -> bool {
        (feet[0] - self.at[0] as f32 - 0.5).abs() < 3.5
            && (feet[2] - self.at[2] as f32 - 0.5).abs() < 3.5
            && (feet[1] - self.at[1] as f32).abs() < 4.0
            && ((feet[1] + 1.7).ceil() as i32..=self.at[1]).all(|y| {
                !w.get(feet[0].floor() as i32, y, feet[2].floor() as i32)
                    .is_solid()
            })
    }
}
/// Updates inspect the current block and its neighbors when they run. A piston
/// clock can wake the same cell many times before it reaches the front of the
/// queue. Keep its earliest visit, without postponing it on each new pulse.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(transparent)]
struct Updates {
    due: BTreeSet<(u64, Cell)>,
    #[serde(skip)]
    scheduled: HashMap<Cell, u64>,
}

impl Updates {
    fn schedule(&mut self, time: u64, p: Cell) {
        if let Some(&old) = self.scheduled.get(&p) {
            if old <= time {
                return;
            }
            self.due.remove(&(old, p));
        }
        self.scheduled.insert(p, time);
        self.due.insert((time, p));
    }

    fn pop(&mut self, now: u64) -> Option<Cell> {
        if self.due.first()?.0 > now {
            return None;
        }
        let (_, p) = self.due.pop_first()?;
        self.scheduled.remove(&p);
        Some(p)
    }
}

impl<'de> Deserialize<'de> for Updates {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        // Preserve the original sequence format. Collapse duplicate wakeups
        // as they arrive so loading a long-running clock doesn't first need
        // enough memory for the entire obsolete queue.
        struct Pending;
        impl<'de> serde::de::Visitor<'de> for Pending {
            type Value = Updates;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a sequence of scheduled block updates")
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Updates, A::Error> {
                let mut updates = Updates::default();
                while let Some((time, p)) = seq.next_element()? {
                    updates.schedule(time, p);
                }
                Ok(updates)
            }
        }
        d.deserialize_seq(Pending)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Environment {
    pub(crate) love: BTreeMap<u64, u64>,
    pub(crate) cooldown: BTreeMap<u64, u64>,
    pub(crate) shorn: BTreeSet<u64>,
    pub(crate) owner: BTreeMap<u64, u64>,
    pub(crate) sitting: BTreeSet<u64>,
    pub(crate) angry: BTreeMap<u64, u64>,
    pending: Updates,
    #[serde(default)]
    water: Updates,
    #[serde(default)]
    lava: Updates,
    #[serde(default)]
    gravity: Updates,
    #[serde(default)]
    falling: Vec<motion::Falling>,
    #[serde(with = "entries")]
    flow: BTreeMap<Cell, u8>,
    #[serde(with = "entries")]
    crops: BTreeMap<Cell, u8>,
    #[serde(with = "entries")]
    pub(crate) chests: BTreeMap<Cell, Chest>,
    pub weather: Weather,
    until: u64,
    #[serde(skip)]
    pub lightning: Option<Lightning>,
    #[serde(skip)]
    changed: BTreeSet<Cell>,
    #[serde(skip)]
    pub(crate) detached: Vec<(Cell, u16)>,
}
impl Environment {
    pub fn wake(&mut self, time: u64, p: Cell) {
        for offset in ADJ.into_iter().chain([[0, 0, 0]]) {
            let cell = add(p, offset);
            if (0..HEIGHT as i32).contains(&cell[1]) {
                self.pending.schedule(time + 1, cell);
            }
        }
    }
    pub fn mark(&mut self, p: Cell) {
        self.changed.insert(p);
    }
    pub fn take_changes(&mut self) -> Vec<Cell> {
        std::mem::take(&mut self.changed).into_iter().collect()
    }
    pub fn set(&mut self, w: &mut World, t: u64, p: Cell, b: Block) -> bool {
        if w.set(p[0], p[1], p[2], b) {
            self.changed.insert(p);
            self.wake(t, p);
            if !matches!(b, Block::FlowingWater | Block::FlowingLava) {
                self.flow.remove(&p);
            }
            if !matches!(
                b,
                Block::Wheat | Block::PumpkinStem | Block::MelonStem | Block::NetherWart
            ) {
                self.crops.remove(&p);
            }
            true
        } else {
            false
        }
    }
    pub fn mature(&self, p: Cell) -> bool {
        self.crops.get(&p).copied().unwrap_or(7) >= 7
    }
    pub fn plant(&mut self, w: &mut World, t: u64, p: Cell, crop: Block) -> bool {
        if !self.set(w, t, p, crop) {
            return false;
        }
        self.crops.insert(p, 0);
        true
    }
    pub fn fertilize(&mut self, p: Cell) -> bool {
        if let Some(stage) = self.crops.get_mut(&p)
            && *stage < 7
        {
            *stage = 7;
            return true;
        }
        false
    }
    pub fn tick(&mut self, w: &mut World, t: u64, players: &[Point]) {
        self.tick_phase(w, t, t % 24_000, players);
    }
    pub fn tick_phase(&mut self, w: &mut World, t: u64, hour: u64, players: &[Point]) {
        let overworld = crate::travel::Dimension::of(w) == crate::travel::Dimension::Overworld;
        if overworld && t >= self.until {
            let random = mix(w.seed() ^ t);
            self.weather = match self.weather {
                Weather::Clear if self.until != 0 => {
                    if random.is_multiple_of(4) {
                        Weather::Thunder
                    } else {
                        Weather::Rain
                    }
                }
                _ => Weather::Clear,
            };
            self.until = t + if self.weather == Weather::Clear {
                12_000 + random % 168_000
            } else {
                12_000 + random % 12_000
            };
        }
        if t.is_multiple_of(600) {
            self.love.retain(|_, v| *v > t);
            self.cooldown.retain(|_, v| *v > t);
        }
        if self.lightning.is_some_and(|s| t.saturating_sub(s.tick) > 8) {
            self.lightning = None;
        }
        if players.is_empty() {
            return;
        }
        self.tick_gravity(w, t, players);
        self.tick_fluids(w, t, players);
        if overworld && self.weather == Weather::Thunder {
            let roll = mix(w.seed() ^ t);
            if roll.is_multiple_of(960) {
                let at = players[((roll >> 16) as usize) % players.len()];
                let x = at[0].floor() as i32 + ((roll >> 24) % 65) as i32 - 32;
                let z = at[2].floor() as i32 + ((roll >> 40) % 65) as i32 - 32;
                if climate::surface(w.seed(), x.into(), z.into()).biome != Biome::Desert {
                    self.strike(w, t, x, z);
                }
            }
        }
        for _ in 0..96 {
            let Some(p) = self.pending.pop(t) else {
                break;
            };
            if motion::nearby(players, p) {
                self.update(w, t, p);
            } else {
                self.pending.schedule(t + 100, p);
            }
        }
        if overworld && t.is_multiple_of(40) {
            for player in players {
                let random = mix(t ^ w.seed() ^ (player[0] as i32 as u64));
                let [x, _, z] = player.map(|v| v.floor() as i32);
                let x = x + (random % 25) as i32 - 12;
                let z = z + ((random >> 16) % 25) as i32 - 12;
                let surface = climate::surface(w.seed(), x.into(), z.into());
                if let Some(y) = (0..HEIGHT as i32).rev().find(|&y| {
                    let b = w.get(x, y, z);
                    b.is_solid() || b.is_fluid()
                }) {
                    self.surface_weather(w, t, hour, [x, y, z], surface.biome);
                }
            }
        }
        if t.is_multiple_of(240) {
            let mut fruits = vec![];
            for (&p, stage) in &mut self.crops {
                if !players
                    .iter()
                    .any(|a| (p[0] as f32 - a[0]).abs() < 128. && (p[2] as f32 - a[2]).abs() < 128.)
                {
                    continue;
                }
                if !mix(t ^ (p[0] as u64) ^ (p[2] as u64).rotate_left(17)).is_multiple_of(4) {
                    continue;
                }
                if get(w, p) == Block::NetherWart {
                    *stage = stage.saturating_add(1).min(7);
                    continue;
                }
                let sky = if overworld {
                    (self.weather.daylight(hour) * 15.).round() as u8
                } else {
                    0
                };
                if w.light_at(add(p, [0, 1, 0]), sky) < 9 {
                    continue;
                }
                if *stage < 7 {
                    *stage += 1;
                    continue;
                }
                let fruit = match get(w, p) {
                    Block::PumpkinStem => Block::Pumpkin,
                    Block::MelonStem => Block::Melon,
                    _ => continue,
                };
                let dest = add(p, SIDES[(t as usize / 240) % 4]);
                if get(w, dest) == Block::Air && get(w, add(dest, [0, -1, 0])).is_solid() {
                    fruits.push((dest, fruit));
                }
            }
            for (p, b) in fruits {
                self.set(w, t, p, b);
            }
        }
    }

    fn surface_weather(&mut self, w: &mut World, t: u64, hour: u64, p: Cell, biome: Biome) {
        let above = add(p, [0, 1, 0]);
        let cover = get(w, above);
        let base = get(w, p);
        let cold = matches!(biome, Biome::IcePlains | Biome::FrozenRiver | Biome::Taiga);

        if cover != Block::Air {
            return;
        }
        let (target, replacement) =
            if cold && (17_000..=20_000).contains(&hour) && base == Block::Water {
                (p, Block::Ice)
            } else if self.weather == Weather::Clear
                && (5000..=7500).contains(&hour)
                && base == Block::Ice
            {
                (p, Block::Water)
            } else if cold && self.weather != Weather::Clear && base.is_solid() {
                (above, Block::SnowLayer)
            } else {
                return;
            };
        if (above[1] + 1..HEIGHT as i32).all(|y| !w.get(p[0], y, p[2]).is_solid()) {
            self.set(w, t, target, replacement);
        }
    }

    fn strike(&mut self, w: &mut World, t: u64, x: i32, z: i32) {
        let Some(y) = (0..HEIGHT as i32).rev().find(|&y| {
            let b = w.get(x, y, z);
            b.is_solid() || b.is_fluid()
        }) else {
            return;
        };
        let at = [x, y + 1, z];
        self.lightning = Some(Lightning { at, tick: t });
        if get(w, at) == Block::Air && w.get(x, y, z).is_solid() {
            self.set(w, t, at, Block::Fire);
        }
    }
    fn burn(&mut self, w: &mut World, t: u64, p: Cell) {
        let down = get(w, add(p, [0, -1, 0]));
        let r = mix(w.seed() ^ t ^ (p[0] as u64).rotate_left(13) ^ (p[2] as u64).rotate_left(37));
        let exposed = self.weather != Weather::Clear
            && (p[1] + 1..HEIGHT as i32).all(|y| !get(w, [p[0], y, p[2]]).is_solid());
        let fuel = |b: Block| {
            matches!(
                b.launch_id(),
                5 | 17 | 18 | 31 | 35 | 46 | 47 | 53 | 85 | 106 | 107
            )
        };
        let nearby = ADJ.map(|d| add(p, d));
        if exposed
            || (down != Block::Netherrack
                && (!nearby.iter().any(|q| fuel(get(w, *q))) || r.is_multiple_of(10)))
        {
            self.set(w, t, p, Block::Air);
            return;
        }
        for (i, q) in nearby.into_iter().enumerate() {
            if (r.rotate_left(i as u32 * 7) % 12) < 2 && fuel(get(w, q)) {
                self.set(
                    w,
                    t,
                    q,
                    if r.rotate_left(i as u32).is_multiple_of(3) {
                        Block::Air
                    } else {
                        Block::Fire
                    },
                );
            }
        }
        self.pending.schedule(t + 30 + r % 10, p);
    }

    fn update(&mut self, w: &mut World, t: u64, p: Cell) {
        let block = get(w, p);
        let down = add(p, [0, -1, 0]);
        if block == Block::Fire {
            self.burn(w, t, p);
            return;
        }
        if motion::loose(block) {
            if p[1] > 0 && motion::unsupported(get(w, down)) {
                self.gravity.schedule(t + 1, p);
            }
            return;
        }
        if let Some((other, expected)) = block.bed_partner(p) {
            if get(w, other) != expected {
                self.set(w, t, p, Block::Air);
            } else if !get(w, down).is_solid() && self.set(w, t, p, Block::Air) {
                self.set(w, t, other, Block::Air);
                self.detached.push((p, 355));
            }
            return;
        }
        if let Some(offset) = block.support() {
            if !get(w, add(p, offset)).is_solid() && self.set(w, t, p, Block::Air) {
                self.detached.push((p, block.launch_id()));
            }
            return;
        }
        if matches!(block.launch_id(), 6 | 37 | 38 | 59 | 104 | 105) {
            if !get(w, down).is_solid() {
                self.set(w, t, p, Block::Air);
            }
            return;
        }
        if block != Block::Air && !block.is_fluid() {
            return;
        }
        // One tick has passed since the edit. Keep slow updates independent
        // of attachment checks, so a busy neighbor can't speed up the flow.
        let (queue, delay) = match Self::source(w, p, block) {
            Some(Block::Water) => (&mut self.water, 5),
            Some(Block::Lava) if w.generator() == rustcraft_voxel::Generator::Nether => {
                (&mut self.lava, 10)
            }
            Some(Block::Lava) => (&mut self.lava, 30),
            _ => return,
        };
        let due = t + delay - 1;
        queue.schedule(due, p);
        // The block below may just have filled. Its direct neighbors do not
        // include the four outlets beside this source or waterfall.
        if block.is_fluid() {
            for d in SIDES {
                let q = add(p, d);
                if matches!(
                    get(w, q),
                    Block::Air | Block::FlowingWater | Block::FlowingLava
                ) {
                    queue.schedule(due, q);
                }
            }
        }
    }

    fn source(w: &mut World, p: Cell, block: Block) -> Option<Block> {
        Some(match block {
            Block::Water | Block::FlowingWater => Block::Water,
            Block::Lava | Block::FlowingLava => Block::Lava,
            Block::Air => {
                let up = get(w, add(p, [0, 1, 0]));
                if matches!(up, Block::Lava | Block::FlowingLava) {
                    Block::Lava
                } else if matches!(up, Block::Water | Block::FlowingWater)
                    || SIDES
                        .iter()
                        .any(|&d| matches!(get(w, add(p, d)), Block::Water | Block::FlowingWater))
                {
                    Block::Water
                } else if SIDES
                    .iter()
                    .any(|&d| matches!(get(w, add(p, d)), Block::Lava | Block::FlowingLava))
                {
                    Block::Lava
                } else {
                    return None;
                }
            }
            _ => return None,
        })
    }

    fn tick_fluids(&mut self, w: &mut World, t: u64, players: &[Point]) {
        // Evaluate against the same terrain before committing. Otherwise, a
        // row of already awake cells can fill in one tick in coordinate order.
        let mut changes = Vec::new();
        for source in [Block::Water, Block::Lava] {
            for _ in 0..96 {
                let queue = if source == Block::Water {
                    &mut self.water
                } else {
                    &mut self.lava
                };
                let Some(p) = queue.pop(t) else { break };
                if !motion::nearby(players, p) {
                    queue.schedule(t + 100, p);
                    continue;
                }
                let block = get(w, p);
                if Self::source(w, p, block) == Some(source)
                    && let Some(change) = self.flow_change(w, p, block, source)
                {
                    changes.push((p, change));
                }
            }
        }
        for (p, (material, level)) in changes {
            let changed = self.set(w, t, p, material);
            if let Some(level) = level
                && self.flow.insert(p, level) != Some(level)
                && !changed
            {
                self.wake(t, p);
            }
        }
    }

    fn flow_change(
        &self,
        w: &mut World,
        p: Cell,
        block: Block,
        source: Block,
    ) -> Option<(Block, Option<u8>)> {
        let down = add(p, [0, -1, 0]);
        let flowing = if source == Block::Water {
            Block::FlowingWater
        } else {
            Block::FlowingLava
        };
        if source == Block::Lava
            && block.is_fluid()
            && SIDES
                .into_iter()
                .chain([[0, 1, 0]])
                .any(|d| matches!(get(w, add(p, d)), Block::Water | Block::FlowingWater))
        {
            return Some((
                if block == Block::Lava {
                    Block::Obsidian
                } else {
                    Block::Cobblestone
                },
                None,
            ));
        }
        if block == source {
            return None;
        }
        let above = get(w, add(p, [0, 1, 0]));
        let level = if above == source || above == flowing {
            Some(8)
        } else {
            let mut nsource = 0;
            let mut best = 8;
            for d in SIDES {
                let q = add(p, d);
                let b = get(w, q);
                if b == source {
                    nsource += 1;
                    if get(w, add(q, [0, -1, 0])) != Block::Air {
                        best = 0;
                    }
                } else if b == flowing
                    && !matches!(
                        get(w, add(q, [0, -1, 0])),
                        Block::Air | Block::FlowingWater | Block::FlowingLava
                    )
                {
                    best = best.min(self.flow.get(&q).copied().unwrap_or(7) % 8);
                }
            }
            if nsource >= 2
                && source == Block::Water
                && (get(w, down).is_solid() || get(w, down) == Block::Water)
            {
                return Some((Block::Water, None));
            }
            let new = best
                + if source == Block::Water || w.generator() == rustcraft_voxel::Generator::Nether {
                    1
                } else {
                    2
                };
            (new < 8).then_some(new)
        };
        if let Some(level) = level {
            Some((flowing, Some(level)))
        } else if block == flowing {
            Some((Block::Air, None))
        } else {
            None
        }
    }
}
pub(crate) fn mix(mut x: u64) -> u64 {
    x ^= x >> 30;
    x = x.wrapping_mul(0xbf58476d1ce4e5b9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeated_machine_wakes_are_bounded_and_keep_the_first_deadline() {
        let mut env = Environment::default();
        let p = [2, 90, -4];
        for t in 1..=10_000 {
            env.wake(t, p);
        }
        assert_eq!(env.pending.due.len(), 7);
        assert_eq!(env.pending.scheduled.len(), 7);
        assert_eq!(env.pending.pop(1), None);
        for _ in 0..7 {
            assert!(env.pending.pop(2).is_some());
        }
        assert!(env.pending.scheduled.is_empty());
        env.wake(10_001, p);
        assert_eq!(env.pending.due.len(), 7);
    }

    #[test]
    fn old_queued_updates_reload_in_order_and_an_earlier_wake_wins() {
        let a = [0, 80, -1];
        let b = [1, 80, -1];
        let old = BTreeSet::from([(20, a), (20, b), (37, a)]);
        let mut updates: Updates =
            serde_json::from_slice(&serde_json::to_vec(&old).unwrap()).unwrap();
        updates.schedule(7, b);
        assert_eq!(updates.pop(7), Some(b));
        assert_eq!(updates.pop(19), None);
        assert_eq!(updates.pop(20), Some(a));
        assert_eq!(updates.pop(100), None);
        assert!(updates.scheduled.is_empty());
    }

    #[test]
    fn lightning_strikes_the_surface_and_changes_a_pig_and_exposed_player() {
        use crate::life::{Body, Creature, Explorer, Life};
        let mut w = World::new(7);
        let seed = w.seed();
        let x = (0..256)
            .find(|&x| climate::surface(seed, x, 0).biome != Biome::Desert)
            .unwrap() as i32;
        let t = (1..20000)
            .find(|t| mix(seed ^ *t).is_multiple_of(960))
            .unwrap();
        let roll = mix(seed ^ t);
        let observer = [
            (x - ((roll >> 24) % 65) as i32 + 32) as f32 + 0.5,
            121.,
            (32 - ((roll >> 40) % 65) as i32) as f32 + 0.5,
        ];
        w.set(x, 120, 0, Block::Log);
        for y in 121..HEIGHT as i32 {
            w.set(x, y, 0, Block::Air);
        }
        let at = [x as f32 + 0.5, 121., 0.5];
        let mut life = Life::default();
        life.time = t - 1;
        life.environment.until = t + 600;
        life.environment.weather = Weather::Thunder;
        life.entity(at, Body::Creature(Creature::Pig), 10);
        life.entity(at, Body::Creature(Creature::Creeper), 20);
        life.tick(&mut w, &[observer]);
        assert_eq!(
            life.environment.lightning,
            Some(Lightning {
                tick: t,
                at: [x, 121, 0]
            })
        );
        assert!(
            life.entities
                .iter()
                .any(|e| matches!(e.body, Body::Creature(Creature::Pigman)))
        );
        let snapshot = serde_json::to_vec(&life).unwrap();
        let reloaded: Life = serde_json::from_slice(&snapshot).unwrap();
        assert!(
            reloaded
                .visible(at)
                .iter()
                .any(|e| matches!(e.body, Body::ChargedCreeper))
        );
        assert_eq!(w.get(x, 121, 0), Block::Fire);
        let mut player = Explorer::default();
        life.tick_actor(&mut w, &mut player, at, false);
        assert!(player.vitals.health <= 15);
        let mut sheltered = Explorer::default();
        life.tick_actor(&mut w, &mut sheltered, [at[0], 118., at[2]], false);
        assert_eq!(sheltered.vitals.health, 20);
    }

    #[test]
    fn a_lit_underground_farm_grows_while_its_sealed_neighbor_stays_dormant() {
        let mut w = World::new(27);
        let mut env = Environment::default();
        let fields = [[0, 85, 0], [20, 85, 0]];
        for [x, y, z] in fields {
            for dx in -2_i32..=2 {
                for dz in -2_i32..=2 {
                    for dy in -1..=3 {
                        let shell = dx.abs_diff(0i32) == 2
                            || dz.abs_diff(0i32) == 2
                            || !((0..3).contains(&dy));
                        w.set(
                            x + dx,
                            y + dy,
                            z + dz,
                            if shell { Block::Stone } else { Block::Air },
                        );
                    }
                }
            }
            w.set(x, y - 1, z, Block::Farmland);
            assert!(env.plant(&mut w, 0, [x, y, z], Block::Wheat));
        }
        w.set(1, 86, 0, Block::Glowstone);
        for n in 1..=120 {
            env.tick(&mut w, n * 240, &[[0.5, 85., 0.5]]);
        }
        assert!(env.mature(fields[0]));
        assert_eq!(env.crops[&fields[1]], 0);
    }
    #[test]
    fn flint_and_steel_ignites_wood_through_player_use() {
        use crate::life::{Aim, Command, Explorer, Life};
        let mut w = World::new(6);
        let mut life = Life::default();
        let mut player = Explorer::default();
        player.pack.items.belt[0] = Some(Stack::one(259));
        w.set(1, 121, 0, Block::Log);
        w.set(1, 122, 0, Block::Air);
        let p = [1, 122, 0];
        let aim = Aim {
            feet: [0.5, 121., 0.5],
            direction: [1., 0., 0.],
            slot: 0,
            hit: Some(([1, 121, 0], p)),
            can_place: true,
        };
        let outcome = life.act(&mut w, &mut player, aim, false, Some(Command::Use));
        assert_eq!(outcome.changed, Some(p));
        assert_eq!(get(&mut w, p), Block::Fire);
        assert_eq!(player.pack.items.belt[0].unwrap().damage(), 1);
    }

    #[test]
    fn a_frozen_river_freezes_at_night_and_thaws_under_the_midday_sky() {
        let mut w = World::new(7);
        let mut env = Environment::default();
        let p = [3, 116, 15];
        w.set(3, 116, 15, Block::Water);
        w.set(3, 120, 15, Block::Stone);
        env.surface_weather(&mut w, 18_000, 18_000, p, Biome::FrozenRiver);
        assert_eq!(get(&mut w, p), Block::Water);
        w.set(3, 120, 15, Block::Air);
        env.surface_weather(&mut w, 18_000, 18_000, p, Biome::FrozenRiver);
        assert_eq!(get(&mut w, p), Block::Ice);
        env.surface_weather(&mut w, 30_000, 6_000, p, Biome::FrozenRiver);
        assert_eq!(get(&mut w, p), Block::Water);
    }
}
