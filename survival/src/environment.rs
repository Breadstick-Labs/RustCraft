use crate::{
    Stack,
    life::{Cell, FarmOccupants, Point},
};
#[cfg(test)]
use rustcraft_voxel::HEIGHT;
use rustcraft_voxel::{Block, Generator, World, climate::Biome};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

mod copper;
mod dripstone;
mod pale;
mod rime;
mod sculk;
mod spikes;
mod storm;
pub(crate) use storm::catches as can_light_fire;
mod sulfur;

/// Reuse one column lookup and skip the empty sections above its contents.
/// Callers only look for obstructions, never for air above the build limit.
pub(crate) fn upper_blocks(
    w: &mut World,
    [x, y, z]: Cell,
) -> impl DoubleEndedIterator<Item = (i32, Block)> + '_ {
    use rustcraft_voxel::{ChunkPos, WIDTH};
    let i = x.rem_euclid(WIDTH as i32) as usize;
    let k = z.rem_euclid(WIDTH as i32) as usize;
    let column = if y < w.max_y() {
        Some(w.column(ChunkPos::at(x, z)))
    } else {
        None
    };
    column.into_iter().flat_map(move |column| {
        let end = column.min_y() + column.occupied_height() as i32;
        (y.max(column.min_y())..end).map(move |h| (h, column.get_signed(i, h, k).effective()))
    })
}

fn weather_surface(w: &mut World, x: i32, z: i32) -> Option<i32> {
    let start = w.min_y();
    upper_blocks(w, [x, start, z])
        .rev()
        .find(|(_, b)| b.is_solid() || b.is_fluid())
        .map(|(h, _)| h)
}

fn soul_fire_base(b: Block) -> bool {
    matches!(b, Block::SoulSand | Block::SoulSoil)
}

fn flammable(b: Block) -> bool {
    !b.is_waterlogged()
        && !b.nether_wood()
        && (matches!(
            b.launch_id(),
            5 | 17 | 18 | 151
                ..=154
                    | 31
                    | 35
                    | 46
                    | 47
                    | 53
                    | 85
                    | 106
                    | 107
                    | 138
                    | 141
                    | 147
                    | 148
                    | 171
                    | 204
                    | 205
                    | 236
                    | 237
                    | 4289
                    | 4290
                    | 250
                    | 4305
                    | 4306
                    | 4369
                    | 4370
                    | 4379
                    | 4096
                    | 4098
                    | 4099
                    | 4287
                    | 4173
                    | 4253
                    | 4278
                    | 4304
                    | 4354..=4366
        ) || b.is_meadow()
            || b.stalk().is_some()
            || b.garden().is_some_and(|m| m.burns)
            || b.slab().is_some_and(|s| s.lower == Block::WoodenSlab))
}

mod aquatic;
pub(crate) use aquatic::aquatic_placement;
mod currents;
mod dripleaf;
mod fluids;
mod motion;
mod plants;
mod reef;
mod reef_meal;
pub(crate) use fluids::{admits_lava, washable};
pub(crate) use plants::{harvest_leaves, leaf_drops};
pub(crate) use plants::{plant_supported, roll as incubation_roll};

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
        let [x, y, z] = feet.map(|n| n.floor() as i32);
        self.precipitation_from(world, [x, y.saturating_add(2), z])
    }

    /// The first cell above a body depends on its height.
    pub(crate) fn precipitation_from(
        self,
        world: &mut World,
        [x, y, z]: Cell,
    ) -> Option<Precipitation> {
        let kind = self.local(world, x, z)?;
        upper_blocks(world, [x, y, z])
            .all(|(_, b)| !b.is_solid())
            .then_some(kind)
    }

    /// Precipitation in this biome before taking shelter into account.
    pub fn local(self, world: &World, x: i32, z: i32) -> Option<Precipitation> {
        if self == Weather::Clear
            || crate::travel::Dimension::of(world) != crate::travel::Dimension::Overworld
        {
            return None;
        }
        match world.surface(x, z).biome {
            Biome::Desert | Biome::SandstoneBluffs | Biome::Savanna => None,
            Biome::IcePlains | Biome::FrozenRiver | Biome::Taiga | Biome::HighPeaks => {
                Some(Precipitation::Snow)
            }
            _ => Some(Precipitation::Rain),
        }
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
        let [x, y, z] = self.at;
        if w.loaded_block([x, y - 1, z])
            .and_then(Block::rod_facing)
            .is_some()
        {
            let dy = feet[1] - (y - 1) as f32;
            return (feet[0] - x as f32 - 0.5).abs() < 3.
                && (feet[2] - z as f32 - 0.5).abs() < 3.
                && (-2.0..10.0).contains(&dy);
        }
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
#[derive(Debug, Default, Serialize)]
#[serde(transparent)]
struct UpdateQueue {
    due: BTreeSet<(u64, Cell)>,
    #[serde(skip)]
    scheduled: HashMap<Cell, u64>,
}

// Checkpoints need only the ordered sequence. Copying the tree nodes and
// the lookup table under the world lock is expensive on busy circuits.
// A clone used for play rebuilds its own indexes on first use. The live
// simulation keeps both indexes throughout capture and the following tick.
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum Updates {
    Live(UpdateQueue),
    Snapshot(Vec<(u64, Cell)>),
}

impl Default for Updates {
    fn default() -> Self {
        Self::Live(UpdateQueue::default())
    }
}

impl Clone for Updates {
    fn clone(&self) -> Self {
        match self {
            Self::Live(queue) => Self::Snapshot(queue.due.iter().copied().collect()),
            Self::Snapshot(entries) => Self::Snapshot(entries.clone()),
        }
    }
}

impl Updates {
    fn is_empty(&self) -> bool {
        match self {
            Self::Live(queue) => queue.due.is_empty(),
            Self::Snapshot(entries) => entries.is_empty(),
        }
    }

    fn live(&mut self) -> &mut UpdateQueue {
        if let Self::Snapshot(entries) = self {
            // Already unique and sorted, unlike input from older saves.
            *self = Self::Live(UpdateQueue {
                scheduled: entries.iter().map(|&(time, p)| (p, time)).collect(),
                due: std::mem::take(entries).into_iter().collect(),
            });
        }
        let Self::Live(queue) = self else {
            unreachable!()
        };
        queue
    }

    fn deadline(&mut self, p: Cell) -> Option<u64> {
        self.live().scheduled.get(&p).copied()
    }

    fn cancel(&mut self, p: Cell) {
        let queue = self.live();
        if let Some(time) = queue.scheduled.remove(&p) {
            queue.due.remove(&(time, p));
        }
    }

    fn schedule(&mut self, time: u64, p: Cell) {
        let queue = self.live();
        if let Some(&old) = queue.scheduled.get(&p) {
            if old <= time {
                return;
            }
            queue.due.remove(&(old, p));
        }
        queue.scheduled.insert(p, time);
        queue.due.insert((time, p));
    }

    fn pop(&mut self, now: u64) -> Option<Cell> {
        let queue = self.live();
        if queue.due.first()?.0 > now {
            return None;
        }
        let (_, p) = queue.due.pop_first()?;
        queue.scheduled.remove(&p);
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    charges: Vec<sculk::Charge>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) player_deaths: Vec<(Cell, u32)>,
    pub(crate) love: BTreeMap<u64, u64>,
    pub(crate) cooldown: BTreeMap<u64, u64>,
    pub(crate) shorn: BTreeSet<u64>,
    pub(crate) owner: BTreeMap<u64, u64>,
    pub(crate) sitting: BTreeSet<u64>,
    pub(crate) angry: BTreeMap<u64, u64>,
    #[serde(default, with = "entries", skip_serializing_if = "BTreeMap::is_empty")]
    tilts: BTreeMap<Cell, dripleaf::Delay>,
    #[serde(default, with = "entries", skip_serializing_if = "BTreeMap::is_empty")]
    springs: BTreeMap<Cell, sulfur::Cycle>,
    #[serde(default, skip_serializing_if = "Updates::is_empty")]
    blossoms: Updates,
    #[serde(default, skip_serializing_if = "Updates::is_empty")]
    thaw: Updates,
    #[serde(default, with = "entries", skip_serializing_if = "BTreeMap::is_empty")]
    brittle_pressure: BTreeMap<Cell, u64>,
    #[serde(default, with = "entries", skip_serializing_if = "BTreeMap::is_empty")]
    resin_until: BTreeMap<Cell, u64>,
    #[serde(default, with = "entries", skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) heart_due: BTreeMap<Cell, u64>,
    #[serde(skip)]
    pub(crate) heart_links: BTreeSet<Cell>,
    #[serde(skip)]
    pub(crate) heart_calls: Vec<Cell>,
    #[serde(default, skip_serializing_if = "Updates::is_empty")]
    water_drips: Updates,
    #[serde(default, skip_serializing_if = "Updates::is_empty")]
    lava_drips: Updates,
    #[serde(skip)]
    spike_impacts: Vec<(Cell, u8)>,
    pending: Updates,
    #[serde(default, skip_serializing_if = "Updates::is_empty")]
    compost: Updates,
    #[serde(default, skip_serializing_if = "Updates::is_empty")]
    drying: Updates,
    #[serde(default)]
    water: Updates,
    #[serde(default)]
    lava: Updates,
    #[serde(skip)]
    reactions: fluids::Reactions,
    #[serde(default)]
    gravity: Updates,
    #[serde(default, deserialize_with = "motion::deserialize_falls")]
    falling: Vec<motion::Falling>,
    #[serde(skip)]
    pub(crate) anvil_impacts: Vec<(Cell, u8)>,
    // Read-only legacy distances. Consumed when paired with their terrain.
    #[serde(
        default,
        serialize_with = "entries::serialize",
        deserialize_with = "fluids::legacy::levels"
    )]
    flow: BTreeMap<Cell, u8>,
    #[serde(default = "legacy_world")]
    migrate_1_2: bool,
    #[serde(default, with = "entries")]
    growth: BTreeMap<Cell, u8>,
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) detached: Vec<(Cell, Stack)>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) grown_nests: BTreeSet<Cell>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) burned_homes: BTreeSet<Cell>,
    // Controls keep their mounting face in the machine registry.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) lost_supports: Vec<Cell>,
    #[serde(default, skip_serializing_if = "Updates::is_empty")]
    currents: Updates,
    #[serde(default, with = "entries", skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) incubation: BTreeMap<Cell, crate::life::incubation::Clock>,
}

