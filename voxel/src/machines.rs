//! Event-driven redstone and mechanism state. Ordinary terrain carries no circuit allocation.
use crate::{Block, World};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
mod blast;
pub use blast::Blast;
mod devices;
mod sound;
pub use sound::{ApiarySound, DeviceEvent, DeviceSound, ResourceSound};
mod notes;
mod push;
pub use push::{PushBounds, Stroke};
mod pressure;
pub use pressure::PressureBody;
mod sculk;
mod sensors;
mod signals;
mod tripwire;
pub use notes::{HeadSound, Instrument, Note};
pub type Cell = [i32; 3];
// Share the 50 ms tick with players, circuits and entity effects. Use a
// deterministic work limit so replay and checkpoint recovery agree.
const TNT_PER_TICK: usize = 64;

/// Keep the igniter on the individual fuse. More than one charge can
/// explode in the same cell on the same tick. Old saves contain bare cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
enum Fuse {
    Unowned(Cell),
    Lit { at: Cell, player: u64 },
}

impl Fuse {
    fn new(at: Cell, player: Option<u64>) -> Self {
        match player {
            Some(player) => Self::Lit { at, player },
            None => Self::Unowned(at),
        }
    }

    fn parts(self) -> (Cell, Option<u64>) {
        match self {
            Self::Unowned(at) => (at, None),
            Self::Lit { at, player } => (at, Some(player)),
        }
    }
}

const DISPENSER_SLOTS: usize = 9;
const SPAWN_EGG: u16 = 383;
const NEIGHBORS: [Cell; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];
pub(super) fn offset(p: Cell, d: Cell, n: i32) -> Cell {
    std::array::from_fn(|i| p[i].saturating_add(d[i] * n))
}
pub(super) fn read(w: &mut World, p: Cell) -> Block {
    w.get(p[0], p[1], p[2])
}
fn tag(b: Block) -> u16 {
    match b.circuit_id() {
        94 => 93,
        75 => 76,
        id => id,
    }
}
pub(crate) fn take_cargo(
    slots: &mut Vec<(u16, u64, u8)>,
    mut accept: impl FnMut(u16, u64) -> bool,
) -> Option<(u16, u64)> {
    let index = slots
        .iter()
        .position(|&(id, meta, count)| count > 0 && accept(id, meta))?;
    let (id, meta, count) = &mut slots[index];
    let one = (*id, *meta);
    *count -= 1;
    if *count == 0 {
        slots.remove(index);
    }
    Some(one)
}

fn is_device(id: u16) -> bool {
    matches!(id,23|25|27..=29|33|46|55|64|69..=72|76|77|93|96|107|123|210|211|221|228|229|247|248|4163|4275..=4277|4284..=4287|4288|4290|4320..=4326|4354..=4366|4377|4378)
}
fn aim_index(v: [f32; 3]) -> usize {
    let i = if v[1].abs() > 0.75 {
        1
    } else if v[0].abs() > v[2].abs() {
        0
    } else {
        2
    };
    i * 2 + usize::from(v[i] < 0.)
}

impl Block {
    fn device_base(self) -> Option<Self> {
        match self.launch_id() {
            23 => Some(Self::DispenserEast),
            29 => Some(Self::StickyPistonEast),
            33 => Some(Self::PistonEast),
            _ => None,
        }
    }

    pub(crate) fn aimed_device(self, look: [f32; 3]) -> Option<Self> {
        match self.launch_id() {
            93 | 94 => Some(Self::repeater(
                NEIGHBORS[aim_index([look[0], 0., look[2]])],
                self.launch_id() == 94,
            )),
            4394..=4396 => Some(self.command_pose(NEIGHBORS[aim_index(look)], false)),
            4377 | 4378 | 4397 => {
                let front = NEIGHBORS[aim_index(look)];
                let horizontal = NEIGHBORS[aim_index([look[0], 0., look[2]])];
                let top = if front[1] == 1 {
                    horizontal.map(|x| -x)
                } else {
                    horizontal
                };
                Some(if self.launch_id() == 4397 {
                    Self::jigsaw_pose(front, top)
                } else {
                    self.automation_pose(front, top, false, false)
                })
            }
            4284 => Some(Self::comparator(
                NEIGHBORS[aim_index([look[0], 0., look[2]])],
                self.comparator_subtracts(),
                self.sensor_power() != 0,
            )),
            4286 => Some(Self::observer(
                NEIGHBORS[aim_index(look)],
                self.sensor_power() != 0,
            )),
            _ => Some(Self::ALL[self.device_base()? as usize + aim_index(look)]),
        }
    }

    pub const fn is_piston_head(self) -> bool {
        self.launch_id() == 34
    }

    pub fn piston_head(facing: Cell) -> Self {
        NEIGHBORS
            .iter()
            .position(|d| *d == facing)
            .map_or(Self::PistonHead, |i| {
                Self::ALL[Self::PistonHeadEast as usize + i]
            })
    }

    /// Legacy heads have no direction until the owning machine ticks.
    pub fn head_direction(self) -> Option<Cell> {
        let index = (self as usize).checked_sub(Self::PistonHeadEast as usize)?;
        NEIGHBORS.get(index).copied()
    }

    fn fits_piston(self, facing: Cell) -> bool {
        self == Self::PistonHead || self.head_direction() == Some(facing)
    }

    /// Replicate the same direction that drives the circuit to observers.
    pub fn device_front(self) -> Option<Cell> {
        if let Some(pose) = self.automation() {
            return Some(pose.front);
        }
        let index = (self as usize).checked_sub(self.device_base()? as usize)?;
        NEIGHBORS.get(index).copied()
    }
}

