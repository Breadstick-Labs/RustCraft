use crate::{Difficulty, Furnace, Pack, Slot, Stack, Vitals, harvest, wear_tool};
use rustcraft_voxel::{Block, HEIGHT, World};
use serde::{Deserialize, Serialize};

pub mod combat;
pub mod equipment;
mod farming;
mod fieldcraft;
mod loot;
mod mechanisms;
mod splash;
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
    Brew(Cell),
    Enchant(Cell),
    Sign(Cell),
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Command {
    Inventory,
    Close,
    Click(Slot, bool),
    Use,
    Attack,
    Respawn,
    Enchant(u8),
    DismissEnding,
    WriteSign(u8, [char; 15]),
    Toss,
    PickBlock,
    CreativeSlot(u16),
    ToggleFlight,
    ReleaseWeapon,
    CancelWeapon,
}
#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct Explorer {
    #[serde(skip)]
    pub jump_held: bool,
    #[serde(default)]
    pub mode: crate::progress::Mode,
    #[serde(default)]
    pub journal: crate::progress::Progress,
    #[serde(default)]
    pub flying: bool,
    #[serde(skip)]
    last_position: Option<Point>,
    #[serde(default)]
    rail_origin: Option<Point>,
    #[serde(default)]
    pig_peak: Option<f32>,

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
    mining: Option<(Cell, Block, u16, u16)>,
    #[serde(default)]
    pub journey: crate::travel::Journey,
    #[serde(default)]
    pub gear: equipment::Gear,
    pub progress: f32,
    #[serde(skip)]
    last_height: Option<f32>,
    #[serde(skip)]
    weapon: Option<combat::WeaponUse>,
    #[serde(skip)]
    falling: bool,
    /// Zero denotes a raised sword. Bow progress runs from one to twenty-one.
    #[serde(default)]
    pub weapon_pose: Option<u8>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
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
    Blaze,
    Ghast,
    Pigman,
    MagmaCube,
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
    ChargedCreeper,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entity {
    #[serde(default)]
    pub fleece: u8,
    pub id: u64,
    pub at: Point,
    pub body: Body,
    pub health: u8,
    age: u32,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Life {
    #[serde(default)]
    pub encounter: crate::encounter::Encounter,
    #[serde(default)]
    pub furnishings: crate::furnishings::Furnishings,
    #[serde(default)]
    arrow_starts: std::collections::BTreeMap<u64, Point>,
    #[serde(default)]
    ranged_kills: std::collections::BTreeMap<u64, (u32, bool, bool)>,
    #[serde(default)]
    drawn_arrows: std::collections::BTreeMap<u64, (bool, bool)>,
    #[serde(default)]
    creature_recovery: std::collections::BTreeMap<u64, (u64, u8)>,
    pub time: u64,
    #[serde(default)]
    day_offset: u64,
    #[serde(default)]
    pub rules: crate::rules::ServerRules,
    pub entities: Vec<Entity>,
    #[serde(skip)]
    defeated: Vec<(u64, Entity)>,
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
    blasts: Vec<rustcraft_voxel::machines::Blast>,
    #[serde(default)]
    charged_creepers: std::collections::BTreeSet<u64>,
    #[serde(default)]
    creeper_fuses: std::collections::BTreeMap<u64, u8>,
    #[serde(default)]
    pub gates: Vec<Cell>,
    #[serde(default)]
    pigman_anger: u64,
    #[serde(default)]
    burning: std::collections::BTreeMap<u64, u64>,
    #[serde(default)]
    alchemy: splash::Alchemy,
    #[serde(default)]
    pub brewing: Vec<(Cell, crate::alchemy::BrewingStand)>,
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
    pub travel: Option<crate::travel::Travel>,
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
fn collision_parts(w: &mut World, [x, y, z]: Cell) -> rustcraft_voxel::shape::Shape {
    let b = at(w, [x, y, z]);
    let neighbors = if rustcraft_voxel::shape::connected(b) {
        [[-1, 0], [1, 0], [0, -1], [0, 1]].map(|[dx, dz]| at(w, [x + dx, y, z + dz]))
    } else {
        [Block::Air; 4]
    };
    rustcraft_voxel::shape::at(b, neighbors, true)
}
fn creature_can_move(w: &mut World, feet: Point) -> bool {
    let [x, y, z] = cell(feet);
    let [lx, _, lz] = feet.map(|p| (p - p.floor()) * 16.);
    (y - 1..=(feet[1] + 1.).floor() as i32).all(|level| {
        collision_parts(w, [x, level, z]).parts().iter().all(|b| {
            lx < f32::from(b.min[0])
                || lx >= f32::from(b.max[0])
                || lz < f32::from(b.min[2])
                || lz >= f32::from(b.max[2])
                || feet[1] >= level as f32 + f32::from(b.max[1]) / 16.
                || feet[1] + 1. <= level as f32 + f32::from(b.min[1]) / 16.
        })
    })
}
// Follow the collision surface under a grounded creature, including half slabs.
fn settle_feet(w: &mut World, feet: Point) -> f32 {
    let [x, y, z] = cell(feet);
    let lx = (feet[0] - x as f32) * 16.;
    let lz = (feet[2] - z as f32) * 16.;
    let mut next = feet[1] - 0.24;
    for level in y - 2..=y {
        for part in collision_parts(w, [x, level, z]).parts() {
            let top = level as f32 + f32::from(part.max[1]) / 16.;
            if top <= feet[1] + 0.001
                && lx >= f32::from(part.min[0])
                && lx < f32::from(part.max[0])
                && lz >= f32::from(part.min[2])
                && lz < f32::from(part.max[2])
            {
                next = next.max(top);
            }
        }
    }
    next
}

#[test]
fn land_creatures_settle_on_full_and_partial_surfaces() {
    let mut w = World::new(7);
    for (block, height) in [(Block::Stone, 117.), (Block::Slab, 116.5)] {
        w.set(0, 116, 0, block);
        let mut feet = [0.5, 118.3, 0.5];
        for _ in 0..16 {
            feet[1] = settle_feet(&mut w, feet);
        }
        assert_eq!(feet[1], height);
        assert!(creature_can_move(&mut w, feet));
        feet[1] -= 0.1;
        assert!(!creature_can_move(&mut w, feet));
    }
}
impl Explorer {
    pub fn mining_cell(&self) -> Option<[i32; 3]> {
        self.mining.map(|(p, ..)| p)
    }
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
// Version 2 checkpoints use positional Postcard records. Keep the original entity
// layout here so fields added to the current network and JSON formats cannot shift it.
#[derive(Deserialize)]
struct LegacyEntity {
    id: u64,
    at: Point,
    body: Body,
    health: u8,
    age: u32,
}

impl From<LegacyEntity> for Entity {
    fn from(old: LegacyEntity) -> Self {
        Self {
            id: old.id,
            at: old.at,
            body: old.body,
            health: old.health,
            age: old.age,
            fleece: 0,
        }
    }
}

#[derive(Deserialize)]
pub struct LegacyLife {
    time: u64,
    entities: Vec<LegacyEntity>,
    furnaces: Vec<(Cell, Furnace)>,
    torches: std::collections::BTreeSet<Cell>,
    next_id: u64,
}
impl From<LegacyLife> for Life {
    fn from(v: LegacyLife) -> Self {
        Self {
            time: v.time,
            entities: v.entities.into_iter().map(Entity::from).collect(),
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
        let broken = b != Block::Obsidian && !self.gates.is_empty() && old == Block::Obsidian;
        if !self.environment.set(w, self.time, p, b) {
            return false;
        }
        if old.is_furnace() && !b.is_furnace() {
            self.spill_furnace(p);
        }
        if let Some((other, expected)) = old.bed_partner(p)
            && at(w, other) == expected
        {
            self.environment.set(w, self.time, other, Block::Air);
        }
        if matches!(old, Block::WallSign | Block::StandingSign) && b != old {
            self.furnishings.signs.remove(&p);
            self.furnishings.attachments.remove(&p);
        }
        if old == Block::Jukebox
            && b != old
            && let Some(record) = self.furnishings.records.remove(&p)
        {
            self.drop_stack(center(p), Stack::one(record.disc));
        }
        if broken {
            self.gates.retain(|&origin| {
                if (0..3).any(|axis| origin[axis].abs_diff(p[axis]) > 3) {
                    return true;
                }
                let removed = rustcraft_voxel::portals::extinguish(w, origin);
                let valid = removed.is_empty();
                for cell in removed {
                    self.environment.mark(cell);
                }
                valid
            });
        }
        true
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
    pub fn world_time(&self) -> u64 {
        self.time.wrapping_add(self.day_offset)
    }
    pub fn set_world_time(&mut self, time: u64) {
        self.day_offset = time.wrapping_sub(self.time);
    }
    pub fn night(&self) -> bool {
        (12500..23500).contains(&(self.world_time() % DAY))
    }
    pub fn daylight(&self) -> f32 {
        self.environment.weather.daylight(self.world_time())
    }
    pub fn entity(&mut self, at: Point, body: Body, health: u8) {
        self.next_id = self.next_id.wrapping_add(1);
        self.entities.push(Entity {
            id: self.next_id,
            fleece: 0,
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
            .chain(self.defeated.iter().map(|(_, e)| e))
            .filter(|e| dist(e.at, feet) < 96. * 96.)
            .cloned()
            .map(|mut e| {
                if matches!(e.body, Body::Creature(Creature::Pig))
                    && self.saddles.contains_key(&e.id)
                {
                    e.body = Body::SaddledPig;
                } else if self.charged_creepers.contains(&e.id) {
                    e.body = Body::ChargedCreeper;
                }
                e
            })
            .chain(
                self.fleet
                    .views()
                    .filter(|v| dist(v.at, feet) < 96. * 96.)
                    .map(|v| Entity {
                        fleece: 0,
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
    fn spill_furnace(&mut self, p: Cell) {
        if let Some(i) = self.furnaces.iter().position(|v| v.0 == p) {
            let f = self.furnaces.swap_remove(i).1;
            for s in [f.input, f.fuel, f.output].into_iter().flatten() {
                self.drop_stack(center(p), s);
            }
        }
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
    pub fn depart(&mut self, actor: &mut Explorer, feet: Point) {
        self.furnishings.lines.remove(&actor.owner);
        actor.weapon = None;
        if let Some(id) = actor.mount.take() {
            self.release_ride(id, actor.owner);
        }
        self.close(actor, feet);
    }
    pub fn close(&mut self, actor: &mut Explorer, feet: Point) {
        actor.weapon = None;
        actor.weapon_pose = None;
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
    fn illuminated(&self, w: &mut World, p: Cell) -> bool {
        w.light_at(p, (self.daylight() * 15.).round() as u8) > 7
    }
    pub fn tick(&mut self, w: &mut World, players: &[Point]) {
        self.time = self.time.wrapping_add(1);
        self.blasts.clear();
        self.defeated.retain(|(until, _)| *until > self.time);
        self.encounter_tick(w, players);
        self.environment
            .tick_phase(w, self.time, self.world_time() % DAY, players);
        if let Some(strike) = self.environment.lightning.filter(|s| s.tick == self.time) {
            for entity in self.entities.iter_mut().filter(|e| strike.hits(w, e.at)) {
                match entity.body {
                    Body::Creature(Creature::Pig) | Body::Young(Creature::Pig) => {
                        entity.body = Body::Creature(Creature::Pigman);
                        entity.health = 20;
                    }
                    Body::Creature(Creature::Creeper) => {
                        self.charged_creepers.insert(entity.id);
                        entity.health = entity.health.saturating_sub(5);
                        self.burning.insert(entity.id, self.time + 60);
                    }
                    Body::Creature(_) | Body::Young(_) => {
                        entity.health = entity.health.saturating_sub(5);
                        self.burning.insert(entity.id, self.time + 60);
                    }
                    _ => {}
                }
            }
        }
        for (p, id) in std::mem::take(&mut self.environment.detached) {
            if id == 50 {
                self.torches.remove(&p);
            }
            if id == 96 {
                self.machines.edit(w, p, [0.; 3], [0, -1, 0]);
            }
            self.drop_stack(center(p), Stack::one(id));
        }
        self.step_machines(w, players);
        self.tick_furnishings(w, players);
        for (_, stand) in &mut self.brewing {
            stand.tick();
        }
        if self.rules.allows_monsters() {
            self.nether_spawn(w, players);
        }
        if self.rules.difficulty == Difficulty::Peaceful {
            self.entities
                .retain(|e| !matches!(e.body,Body::Creature(k)|Body::Young(k) if k.monster()));
        }
        self.alchemy.tick(&self.impacts, &mut self.entities);
        self.nether_fire(w, players);
        if self.time.is_multiple_of(20) {
            self.alchemy.purge(&self.entities);
        }
        for (p, f) in &mut self.furnaces {
            let burning = f.burn_left > 0;
            f.tick();
            let lit = f.burn_left > 0;
            // Resync old saves on the next loaded tick without pulling a
            // distant workshop back into the streaming radius every second.
            if burning != lit
                || (self.time.is_multiple_of(20)
                    && w.loaded(rustcraft_voxel::ChunkPos::at(p[0], p[2]))
                        .is_some())
            {
                let old = at(w, *p);
                let new = old.furnace_state(lit);
                if old != new {
                    self.environment.set(w, self.time, *p, new);
                }
            }
        }
        if !matches!(
            w.generator(),
            rustcraft_voxel::Generator::End | rustcraft_voxel::Generator::Nether
        ) && !players.is_empty()
            && (self.time == 1 || self.time.is_multiple_of(160))
        {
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
        self.burning.retain(|_, until| *until > self.time);
        for e in &mut self.entities {
            if self.burning.contains_key(&e.id) && self.time.is_multiple_of(20) {
                e.health = e.health.saturating_sub(1);
            }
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
            let c = cell(e.at);
            if matches!(e.body, Body::Creature(Creature::Ghast | Creature::Blaze)) {
                let dy = (nearest.unwrap()[1] + 3. - e.at[1]).clamp(-0.08, 0.08);
                if !at(w, cell([e.at[0], e.at[1] + dy + 1., e.at[2]])).is_solid() {
                    e.at[1] += dy;
                }
            } else if matches!(e.body, Body::Creature(_) | Body::Young(_))
                && !matches!(e.body, Body::Creature(Creature::Squid))
            {
                e.at[1] = settle_feet(w, e.at);
            } else if !at(w, [c[0], c[1] - 1, c[2]]).is_solid()
                && !(matches!(e.body, Body::Creature(Creature::Squid)) && at(w, c).is_fluid())
            {
                e.at[1] -= 0.24;
            }
            if let Body::Creature(kind) = e.body {
                if e.health == 0 {
                    continue;
                }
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
                if kind == Creature::Creeper {
                    let distance = dist(e.at, *target);
                    let fuse = self.creeper_fuses.entry(e.id).or_default();
                    let visible = distance < 49.
                        && (1..8).all(|i| {
                            let t = i as f32 / 8.;
                            let point = std::array::from_fn(|d| {
                                e.at[d] + (target[d] - e.at[d]) * t + if d == 1 { 1. } else { 0. }
                            });
                            !at(w, cell(point)).is_solid()
                        });
                    if visible && (distance < 9. || *fuse > 0) {
                        *fuse += 1;
                        if *fuse == 30 {
                            e.health = 0;
                            let power = if self.charged_creepers.contains(&e.id) {
                                6
                            } else {
                                3
                            };
                            blasts.push((cell(e.at), power));
                        }
                        continue;
                    }
                    *fuse = fuse.saturating_sub(1);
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
                            | Creature::MagmaCube
                            | Creature::Blaze
                            | Creature::Slime
                    ) || (kind == Creature::Enderman
                        && self
                            .environment
                            .angry
                            .get(&e.id)
                            .is_some_and(|&t| t > self.time))
                        || (kind == Creature::Pigman && self.pigman_anger > self.time)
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
                        next[axis] +=
                            self.alchemy.speed(e.id) * if aggressive { 0.075 } else { 0.025 } * d
                                / len;
                        if creature_can_move(w, next) {
                            e.at = next;
                        }
                    }
                }
            }
        }
        for (p, power) in blasts {
            let blast = self.machines.detonate(w, p, power, self.time);
            self.apply_blast(w, blast);
        }
        for p in eggs {
            self.drop_stack(p, Stack::one(344));
        }
        self.entities
            .retain(|e| e.health > 0 && !matches!(e.body,Body::Drop(_) if e.age>=6000));
        self.charged_creepers
            .retain(|id| self.entities.iter().any(|e| e.id == *id));
        self.creeper_fuses
            .retain(|id, fuse| *fuse > 0 && self.entities.iter().any(|e| e.id == *id));
    }
    pub fn tick_actor(&mut self, w: &mut World, a: &mut Explorer, feet: Point, moving: bool) {
        if let Some(line) = self.furnishings.lines.get_mut(&a.owner) {
            line.hand = [feet[0], feet[1] + 1.25, feet[2]];
            if dist(line.hand, line.float) > 32. * 32. || a.vitals.health == 0 {
                self.furnishings.lines.remove(&a.owner);
            }
        }
        a.moving = moving;
        a.weapon_pose = a.weapon.map(|held| {
            if held.item == 261 {
                1 + self.time.saturating_sub(held.since).min(20) as u8
            } else {
                0
            }
        });
        if let Some((kills, snipe, deflected)) = self.ranged_kills.remove(&a.owner) {
            a.journal.kills = a.journal.kills.saturating_add(kills);
            a.journal.award(crate::progress::Goal::Enemy);
            if snipe {
                a.journal.award(crate::progress::Goal::Snipe);
            }
            if deflected {
                a.journal.award(crate::progress::Goal::ReturnFire);
            }
        }
        if let Some(Ride::Craft(ticket)) = a.mount
            && self.fleet.rider_kind(ticket) == Some(rustcraft_voxel::vehicles::VehicleKind::Cart)
        {
            let origin = *a.rail_origin.get_or_insert(feet);
            if (origin[0] - feet[0]).hypot(origin[2] - feet[2]) >= 1000. {
                a.journal.award(crate::progress::Goal::Rail);
            }
        } else {
            a.rail_origin = None;
        }
        if matches!(a.mount, Some(Ride::Pig(_))) {
            let peak = a.pig_peak.get_or_insert(feet[1]);
            *peak = peak.max(feet[1]);
            if *peak - feet[1] > 5. {
                a.journal.award(crate::progress::Goal::Pig);
                *peak = feet[1];
            }
        } else {
            a.pig_peak = None;
        }
        a.journal.ticks = a.journal.ticks.saturating_add(1);
        let descending = a.last_position.is_some_and(|old| feet[1] < old[1] - 0.001);
        if let Some(old) = a.last_position.replace(feet) {
            let meters = dist(old, feet).sqrt();
            if meters < 12. {
                a.journal.travel_cm = a
                    .journal
                    .travel_cm
                    .saturating_add((meters * 100.).round() as u64);
            }
        }
        if a.mode == crate::progress::Mode::Creative {
            a.vitals = Vitals::default();
            a.poison = 0;
            return;
        }
        if let Some(damage) = self.blasts.iter().map(|burst| burst.damage(w, feet)).max()
            && damage > 0
        {
            a.hurt(damage, 3, true);
        }
        if a.vitals.health == 0 {
            return;
        }
        if a.journey.ending == crate::encounter::Ending::Reading {
            return;
        }
        self.encounter_actor(a, feet);
        if self
            .environment
            .lightning
            .is_some_and(|s| s.tick == self.time && s.hits(w, feet))
        {
            a.hurt(5, 0, true);
            a.vitals.fire_ticks = a.vitals.fire_ticks.max(60);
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
        let before_air = a.vitals.air;
        if a.gear
            .active(crate::alchemy::Effect::FireResistance)
            .is_some()
        {
            a.vitals.fire_ticks = 0;
        }
        a.vitals.tick_with_heat(
            if a.mode == crate::progress::Mode::Hardcore {
                Difficulty::Hard
            } else {
                self.rules.difficulty
            },
            submerged,
            wet,
            at(w, p).launch_id() == 51
                && a.gear
                    .active(crate::alchemy::Effect::FireResistance)
                    .is_none(),
            lava && a
                .gear
                .active(crate::alchemy::Effect::FireResistance)
                .is_none(),
            |accepted, contact| a.gear.reduce_damage(accepted, 1, contact),
        );
        let breath = a.gear.armor_enchantment(5);
        if submerged
            && breath > 0
            && before_air > 0
            && !self.time.is_multiple_of(1 + u64::from(breath))
        {
            a.vitals.air = before_air;
        }
        self.alchemy.actor(a, feet, self.rules.pvp);
        self.tick_effects(a, feet);
        if w.generator() == rustcraft_voxel::Generator::End
            && feet[1] <= -64.
            && self.time.is_multiple_of(10)
        {
            a.vitals.hit(4);
        }
        if moving {
            a.vitals.exhaust(0.002);
        }
        let feet_on = at(w, [p[0], (feet[1] - 0.06).floor() as i32, p[2]]).is_solid();
        a.falling =
            descending && !feet_on && !wet && a.mount.is_none() && at(w, p).launch_id() != 65;
        let height = a.last_height.unwrap_or(feet[1]).max(feet[1]);
        if feet_on && a.mount.is_none() {
            let fall = (height - feet[1] - 3.).ceil().max(0.) as u8;
            if fall > 0 {
                a.hurt(fall, 2, false)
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
            if (matches!(e.body, Body::Missile { arrow: true, .. })
                || matches!(e.body, Body::Thrown { item: 262, .. })
                    && !self.throwers.contains_key(&e.id))
                && dist([feet[0], feet[1] + 1., feet[2]], e.at) < 1.0
                && e.health > 0
            {
                a.hurt(4, 4, true);
                e.health = 0;
            }
            if dist(feet, e.at) > 2.3 {
                continue;
            }
            match e.body {
                Body::Drop(s) if e.age >= 10 => match a.pack.items.insert(s) {
                    Some(left) => {
                        if left.count < s.count {
                            a.journal.picked_up(s.id);
                        }
                        e.body = Body::Drop(left);
                    }
                    None => {
                        a.journal.picked_up(s.id);
                        e.health = 0;
                    }
                },
                Body::Creature(Creature::CaveSpider) if self.time.is_multiple_of(20) => {
                    a.hurt(2, 0, true);
                    a.poison = 140;
                }
                Body::Creature(kind)
                    if self.time.is_multiple_of(20)
                        && (matches!(kind, Creature::MagmaCube | Creature::Blaze)
                            || (kind == Creature::Pigman && self.pigman_anger > self.time)) =>
                {
                    a.hurt(self.alchemy.attack(e.id, 3), 0, true)
                }
                Body::Creature(
                    Creature::Zombie
                    | Creature::Spider
                    | Creature::Silverfish
                    | Creature::Slime
                    | Creature::Creeper,
                ) if self.time.is_multiple_of(20) => a.hurt(3, 0, true),
                _ => {}
            }
        }
        self.entities.retain(|e| e.health > 0);
        if a.vitals.health == 0 {
            self.drop_on_death(a, feet);
        }
    }
    pub fn hit_player(&mut self, a: &mut Explorer, feet: Point, damage: u8, projectile: bool) {
        if a.mode == crate::progress::Mode::Creative || a.vitals.health == 0 {
            return;
        }
        a.hurt(damage, if projectile { 4 } else { 0 }, true);
        if a.vitals.health == 0 {
            self.drop_on_death(a, feet);
        }
    }
    fn drop_on_death(&mut self, a: &mut Explorer, feet: Point) {
        a.weapon = None;
        a.journal.deaths = a.journal.deaths.saturating_add(1);
        for s in a.pack.death_drops() {
            self.drop_stack(feet, s)
        }
        for s in a.gear.armor.iter_mut().filter_map(Option::take) {
            self.drop_stack(feet, s);
        }
        a.gear = Default::default();
        a.station = Station::Closed;
    }
    fn attack(&mut self, w: &mut World, aim: Aim, held: u16, actor: &mut Explorer) -> bool {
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
        let mut damage: u8 = match held {
            268 | 283 => 4,
            272 => 5,
            267 => 6,
            276 => 7,
            _ => 1,
        };
        let spells = actor.pack.items.belt[aim.slot].map_or(Default::default(), Stack::spells);
        damage = damage
            .saturating_add(spells.level(16))
            .saturating_add(actor.gear.strength());
        if actor
            .gear
            .active(crate::alchemy::Effect::Weakness)
            .is_some()
        {
            damage = damage.saturating_sub(2);
        }
        match self.entities[i].body {
            Body::Creature(Creature::Zombie | Creature::Pigman | Creature::Skeleton) => {
                damage = damage.saturating_add(2 * spells.level(17))
            }
            Body::Creature(Creature::Spider) => {
                damage = damage.saturating_add(2 * spells.level(18))
            }
            _ => {}
        }
        if matches!(self.entities[i].body, Body::Creature(Creature::Pigman)) {
            self.pigman_anger = self.time + 600;
        }
        damage = actor.melee_damage(damage);
        damage = combat::creature_hit(
            &mut self.creature_recovery,
            self.entities[i].id,
            self.time,
            damage,
        );
        if damage == 0 {
            return true;
        }
        let e = &mut self.entities[i];
        if matches!(e.body, Body::Creature(Creature::Enderman)) {
            self.environment.angry.insert(e.id, self.time + 800);
        }
        let knock = spells.level(19);
        {
            let distance = 0.4 + f32::from(knock);
            let target = [
                e.at[0] + aim.direction[0] * distance,
                e.at[1],
                e.at[2] + aim.direction[2] * distance,
            ];
            if !at(w, cell(target)).is_solid() {
                e.at = target;
            }
        }
        if spells.level(20) > 0
            && !matches!(
                e.body,
                Body::Creature(
                    Creature::Blaze | Creature::MagmaCube | Creature::Ghast | Creature::Pigman
                )
            )
        {
            self.burning
                .insert(e.id, self.time + u64::from(spells.level(20)) * 80);
        }
        if damage >= 18 {
            actor.journal.award(crate::progress::Goal::HeavyHit);
        }
        e.health = e.health.saturating_sub(damage);
        if e.health == 0 {
            if let Body::Creature(kind) = e.body {
                self.encounter.creature_reward(kind, e.at, self.time);
            }
            actor.journal.kills = actor.journal.kills.saturating_add(1);
            if matches!(
                e.body,
                Body::Creature(
                    Creature::Zombie
                        | Creature::Spider
                        | Creature::Creeper
                        | Creature::Skeleton
                        | Creature::CaveSpider
                        | Creature::Enderman
                        | Creature::Silverfish
                        | Creature::Blaze
                        | Creature::MagmaCube
                        | Creature::Ghast
                        | Creature::Slime
                        | Creature::Pigman
                )
            ) {
                actor.journal.award(crate::progress::Goal::Enemy);
            }
            let e = self.entities.swap_remove(i);
            self.creature_loot(&e, spells.level(21));
            self.defeated.push((self.time + 4, e));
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
        if !mining || !matches!(a.station, Station::Closed) || a.vitals.health == 0 {
            a.mining = None;
            a.progress = 0.;
        }
        if a.weapon.is_some_and(|held| {
            held.slot != aim.slot || a.pack.items.belt[aim.slot].is_none_or(|s| s.id != held.item)
        }) || !matches!(a.station, Station::Closed)
            || a.vitals.health == 0
            || matches!(
                cmd,
                Some(Command::Inventory | Command::Close | Command::CancelWeapon)
            )
        {
            a.weapon = None;
        }
        if let Some(cmd) = cmd
            && let Some(out) = self.field_action(w, a, aim, cmd)
        {
            return out;
        }
        if a.mode == crate::progress::Mode::Creative {
            match cmd {
                Some(Command::CreativeSlot(i)) if matches!(a.station, Station::Pack) => {
                    if let Some(stack) = crate::creative::stack(i as usize)
                        && let Some(slot) = a.pack.items.belt.get_mut(aim.slot)
                    {
                        *slot = Some(stack);
                    }
                    return Outcome::default();
                }
                Some(Command::ToggleFlight) if matches!(a.station, Station::Closed) => {
                    a.flying = !a.flying;
                    return Outcome::default();
                }
                _ => {}
            }
            if mining
                && matches!(a.station, Station::Closed)
                && let Some((p, _)) = aim.hit
                && a.vitals.health > 0
                && a.journey.ending != crate::encounter::Ending::Reading
            {
                let p = if at(w, p).is_upper_door() {
                    [p[0], p[1] - 1, p[2]]
                } else {
                    p
                };
                if !self.change(w, p, Block::Air) {
                    return Outcome::default();
                }
                self.machines.edit(w, p, aim.direction, [0, -1, 0]);
                self.torches.remove(&p);
                return Outcome {
                    changed: Some(p),
                    ..Default::default()
                };
            }
        }
        let original = a.pack.items.belt.get(aim.slot).copied().flatten();
        let result = self.act_survival(w, a, aim, mining, cmd);
        if a.mode == crate::progress::Mode::Creative
            && matches!(cmd, Some(Command::Use | Command::Attack))
            && let Some(s) = original
        {
            a.pack.items.belt[aim.slot] = Some(s);
        }
        if matches!(cmd, Some(Command::Use))
            && result.changed.is_some()
            && let Some(s) = original
        {
            *a.journal.used.entry(s.id).or_default() += 1;
        }
        result
    }
    fn act_survival(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        mining: bool,
        cmd: Option<Command>,
    ) -> Outcome {
        let mut out = Outcome::default();
        if a.journey.ending == crate::encounter::Ending::Reading {
            if matches!(cmd, Some(Command::DismissEnding)) {
                a.journey.ending = crate::encounter::Ending::Seen;
            }
            return out;
        }
        let Some(held) = a.pack.items.belt.get(aim.slot).copied() else {
            return out;
        };
        let id = held.map_or(0, |s| s.id);
        if a.vitals.health > 0 && self.equipment(w, a, aim, cmd, &mut out) {
            return out;
        }
        if a.vitals.health == 0 {
            if let Some(id) = a.mount.take() {
                self.release_ride(id, a.owner);
            }
            if matches!(cmd, Some(Command::Respawn)) && a.mode != crate::progress::Mode::Hardcore {
                if a.journey.dimension != crate::travel::Dimension::Overworld {
                    a.vitals = Vitals::default();
                    a.journey = Default::default();
                    out.travel = Some(crate::travel::Travel {
                        dest: crate::travel::Dimension::Overworld,
                        from: cell(aim.feet),
                        return_home: true,
                    });
                    return out;
                }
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
        if matches!(a.station, Station::Closed)
            && (self.wield(a, aim, cmd) || self.encounter_act(w, a, aim, cmd))
        {
            return out;
        }
        if matches!(a.station, Station::Closed) && self.travel(w, a, aim, cmd, &mut out) {
            return out;
        }
        match cmd {
            Some(Command::Inventory) => {
                a.journal.award(crate::progress::Goal::Pack);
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
                    a.pack.craft_click(slot, right, false, &mut a.journal);
                }
                Station::Table(p)
                    if dist(aim.feet, center(p)) <= 36. && at(w, p).launch_id() == 58 =>
                {
                    a.pack.craft_click(slot, right, true, &mut a.journal);
                }
                Station::Furnace(p)
                    if dist(aim.feet, center(p)) <= 36. && at(w, p).is_furnace() =>
                {
                    let f = self.forge(p);
                    let previous = f.output;
                    if a.pack.click(slot, right, false, Some(f))
                        && matches!(slot, Slot::SmeltResult)
                        && let Some(output) = previous
                    {
                        a.journal.smelted(output.id);
                    }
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
                        61 | 62 => {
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
                                a.bed = Some(
                                    at(w, h)
                                        .bed_partner(h)
                                        .filter(|(_, mate)| mate.is_bed_head())
                                        .map_or(h, |(head, _)| head),
                                );
                                self.set_world_time(
                                    self.world_time()
                                        .saturating_sub(self.world_time() % DAY)
                                        .saturating_add(DAY),
                                );
                            }
                            return out;
                        }
                        _ => {}
                    }
                    if id == 44
                        && aim.can_place
                        && let Some(held) = held
                        && p[1] == h[1] + 1
                        && p[0] == h[0]
                        && p[2] == h[2]
                        && at(w, h) == Block::from_item(44, held.meta).unwrap_or(Block::Slab)
                        && let Some(double) = Block::from_item(43, held.meta)
                        && self.change(w, h, double)
                    {
                        consume(&mut a.pack.items.belt[aim.slot]);
                        out.changed = Some(h);
                        return out;
                    }
                    if let Some((b, support)) = held
                        .and_then(crate::placement::block)
                        .and_then(|b| crate::placement::prepare(w, b, (h, p), aim.direction))
                        && aim.can_place
                        && crate::placement::replaceable(at(w, p))
                        && (b != Block::Chest || Self::can_pair(w, p))
                        && (!matches!(b.launch_id(), 64 | 71)
                            || (p[1] + 1 < HEIGHT as i32
                                && at(w, [p[0], p[1] + 1, p[2]]) == Block::Air))
                        && self.change(w, p, b)
                    {
                        consume(&mut a.pack.items.belt[aim.slot]);
                        // Both cells were checked by prepare before consuming one item.
                        if let Some((head, pillow)) = b.bed_partner(p) {
                            self.change(w, head, pillow);
                        }
                        if b == Block::Pumpkin {
                            self.construct_golem(w, p);
                        }
                        self.machines.edit(w, p, aim.direction, support);
                        if b.launch_id() == 50 {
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
                if matches!(a.station, Station::Closed) && self.attack(w, aim, id, a) =>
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
            // Progress follows the face under the cursor. Door removal still
            // starts at the lower half, where the hinge state lives.
            let selected = p;
            let p = if at(w, p).is_upper_door() {
                [p[0], p[1] - 1, p[2]]
            } else {
                p
            };
            let mined_block = at(w, p).furnace_state(false);
            let block = mined_block.launch_id();
            let eye = cell([aim.feet[0], aim.feet[1] + 1.62, aim.feet[2]]);
            let underwater = matches!(at(w, eye), Block::Water | Block::FlowingWater)
                && a.gear.armor_enchantment(6) == 0;
            if let Some(h) = harvest(block, id, underwater, true) {
                let n = a
                    .mining
                    .filter(|(pos, b, tool, _)| {
                        *pos == selected && *b == mined_block && *tool == id
                    })
                    .map_or(1, |(_, _, _, v)| v.saturating_add(1));
                a.mining = Some((selected, mined_block, id, n));
                let speed = held.map_or(0, |s| s.spells().level(32));
                let ticks = h.ticks.div_ceil(1 + u16::from(speed).pow(2)).max(1);
                a.progress = f32::from(n) / f32::from(ticks);
                if n < ticks {
                    return out;
                }
                let mature = self.environment.mature(p);
                if self.change(w, p, Block::Air) {
                    *a.journal.mined.entry(block).or_default() += 1;
                    if block == 97 {
                        self.entity(center(p), Body::Creature(Creature::Silverfish), 8);
                    }
                    if block == 59 && mature {
                        self.drop_stack(center(p), Stack::one(296));
                    }
                    out.changed = Some(p);
                    self.machines.edit(w, p, aim.direction, [0, -1, 0]);
                    self.torches.remove(&p);
                    if block == 117
                        && let Some(i) = self.brewing.iter().position(|(q, _)| *q == p)
                    {
                        let b = self.brewing.swap_remove(i).1;
                        for s in b.bottles.into_iter().chain([b.ingredient]).flatten() {
                            self.drop_stack(center(p), s);
                        }
                    }
                    let spells = held.map_or(Default::default(), Stack::spells);
                    let mut harvest = h.drop;
                    if let Some(s) = &mut harvest
                        && (s.id == block || (block == 43 && s.id == 44))
                    {
                        s.meta = u64::from(mined_block.variant());
                    }
                    if block == 43
                        && let Some(s) = &mut harvest
                    {
                        s.count = 2;
                    }
                    if block == 13 && spells.level(33) == 0 {
                        let chance = 10 - 3 * u64::from(spells.level(35).min(3));
                        let roll = crate::environment::mix(
                            w.seed()
                                ^ self.time
                                ^ (p[0] as u64).rotate_left(21)
                                ^ (p[1] as u64).rotate_left(42)
                                ^ p[2] as u64,
                        );
                        if roll.is_multiple_of(chance) {
                            harvest = Some(Stack::one(318));
                        }
                    }
                    if block == 115 && mature {
                        harvest = Some(Stack {
                            id: 372,
                            count: 2 + (crate::environment::mix(self.time) % 3) as u8,
                            meta: 0,
                        });
                    }
                    if spells.level(33) > 0
                        && matches!(
                            block,
                            1 | 2 | 16 | 18 | 20 | 21 | 47 | 56 | 73 | 79 | 89 | 110
                        )
                    {
                        harvest = Some(Stack {
                            meta: u64::from(mined_block.variant()),
                            ..Stack::one(block)
                        });
                    }
                    if let Some(s) = harvest.as_mut()
                        && spells.level(35) > 0
                        && matches!(block, 16 | 21 | 56 | 73 | 89 | 115)
                    {
                        s.count = s.count.saturating_add(
                            (crate::environment::mix(self.time) % (1 + u64::from(spells.level(35))))
                                as u8,
                        );
                    }
                    if spells.level(33) > 0
                        && let Some(s) = &mut harvest
                        && s.id == block
                    {
                        s.meta = u64::from(mined_block.variant());
                    }
                    if let Some(s) = harvest {
                        self.drop_stack(center(p), s)
                    }
                    if crate::environment::mix(self.time)
                        .is_multiple_of(1 + u64::from(spells.level(34)))
                    {
                        wear_tool(&mut a.pack.items.belt[aim.slot], 1);
                    }
                    a.vitals.exhaust(0.025);
                }
            }
        }
        a.mining = None;
        a.progress = 0.;
        out
    }
}