// Newly created environments default to false. Old checkpoints lack this field.
fn legacy_world() -> bool {
    true
}

impl Environment {
    pub(crate) fn after_sleep(&mut self, now: u64, seed: u64) {
        if self.weather != Weather::Clear {
            self.weather = Weather::Clear;
            self.until = now.saturating_add(12_000 + mix(seed ^ now) % 168_000);
            self.lightning = None;
        }
    }

    /// An old slot without a simulation or an imported pre-Riverbanks
    /// terrain file can only identify foliage placed by its edit records.
    pub(crate) fn legacy() -> Self {
        Self {
            migrate_1_2: true,
            ..Self::default()
        }
    }

    pub fn wake(&mut self, time: u64, p: Cell) {
        // Host notifications may arrive without a world. Check the active
        // dimension when draining this queue.
        self.wake_in(Generator::Tall, time, p);
    }
    pub(crate) fn wake_in(&mut self, generator: Generator, time: u64, p: Cell) {
        self.wake_neighbors(generator, time, p, |_| true);
    }
    pub(crate) fn wake_loaded(&mut self, w: &World, t: u64, p: Cell) {
        use rustcraft_voxel::ChunkPos;
        let here = ChunkPos::at(p[0], p[2]);
        self.wake_neighbors(w.generator(), t, p, |q| {
            let next = ChunkPos::at(q[0], q[2]);
            here == next || w.loaded(next).is_some()
        });
    }
    fn wake_neighbors(
        &mut self,
        generator: Generator,
        time: u64,
        p: Cell,
        active: impl Fn(Cell) -> bool,
    ) {
        for offset in ADJ.into_iter().chain([[0, 0, 0]]) {
            let cell = add(p, offset);
            if generator.contains_y(cell[1]) && active(cell) {
                self.pending.schedule(time + 1, cell);
            }
        }
    }
    pub fn mark(&mut self, p: Cell) {
        self.changed.insert(p);
    }
    pub(crate) fn machine_support_changed(&mut self, w: &World, time: u64, p: Cell, block: Block) {
        let generator = w.generator();
        // A piston can refill the gap with another live coral in the same
        // stroke. Discard the old occupant's deadline before checking the arrival.
        self.drying.cancel(p);
        self.incubation_change(w, time, p, block);
        // A stair can still be present with a new corner and new openings.
        if block.is_solid() && block.stair().is_none() && block.hatch_side().is_none() {
            if block.stem_pores().is_some() {
                self.wake_in(generator, time, p);
            }
            return;
        }
        // A head may have blocked an empty outlet before its incoming
        // wave arrived. Reopening it starts a fresh water delay.
        self.water.cancel(p);
        self.wake_in(generator, time, p);
        self.lost_supports.push(p);
    }
    pub fn take_changes(&mut self) -> Vec<Cell> {
        std::mem::take(&mut self.changed).into_iter().collect()
    }
    pub fn set(&mut self, w: &mut World, t: u64, p: Cell, b: Block) -> bool {
        let old = get(w, p);
        let b = if b == Block::WetSponge && w.generator().is_nether() {
            Block::Sponge
        } else if b == Block::Fire && soul_fire_base(get(w, add(p, [0, -1, 0]))) {
            Block::SoulFire
        } else if b.is_campfire() {
            b.with_campfire_signal(get(w, add(p, [0, -1, 0])).is_hay_bale())
        } else if old.is_water() {
            b.hardened().unwrap_or(b)
        } else {
            b
        };
        let changed = self.replace(w, t, p, old, b);
        if changed && old.frosted_age().is_some() && b.frosted_age().is_none() {
            self.thaw_neighbors(w, t, p, false);
        }
        changed
    }