/// A successful sticky extension can release its payload before it settles.
/// The state identifies the pushed material after any placement transform.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct StickyPush {
    tick: u64,
    state: u16,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Node {
    id: u16,
    facing: Cell,
    attachment: Cell,
    signal: u8,
    setting: u8,
    manual: bool,
    // Older receivers keep their original dust inputs until replaced.
    // The setting travels with the device when a piston moves it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    directed_dust: bool,
    /// Uphill connection under a parked cart, while its terrain is absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    detector_rise: Option<pressure::DetectorRise>,
    /// Simulation deadline and its payload. A weighted plate holds the
    /// number of bodies sampled together, an inverter or repeater its target.
    #[serde(deserialize_with = "Option::deserialize")]
    pending: Option<(u64, u8)>,
    // A new pulse can arrive before the previous craft closes its mouth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    crafting_until: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    vibration: Option<Box<sculk::Vibration>>,
    // Only a generated shrieker retains permission across phase edits.
    // Zero is idle, ranks 1..=4 owe a response on completion or removal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    warning: Option<u8>,
    magazine: Vec<(u16, u64, u8)>,
    // The matching effect is transient too. Removing this dispenser
    // spills the entire magazine and cancels its offer to hatch an egg.
    #[serde(skip)]
    egg_ready: bool,
    #[serde(default)]
    torch_switches: Vec<u64>,
    // A direct edit arrives after its lower cell has been replaced.
    // Only remove a matching upper half owned by this registration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    door_top: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    watched: Option<(u16, u8)>,
    // An extended base from an older save is already settled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pushed: Option<Box<StickyPush>>,
}
impl Node {
    /// Support that receives power. Dust gives its support weak power,
    /// so it can operate a device but cannot feed another wire through it.
    fn powered_support(&self, p: Cell) -> Option<Cell> {
        let d = match self.id {
            69 | 77 | 221 | 247 => self.attachment,
            55 | 70 | 72 | 28 | 4290 | 4329 | 4332 => [0, -1, 0],
            76 => [0, 1, 0],
            93 | 4284 | 4286 => self.facing,
            _ => return None,
        };
        Some(offset(p, d, 1))
    }

    // Use the same rule when sampling power and when a step turns an
    // adjacent dust arm without changing its strength.
    fn checks_dust_direction(&self, d: Cell) -> bool {
        match self.id {
            23 | 25 | 29 | 33 => self.directed_dust,
            // A legacy wooden trapdoor can still gauge the wire underneath.
            96 => self.directed_dust || d[1] == 0,
            27
            | 46
            | 64
            | 66
            | 71
            | 107
            | 210
            | 211
            | 228
            | 229
            | 4163
            | 4275
            | 4277
            | 4288
            | 4320..=4326
            | 4354..=4366
            | 4377
            | 4378 => true,
            _ => false,
        }
    }

