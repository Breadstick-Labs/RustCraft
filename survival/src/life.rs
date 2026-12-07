use crate::{Difficulty, Furnace, Pack, Slot, Stack, Vitals, harvest, wear_tool};
use rustcraft_voxel::{Block, HEIGHT, World};
use serde::{Deserialize, Serialize};

mod farming;
mod mechanisms;
mod storage;
mod wildlife;
pub type Cell = [i32; 3];
pub type Point = [f32; 3];
pub const DAY: u64 = 24_000;

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub enum Station {
    #[default]
    Closed,
    Pack,
    Table(Cell),
    Furnace(Cell),
    Chest(Cell),
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Command {
    Inventory,
    Close,
    Click(Slot, bool),
    Use,
    Attack,
    Respawn,
}
#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct Explorer {
    #[serde(default)]
    pub owner: u64,
    #[serde(default)]
    pub poison: u16,
    pub pack: Pack,
    pub vitals: Vitals,
    pub station: Station,
    #[serde(default)]
    pub mount: Option<Ride>,
    #[serde(default)]
    pub chart: Vec<u8>,
    #[serde(skip)]
    moving: bool,
    pub bed: Option<Cell>,
    #[serde(skip)]
    mining: Option<(Cell, u16, u16)>,
    pub progress: f32,
    #[serde(skip)]
    last_height: Option<f32>,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Creature {
    Zombie,
    Sheep,
    Cow,
    Pig,
    Chicken,
    Mooshroom,
    Spider,
    Creeper,
    Wolf,
    Squid,
    Villager,
    SnowGolem,
    Skeleton,
    CaveSpider,
    Silverfish,
    Slime,
    Enderman,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Body {
    Drop(Stack),
    Creature(Creature),
    Young(Creature),
    Missile { velocity: Point, arrow: bool },
    Vehicle(rustcraft_voxel::vehicles::VehicleKind, f32),
    Thrown { velocity: Point, item: u16 },
    SaddledPig,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entity {
    pub id: u64,
    pub at: Point,
    pub body: Body,
    pub health: u8,
    age: u32,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Life {
    pub time: u64,
    pub entities: Vec<Entity>,
    furnaces: Vec<(Cell, Furnace)>,
    torches: std::collections::BTreeSet<Cell>,
    next_id: u64,
    #[serde(default)]
    pub environment: crate::environment::Environment,
    #[serde(default)]
    pub machines: rustcraft_voxel::machines::Machines,
    #[serde(default)]
    pub fleet: rustcraft_voxel::vehicles::Fleet,
    #[serde(default)]
    atlas: rustcraft_voxel::maps::Atlas,
    #[serde(skip)]
    pub notes: Vec<rustcraft_voxel::machines::Note>,
    #[serde(default)]
    saddles: std::collections::BTreeMap<u64, Option<(u64, u64)>>,
    #[serde(default)]
    throwers: std::collections::BTreeMap<u64, u64>,
    #[serde(default)]
    arrivals: std::collections::BTreeMap<u64, Point>,
    #[serde(skip)]
    pub impacts: Vec<Impact>,
    #[serde(skip)]
    last_blast: Option<(u64, Cell)>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Ride {
    Craft(u64),
    Pig(u64),
}
#[derive(Clone, Copy, Debug)]
pub struct Impact {
    pub projectile: u64,
    pub item: u16,
    pub at: Point,
    pub owner: Option<u64>,
}
#[derive(Clone, Copy, Debug)]
pub struct Aim {
    pub feet: Point,
    pub direction: Point,
    pub slot: usize,
    pub hit: Option<(Cell, Cell)>,
    pub can_place: bool,
}
#[derive(Default)]
pub struct Outcome {
    pub changed: Option<Cell>,
    pub teleport: Option<Point>,
}

fn at(w: &mut World, p: Cell) -> Block {
    w.get(p[0], p[1], p[2])
}
fn cell(p: Point) -> Cell {
    p.map(|v| v.floor() as i32)
}
fn center(p: Cell) -> Point {
    [p[0] as f32 + 0.5, p[1] as f32 + 0.3, p[2] as f32 + 0.5]
}
fn dist(a: Point, b: Point) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum()
}
fn ground(w: &mut World, x: i32, z: i32) -> Option<i32> {
    (1..HEIGHT as i32 - 2).rev().find(|&y| {
        at(w, [x, y - 1, z]).is_solid()
            && at(w, [x, y, z]) == Block::Air
            && at(w, [x, y + 1, z]) == Block::Air
    })
}
fn burnable_food(id: u16) -> Option<(u8, f32)> {
    match id {
        260 => Some((4, 0.3)),
        282 => Some((6, 0.6)),
        297 => Some((5, 0.6)),
        319 | 363 => Some((3, 0.3)),
        320 | 364 => Some((8, 0.8)),
        349 | 365 => Some((2, 0.3)),
        350 | 366 => Some((5, 0.6)),
        360 | 357 => Some((2, 0.3)),
        _ => None,
    }
}
fn consume(slot: &mut Option<Stack>) {
    crate::inventory::take_one(slot);
}
#[derive(Deserialize)]
pub struct LegacyExplorer {
    pack: Pack,
    vitals: Vitals,
    station: Station,
    bed: Option<Cell>,
    progress: f32,
}
impl From<LegacyExplorer> for Explorer {
    fn from(v: LegacyExplorer) -> Self {
        Self {
            pack: v.pack,
            vitals: v.vitals,
            station: v.station,
            bed: v.bed,
            progress: v.progress,
            ..Default::default()
        }
    }
}
#[derive(Deserialize)]
pub struct LegacyLife {
    time: u64,
    entities: Vec<Entity>,
    furnaces: Vec<(Cell, Furnace)>,
    torches: std::collections::BTreeSet<Cell>,
    next_id: u64,
}
impl From<LegacyLife> for Life {
    fn from(v: LegacyLife) -> Self {
        Self {
            time: v.time,
            entities: v.entities,
            furnaces: v.furnaces,
            torches: v.torches,
            next_id: v.next_id,
            ..Default::default()
        }
    }
}
impl Life {
    pub fn wake(&mut self, p: Cell) {
        self.environment.wake(self.time, p)
    }
    pub fn change(&mut self, w: &mut World, p: Cell, b: Block) -> bool {
        let old = at(w, p);
        if old == Block::Chest && b != old {
            self.spill_storage(w, p);
        }
        self.environment.set(w, self.time, p, b)
    }
    pub fn take_changes(&mut self) -> Vec<Cell> {
        let mut changed = self.environment.take_changes();
        for &p in &changed {
            self.machines.neighbor_change(p);
        }
        for p in self.machines.take_changes() {
            self.environment.wake(self.time, p);
            changed.push(p);
        }
        changed.sort_unstable();
        changed.dedup();
        changed
    }
    pub fn chest(&self, p: Cell) -> Option<&crate::environment::Chest> {
        self.environment.chests.get(&p)
    }
    pub fn night(&self) -> bool {
        (12500..23500).contains(&(self.time % DAY))
    }
    pub fn daylight(&self) -> f32 {
        let t = self.time % DAY;
        let base = match t {
            0..=11999 => 1.,
            12000..=13999 => 1. - (t - 12000) as f32 / 2000. * 0.84,
            14000..=21999 => 0.16,
            _ => 0.16 + (t - 22000) as f32 / 2000. * 0.84,
        };
        base * match self.environment.weather {
            crate::environment::Weather::Clear => 1.0,
            crate::environment::Weather::Rain => 0.78,
            crate::environment::Weather::Thunder => 0.53,
        }
    }
    fn entity(&mut self, at: Point, body: Body, health: u8) {
        self.next_id = self.next_id.wrapping_add(1);
        self.entities.push(Entity {
            id: self.next_id,
            at,
            body,
            health,
            age: 0,
        });
    }
    pub fn drop_stack(&mut self, at: Point, s: Stack) {
        self.entity(at, Body::Drop(s), 1)
    }
    pub fn visible(&self, feet: Point) -> Vec<Entity> {
        self.entities
            .iter()
            .filter(|e| dist(e.at, feet) < 96. * 96.)
            .cloned()
            .map(|mut e| {
                if matches!(e.body, Body::Creature(Creature::Pig))
                    && self.saddles.contains_key(&e.id)
                {
                    e.body = Body::SaddledPig;
                }
                e
            })
            .chain(
                self.fleet
                    .views()
                    .filter(|v| dist(v.at, feet) < 96. * 96.)
                    .map(|v| Entity {
                        id: v.id,
                        at: v.at,
                        body: Body::Vehicle(v.kind, v.yaw),
                        health: 1,
                        age: 0,
                    }),
            )
            .take(512)
            .collect()
    }
    pub fn furnace_at(&self, p: Cell) -> Option<&Furnace> {
        self.furnaces
            .iter()
            .find(|entry| entry.0 == p)
            .map(|v| &v.1)
    }
    fn forge(&mut self, p: Cell) -> &mut Furnace {
        let i = self
            .furnaces
            .iter()
            .position(|v| v.0 == p)
            .unwrap_or_else(|| {
                self.furnaces.push((p, Furnace::default()));
                self.furnaces.len() - 1
            });
        &mut self.furnaces[i].1
    }
    pub fn close(&mut self, actor: &mut Explorer, feet: Point) {
        for s in actor.pack.close() {
            self.drop_stack(feet, s)
        }
        actor.station = Station::Closed;
    }
    pub fn nearest_light(&self, feet: Point) -> Option<Cell> {
        let p = cell(feet);
        self.torches
            .range([p[0] - 15, i32::MIN, i32::MIN]..=[p[0] + 15, i32::MAX, i32::MAX])
            .filter(|q| dist(center(**q), feet) <= 15. * 15.)
            .min_by_key(|q| dist(center(**q), feet) as u32)
            .copied()
    }
    fn illuminated(&self, p: Cell) -> bool {
        self.torches
            .range([p[0] - 7, i32::MIN, i32::MIN]..=[p[0] + 7, i32::MAX, i32::MAX])
            .any(|q| p.iter().zip(q).map(|(x, y)| x.abs_diff(*y)).sum::<u32>() <= 6)
    }
    pub fn tick(&mut self, w: &mut World, players: &[Point]) {
        self.time = self.time.wrapping_add(1);
        self.environment.tick(w, self.time, players);
        self.step_machines(w, players);
        for (_, f) in &mut self.furnaces {
            f.tick()
        }
        if !players.is_empty() && (self.time == 1 || self.time.is_multiple_of(160)) {
            let n = self.time / 160;
            let p = cell(players[(n as usize) % players.len()]);
            let h = w.seed().wrapping_add(n.wrapping_mul(6364136223846793005));
            let x = p[0] + if h & 1 == 0 { 9 } else { -9 } + ((h >> 12) % 7) as i32;
            let z = p[2] + if h & 2 == 0 { 8 } else { -8 } + ((h >> 16) % 6) as i32;
            self.spawn_local(w, players[(n as usize) % players.len()], x, z, h, n);
        }
        self.wildlife_step(w, players);
        let night = self.night();
        let mut eggs = vec![];
        let mut blasts = vec![];
        for e in &mut self.entities {
            if let Body::Young(kind) = e.body
                && kind != Creature::Slime
                && e.age >= 24_000
            {
                e.body = Body::Creature(kind);
            }
            e.age = e.age.saturating_add(1);
            let nearest = players
                .iter()
                .min_by(|a, b| dist(**a, e.at).total_cmp(&dist(**b, e.at)));
            if nearest.is_none_or(|p| dist(*p, e.at) > 64. * 64.) {
                continue;
            }
            if matches!(e.body, Body::Missile { .. } | Body::Thrown { .. }) {
                continue;
            }
            let mut c = cell(e.at);
            if !at(w, [c[0], c[1] - 1, c[2]]).is_solid()
                && !(matches!(e.body, Body::Creature(Creature::Squid)) && at(w, c).is_fluid())
            {
                e.at[1] -= 0.24;
            }
            if let Body::Creature(kind) = e.body {
                let target = nearest.unwrap();
                if matches!(kind, Creature::Zombie | Creature::Skeleton)
                    && !night
                    && self.time.is_multiple_of(20)
                    && (c[1] + 2..HEIGHT as i32).all(|y| !at(w, [c[0], y, c[2]]).is_solid())
                {
                    e.health = e.health.saturating_sub(1);
                }
                if kind == Creature::Chicken && e.age.is_multiple_of(7200) {
                    eggs.push(e.at);
                }
                if kind == Creature::Creeper
                    && dist(e.at, *target) < 6.0
                    && e.age.is_multiple_of(30)
                {
                    e.health = 0;
                    blasts.push(cell(e.at));
                }
                {
                    if matches!(kind, Creature::Wolf) && self.environment.owner.contains_key(&e.id)
                    {
                        continue;
                    }
                    let aggressive = matches!(
                        kind,
                        Creature::Zombie
                            | Creature::Creeper
                            | Creature::CaveSpider
                            | Creature::Silverfish
                            | Creature::Slime
                    ) || (kind == Creature::Enderman
                        && self
                            .environment
                            .angry
                            .get(&e.id)
                            .is_some_and(|&t| t > self.time))
                        || (kind == Creature::Spider && night);
                    let phase = crate::environment::mix(e.id ^ (self.time / 100));
                    let dx = if aggressive {
                        target[0] - e.at[0]
                    } else {
                        (phase % 3) as f32 - 1.
                    };
                    let dz = if aggressive {
                        target[2] - e.at[2]
                    } else {
                        ((phase >> 8) % 3) as f32 - 1.
                    };
                    let len = dx.hypot(dz).max(1.);
                    for (axis, d) in [(0, dx), (2, dz)] {
                        let mut next = e.at;
                        next[axis] += if aggressive { 0.075 } else { 0.025 } * d / len;
                        c = cell(next);
                        if !at(w, c).is_solid() && !at(w, [c[0], c[1] + 1, c[2]]).is_solid() {
                            e.at = next;
                        }
                    }
                }
            }
        }
        for p in blasts {
            for dx in -2..=2 {
                for dy in -2..=2 {
                    for dz in -2..=2 {
                        if dx * dx + dy * dy + dz * dz <= 5 {
                            let q = [p[0] + dx, p[1] + dy, p[2] + dz];
                            if !matches!(
                                at(w, q),
                                Block::Bedrock
                                    | Block::Obsidian
                                    | Block::Chest
                                    | Block::EndPortalFrame
                            ) {
                                self.change(w, q, Block::Air);
                            }
                        }
                    }
                }
            }
        }
        for p in eggs {
            self.drop_stack(p, Stack::one(344));
        }
        self.entities
            .retain(|e| e.health > 0 && !matches!(e.body,Body::Drop(_) if e.age>=6000));
    }
    pub fn tick_actor(&mut self, w: &mut World, a: &mut Explorer, feet: Point, moving: bool) {
        a.moving = moving;
        if let Some((t, p)) = self.last_blast
            && t == self.time
        {
            let d = dist(center(p), feet).sqrt();
            if d < 5. {
                a.vitals.hit(((5. - d) * 5.) as u8);
            }
        }
        if a.vitals.health == 0 {
            return;
        }
        if a.poison > 0 {
            a.poison -= 1;
            if a.poison.is_multiple_of(25) && a.vitals.health > 1 {
                a.vitals.hit(1);
            }
        }
        let p = cell(feet);
        let eye = cell([feet[0], feet[1] + 1.62, feet[2]]);
        let wet = at(w, p).launch_id() == 9 || at(w, p).launch_id() == 8;
        let submerged = matches!(at(w, eye).launch_id(), 8 | 9);
        let lava = matches!(at(w, p).launch_id(), 10 | 11);
        a.vitals.tick(
            Difficulty::Normal,
            submerged,
            wet,
            at(w, p).launch_id() == 51,
            lava,
        );
        if moving {
            a.vitals.exhaust(0.002);
        }
        let feet_on = at(w, [p[0], (feet[1] - 0.06).floor() as i32, p[2]]).is_solid();
        let height = a.last_height.unwrap_or(feet[1]).max(feet[1]);
        if feet_on && a.mount.is_none() {
            let fall = (height - feet[1] - 3.).ceil().max(0.) as u8;
            if fall > 0 {
                a.vitals.hit(fall)
            }
        }
        a.last_height = Some(if feet_on || wet || a.mount.is_some() {
            feet[1]
        } else {
            height
        });
        for e in &mut self.entities {
            if matches!(e.body, Body::Creature(Creature::Wolf))
                && self.environment.owner.get(&e.id) == Some(&a.owner)
                && !self.environment.sitting.contains(&e.id)
            {
                let d = dist(e.at, feet);
                if d > 12. && d < 400. {
                    for axis in [0, 2] {
                        let mut next = e.at;
                        next[axis] += (feet[axis] - e.at[axis]) / d.sqrt() * 0.13;
                        if !at(w, cell(next)).is_solid() {
                            e.at = next
                        }
                    }
                } else if d >= 400.
                    && let Some(y) = ground(w, p[0] + 1, p[2])
                {
                    e.at = center([p[0] + 1, y, p[2]]);
                }
            }
            if matches!(
                e.body,
                Body::Missile { arrow: true, .. } | Body::Thrown { item: 262, .. }
            ) && dist([feet[0], feet[1] + 1., feet[2]], e.at) < 1.0
                && e.health > 0
            {
                a.vitals.hit(4);
                e.health = 0;
            }
            if dist(feet, e.at) > 2.3 {
                continue;
            }
            match e.body {
                Body::Drop(s) if e.age >= 10 => match a.pack.items.insert(s) {
                    Some(left) => e.body = Body::Drop(left),
                    None => e.health = 0,
                },
                Body::Creature(Creature::CaveSpider) if self.time.is_multiple_of(20) => {
                    a.vitals.hit(2);
                    a.poison = 140;
                }
                Body::Creature(
                    Creature::Zombie
                    | Creature::Spider
                    | Creature::Silverfish
                    | Creature::Slime
                    | Creature::Creeper,
                ) if self.time.is_multiple_of(20) => a.vitals.hit(3),
                _ => {}
            }
        }
        self.entities.retain(|e| e.health > 0);
        if a.vitals.health == 0 {
            for s in a.pack.death_drops() {
                self.drop_stack(feet, s)
            }
            a.station = Station::Closed;
        }
    }
    fn attack(&mut self, aim: Aim, held: u16) -> bool {
        let eye = [aim.feet[0], aim.feet[1] + 1.62, aim.feet[2]];
        let limit = aim
            .hit
            .map_or(4., |(h, _)| dist(center(h), eye).sqrt().min(4.));
        let target = self
            .entities
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                if !matches!(e.body, Body::Creature(_) | Body::Young(Creature::Slime)) {
                    return None;
                }
                let d = [e.at[0] - eye[0], e.at[1] + 0.65 - eye[1], e.at[2] - eye[2]];
                let along = (0..3).map(|i| d[i] * aim.direction[i]).sum::<f32>();
                let off = (0..3)
                    .map(|i| (d[i] - along * aim.direction[i]).powi(2))
                    .sum::<f32>();
                ((0.0..=limit).contains(&along) && off < 0.72).then_some((i, along))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((i, _)) = target else { return false };
        let damage = match held {
            268 | 283 => 4,
            272 => 5,
            267 => 6,
            276 => 7,
            _ => 1,
        };
        let e = &mut self.entities[i];
        if matches!(e.body, Body::Creature(Creature::Enderman)) {
            self.environment.angry.insert(e.id, self.time + 800);
        }
        e.health = e.health.saturating_sub(damage);
        if e.health == 0 {
            let e = self.entities.swap_remove(i);
            let id = match e.body {
                Body::Creature(Creature::Sheep) => 35,
                Body::Creature(Creature::Cow | Creature::Mooshroom) => 363,
                Body::Creature(Creature::Enderman) => 368,
                Body::Creature(Creature::Squid) => 351,
                Body::Creature(Creature::Skeleton) => 352,
                Body::Creature(Creature::CaveSpider) => 375,
                Body::Creature(Creature::Slime) | Body::Young(Creature::Slime) => 341,
                Body::Creature(Creature::SnowGolem) => 332,
                Body::Creature(Creature::Wolf | Creature::Villager | Creature::Silverfish) => 0,
                Body::Creature(Creature::Pig) => 319,
                Body::Creature(Creature::Chicken) => 365,
                Body::Creature(Creature::Spider) => 287,
                Body::Creature(Creature::Creeper) => 289,
                _ => 367,
            };
            if matches!(e.body, Body::Creature(Creature::Cow | Creature::Mooshroom)) {
                self.drop_stack(e.at, Stack::one(334));
            }
            if matches!(e.body, Body::Creature(Creature::Slime)) {
                for d in [-0.4, 0.4] {
                    self.entity(
                        [e.at[0] + d, e.at[1], e.at[2]],
                        Body::Young(Creature::Slime),
                        2,
                    );
                }
            } else if id != 0 && (!self.environment.shorn.remove(&e.id) || id != 35) {
                self.drop_stack(e.at, Stack::one(id));
            }
        }
        true
    }

    pub fn act(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        mining: bool,
        cmd: Option<Command>,
    ) -> Outcome {
        let mut out = Outcome::default();
        let Some(held) = a.pack.items.belt.get(aim.slot).copied() else {
            return out;
        };
        let id = held.map_or(0, |s| s.id);
        if a.vitals.health == 0 {
            if let Some(id) = a.mount.take() {
                self.release_ride(id, a.owner);
            }
            if matches!(cmd, Some(Command::Respawn)) {
                let start = a
                    .bed
                    .filter(|&b| at(w, b).launch_id() == 26)
                    .and_then(|b| {
                        [(1, 0), (-1, 0), (0, 1), (0, -1)]
                            .into_iter()
                            .find_map(|(x, z)| {
                                let p = [b[0] + x, b[1], b[2] + z];
                                (at(w, [p[0], p[1] - 1, p[2]]).is_solid()
                                    && at(w, p) == Block::Air
                                    && at(w, [p[0], p[1] + 1, p[2]]) == Block::Air)
                                    .then_some(p)
                            })
                    })
                    .unwrap_or_else(|| w.generator().spawn(w.seed()));
                a.vitals = Vitals::default();
                a.last_height = None;
                out.teleport = Some([
                    start[0] as f32 + 0.5,
                    start[1] as f32,
                    start[2] as f32 + 0.5,
                ]);
            }
            return out;
        }
        let eye = [aim.feet[0], aim.feet[1] + 1.62, aim.feet[2]];
        for e in &self.entities {
            if matches!(e.body, Body::Creature(Creature::Enderman)) {
                let d = [e.at[0] - eye[0], e.at[1] + 2.5 - eye[1], e.at[2] - eye[2]];
                let len = d.iter().map(|v| v * v).sum::<f32>().sqrt();
                if len < 24.
                    && len > 0.
                    && d.iter().zip(aim.direction).map(|(v, a)| v * a).sum::<f32>() / len > 0.998
                    && aim.hit.is_none()
                {
                    self.environment.angry.insert(e.id, self.time + 800);
                }
            }
        }
        if matches!(a.station, Station::Closed) && self.travel(w, a, aim, cmd, &mut out) {
            return out;
        }
        match cmd {
            Some(Command::Inventory) => {
                self.close(a, aim.feet);
                a.station = Station::Pack;
            }
            Some(Command::Close) => self.close(a, aim.feet),
            Some(Command::Click(slot, right)) => match a.station {
                Station::Closed => {}
                Station::Chest(p)
                    if dist(aim.feet, center(p)) <= 36. && at(w, p) == Block::Chest =>
                {
                    if let Slot::Chest(i) = slot {
                        if let Some(dest) = self.storage_slot(p, i) {
                            Pack::transfer(&mut a.pack.cursor, dest, right);
                        }
                    } else if matches!(slot, Slot::Belt(_) | Slot::Bag(_)) {
                        a.pack.click(slot, right, false, None);
                    }
                }
                Station::Pack => {
                    a.pack.click(slot, right, false, None);
                }
                Station::Table(p)
                    if dist(aim.feet, center(p)) <= 36. && at(w, p).launch_id() == 58 =>
                {
                    a.pack.click(slot, right, true, None);
                }
                Station::Furnace(p)
                    if dist(aim.feet, center(p)) <= 36. && at(w, p).launch_id() == 61 =>
                {
                    a.pack.click(slot, right, false, Some(self.forge(p)));
                }
                _ => self.close(a, aim.feet),
            },
            Some(Command::Use) if matches!(a.station, Station::Closed) => {
                if self.pet_use(a, aim, id) {
                    return out;
                }
                if let Some((h, p)) = aim.hit {
                    if self.farm_use(w, a, aim, (h, p), id, &mut out) {
                        return out;
                    }
                    match at(w, h).launch_id() {
                        54 => {
                            if self.open_storage(w, h) {
                                a.station = Station::Chest(h);
                            }
                            return out;
                        }
                        58 => {
                            a.station = Station::Table(h);
                            return out;
                        }
                        61 => {
                            a.station = Station::Furnace(h);
                            self.forge(h);
                            return out;
                        }
                        26 => {
                            if self.night()
                                && !self.entities.iter().any(|e| {
                                    matches!(e.body, Body::Creature(Creature::Zombie))
                                        && dist(e.at, center(h)) < 64.
                                })
                            {
                                a.bed = Some(h);
                                self.time = (self.time / DAY + 1) * DAY;
                            }
                            return out;
                        }
                        _ => {}
                    }
                    let block = match id {
                        355 => 26,
                        331 => 55,
                        356 => 93,
                        324 => 64,
                        330 => 71,
                        1..=122 => id,
                        _ => 0,
                    };
                    if block != 0
                        && let Some(b) = Block::from_launch_id(block)
                        && aim.can_place
                        && at(w, p) == Block::Air
                        && (b != Block::Chest || Self::can_pair(w, p))
                        && (!matches!(block, 64 | 71)
                            || (p[1] + 1 < HEIGHT as i32
                                && at(w, [p[0], p[1] + 1, p[2]]) == Block::Air))
                        && self.change(w, p, b)
                    {
                        consume(&mut a.pack.items.belt[aim.slot]);
                        if block == 86 {
                            self.construct_golem(w, p);
                        }
                        self.machines.edit(
                            w,
                            p,
                            aim.direction,
                            std::array::from_fn(|i| h[i] - p[i]),
                        );
                        if block == 50 {
                            self.torches.insert(p);
                        }
                        out.changed = Some(p);
                        return out;
                    }
                }
                if let Some((points, sat)) = burnable_food(id)
                    && a.vitals.eat(points, sat)
                {
                    consume(&mut a.pack.items.belt[aim.slot]);
                }
            }
            Some(Command::Attack)
                if matches!(a.station, Station::Closed) && self.attack(aim, id) =>
            {
                wear_tool(&mut a.pack.items.belt[aim.slot], 1);
                return out;
            }
            _ => {}
        }
        if mining
            && matches!(a.station, Station::Closed)
            && let Some((p, _)) = aim.hit
        {
            let p = if at(w, p).is_upper_door() {
                [p[0], p[1] - 1, p[2]]
            } else {
                p
            };
            let block = at(w, p).launch_id();
            if let Some(h) = harvest(block, id, false, true) {
                let n = a
                    .mining
                    .filter(|(pos, b, _)| *pos == p && *b == block)
                    .map_or(1, |(_, _, v)| v.saturating_add(1));
                a.mining = Some((p, block, n));
                a.progress = f32::from(n) / f32::from(h.ticks);
                if n < h.ticks {
                    return out;
                }
                let mature = self.environment.mature(p);
                if self.change(w, p, Block::Air) {
                    if block == 97 {
                        self.entity(center(p), Body::Creature(Creature::Silverfish), 8);
                    }
                    if block == 59 && mature {
                        self.drop_stack(center(p), Stack::one(296));
                    }
                    out.changed = Some(p);
                    self.machines.edit(w, p, aim.direction, [0, -1, 0]);
                    self.torches.remove(&p);
                    if let Some(s) = h.drop {
                        self.drop_stack(center(p), s)
                    }
                    if block == 61
                        && let Some(i) = self.furnaces.iter().position(|v| v.0 == p)
                    {
                        let f = self.furnaces.swap_remove(i).1;
                        for s in [f.input, f.fuel, f.output].into_iter().flatten() {
                            self.drop_stack(center(p), s)
                        }
                    }
                    wear_tool(&mut a.pack.items.belt[aim.slot], 1);
                    a.vitals.exhaust(0.025);
                }
            }
        }
        a.mining = None;
        a.progress = 0.;
        out
    }
}