    fn replace(&mut self, w: &mut World, t: u64, p: Cell, old: Block, b: Block) -> bool {
        self.replace_with_wakes(w, t, p, old, b, false)
    }

    // Passive trampling must not generate an unseen column on the next
    // update. Keep existing wakes and notify every loaded neighbor.
    pub(crate) fn trample_plant(&mut self, w: &mut World, t: u64, p: Cell, old: Block) -> bool {
        let replacement = if old.is_waterlogged() {
            Block::Water
        } else {
            Block::Air
        };
        self.replace_with_wakes(w, t, p, old, replacement, true)
    }

    fn replace_with_wakes(
        &mut self,
        w: &mut World,
        t: u64,
        p: Cell,
        old: Block,
        b: Block,
        loaded_only: bool,
    ) -> bool {
        use rustcraft_voxel::vehicles::{RailPath, rail};
        let b = if rail(old) || rail(b) {
            RailPath::prepare_edit(w, p, old, b, |q| {
                self.changed.insert(q);
            })
        } else {
            b
        };
        if w.set(p[0], p[1], p[2], b) {
            if old.is_solid() && !b.is_solid() {
                RailPath::settle_ramps(w, p, |q| {
                    self.changed.insert(q);
                });
            }
            if old.brittle_age().is_some() && b.brittle_age().is_none() {
                self.brittle_pressure.remove(&p);
            }
            if old.frosted_age().is_some() {
                self.thaw.cancel(p);
            }
            if b.frosted_age().is_some() {
                self.schedule_thaw(w, t, p);
            }
            if matches!(old.launch_id(), 4373..=4376) || matches!(b.launch_id(), 4373..=4376) {
                self.incubation_change(w, t, p, b);
            }
            if b.heart().is_none() {
                self.remove_pale_state(p, old);
            }
            if old.is_hay_bale() != b.is_hay_bale() {
                let above = add(p, [0, 1, 0]);
                let fire = get(w, above);
                if fire.is_campfire() {
                    self.set(w, t, above, fire.with_campfire_signal(b.is_hay_bale()));
                }
            }
            if old.launch_id() == 4248 && b.launch_id() != 4248 {
                self.springs.remove(&p);
            }
            if old.launch_id() == 118 {
                self.water_drips.cancel(p);
                self.lava_drips.cancel(p);
            }
            if old.is_aquatic_plant() || b.is_aquatic_plant() {
                self.edit_aquatic(w, t, p, old, b);
            }
            if old.compost_level() == Some(7) {
                self.compost.cancel(p);
            }
            if b.compost_level() == Some(7) {
                self.compost.schedule(t + 20, p);
            }
            if b.stem_pores().is_some() && old.stem_pores().is_none() {
                self.join_stems(w, t, p, b);
            }
            if matches!(old.launch_id(), 4330 | 4334) && old.launch_id() != b.launch_id() {
                self.charges.retain(|c| c.at != p);
            }
            if old.coral().is_some() {
                self.drying.cancel(p);
            }
            if let Some(coral) = b.coral() {
                self.expose_coral(w, t, p, coral);
            }
            if old.launch_id() == 201 && old.tilt() != b.tilt() {
                self.tilts.remove(&p);
            }
            self.changed.insert(p);
            // A new stream depth changes horizontal supply and the mesh,
            // but no supports, source status or material contact. Keep
            // the liquid clock independent of the general neighbor queue.
            if matches!(b.launch_id(), 8 | 10) && old.launch_id() == b.launch_id() {
                self.wake_outlets(w, t, p, b);
                self.react(w, t, p, old, b);
                return true;
            }
            let water_only = old.is_waterlogged() != b.is_waterlogged()
                && old.with_waterlogged(false) == b.with_waterlogged(false);
            // Placing, advancing or scooping a liquid never needs to
            // generate the neighboring column. Its seam wakes on load.
            if loaded_only
                || water_only
                || b.is_fluid() && (old == Block::Air || old.is_fluid())
                || b == Block::Air && old.is_fluid()
            {
                self.wake_loaded(w, t, p);
            } else {
                self.wake_in(w.generator(), t, p);
            }
            if matches!(old, Block::Pumpkin | Block::Melon)
                || matches!(b, Block::Pumpkin | Block::Melon)
            {
                self.repair_neighbor_stems(w, t, p);
            }
            if (old.launch_id() == 203 || old.bamboo_soil())
                && b.launch_id() != 203
                && !b.bamboo_soil()
            {
                self.cut_bamboo_above(w, t, p);
            }
            if !water_only && (b.stair().is_some() || old.stair().is_some()) {
                // A turn can open a fluid path or remove a side supporting
                // an attachment one more cell away, even across a chunk edge.
                for d in SIDES {
                    let q = add(p, d);
                    if get(w, q).stair().is_some() {
                        self.wake_in(w.generator(), t, q);
                        self.lost_supports.push(q);
                    }
                }
            }
            // An intact but narrower replacement can lose the mounting face.
            // A lava wave can destroy a torch or tripwire without queuing
            // an item. Include these cells in host-side cleanup too.
            if matches!(old.launch_id(), 75 | 76 | 247 | 248) && old.launch_id() != b.launch_id()
                || matches!(old.launch_id(), 223 | 4176) && b.circuit_id() != 50
                || (old.is_solid() || old.is_sign() || old.is_open_trapdoor() || old.is_open_door())
                    && (!b.is_solid() || old.mining_state() != b.mining_state())
            {
                self.lost_supports.push(p);
            }
            // Remove the partner before a second outlet in the same wave
            // can harvest it. A mismatched neighbor belongs to another pair.
            if let Some((other, expected)) = old.meadow_partner(p)
                && get(w, other) == expected
            {
                if loaded_only {
                    self.trample_plant(w, t, other, expected);
                } else {
                    self.set(w, t, other, Block::Air);
                }
            }
            if old.is_straw_bed()
                && let Some((other, expected)) = old.bed_partner(p)
                && get(w, other) == expected
            {
                self.set(w, t, other, Block::Air);
            }
            if (b.is_water() && washable(old))
                || (old.is_straw_bed() && (b.is_fire() || b.is_lava()))
                || (b.is_lava()
                    && matches!(
                        old.circuit_id(),
                        77 | 4177 | 4188 | 4192 | 4199 | 4302 | 4304
                    ))
            {
                self.harvest(w.seed(), t, p, old);
            }
            if (old.water_material().is_water()
                || old.frosted_age().is_some() && b.frosted_age().is_none())
                && !b.water_material().is_water()
            {
                self.liquid_removed(w, t, p, old, b == Block::Air);
            } else if b.is_solid() || fluids::blocks_incoming_water(b) {
                // Reopening this outlet must start a fresh delay.
                self.water.cancel(p);
            }
            if old.is_lava() && !b.is_lava() {
                self.liquid_removed(w, t, p, old, b == Block::Air);
            } else if b.is_solid() {
                self.lava.cancel(p);
            }
            self.growth.remove(&p);
            self.crops.remove(&p);
            // A replacement cannot inherit an earlier support's deadline.
            self.currents.cancel(p);
            self.currents.cancel(add(p, [0, 1, 0]));
            if b == Block::Sponge {
                self.absorb(w, t, p);
            } else if b.water_material().is_water() && !old.water_material().is_water() {
                for d in ADJ {
                    let q = add(p, d);
                    // A passive water update must not generate adjacent columns.
                    if w.loaded_block(q) == Some(Block::Sponge) {
                        self.absorb(w, t, q);
                        if w.loaded_block(p) != Some(b) {
                            return true;
                        }
                        break;
                    }
                }
            }
            if b.is_fluid() {
                self.wake_outlets(w, t, p, b);
            }
            self.react(w, t, p, old, b);
            true
        } else {
            false
        }
    }
    pub(crate) fn crop_age(&self, p: Cell, block: Block) -> u8 {
        block
            .crop_age()
            .or_else(|| self.crops.get(&p).copied())
            .unwrap_or(7)
            .min(7)
    }