    fn new(b: Block) -> Self {
        let id = tag(b);
        Self {
            id,
            facing: b
                .repeater_output_face()
                .or_else(|| b.comparator_output_face())
                .or_else(|| b.observer_face().map(|face| face.map(|d| -d)))
                .or_else(|| b.device_front())
                .unwrap_or([0, 0, 1]),
            attachment: if b.mounted_control() {
                b.support().unwrap()
            } else {
                [0, -1, 0]
            },
            signal: if matches!(id, 4284..=4287) {
                b.sensor_power()
            } else if matches!(b, Block::RedstoneBlock | Block::LitRedstoneLamp)
                || (b.launch_id() == 94 && b.repeater_output_face().is_some())
                || (b.launch_id() == 76 && b.support().is_some())
                || (b.mounted_control() && b.control_powered())
                || b.iron_hatch_powered()
                || b.copper_fixture().is_some_and(|p| p.powered)
                || b.bell_state().is_some_and(|(_, _, powered)| powered)
                || b.copper_bulb().is_some_and(|p| p.powered)
                || b.head().is_some_and(|p| p.powered)
            {
                15
            } else if b.launch_id() == 123 {
                b.emission()
            } else {
                0
            },
            setting: 0,
            manual: b.mounted_control() && b.launch_id() == 69 && b.control_powered(),
            directed_dust: matches!(id, 23 | 25 | 29 | 33 | 96),
            detector_rise: None,
            pending: None,
            crafting_until: None,
            vibration: None,
            warning: None,
            magazine: Vec::new(),
            egg_ready: false,
            torch_switches: Vec::new(),
            watched: None,
            pushed: None,
            door_top: b.door_partner([0; 3]).map(|(_, other)| other.state_id()),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    RelayShriek {
        at: Cell,
        owner: u64,
    },
    FinishShriek {
        at: Cell,
        rank: u8,
    },
    /// Sample the live inventory on delivery, even after a short pulse.
    Automate {
        at: Cell,
    },
    Ring {
        at: Cell,
    },
    // Only a sign's owner knows its exact support, including on older walls.
    SignSupportMoved {
        at: Cell,
    },
    Unmounted {
        at: Cell,
        banner: Option<crate::BannerDesign>,
        block: Block,
    },
    PistonDisplaced {
        at: Cell,
        site_pot: bool,
        block: Block,
        direction: Cell,
    },
    /// A directed spawn egg still belongs to the source magazine until
    /// the host calls [Machines::claim_egg_pulse] and hatches it.
    Dispense {
        at: Cell,
        item: u16,
        meta: u64,
        direction: Cell,
    },
    Note {
        at: Cell,
        pitch: u8,
    },
    Blast(Blast),
    /// A moved face may carry a fan, or be replaced in the same stroke.
    RecheckCoral(Cell),
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Machines {
    #[serde(skip)]
    chest_viewers: HashMap<Cell, u32>,
    #[serde(skip)]
    shulker_viewers: HashMap<Cell, u32>,
    /// Derived from the host's record trays and clock, independent of comparator readings.
    #[serde(skip)]
    playing_jukeboxes: BTreeSet<Cell>,
    /// Derived from a validated, active game test in the simulation.
    #[serde(skip)]
    test_source: Option<Cell>,
    // Only comparators need inventory refresh. Keep idle worlds independent
    // of the total number of wires, switches and receivers.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    comparators: BTreeSet<Cell>,
    #[serde(skip)]
    readings: HashMap<Cell, u8>,
    #[serde(skip)]
    frame_readings: HashMap<Cell, u8>,
    #[serde(skip)]
    sun: sensors::Sun,
    #[serde(with = "node_table")]
    nodes: HashMap<Cell, Node>,
    dirty: BTreeSet<Cell>,
    // Persist every phase if a large build crosses the per-tick work limit.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    lines: BTreeSet<Cell>,
    // Torches can power a solid directly above themselves. Resolve those
    // direct dependencies bottom up before propagating through wires.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    inverters: BTreeSet<(i32, Cell)>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    inverter_outputs: BTreeSet<Cell>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    receivers: BTreeSet<Cell>,
    due: BTreeMap<u64, BTreeSet<Cell>>,
    fuses: BTreeMap<u64, VecDeque<Fuse>>,
    // A removed device no longer owns its cargo. Keep whole stacks here
    // until the simulation has turned them into persistent item entities.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    spills: Vec<(Cell, u16, u64, u8)>,
    // A retracting head or opening door bypasses the environment editor.
    // Support checks must survive a save before the next frame is sent.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    lost_supports: BTreeSet<Cell>,
    #[serde(skip)]
    changed: BTreeSet<Cell>,
    #[serde(skip)]
    effects: Vec<Effect>,
    // Until the host delivers piston drops, later strokes must leave an
    // outlet for each one. Index the source and its original push direction.
    #[serde(skip)]
    pending_drops: BTreeSet<(Cell, Cell)>,
    #[serde(skip)]
    sounds: VecDeque<DeviceEvent>,
}

// A sequence also works in JSON save files, where coordinate arrays cannot be map keys.
mod node_table {
    use super::*;
    use serde::{Deserializer, Serializer};
    // Circuit lookups dominate dense clocks. Only saves need the ordered
    // table. The work queues still process cells in coordinate order.
    pub fn serialize<S: Serializer>(map: &HashMap<Cell, Node>, s: S) -> Result<S::Ok, S::Error> {
        let mut entries: Vec<_> = map.iter().collect();
        entries.sort_unstable_by_key(|&(&p, _)| p);
        s.collect_seq(entries)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<HashMap<Cell, Node>, D::Error> {
        let entries = Vec::<(Cell, Node)>::deserialize(d)?;
        let mut nodes = HashMap::with_capacity(entries.len());
        for (cell, node) in entries {
            if node.magazine.len() > DISPENSER_SLOTS {
                return Err(serde::de::Error::custom("too many dispenser slots"));
            }
            if nodes.insert(cell, node).is_some() {
                return Err(serde::de::Error::custom("duplicate machine position"));
            }
        }
        Ok(nodes)
    }
}

impl Machines {
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
    // A switch or torch stores its mounting face in the circuit. Ignore
    // stale entries left by a same-tick world edit.
    fn control_face(&self, p: Cell, block: Block) -> Option<Cell> {
        let id = tag(block);
        if !matches!(id, 69 | 76 | 77 | 247) {
            return None;
        }
        self.nodes
            .get(&p)
            .filter(|n| n.id == id)
            .map(|n| n.attachment)
    }

    pub fn mounted_controls(&self, w: &mut World, p: Cell) -> Vec<Cell> {
        let mut parts = Vec::new();
        if !self.nodes.is_empty() {
            for d in NEIGHBORS {
                let q = offset(p, d, 1);
                if self.nodes.contains_key(&q)
                    && let Some(face) = self.control_face(q, read(w, q))
                    && offset(q, face, 1) == p
                {
                    parts.push(q);
                }
            }
        }
        parts
    }
    pub fn neighbor_change(&mut self, p: Cell) {
        if !self.nodes.is_empty() {
            self.wake(p);
        }
    }
    fn record_viewer(viewers: &mut HashMap<Cell, u32>, p: Cell, opened: bool) -> bool {
        let count = viewers.entry(p).or_default();
        let was_open = *count != 0;
        *count = if opened {
            count.saturating_add(1)
        } else {
            count.saturating_sub(1)
        };
        let is_open = *count != 0;
        if !is_open {
            viewers.remove(&p);
        }
        was_open != is_open
    }
    pub fn chest_viewer(&mut self, p: Cell, opened: bool) {
        Self::record_viewer(&mut self.chest_viewers, p, opened);
        self.trapped_chest_changed(p);
    }

    /// Trapped chests supply their viewer count to adjacent cells and
    /// strongly power only the block directly below both halves.
    pub fn trapped_chest_changed(&mut self, p: Cell) {
        self.wake_around(p, true, Some(offset(p, [0, -1, 0], 1)));
    }

    fn trapped_power(&self, w: &World, p: Cell) -> Option<u8> {
        let &viewers = self.chest_viewers.get(&p)?;
        let block = w.loaded_block(p).or_else(|| w.edited_block(p))?;
        (block.launch_id() == 239).then_some(viewers.min(15) as u8)
    }

    /// A lid edge changes conduction but sends no ordinary neighbor update.
    /// Preserve even a brief open-close for observers watching this face.
    pub fn shulker_viewer(&mut self, p: Cell, opened: bool) {
        if Self::record_viewer(&mut self.shulker_viewers, p, opened) {
            self.observed_edge(p);
        }
    }

    /// The encounter stores the eye separately from the frame's terrain
    /// state. Only a successful insertion produces an observable edge.
    pub fn end_frame_filled(&mut self, w: &World, p: Cell) {
        self.register_sensors(w, p);
        self.observed_edge(p);
    }

    // These properties live outside the terrain. Preserve the edge even
    // when two interactions restore the original state before sampling.
    fn observed_edge(&mut self, p: Cell) {
        for d in NEIGHBORS {
            let q = offset(p, d, 1);
            if let Some(n) = self.nodes.get_mut(&q)
                && n.id == 4286
                && n.facing == d
            {
                n.watched = None;
                self.receivers.insert(q);
            }
        }
    }
    /// Only the active Start emits. Wake existing wires and receivers on both edges.
    pub fn test_source(&mut self, w: &World, next: Option<Cell>) {
        if self.test_source == next {
            return;
        }
        let old = std::mem::replace(&mut self.test_source, next);
        if let Some(p) = old {
            self.wake_neighbors(p, true);
        }
        if let Some(p) = next {
            self.register_generated_loads(w, p);
            self.wake_neighbors(p, true);
        }
    }

    /// An insertion or ejection changes tray occupancy. Ending playback
    /// with the record still in place does not change this property.
    pub fn jukebox_record_changed(&mut self, w: &mut World, p: Cell, time: u64, occupied: bool) {
        self.jukebox_playback(w, p, occupied);
        self.register_sensors(w, p);
        self.observed_edge(p);
        self.vibrate(w, p, time, 11, false);
    }

    /// Playback is a weak source. It has no strong output through a support.
    pub fn jukebox_playback(&mut self, w: &World, p: Cell, playing: bool) {
        let powered =
            playing && w.loaded_block(p).or_else(|| w.edited_block(p)) == Some(Block::Jukebox);
        if powered {
            if !self.playing_jukeboxes.insert(p) {
                return;
            }
            self.register_generated_loads(w, p);
        } else if !self.playing_jukeboxes.remove(&p) {
            return;
        }
        self.wake_neighbors(p, true);
    }

    pub fn signal(&self, p: Cell) -> u8 {
        if self.test_source == Some(p) || self.playing_jukeboxes.contains(&p) {
            return 15;
        }
        if let Some(count) = self.chest_viewers.get(&p) {
            return (*count).min(15) as u8;
        }
        self.nodes.get(&p).map_or(0, |n| n.signal)
    }
    /// Render directly from the saved queue, including short chained fuses.
    pub fn primed(&self, time: u64) -> impl Iterator<Item = (Cell, u8)> + '_ {
        self.fuses.iter().flat_map(move |(&due, cells)| {
            let remaining = due.saturating_sub(time).min(80) as u8;
            cells.iter().map(move |fuse| (fuse.parts().0, remaining))
        })
    }
    /// Inspect terrain writes without consuming the next frame's changes.
    pub fn changed_cells(&self) -> impl Iterator<Item = Cell> + '_ {
        self.changed.iter().copied()
    }
    pub fn take_changes(&mut self) -> impl Iterator<Item = Cell> + use<> {
        std::mem::take(&mut self.changed).into_iter()
    }
    /// A piston may refill a cell within one stroke. Window owners need
    /// its removal history before the attachment pass consumes this set.
    pub fn lost_supports(&self) -> impl Iterator<Item = Cell> + '_ {
        self.lost_supports.iter().copied()
    }
    pub fn take_lost_supports(&mut self) -> BTreeSet<Cell> {
        std::mem::take(&mut self.lost_supports)
    }
    pub fn take_effects(&mut self) -> Vec<Effect> {
        self.pending_drops.clear();
        std::mem::take(&mut self.effects)
    }
    /// Items awaiting a dispenser pulse or a spill into the world. The
    /// survival layer owns item metadata and save compatibility checks.
    pub fn stored_stacks(&self) -> impl Iterator<Item = (u16, u64, u8)> + '_ {
        self.nodes
            .values()
            .flat_map(|n| n.magazine.iter().copied())
            .chain(
                self.spills
                    .iter()
                    .map(|&(_, id, meta, count)| (id, meta, count)),
            )
    }