    // Older saves store planted stem ages separately. All other crops
    // with eight stages, including newly sown stems, carry their own age.
    fn growing_age(&self, p: Cell, block: Block) -> Option<u8> {
        match block {
            Block::PumpkinStem | Block::MelonStem => self.crops.get(&p).copied(),
            _ => block.crop_age(),
        }
        .filter(|&age| age < 7)
    }

    pub fn plant(&mut self, w: &mut World, t: u64, p: Cell, crop: Block) -> bool {
        if !matches!(
            crop,
            Block::Wheat
                | Block::Wheat0
                | Block::Carrots
                | Block::Potatoes
                | Block::Beetroots
                | Block::PitcherCrop
                | Block::TorchflowerCrop
                | Block::PumpkinStem
                | Block::MelonStem
                | Block::NetherWart
        ) || !(w.min_y() + 1..w.max_y()).contains(&p[1])
            || !matches!(get(w, p), Block::Air | Block::Fire)
            || !plant_supported(w, p, crop)
        {
            return false;
        }
        if matches!(crop, Block::PumpkinStem | Block::MelonStem) {
            return self.set(w, t, p, crop.stem_at(0));
        }
        if crop.crop_age().is_some() {
            let seedling = if crop == Block::Wheat {
                Block::Wheat0
            } else {
                crop
            };
            return plants::crop_light(w, p) >= 8 && self.set(w, t, p, seedling);
        }
        if !self.set(w, t, p, crop) {
            return false;
        }
        self.crops.insert(p, 0);
        true
    }
    pub fn fertilize(&mut self, w: &mut World, p: Cell) -> bool {
        self.fertilize_at(w, 0, p)
    }
    pub(crate) fn fertilize_at(&mut self, w: &mut World, t: u64, p: Cell) -> bool {
        self.feed_near(w, t, p, FarmOccupants::default())
    }

    pub(crate) fn feed_near(
        &mut self,
        w: &mut World,
        t: u64,
        p: Cell,
        occupants: FarmOccupants<'_>,
    ) -> bool {
        let b = get(w, p);
        if b.is_aquatic_plant() {
            return self.feed_aquatic(w, t, p, b);
        }
        if b == Block::Grass {
            return self.feed_grass(w, t, p);
        }
        if b.launch_id() == 203 && plant_supported(w, p, b) {
            return self.feed_bamboo(w, t, p, occupants);
        }
        if matches!(b, Block::MossBlock | Block::PaleMossBlock) {
            return self.spread_moss(w, t, p, b, occupants);
        }
        if !plant_supported(w, p, b) {
            return false;
        }
        if let Some((turn, false)) = b.shelf() {
            let large = Block::shelf_mushroom(turn, true);
            let offset = b.support().unwrap();
            return crate::placement::supports(w, add(p, offset), b, offset)
                && !occupants.blocks(p, large)
                && self.set(w, t, p, large);
        }
        if matches!(b, Block::RedMushroom | Block::BrownMushroom) {
            return self.grow_mushroom(w, t, p, b, occupants);
        }
        if b.is_meadow() || matches!(b, Block::GrassTuft | Block::Fern) {
            return self.feed_meadow(w, t, p, b);
        }
        if b.is_garden() {
            return self.feed_garden(w, t, p, b);
        }
        if b.nylium() || b.nether_vine() != 0 || b == Block::Netherrack {
            return self.feed_grove(w, t, p, b);
        }
        if let Some(age) = b.hanging_propagule() {
            return age < 4 && self.set(w, t, p, Block::sprout(age + 1, b.is_waterlogged()));
        }
        if matches!(b, Block::MangroveLeaves | Block::PlacedMangroveLeaves) && p[1] > w.min_y() {
            let below = add(p, [0, -1, 0]);
            return get(w, below) == Block::Air && self.set(w, t, below, Block::sprout(0, false));
        }
        if let Some(age @ 0..=2) = b.sweet_berry_age() {
            return self.set(w, t, p, Block::sweet_berry_bush(age + 1));
        }
        if let Some(age @ 0..=1) = b.cocoa_age() {
            let next = Block::cocoa(b.plant_turn().unwrap(), age + 1);
            return !occupants.blocks(p, next) && self.set(w, t, p, next);
        }
        if matches!(b.launch_id(), 4367 | 4368 | 4371) {
            // A failed roll on a growing beetroot still consumes the meal.
            if matches!(b.beetroot_age(), Some(0..=2))
                && plants::roll(w.seed(), t, p).is_multiple_of(4)
            {
                return true;
            }
            return self.advance_short_crop(w, t, p, b);
        }
        if let Some(age) = self.growing_age(p, b) {
            let grow = 2 + (plants::roll(w.seed(), t ^ u64::from(age), p) % 4) as u8;
            return self.ripen(w, t, p, (age + grow).min(7));
        }
        false
    }
    pub fn tick(&mut self, w: &mut World, t: u64, players: &[Point]) {
        self.tick_phase(w, t, t % 24_000, players);
    }
    pub fn tick_phase(&mut self, w: &mut World, t: u64, hour: u64, players: &[Point]) {
        self.tick_occupied(
            w,
            t,
            hour,
            players,
            FarmOccupants {
                players,
                ..Default::default()
            },
        );
    }
    pub(crate) fn tick_occupied(
        &mut self,
        w: &mut World,
        t: u64,
        hour: u64,
        players: &[Point],
        occupants: FarmOccupants<'_>,
    ) {
        self.tick_weather(
            w,
            (t, hour),
            players,
            occupants,
            Default::default(),
            |_, _| false,
        );
    }

    pub(crate) fn tick_weather(
        &mut self,
        w: &mut World,
        (t, hour): (u64, u64),
        players: &[Point],
        occupants: FarmOccupants<'_>,
        rules: crate::rules::ServerRules,
        try_trap: impl FnOnce(&mut World, Cell) -> bool,
    ) {
        self.discharge_sculk(w, t);
        self.restore_terrain(w);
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
        self.spike_impacts.clear();
        if players.is_empty() {
            self.brittle_pressure.clear();
            return;
        }
        self.tick_rime(w, t, hour, players, occupants);
        self.tick_drips(w, t, players);
        self.tick_gravity(w, t, players);
        self.tick_currents(w, t, players);
        self.activate_liquids(w, t, players);
        self.tick_corals(w, t, players);
        for _ in 0..96 {
            let Some(p) = self.compost.pop(t) else { break };
            if !motion::nearby(players, p) {
                self.compost.schedule(t + 100, p);
            } else if get(w, p).compost_level() == Some(7) {
                self.set(w, t, p, Block::composter(8));
            }
        }
        self.tick_field(w, t, hour, players, occupants);
        self.tick_blossoms(w, t, hour, players);
        if overworld && self.weather == Weather::Thunder {
            let roll = mix(w.seed() ^ t);
            if roll.is_multiple_of(960) {
                let at = players[((roll >> 16) as usize) % players.len()];
                let x = at[0].floor() as i32 + ((roll >> 24) % 65) as i32 - 32;
                let z = at[2].floor() as i32 + ((roll >> 40) % 65) as i32 - 32;
                if !matches!(
                    w.surface(x, z).biome,
                    Biome::Desert | Biome::SandstoneBluffs | Biome::Savanna
                ) {
                    self.strike(w, t, x, z, try_trap);
                }
            }
        }
        for _ in 0..96 {
            let Some(p) = self.pending.pop(t) else {
                break;
            };
            if !w.contains_y(p[1]) {
                continue;
            }
            if let Some(block) = motion::scheduled_block(w, players, p) {
                self.update_with_rules(w, t, p, block, occupants, rules.fire_spread);
            } else {
                self.pending.schedule(t + 100, p);
            }
        }
        // Finish the preceding turn's neighbor notifications before the
        // next wave. Otherwise an old wake sees a just-filled outlet and
        // starts its next step one tick too soon.
        self.tick_fluids(w, t, players, rules);
        if overworld && t.is_multiple_of(40) {
            let seed = w.seed();
            let samples = players.iter().map(|player| {
                let random = mix(t ^ seed ^ (player[0] as i32 as u64));
                let [x, _, z] = player.map(|v| v.floor() as i32);
                let x = x + (random % 25) as i32 - 12;
                let z = z + ((random >> 16) % 25) as i32 - 12;
                (x, z)
            });
            // Keep the draw order, including repeated samples of one cell.
            // The first draw can change what the next one sees.
            let mut terrain = w.prepare_columns(
                samples
                    .clone()
                    .map(|(x, z)| rustcraft_voxel::ChunkPos::at(x, z)),
            );
            for (x, z) in samples {
                let surface = terrain.surface(x, z);
                if let Some(y) = weather_surface(&mut terrain, x, z) {
                    self.surface_weather(&mut terrain, t, hour, [x, y, z], surface.biome);
                }
            }
        }
    }

    fn catch_precipitation(&mut self, w: &mut World, t: u64, p @ [x, y, z]: Cell, b: Block) {
        let next = match self.weather.local(w, x, z) {
            Some(Precipitation::Rain) if let Some(level) = b.cauldron_level() => {
                Block::cauldron(level + 1)
            }
            Some(Precipitation::Snow) if b == Block::Cauldron || b.powder_level().is_some() => {
                Block::powder_cauldron(b.powder_level().unwrap_or_default() + 1)
            }
            _ => return,
        };
        // A vessel has no head clearance. Check from the lip, including
        // overhead fluid, only for a winning draw in an inhabited section.
        if upper_blocks(w, [x, y + 1, z])
            .all(|(_, b)| !b.is_solid() && !b.is_fluid() && b != Block::PowderSnow)
        {
            self.set(w, t, p, next);
        }
    }

    fn surface_weather(&mut self, w: &mut World, t: u64, hour: u64, p: Cell, biome: Biome) {
        let above = add(p, [0, 1, 0]);
        let cover = get(w, above);
        let base = get(w, p);
        let cold = matches!(
            biome,
            Biome::IcePlains | Biome::FrozenRiver | Biome::Taiga | Biome::HighPeaks
        );

        // The hollow rim cannot support a snow layer. Contained
        // water never freezes or participates in the surface pass.
        if cover != Block::Air || base.launch_id() == 118 {
            return;
        }
        // Keep the original midday thaw only on pre-CopperVeins terrain.
        // Changing the default generator must not change an existing world's weather.
        let legacy = !w.generator().has_copper_veins();
        let (target, replacement) =
            if cold && (17_000..=20_000).contains(&hour) && base == Block::Water {
                (p, Block::Ice)
            } else if legacy
                && self.weather == Weather::Clear
                && (5000..=7500).contains(&hour)
                && base == Block::Ice
            {
                (p, Block::Water)
            } else if cold
                && self.weather != Weather::Clear
                && base.is_solid()
                && !crate::placement::rejects_snow_layer(base)
            {
                (above, Block::SnowLayer)
            } else {
                return;
            };
        if upper_blocks(w, [p[0], above[1] + 1, p[2]]).all(|(_, b)| !b.is_solid())
            && (legacy || !rustcraft_voxel::lighting::receives_block_light(w, target, 10))
        {
            self.set(w, t, target, replacement);
        }
    }

    fn strike(
        &mut self,
        w: &mut World,
        t: u64,
        x: i32,
        z: i32,
        try_trap: impl FnOnce(&mut World, Cell) -> bool,
    ) {
        let Some(y) = weather_surface(w, x, z) else {
            return;
        };
        let [x, y, z] = storm::divert(w, [x, y, z]).unwrap_or([x, y, z]);
        let at = [x, y + 1, z];
        self.lightning = Some(Lightning { at, tick: t });
        let struck = w.get(x, y, z);
        if struck.rod_facing().is_none() && try_trap(w, at) {
            return;
        }
        self.struck_copper(w, t, [x, y, z], struck);
        if struck.rod_facing().is_none() && get(w, at) == Block::Air && struck.is_solid() {
            self.set(w, t, at, Block::Fire);
        }
    }
    fn fire_roll(w: &World, t: u64, p: Cell) -> u64 {
        mix(w.seed() ^ t ^ (p[0] as u64).rotate_left(13) ^ (p[2] as u64).rotate_left(37))
    }

    // Only active heat/fuel pairs call this. Keep one ordinary pending
    // turn when paused so a host can resume without editing the site.
    fn lava_spark(&mut self, w: &mut World, t: u64, p: Cell, site: Cell, enabled: bool) -> bool {
        let roll = Self::fire_roll(w, t, p);
        if enabled
            && roll % 12 < 2
            && self.weather.precipitation_from(w, site) != Some(Precipitation::Rain)
        {
            return self.set(w, t, site, Block::Fire);
        }
        self.pending.schedule(t + 30 + roll % 10, p);
        false
    }