    /// Apply the survival layer's save migration without pulsing a device
    /// or consuming a pending spill. Preserve slot order and counts.
    pub fn migrate_item_metadata(&mut self, migrate: impl Fn(u16, u64, u8) -> u64) {
        let Ok(()) = self.try_migrate_item_metadata(|id, meta, count| {
            Ok::<_, std::convert::Infallible>(migrate(id, meta, count))
        });
    }

    /// Check and migrate deserialized cargo in one pass. On error the
    /// caller discards the incomplete load, including any migrated slots.
    pub fn try_migrate_item_metadata<E>(
        &mut self,
        migrate: impl Fn(u16, u64, u8) -> Result<u64, E>,
    ) -> Result<(), E> {
        for node in self.nodes.values_mut() {
            for (id, meta, count) in &mut node.magazine {
                *meta = migrate(*id, *meta, *count)?;
            }
        }
        for (_, id, meta, count) in &mut self.spills {
            *meta = migrate(*id, *meta, *count)?;
        }
        Ok(())
    }

    /// Does not advance the circuit or consume unrelated pending effects.
    pub fn take_spills(&mut self) -> Vec<(Cell, u16, u64, u8)> {
        std::mem::take(&mut self.spills)
    }

    /// Direct terrain writes can erase storage and tuned blocks without
    /// registering a new mechanism or stepping the circuit.
    pub fn reconcile_storage(&mut self, p: Cell, block: Block) {
        if block != Block::Jukebox && self.playing_jukeboxes.remove(&p) {
            self.wake_neighbors(p, true);
        }
        if block.launch_id() != 239 && self.chest_viewers.remove(&p).is_some() {
            self.trapped_chest_changed(p);
        }
        if !block.is_shulker_box() {
            self.shulker_viewers.remove(&p);
        }
        if self
            .nodes
            .get(&p)
            .is_some_and(|n| matches!(n.id, 23 | 25 | 210 | 4377 | 4378) && n.id != tag(block))
        {
            self.remove_node(p);
            self.wake(p);
        }
    }

    /// Repair old saves in which direct terrain writes skipped device edits.
    pub fn check_storage(&mut self, world: &World) {
        // Older saves can have an active base whose head was mined in
        // Creative. Queue a checked stroke on the next simulation step.
        for (&p, n) in &self.nodes {
            if matches!(n.id, 29 | 33)
                && n.signal != 0
                && world.edited_block(offset(p, n.facing, 1)) != Some(Block::piston_head(n.facing))
            {
                self.receivers.insert(p);
            }
        }
        let mut stale: Vec<_> = self
            .nodes
            .iter()
            .filter_map(|(&p, node)| {
                (matches!(node.id, 23 | 25 | 4377 | 4378)
                    && world.edited_block(p).is_some_and(|b| tag(b) != node.id))
                .then_some(p)
            })
            .collect();
        // The order of dropped stacks affects their persistent entity IDs.
        stale.sort_unstable();
        for p in stale {
            self.remove_node(p);
            self.wake(p);
        }
    }

    fn remove_node(&mut self, p: Cell) -> Option<Node> {
        self.detach_node(p, false)
    }