    fn burn(&mut self, w: &mut World, t: u64, p: Cell) {
        let down = get(w, add(p, [0, -1, 0]));
        let r = Self::fire_roll(w, t, p);
        let nearby = ADJ.map(|d| add(p, d));
        // A flame occupies one cell. Even a roof immediately above it shelters it.
        if !matches!(down, Block::Netherrack | Block::MagmaBlock)
            && (r.is_multiple_of(10)
                || !nearby.iter().any(|q| flammable(get(w, *q)))
                || self.weather.precipitation_from(w, add(p, [0, 1, 0]))
                    == Some(Precipitation::Rain))
        {
            self.set(w, t, p, Block::Air);
            return;
        }
        for (i, q) in nearby.into_iter().enumerate() {
            let candidate = get(w, q);
            let spark = r.rotate_left(i as u32 * 7);
            let catches = match candidate.launch_id() {
                236 | 4098 | 4290 => spark % 300 < 30,
                237 | 4096 | 4289 => spark % 300 < 5,
                4099 => spark % 300 < 60,
                4287 => spark % 300 < 15,
                _ if candidate.stalk().is_some() => spark % 300 < 60,
                _ => spark % 12 < 2,
            };
            if catches && flammable(candidate) {
                let roll = r.rotate_left(i as u32);
                // Within the shared spread tick use carpet's relative
                // ignition and burnout weights for flame versus ash.
                if candidate.is_straw_bed() {
                    self.set(w, t, q, Block::Fire);
                    continue;
                }
                let burned_out = if get(w, q).launch_id() == 171 {
                    const IGNITE: u64 = 60;
                    const BURN: u64 = 20;
                    roll.rotate_left(11) % (IGNITE + BURN) < BURN
                } else {
                    roll.is_multiple_of(3)
                };
                let untouched = candidate == Block::BeeNestSouth && w.edited_block(q).is_none();
                if self.set(w, t, q, if burned_out { Block::Air } else { Block::Fire })
                    && candidate.bee_home()
                {
                    if untouched {
                        self.grown_nests.insert(q);
                    }
                    self.burned_homes.insert(q);
                }
            }
        }
        self.pending.schedule(t + 30 + r % 10, p);
    }

    #[cfg(test)]
    fn update(&mut self, w: &mut World, t: u64, p: Cell, occupants: FarmOccupants<'_>) {
        let block = get(w, p);
        self.update_with_rules(w, t, p, block, occupants, true);
    }

    fn update_with_rules(
        &mut self,
        w: &mut World,
        t: u64,
        p: Cell,
        block: Block,
        occupants: FarmOccupants<'_>,
        fire_spread: bool,
    ) {
        if block.is_water()
            && SIDES
                .iter()
                .any(|&d| w.loaded_block(add(p, d)) == Some(Block::BlueIce))
        {
            self.set(w, t, p, Block::BrittleIce);
            return;
        }
        if block.frosted_age().is_some() {
            self.schedule_thaw(w, t, p);
        }
        if matches!(block.launch_id(), 4373..=4376) && !self.incubation.contains_key(&p) {
            self.incubation_change(w, t, p, block);
        }
        if block.stem_pores().is_some() {
            // A moving piston can bring two skin faces together.
            self.join_stems(w, t, p, block);
        }
        if block.resin_faces() != 0 && self.detach_resin(w, t, p, block) {
            return;
        }
        // Machine writes wake neighbors too, but can bypass set. Discard
        // counters left at a vacated position after the stroke.
        if !matches!(block.launch_id(), 6 | 60 | 81 | 83) {
            self.growth.remove(&p);
        }
        if !matches!(
            block,
            Block::PumpkinStem | Block::MelonStem | Block::NetherWart
        ) {
            self.crops.remove(&p);
        }
        let down = add(p, [0, -1, 0]);
        self.schedule_current(w, t, p, block);
        // Empty receivers and free liquids have no attachments, crops
        // or structural supports to inspect. Keep current, frost and
        // vacated-cell bookkeeping above this shortcut.
        if block == Block::Air || block.is_fluid() {
            // A floor change or adjacent fuel edit already wakes this air
            // cell. Only retry a spark while both heat and fuel are present.
            if block == Block::Air
                && get(w, down).is_lava()
                && ADJ
                    .into_iter()
                    .any(|d| w.loaded_block(add(p, d)).is_some_and(flammable))
                && self.lava_spark(w, t, p, p, fire_spread)
            {
                return;
            }
            self.schedule_fluid(w, t, p, block);
            return;
        }
        if block == Block::Sponge {
            self.absorb(w, t, p);
        }
        if block == Block::SoulFire {
            if !soul_fire_base(get(w, down)) {
                self.set(w, t, p, Block::Air);
                return;
            }
        } else if block == Block::Fire {
            if fire_spread {
                self.burn(w, t, p);
            } else {
                self.pending
                    .schedule(t + 30 + Self::fire_roll(w, t, p) % 10, p);
            }
        }
        if block.is_campfire() && block.campfire_signal() != get(w, down).is_hay_bale() {
            self.set(
                w,
                t,
                p,
                block.with_campfire_signal(!block.campfire_signal()),
            );
            return;
        }
        if let Some((distance, _, wet)) = block.scaffolding() {
            let next = crate::placement::scaffold_state(w, p, wet);
            if matches!(next.scaffolding(), Some((7, _, _))) {
                let residue = if wet { Block::Water } else { Block::Air };
                if self.set(w, t, p, residue) {
                    // A newly extended seventh span falls as a block. Losing
                    // support on an established span instead releases its item.
                    if distance == 7 {
                        self.falling_scaffold(p);
                    } else {
                        self.detached.push((p, Stack::one(block.launch_id())));
                    }
                }
            } else if next != block {
                self.set(w, t, p, next);
            } else if wet {
                self.schedule_fluid(w, t, p, block);
            }
            return;
        }
        if motion::loose(block) {
            if let Some(solid) = Self::beside_water(w, p, block) {
                self.set(w, t, p, solid);
            } else if p[1] > w.min_y() && motion::falls_through(block.launch_id(), get(w, down)) {
                self.gravity.schedule(t + 1, p);
            }
            return;
        }
        if matches!(block, Block::Farmland | Block::DirtPath) {
            let cover = get(w, add(p, [0, 1, 0]));
            if cover.is_solid() && (block != Block::Farmland || !plants::maintains_farmland(cover))
            {
                self.compact_plot(w, t, p, occupants);
                return;
            }
        }
        if block.cake_slices().is_some() && !get(w, down).is_solid() {
            if self.set(w, t, p, Block::Air)
                && let Some((id, _)) = block.cake_candle()
            {
                self.detached.push((p, Stack::one(id)));
            }
            return;
        }
        if let Some((other, expected)) = block.bed_partner(p) {
            if get(w, other) != expected {
                self.set(w, t, p, Block::Air);
            } else if block.is_straw_bed() {
                self.schedule_fluid(w, t, p, block);
            } else if !get(w, down).is_solid() && self.set(w, t, p, Block::Air) {
                self.set(w, t, other, Block::Air);
                self.detached
                    .push((p, crate::placement::pick(block).unwrap()));
            }
            return;
        }
        // Either half can outlive a replacement. Only clear the orphan
        // itself, leaving the replacement and any drop to the original edit.
        if block.launch_id() == 228
            && let Some((other, expected)) = block.door_partner(p)
        {
            if get(w, other) != expected {
                self.set(w, t, p, Block::Air);
                return;
            }
            if block.is_upper_door() {
                return;
            }
        } else if block.is_upper_door() {
            let lower = get(w, down);
            if lower.launch_id() != block.launch_id() || lower.is_upper_door() {
                self.set(w, t, p, Block::Air);
            }
            return;
        }
        if block.compost_level() == Some(7) {
            self.compost.schedule(t + 20, p);
        }
        if block.launch_id() == 4288 {
            let adjusted = crate::placement::bell_mount(w, p, block);
            if adjusted != block {
                self.set(w, t, p, adjusted);
                return;
            }
        }
        if let Some((down, profile)) = block.spike_profile() {
            self.update_spike(w, t, p, block, down, profile);
            return;
        }
        if block.is_aquatic_plant() {
            self.check_aquatic(w, t, p, block);
            if get(w, p) != block {
                return;
            }
        }
        if block.launch_id() == 4334 {
            let wet = block.is_waterlogged();
            let supported = block
                .sculk_faces()
                .filter(|&d| crate::placement::supports(w, add(p, d), block, d));
            let next = Block::sculk_vein(supported, wet).unwrap_or(if wet {
                Block::Water
            } else {
                Block::Air
            });
            if next != block {
                self.set(w, t, p, next);
                return;
            }
        }
        let banner = if block.is_banner() {
            w.site_banner(p)
        } else {
            None
        };
        if let Some(coral) = block.coral() {
            if let Some(offset) = coral.support()
                && !crate::placement::supports(w, add(p, offset), block, offset)
            {
                // Unsupported growth breaks without a tool. A trapped source remains.
                let remaining = if coral.wet() {
                    Block::Water
                } else {
                    Block::Air
                };
                self.set(w, t, p, remaining);
                return;
            }
            // A neighboring source vanished on the previous step. A machine
            // may also have moved the block without going through set().
            self.expose_coral(w, t.saturating_sub(1), p, coral);
        } else if block.cocoa_age().is_none() // Detached pods use age-dependent harvest below.
            && let Some(offset) = block.support()
            && !crate::placement::supports(w, add(p, offset), block, offset)
            && self.set(
                w,
                t,
                p,
                if block.is_waterlogged() {
                    Block::Water
                } else {
                    Block::Air
                },
            )
        {
            if let Some((upper, expected)) = block.door_partner(p)
                && get(w, upper) == expected
            {
                self.set(w, t, upper, Block::Air);
            }
            if block.shelf().is_some() || block.amethyst_facing().is_some() {
                self.harvest(w.seed(), t, p, block);
                return;
            }
            // Use the portable form for lit wire and powered repeaters.
            if let Some(design) = banner {
                self.detached.push((p, Stack::site_banner(design)));
            } else if let Some(stack) = crate::placement::detached(block) {
                self.detached.push((p, stack));
            }
            return;
        }
        // Signs and banners can expose nearby air to a spark without becoming
        // fire fuel. A hanging sign's ceiling can occupy the cell above it.
        let sign = matches!(block.launch_id(), 4291..=4293)
            || block.is_banner()
            || (block.is_sign() && !block.nether_wood() && !block.is_waterlogged());
        if (sign || block.launch_id() == 171 || block.stalk().is_some())
            && SIDES
                .into_iter()
                .chain([[0, -1, 0]])
                .any(|d| w.loaded_block(add(p, d)).is_some_and(Block::is_lava))
            && let Some(site) = std::iter::once([0, 1, 0])
                .chain(SIDES.into_iter().filter(|_| sign))
                .map(|d| add(p, d))
                .find(|&q| matches!(w.loaded_block(q), Some(Block::Air | Block::Fire)))
            && w.loaded_block(site) == Some(Block::Air)
        {
            self.lava_spark(w, t, p, site, fire_spread);
        }
        // A broken half left by a direct terrain edit has no second harvest.
        if let Some((other, expected)) = block.meadow_partner(p)
            && get(w, other) != expected
        {
            self.set(w, t, p, Block::Air);
            return;
        }
        // Darkness pauses growth immediately, but only a block update uproots
        // the crop. Stems can survive in the dark.
        if !plant_supported(w, p, block)
            || matches!(block.launch_id(), 59 | 180 | 4255 | 4367) && plants::crop_light(w, p) < 8
        {
            self.uproot(w, t, p, block);
            return;
        }
        if matches!(block.launch_id(), 104 | 105 | 4273 | 4274) {
            self.repair_stem(w, t, p, block);
        } else if block.nether_vine() != 0 {
            self.repair_vine(w, t, p, block);
        } else if block.is_garden() {
            self.repair_garden(w, t, p, block);
        }
        self.schedule_fluid(w, t, p, block);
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
    fn apiary_fire_before_activation_and_save_before_drain_release_exactly_one_colony() {
        let p = [-1730, 78, 704];
        let source = [-1730, 78, 705];
        let mut w = World::with_generator(3905553, rustcraft_voxel::Generator::Trials);
        let mut l = crate::life::Life::default();
        assert_eq!(get(&mut w, p), Block::BeeNestSouth);
        assert!(w.edited_block(p).is_none());
        w.set(source[0], source[1] - 1, source[2], Block::Netherrack);
        w.set(source[0], source[1], source[2], Block::Fire);
        for t in 1..=120 {
            l.environment.burn(&mut w, t, source);
            if !get(&mut w, p).bee_home() {
                break;
            }
        }
        assert!(!get(&mut w, p).bee_home());
        let saved = serde_json::to_vec(&l).unwrap();
        let mut l: crate::life::Life = serde_json::from_slice(&saved).unwrap();
        l.tick(&mut w, &[]);
        let bees = l.entities.iter().filter(|e| e.bee()).count();
        assert!((2..=3).contains(&bees));
        assert_eq!(l.bee_count(p), 0);
        l.tick(&mut w, &[]);
        assert_eq!(l.entities.iter().filter(|e| e.bee()).count(), bees);
    }

    #[test]
    fn resource_blocks_catch_fire_at_their_respective_spread_rates() {
        let mut w = World::new(65);
        let mut env = Environment::default();
        let p = [15, 116, 0];
        let q = add(p, ADJ[0]);
        w.set(15, 115, 0, Block::Netherrack);
        w.set(15, 116, 0, Block::Fire);
        for (block, threshold) in [
            (Block::Composter, 5),
            (Block::ReadingLectern, 30),
            (Block::CoalBlock, 5),
            (Block::DriedKelpBlock, 30),
            (Block::HayBlock, 60),
            (Block::HayBlockX, 60),
            (Block::HayBlockZ, 60),
        ] {
            for spark in [threshold, threshold - 1] {
                w.set(q[0], q[1], q[2], block);
                let tick = (0..10000)
                    .find(|t| Environment::fire_roll(&w, *t, p) % 300 == spark)
                    .unwrap();
                env.burn(&mut w, tick, p);
                assert_eq!(get(&mut w, q) == block, spark == threshold);
            }
        }
        for block in [
            Block::Bell,
            Block::BoneBlock,
            Block::RawGoldBlock,
            Block::RawIronBlock,
            Block::NetheriteBlock,
        ] {
            assert!(!flammable(block));
        }
    }

    #[test]
    fn petrified_slab_resists_fire_even_though_it_looks_like_oak() {
        assert!(flammable(Block::WoodenSlab));
        assert!(flammable(Block::OakSlab));
        for &b in Block::ALL
            .iter()
            .filter(|b| matches!(b.launch_id(), 4148..=4153))
        {
            assert!(!flammable(b), "{b:?}");
        }
    }

    #[test]
    fn hot_signs_can_start_a_flame_but_never_feed_one() {
        let mut w = World::new(65);
        let p = [15, 116, 0];
        let top = add(p, [0, 1, 0]);
        let side = add(p, [1, 0, 0]);
        let roll = (1..1000)
            .find(|t| Environment::fire_roll(&w, *t, p) % 12 < 2)
            .unwrap();
        for &b in Block::ALL.iter().filter(|b| b.is_sign()) {
            let mut env = Environment::default();
            let board = b.sign().unwrap();
            let ceiling = board.mount.hanging() && !board.mount.side();
            let site = if ceiling { side } else { top };
            w.set(15, 116, 0, b);
            w.set(15, 117, 0, if ceiling { Block::Stone } else { Block::Air });
            w.set(16, 116, 0, Block::Air);
            w.set(14, 116, 0, Block::Air);
            env.update(&mut w, roll, p, FarmOccupants::default());
            assert_eq!(get(&mut w, site), Block::Air);
            for lava in [Block::Lava, Block::FlowingLava] {
                w.set(14, 116, 0, lava);
                env.update(&mut w, roll, p, FarmOccupants::default());
                let hot = !board.wet && !matches!(board.kind, 10 | 11);
                assert_eq!(get(&mut w, site) == Block::Fire, hot, "{b:?}");
                assert_eq!(get(&mut w, p), b);
                w.set(site[0], site[1], site[2], Block::Air);
            }
            w.set(16, 115, 0, Block::Netherrack);
            w.set(16, 116, 0, Block::Fire);
            for t in 0..18 {
                env.burn(&mut w, t, side);
            }
            assert_eq!(get(&mut w, p), b);
        }
    }

    #[test]
    fn only_dry_wood_and_wool_shapes_feed_a_neighboring_flame() {
        let mut w = World::new(65);
        let p = [15, 116, 0];
        let q = [16, 116, 0];
        let mut env = Environment::default();
        w.set(15, 115, 0, Block::Netherrack);
        w.set(15, 116, 0, Block::Fire);
        for &b in Block::ALL {
            if b.stair().is_none() && b.slab().is_none() {
                continue;
            }
            w.set(16, 116, 0, b);
            for tick in 0..100 {
                env.burn(&mut w, tick, p);
                if get(&mut w, q) != b {
                    break;
                }
            }
            assert_eq!(
                get(&mut w, q) != b,
                !b.is_waterlogged()
                    && !b.nether_wood()
                    && (matches!(b.launch_id(), 53 | 138 | 141 | 147 | 148)
                        || b.slab().is_some_and(|s| s.lower == Block::WoodenSlab)),
                "{b:?}"
            );
        }
    }

    #[test]
    fn repeated_machine_wakes_are_bounded_and_keep_the_first_deadline() {
        let mut env = Environment::default();
        let p = [2, 90, -4];
        for t in 1..=10_000 {
            env.wake(t, p);
        }
        assert_eq!(env.pending.live().due.len(), 7);
        assert_eq!(env.pending.live().scheduled.len(), 7);
        assert_eq!(env.pending.pop(1), None);
        for _ in 0..7 {
            assert!(env.pending.pop(2).is_some());
        }
        assert!(env.pending.live().scheduled.is_empty());
        env.wake(10_001, p);
        assert_eq!(env.pending.live().due.len(), 7);
    }

    #[test]
    fn captured_updates_preserve_save_bytes_and_resume_independently() {
        let a = [0, 80, -1];
        let b = [1, 80, -1];
        let c = [2, 80, -1];
        let mut live = Updates::default();
        live.schedule(42, c);
        live.schedule(30, b);
        live.schedule(30, a);
        live.schedule(31, b);
        let expected = serde_json::to_vec(&[(30, a), (30, b), (42, c)]).unwrap();
        let snapshot = live.clone();
        let mut resumed = snapshot.clone();
        assert_eq!(serde_json::to_vec(&live).unwrap(), expected);
        assert_eq!(live.pop(30), Some(a));
        live.cancel(c);
        resumed.cancel(b);
        resumed.schedule(29, c);
        assert_eq!(resumed.pop(29), Some(c));
        assert_eq!(resumed.pop(30), Some(a));
        assert!(resumed.is_empty());
        assert_eq!(live.pop(30), Some(b));
        assert!(live.is_empty());
        assert_eq!(serde_json::to_vec(&snapshot).unwrap(), expected);
        let mut loaded: Updates = serde_json::from_slice(&expected).unwrap();
        assert_eq!(loaded.pop(30), Some(a));
        assert_eq!(loaded.pop(30), Some(b));
        assert_eq!(loaded.pop(42), Some(c));
        assert!(loaded.clone().is_empty());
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
        assert!(updates.live().scheduled.is_empty());
    }

    #[test]
    fn lightning_strikes_the_surface_and_changes_a_pig_and_exposed_player() {
        use crate::life::{Body, Creature, Explorer, Life};
        let mut w = World::new(7);
        let seed = w.seed();
        let x = (0..256)
            .find(|&x| {
                !matches!(
                    w.surface(x, 0).biome,
                    Biome::Desert | Biome::SandstoneBluffs | Biome::Savanna
                )
            })
            .unwrap();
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
            w.set(x + 1, y + 1, z, Block::Glowstone);
            assert!(env.plant(&mut w, 0, [x, y, z], Block::Wheat));
        }
        w.set(21, 86, 0, Block::Air);
        for t in 1..=300_000 {
            env.tick_plants(&mut w, t, 6000, &[[0.5, 85., 0.5]]);
            if get(&mut w, fields[0]) == Block::Wheat {
                break;
            }
        }
        assert_eq!(get(&mut w, fields[0]), Block::Wheat);
        assert_eq!(get(&mut w, fields[1]), Block::Wheat0);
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
    fn a_cold_vessel_stays_open_beside_snow_and_ice() {
        let mut w = World::new(7);
        let mut env = Environment {
            weather: Weather::Rain,
            ..Default::default()
        };
        for x in 0..=5 {
            let base = match x {
                4 => Block::Stone,
                5 => Block::Water,
                _ => Block::cauldron(x as u8),
            };
            w.set(x, 116, 15, base);
            env.surface_weather(&mut w, 18000, 18000, [x, 116, 15], Biome::FrozenRiver);
            assert_eq!(w.get(x, 116, 15), if x == 5 { Block::Ice } else { base });
            assert_eq!(
                w.get(x, 117, 15),
                if x == 4 { Block::SnowLayer } else { Block::Air }
            );
        }
    }

    #[test]
    fn legacy_frozen_river_freezes_at_night_and_thaws_under_the_midday_sky() {
        let mut w = World::with_generator(7, rustcraft_voxel::Generator::Landmarks);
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

#[cfg(test)]
mod banners;
#[cfg(test)]
mod melt_tests;
#[cfg(test)]
mod mounted_lights;
#[cfg(test)]
mod reef_tests;