    fn detach_node(&mut self, p: Cell, sheared: bool) -> Option<Node> {
        if let Some(n) = self.nodes.get(&p)
            && matches!(n.id, 247 | 248)
        {
            self.tripwire_edit(p, false, !sheared && n.id == 248);
        }
        let mut old = self.nodes.remove(&p)?;
        if old.id == 4284 {
            self.comparators.remove(&p);
        }
        if let Some((due, _)) = old.pending {
            self.cancel_deadline(p, due);
        }
        if let Some(due) = old.crafting_until {
            self.cancel_deadline(p, due);
        }
        self.dirty.remove(&p);
        self.lines.remove(&p);
        self.inverters.remove(&(p[1], p));
        self.inverter_outputs.remove(&p);
        self.receivers.remove(&p);
        self.spills.extend(
            old.magazine
                .drain(..)
                .map(|(id, meta, count)| (p, id, meta, count)),
        );
        if old.signal > 0
            && let Some(support) = old.powered_support(p)
        {
            self.wake(support);
        }
        if old.id == 55 && old.signal > 0 {
            self.wake_wire_loads(p, None);
        }
        Some(old)
    }
    // Generated loads have terrain state but no circuit node. Adopt only the
    // ones reachable from a new source, without generating a neighboring column.
    fn register_generated_loads(&mut self, w: &World, p: Cell) {
        let source = self.nodes.get(&p);
        let support = source.and_then(|n| n.powered_support(p));
        let wire = source.is_some_and(|n| n.id == 55);
        let mut scan = |center| {
            for d in NEIGHBORS {
                let q = offset(center, d, 1);
                if let Some(b) = w.loaded_block(q).or_else(|| w.edited_block(q))
                    && (b.copper_bulb().is_some()
                        || matches!(b.launch_id(), 4275 | 4277 | 4288)
                        || b.is_head())
                {
                    self.nodes.entry(q).or_insert_with(|| Node::new(b));
                }
            }
        };
        scan(p);
        if let Some(base) = support {
            scan(base);
        }
        // Dust can also weakly power a horizontal neighbor.
        if wire {
            for d in NEIGHBORS.into_iter().filter(|d| d[1] == 0) {
                scan(offset(p, d, 1));
            }
        }
    }

    pub fn edit(&mut self, w: &mut World, p: Cell, look: [f32; 3], support: Cell) {
        let b = read(w, p);
        if let Some(old) = self.remove_node(p) {
            if matches!(old.id, 64 | 71 | 228) {
                let top = offset(p, [0, 1, 0], 1);
                let existing = read(w, top);
                if existing.is_upper_door()
                    && existing.launch_id() == old.id
                    && old.door_top == Some(existing.state_id())
                {
                    self.write(w, top, Block::Air);
                    // A piston beside the upper half is two cells from the
                    // lower one. It only retries on a direct neighbor change.
                    self.wake(top);
                }
            }
            if matches!(old.id, 29 | 33) && old.signal != 0 {
                let head = offset(p, old.facing, 1);
                if read(w, head).fits_piston(old.facing) {
                    self.write(w, head, Block::Air);
                    self.wake(head);
                }
            }
        }
        if crate::vehicles::rail(b) {
            self.lay_rail(w, p, b);
        }
        if is_device(tag(b)) && !b.is_upper_door() {
            let mut node = Node::new(b);
            let oriented = b.aimed_device(look).unwrap_or(b);
            node.facing = oriented
                .repeater_output_face()
                .unwrap_or_else(|| NEIGHBORS[aim_index(look)]);
            if b != oriented {
                self.write(w, p, oriented);
            }
            if NEIGHBORS.contains(&support) {
                node.attachment = support
            }
            if node.id == 247 || b.mounted_control() || (node.id == 76 && b.support().is_some()) {
                node.attachment = b.support().unwrap();
            }
            if matches!(node.id, 4284 | 4286) {
                node = Node::new(read(w, p));
                if node.id == 4284 {
                    self.comparators.insert(p);
                } else {
                    node.watched = Some(self.watched_state(w, offset(p, node.facing, -1)));
                }
            }
            self.nodes.insert(p, node);
            if matches!(tag(b), 247 | 248) {
                self.tripwire_edit(p, true, false);
            }
            let top = offset(p, [0, 1, 0], 1);
            if matches!(b.launch_id(), 64 | 71 | 228)
                && !b.is_upper_door()
                && read(w, top) == Block::Air
            {
                self.write(w, top, b.door_state(true, b.is_open_door()));
            }
        }
        if matches!(tag(b), 239 | 4276)
            || self
                .nodes
                .get(&p)
                .is_some_and(|n| n.powered_support(p).is_some())
        {
            self.register_generated_loads(w, p);
        }
        if tag(b) == 239 {
            self.register_generated_loads(w, offset(p, [0, -1, 0], 1));
        }
        self.register_sensors(w, p);
        self.sensor_change(p, read(w, p));
        self.wake(p);
    }
    fn wake(&mut self, p: Cell) {
        if let Some(node) = self.nodes.get(&p) {
            self.enqueue(p, node.id);
        }
        self.wake_neighbors(p, false);
    }

    fn wake_neighbors(&mut self, p: Cell, signal_only: bool) {
        let support = self
            .nodes
            .get(&p)
            .and_then(|source| source.powered_support(p));
        self.wake_around(p, signal_only, support);
    }

    fn wake_around(&mut self, p: Cell, signal_only: bool, support: Option<Cell>) {
        // Manual inputs cannot react to another control's output. Revisit
        // them for terrain edits, which can invalidate their saved node.
        let notify = |n: &Node| {
            !signal_only || !matches!(n.id, 28 | 69 | 70 | 72 | 77 | 221 | 247 | 248 | 4290)
        };
        for (i, d) in NEIGHBORS.into_iter().enumerate() {
            let q = offset(p, d, 1);
            if let Some(node) = self.nodes.get(&q)
                && notify(node)
            {
                self.enqueue(q, node.id);
            }
            // Both routes around a corner lead to the same queued cell.
            // Visit it once but allow either intermediate support to power a piston.
            for &e in &NEIGHBORS[i..] {
                let r = offset(q, e, 1);
                if r != p
                    && let Some(node) = self.nodes.get(&r)
                    && notify(node)
                {
                    // A piston checks quasi-power only after a neighbouring update.
                    // Attached switches also notify the neighbours of their support.
                    if matches!(node.id, 29 | 33)
                        && support != Some(q)
                        && support != Some(offset(p, e, 1))
                    {
                        continue;
                    }
                    self.enqueue(r, node.id);
                }
            }
        }
    }
    /// A strike powers every neighbor and the cube behind the rod's base.
    /// Keep the first deadline while high, sharing the saved switch queue.
    pub fn charge_rod(&mut self, w: &World, p: Cell, time: u64) -> bool {
        let Some(block) = w.loaded_block(p) else {
            return false;
        };
        let Some(face) = block.rod_facing() else {
            return false;
        };
        let node = self.nodes.entry(p).or_insert_with(|| Node::new(block));
        if node.id != 221 || node.manual {
            return false;
        }
        node.attachment = face.map(|v| -v);
        node.manual = true;
        let due = time.saturating_add(8);
        node.pending = Some((due, 0));
        self.due.entry(due).or_default().insert(p);
        self.register_generated_loads(w, p);
        self.wake(p);
        true
    }

    /// A page change publishes one two-tick pulse, even across a reload.
    pub fn turn_page(&mut self, w: &mut World, p: Cell, time: u64) {
        let block = read(w, p);
        if !matches!(block.lectern_state(), Some((_, true, _))) {
            return;
        }
        let node = self.nodes.entry(p).or_insert_with(|| Node::new(block));
        if node.id != 4290 || node.manual {
            return;
        }
        let due = time.saturating_add(2);
        node.pending = Some((due, 0));
        node.manual = true;
        node.signal = 15;
        self.due.entry(due).or_default().insert(p);
        self.transition(w, p, 4290, true, time);
        self.register_generated_loads(w, p);
        self.wake(p);
    }

    pub fn interact(&mut self, w: &mut World, p: Cell, time: u64) -> bool {
        self.interact_from(w, p, time, None)
    }

    pub fn interact_from(
        &mut self,
        w: &mut World,
        p: Cell,
        time: u64,
        feet: Option<[f32; 3]>,
    ) -> bool {
        let hit = read(w, p);
        if let Some((other, expected)) = hit.door_partner(p)
            && read(w, other) != expected
        {
            return false;
        }
        let (p, block) = if hit.is_upper_door() {
            // Before neighbor cleanup, a partial door can stand above an
            // unrelated device. Only its own lower half may receive Use.
            let lower = offset(p, [0, -1, 0], 1);
            let base = read(w, lower);
            if base != hit.door_state(false, hit.is_open_door()) {
                return false;
            }
            (lower, base)
        } else {
            (p, hit)
        };
        let id = tag(block);
        if id == 55 {
            if self.wire_connected(w, p) {
                return false;
            }
            // Preserve the wire's exact signal and pending neighbors. A
            // replacement edit would tear down the node before resampling.
            self.nodes.entry(p).or_insert_with(|| Node::new(block));
            self.write(
                w,
                p,
                Block::wire_state(!block.is_wire_dot(), block.wire_lit()),
            );
            self.wake(p);
            return true;
        }
        if id == 25
            && let Some(pitch) = self.tune_note(w, p)
        {
            self.effects.push(Effect::Note { at: p, pitch });
            return true;
        }
        if matches!(id, 4284 | 4285) {
            self.toggle_sensor(w, p, block, time);
            return true;
        }
        if !matches!(id, 64 | 69 | 77 | 93 | 96 | 107 | 228 | 229) {
            return false;
        }
        if id == 107
            && !block.is_open_gate()
            && let Some(feet) = feet
        {
            let axis = if block.rotation().is_multiple_of(2) {
                2
            } else {
                0
            };
            let dist = p[axis] as f32 + 0.5 - feet[axis];
            if dist != 0. {
                let mut view = [0.; 3];
                view[axis] = dist;
                let turned = block.facing(view);
                if turned != block {
                    self.write(w, p, turned);
                }
            }
        }
        let n = self.nodes.entry(p).or_insert_with(|| Node::new(block));
        match id {
            // A hand action changes the door itself. It lasts until the
            // next power edge, even if the current input is held high.
            64 | 96 | 107 | 228 | 229 => {
                let open = block.is_open_door() || block.is_open_trapdoor() || block.is_open_gate();
                self.door(w, p, !open, false, time);
            }
            77 if n.manual => return true,
            77 => {
                n.manual = true;
                let due = time.saturating_add(block.button_ticks());
                n.pending = Some((due, 0));
                self.due.entry(due).or_default().insert(p);
            }
            93 => n.setting = (n.setting + 1) % 4,
            _ => n.manual = !n.manual,
        }
        if matches!(id, 69 | 77 | 93) {
            self.register_generated_loads(w, p);
        }
        self.wake(p);
        true
    }
    /// Load a real item from the hand into one of the dispenser's nine slots.
    pub fn load_dispenser(
        &mut self,
        w: &mut World,
        p: Cell,
        id: u16,
        meta: u64,
        limit: u8,
    ) -> bool {
        let block = read(w, p);
        if block.launch_id() != 23 || limit == 0 {
            return false;
        }
        let n = self.nodes.entry(p).or_insert_with(|| Node::new(block));
        if let Some(slot) = n
            .magazine
            .iter_mut()
            .find(|s| s.0 == id && s.1 == meta && s.2 < limit)
        {
            slot.2 += 1;
            return true;
        }
        if n.magazine.len() >= DISPENSER_SLOTS {
            return false;
        }
        n.magazine.push((id, meta, 1));
        true
    }
    /// Only the live magazine at this cell, excluding detached spills.
    pub fn dispenser_stacks(&self, p: Cell) -> impl Iterator<Item = (u16, u64, u8)> + '_ {
        self.nodes
            .get(&p)
            .filter(|node| node.id == 23)
            .into_iter()
            .flat_map(|node| node.magazine.iter().copied())
    }

    /// Claim this tick's pulse without disturbing the front slot. The host
    /// spends the egg via take_dispenser_if only after a successful hatch.
    /// A replacement at the same cell needs its own four-tick pulse.
    pub fn claim_egg_pulse(&mut self, p: Cell, direction: Cell, meta: u64) -> bool {
        let Some(n) = self.nodes.get_mut(&p) else {
            return false;
        };
        n.id == 23
            && n.facing == direction
            && n.magazine
                .first()
                .is_some_and(|&(id, data, count)| id == SPAWN_EGG && data == meta && count > 0)
            && std::mem::take(&mut n.egg_ready)
    }

    /// Unload from the first compatible slot. The caller checks the
    /// destination before the item leaves its owner.
    pub fn take_dispenser_if(
        &mut self,
        p: Cell,
        accept: impl FnMut(u16, u64) -> bool,
    ) -> Option<(u16, u64)> {
        let node = self.nodes.get_mut(&p).filter(|n| n.id == 23)?;
        take_cargo(&mut node.magazine, accept)
    }

    /// Unregistered neighbors still affect shape. A toggle or neighbor
    /// change on a chunk boundary must not generate an unexplored column.
    fn wire_arm(&self, w: &World, wire: Cell, d: Cell) -> bool {
        let sample = |p| {
            w.loaded_block(p)
                .or_else(|| w.edited_block(p))
                .unwrap_or(Block::Air)
        };
        let side = offset(wire, d, 1);
        let block = sample(side);
        if block.wire_contact(d)
            || matches!(block, Block::Repeater | Block::PoweredRepeater)
                && self
                    .nodes
                    .get(&side)
                    .is_some_and(|n| n.id == 93 && (n.facing == d || n.facing == d.map(|v| -v)))
        {
            return true;
        }
        for dy in [-1, 1] {
            let other = offset(side, [0, dy, 0], 1);
            let (low, high) = if dy > 0 { (wire, other) } else { (other, wire) };
            if sample(other).launch_id() == 55 && crate::shape::wire_step(low, high, false, sample)
            {
                return true;
            }
        }
        false
    }

    fn wire_connected(&self, w: &World, wire: Cell) -> bool {
        NEIGHBORS
            .into_iter()
            .any(|d| d[1] == 0 && self.wire_arm(w, wire, d))
    }

    /// An explicit arm reaches its target even at a bend, including the
    /// riser beneath a climbing wire. Only an unconnected end needs a
    /// clear perpendicular axis to extend toward a passive neighbor.
    fn wire_end(&self, w: &World, wire: Cell, target: Cell) -> bool {
        let toward @ [x, _, z] = std::array::from_fn(|i| target[i] - wire[i]);
        if self.wire_arm(w, wire, toward) {
            return true;
        }
        if self.wire_arm(w, wire, [z, 0, x]) || self.wire_arm(w, wire, [-z, 0, -x]) {
            return false;
        }
        !w.loaded_block(wire)
            .or_else(|| w.edited_block(wire))
            .is_some_and(Block::is_wire_dot)
            || self.wire_arm(w, wire, [-x, 0, -z])
    }

    // Adding a branch can change a wire's direction without changing
    // its level. Refresh nearby loads only, never the dust network.
    fn wake_wire_loads(&mut self, p: Cell, mut world: Option<&mut World>) {
        for d in NEIGHBORS.into_iter().filter(|d| d[1] == 0) {
            let q = offset(p, d, 1);
            if let Some(n) = self.nodes.get(&q) {
                // A step can turn a live arm from three cells away. Don't
                // wake an idle piston on quasi-power or at its front.
                let id = n.id;
                let toward_wire = d.map(|v| -v);
                // Rail junctions record the last throw instead of a signal.
                let powered = if id == 66 { n.manual } else { n.signal > 0 };
                if n.checks_dust_direction(toward_wire)
                    && !(matches!(id, 29 | 33) && n.facing == toward_wire)
                    && (powered
                        || world
                            .as_deref()
                            .is_some_and(|w| self.signal(p) > 0 && self.wire_end(w, p, q)))
                {
                    self.enqueue(q, id);
                }
                // Lamps, droppers and crafters can also conduct the wire's
                // input to a neighbor, independently of their own output.
                if !matches!(id, 4277 | 4377 | 4378) {
                    continue;
                }
            }
            for e in NEIGHBORS {
                let r = offset(q, e, 1);
                let Some(n) = self.nodes.get(&r) else {
                    continue;
                };
                if matches!(n.id, 55 | 28 | 69 | 70 | 72 | 77 | 221 | 247 | 248 | 4290) {
                    continue;
                }
                // Avoid waking an idle piston across empty space. A removed
                // wire can release an extended piston but cannot start one.
                if matches!(n.id, 29 | 33)
                    && n.signal == 0
                    && !world
                        .as_deref_mut()
                        .is_some_and(|w| self.power(w, q, r) > 0)
                {
                    continue;
                }
                self.enqueue(r, n.id);
            }
        }
    }

    fn power(&self, w: &mut World, q: Cell, p: Cell) -> u8 {
        self.power_from(w, q, p, self.nodes.get(&q))
    }

    fn power_from(&self, w: &mut World, q: Cell, p: Cell, source: Option<&Node>) -> u8 {
        if let Some(level) = self.trapped_power(w, q) {
            return level;
        }
        let mut best = 0;
        if let Some(node) = source {
            match node.id {
                4329 if read(w, q)
                    .sculk_input()
                    .is_some_and(|d| offset(q, d, 1) == p) =>
                {
                    return 0;
                }
                55 if node.signal > 0
                    && p[1] >= q[1]
                    && w.loaded_block(q)
                        .or_else(|| w.edited_block(q))
                        .is_some_and(Block::is_wire_dot) =>
                {
                    return 0;
                }
                55 | 69 | 70 | 72 | 77 | 28 | 221 | 247 | 4276 | 4290 | 4329 | 4332 => {
                    return node.signal;
                }
                76 if p != offset(q, node.attachment, 1) => return node.signal,
                93 | 4284 | 4286 if p == offset(q, node.facing, 1) => return node.signal,
                4285 => return node.signal,
                4287 => best = node.signal,
                23 | 25 | 4277 | 4331 | 4377 | 4378 => (),
                _ => return 0,
            }
        }
        // A repeater aimed into a dispenser or note block powers its
        // neighbors even before registration. Read only the driver here.
        // The receiver's own activation must never feed another cell.
        // Existing cells and saved edits already identify the support. For
        // unknown terrain, only a live driver other than the receiver can
        // energize it. A remote switch alone must not load the next column.
        let support = match w.loaded_block(q).or_else(|| w.edited_block(q)) {
            Some(block) => block,
            None => {
                if !NEIGHBORS.into_iter().any(|d| {
                    let r = offset(q, d, 1);
                    r != p && self.signal(r) > 0
                }) {
                    return 0;
                }
                read(w, q)
            }
        };
        let repeater_only = matches!(tag(support), 23 | 25);
        if support == Block::RedstoneBlock
            || (support == Block::Jukebox && self.playing_jukeboxes.contains(&q))
            || (support == Block::TestBlock && self.test_source == Some(q))
        {
            return 15;
        }
        // A lamp conducts like stone. Its light and delayed turn-off
        // never count as an electrical source.
        if (is_device(tag(support))
            && !repeater_only
            && !matches!(tag(support), 4277 | 4287 | 4377 | 4378))
            || !crate::shape::conducts_redstone(support)
            || (support.is_shulker_box() && self.shulker_viewers.contains_key(&q))
        {
            return 0;
        }
        if !self.chest_viewers.is_empty() {
            let above = offset(q, [0, 1, 0], 1);
            if above != p
                && let Some(level) = self.trapped_power(w, above)
            {
                best = best.max(level);
            }
        }
        for d in NEIGHBORS {
            let r = offset(q, d, 1);
            if r == p {
                continue;
            }
            if let Some(n) = self.nodes.get(&r)
                && n.signal > best
                && (!repeater_only || matches!(n.id, 93 | 4284 | 4286))
                && !(n.id == 55 && self.nodes.get(&p).is_some_and(|target| target.id == 55))
                && (n.powered_support(r) == Some(q)
                    || (n.id == 55
                        && d[1] == 0
                        && (tag(support) == 4287 || self.wire_end(w, r, q))))
            {
                best = n.signal;
            }
        }
        best
    }
    // Dust can sit on a load or point into it. Its support still relays
    // weak power independently of the shape of the horizontal arms.
    fn input_power(&self, w: &mut World, p: Cell, d: Cell, receiver: Option<&Node>) -> u8 {
        let q = offset(p, d, 1);
        let source = self.nodes.get(&q);
        let level = self.power_from(w, q, p, source);
        if level == 0 || d[1] > 0 || source.is_none_or(|n| n.id != 55) {
            return level;
        }
        let directional = receiver.is_some_and(|n| n.checks_dust_direction(d));
        // A rail junction, dripleaf, command or test marker can sample
        // power without a registered receiver node.
        if (directional
            || w.loaded_block(p)
                .or_else(|| w.edited_block(p))
                .is_some_and(|b| matches!(b.launch_id(), 66 | 201 | 4394..=4396 | 4399)))
            && (d[1] < 0 || !self.wire_end(w, q, p))
        {
            return 0;
        }
        level
    }

    /// Strongest incoming signal, including directional and indirect power.
    pub fn adjacent(&self, w: &mut World, p: Cell) -> u8 {
        let receiver = self.nodes.get(&p);
        NEIGHBORS
            .into_iter()
            .map(|d| self.input_power(w, p, d, receiver))
            .max()
            .unwrap_or(0)
    }
    fn dust(&self, w: &mut World, p: Cell) -> u8 {
        let mut strength = 0;
        for d in NEIGHBORS {
            let q = offset(p, d, 1);
            let source = self.nodes.get(&q);
            let wire = source.is_some_and(|n| n.id == 55);
            let raw = self.power_from(w, q, p, source);
            strength = strength.max(if wire { raw.saturating_sub(1) } else { raw });
            if d[1] == 0 {
                for dy in [-1, 1] {
                    let edge = offset(q, [0, dy, 0], 1);
                    if let Some(n) = self.nodes.get(&edge)
                        && n.id == 55
                    {
                        let (low, high) = if dy > 0 { (p, edge) } else { (edge, p) };
                        // The climbing strand remains in place. Only downhill
                        // power needs the riser at q to conduct.
                        if (dy < 0 || !self.shulker_viewers.contains_key(&q))
                            && crate::shape::wire_step(low, high, dy > 0, |p| read(w, p))
                        {
                            strength = strength.max(n.signal.saturating_sub(1));
                        }
                    }
                }
            }
        }
        strength
    }
    fn write(&mut self, w: &mut World, p: Cell, b: Block) {
        let old = read(w, p);
        // An open hatch exposes a vertical face that can carry a wall torch.
        let lost_support = (!b.is_solid() && old.is_solid()) || old.is_open_trapdoor();
        if w.set(p[0], p[1], p[2], b) {
            self.changed.insert(p);
            self.sensor_change(p, b);
            if lost_support {
                self.lost_supports.insert(p);
            }
            // Machine writes bypass the environment editor. A moved stair
            // can change a neighbor's mount or water outlet without replacing it.
            if b.stair().is_some() || old.stair().is_some() {
                for d in NEIGHBORS {
                    let q = offset(p, d, 1);
                    if d[1] == 0 && read(w, q).stair().is_some() {
                        self.lost_supports.insert(q);
                    }
                }
            }
        }
    }
    pub fn tick(&mut self, w: &mut World, time: u64) {
        self.tick_with_actors(w, time, &[], |_, _| true);
    }

    /// Position-only callers reserve a standing player's full height.
    pub fn tick_with_actors(
        &mut self,
        w: &mut World,
        time: u64,
        players: &[[f32; 3]],
        try_entities: impl FnMut(&mut World, Stroke) -> bool,
    ) {
        let bodies = players
            .iter()
            .map(|&feet| crate::player::PlayerBody::at(feet, false));
        self.tick_with_bodies(w, time, bodies, try_entities);
    }

    /// The simulation checks its live occupants before committing a stroke.
    /// Returning false must leave the occupants where they started.
    pub fn tick_with_bodies(
        &mut self,
        w: &mut World,
        time: u64,
        players: impl Iterator<Item = crate::player::PlayerBody> + Clone,
        mut try_entities: impl FnMut(&mut World, Stroke) -> bool,
    ) {
        w.pushes.clear();
        w.launches.clear();
        while self
            .sounds
            .front()
            .is_some_and(|event| time.wrapping_sub(event.tick) >= DeviceEvent::WINDOW)
        {
            self.sounds.pop_front();
        }
        // Keep overdue fuses in the saved queue, oldest first. Chained fuses
        // start when their parent actually explodes, even after a backlog.
        for _ in 0..TNT_PER_TICK {
            let Some(mut next) = self.fuses.first_entry() else {
                break;
            };
            if *next.key() > time {
                break;
            }
            let p = next.get_mut().pop_front();
            if next.get().is_empty() {
                next.remove();
            }
            if let Some(fuse) = p {
                let (at, player) = fuse.parts();
                let blast = self.detonate_from(w, at, 4, time, player);
                self.effects.push(Effect::Blast(blast));
            }
        }
        self.tick_signals(w, time, &mut |w, stroke| {
            stroke.try_push(w, players.clone(), &mut try_entities)
        });
    }
}
