//! Event-driven redstone and mechanism state. Ordinary terrain carries no circuit allocation.
use crate::{Block, HEIGHT, World};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
mod blast;
pub use blast::Blast;
mod devices;
pub type Cell = [i32; 3];
// Share the 50 ms tick with players, circuits and entity effects. Use a
// deterministic work limit so replay and checkpoint recovery agree.
const TNT_PER_TICK: usize = 64;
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
    match b {
        Block::PoweredRepeater => 93,
        Block::UnlitRedstoneTorch => 76,
        _ => b.launch_id(),
    }
}
fn is_device(id: u16) -> bool {
    matches!(id,23|25|27..=29|33|46|55|64|69..=72|76|77|93|96|107|123)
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
        Some(Self::ALL[self.device_base()? as usize + aim_index(look)])
    }

    /// Replicate the same direction that drives the circuit to observers.
    pub fn device_front(self) -> Option<Cell> {
        let index = (self as usize).checked_sub(self.device_base()? as usize)?;
        NEIGHBORS.get(index).copied()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Node {
    id: u16,
    facing: Cell,
    attachment: Cell,
    signal: u8,
    setting: u8,
    manual: bool,
    /// Scheduled change of output. The timestamp is in simulation ticks.
    pending: Option<(u64, u8)>,
    magazine: Vec<(u16, u64, u8)>,
    #[serde(default)]
    torch_switches: Vec<u64>,
}
impl Node {
    /// Support that receives power. Dust gives its support weak power,
    /// so it can operate a device but cannot feed another wire through it.
    fn powered_support(&self, p: Cell) -> Option<Cell> {
        let d = match self.id {
            69 | 77 => self.attachment,
            55 | 70 | 72 | 28 => [0, -1, 0],
            76 => [0, 1, 0],
            93 => self.facing,
            _ => return None,
        };
        Some(offset(p, d, 1))
    }

    fn new(b: Block) -> Self {
        Self {
            id: tag(b),
            facing: b.device_front().unwrap_or([0, 0, 1]),
            attachment: [0, -1, 0],
            signal: if b.launch_id() == 123 {
                b.emission()
            } else {
                0
            },
            setting: 0,
            manual: false,
            pending: None,
            magazine: Vec::new(),
            torch_switches: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Instrument {
    Harp,
    Bass,
    Drum,
    Snare,
    Hat,
}
impl Instrument {
    pub fn above(block: Block) -> Self {
        match block.launch_id() {
            5 | 17 | 25 | 47 | 53 | 54 | 58 | 63..=65 | 68 | 72 | 84..=86 | 96 | 107 => Self::Bass,
            12 | 13 | 88 => Self::Snare,
            20 | 89 | 102 => Self::Hat,
            1
            | 4
            | 7
            | 14..=16
            | 21..=24
            | 43..=45
            | 48
            | 49
            | 56
            | 61
            | 62
            | 67
            | 73
            | 74
            | 87
            | 98
            | 108
            | 109
            | 112
            | 121 => Self::Drum,
            _ => Self::Harp,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub tick: u64,
    pub at: Cell,
    pub pitch: u8,
    pub instrument: Instrument,
}
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    Unmounted {
        at: Cell,
        block: Block,
    },
    PistonDisplaced {
        at: Cell,
        block: Block,
        direction: Cell,
    },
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
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Machines {
    #[serde(with = "node_table")]
    nodes: BTreeMap<Cell, Node>,
    dirty: BTreeSet<Cell>,
    due: BTreeMap<u64, BTreeSet<Cell>>,
    fuses: BTreeMap<u64, VecDeque<Cell>>,
    // A removed device no longer owns its cargo. Keep whole stacks here
    // until the simulation has turned them into persistent item entities.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    spills: Vec<(Cell, u16, u64, u8)>,
    #[serde(skip)]
    changed: BTreeSet<Cell>,
    #[serde(skip)]
    effects: Vec<Effect>,
}

// A sequence also works in JSON save files, where coordinate arrays cannot be map keys.
mod node_table {
    use super::*;
    use serde::{Deserializer, Serializer};
    pub fn serialize<S: Serializer>(map: &BTreeMap<Cell, Node>, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(map.iter())
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<Cell, Node>, D::Error> {
        Ok(Vec::<(Cell, Node)>::deserialize(d)?.into_iter().collect())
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
        if !matches!(id, 69 | 76 | 77) {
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
    pub fn signal(&self, p: Cell) -> u8 {
        self.nodes.get(&p).map_or(0, |n| n.signal)
    }
    /// Render directly from the saved queue, including short chained fuses.
    pub fn primed(&self, time: u64) -> impl Iterator<Item = (Cell, u8)> + '_ {
        self.fuses.iter().flat_map(move |(&due, cells)| {
            let remaining = due.saturating_sub(time).min(80) as u8;
            cells.iter().map(move |&cell| (cell, remaining))
        })
    }
    pub fn take_changes(&mut self) -> impl Iterator<Item = Cell> {
        std::mem::take(&mut self.changed).into_iter()
    }
    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }
    /// Does not advance the circuit or consume unrelated pending effects.
    pub fn take_spills(&mut self) -> Vec<(Cell, u16, u64, u8)> {
        std::mem::take(&mut self.spills)
    }

    /// Direct terrain writes can erase storage and tuned blocks without
    /// registering a new mechanism or stepping the circuit.
    pub fn reconcile_storage(&mut self, p: Cell, block: Block) {
        if self
            .nodes
            .get(&p)
            .is_some_and(|n| matches!(n.id, 23 | 25) && n.id != tag(block))
        {
            self.remove_node(p);
            self.wake(p);
        }
    }

    /// Repair old saves in which direct terrain writes skipped device edits.
    pub fn check_storage(&mut self, world: &World) {
        let stale: Vec<_> = self
            .nodes
            .iter()
            .filter_map(|(&p, node)| {
                (matches!(node.id, 23 | 25)
                    && world.edited_block(p).is_some_and(|b| tag(b) != node.id))
                .then_some(p)
            })
            .collect();
        for p in stale {
            self.remove_node(p);
            self.wake(p);
        }
    }

    fn remove_node(&mut self, p: Cell) -> Option<Node> {
        let mut old = self.nodes.remove(&p)?;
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
        Some(old)
    }
    pub fn edit(&mut self, w: &mut World, p: Cell, look: [f32; 3], support: Cell) {
        let b = read(w, p);
        if let Some(old) = self.remove_node(p) {
            if matches!(old.id, 64 | 71) {
                let top = offset(p, [0, 1, 0], 1);
                if read(w, top).is_upper_door() {
                    self.write(w, top, Block::Air);
                    // A piston beside the upper half is two cells from the
                    // lower one. It only retries on a direct neighbor change.
                    self.wake(top);
                }
            }
            if matches!(old.id, 29 | 33) && old.signal != 0 {
                let head = offset(p, old.facing, 1);
                if read(w, head) == Block::PistonHead {
                    self.write(w, head, Block::Air);
                    self.wake(head);
                }
            }
        }
        if is_device(tag(b)) {
            let mut node = Node::new(b);
            node.facing = NEIGHBORS[aim_index(look)];
            if let Some(oriented) = b.aimed_device(look)
                && b != oriented
            {
                self.write(w, p, oriented);
            }
            if node.id == 93 && node.facing[1] != 0 {
                node.facing = NEIGHBORS[aim_index([look[0], 0., look[2]])];
            }
            if NEIGHBORS.contains(&support) {
                node.attachment = support
            }
            self.nodes.insert(p, node);
            let top = offset(p, [0, 1, 0], 1);
            if matches!(b.launch_id(), 64 | 71) && !b.is_upper_door() && read(w, top) == Block::Air
            {
                self.write(w, top, b.door_state(true, b.is_open_door()));
            }
        }
        self.wake(p);
    }
    fn wake(&mut self, p: Cell) {
        if self.nodes.contains_key(&p) {
            self.dirty.insert(p);
        }
        let support = self
            .nodes
            .get(&p)
            .and_then(|source| source.powered_support(p));
        for d in NEIGHBORS {
            let q = offset(p, d, 1);
            if self.nodes.contains_key(&q) {
                self.dirty.insert(q);
            }
            for e in NEIGHBORS {
                let r = offset(q, e, 1);
                if let Some(node) = self.nodes.get(&r) {
                    // A piston checks quasi-power only after a neighbouring update.
                    // Attached switches also notify the neighbours of their support.
                    if matches!(node.id, 29 | 33) && r != p && support != Some(q) {
                        continue;
                    }
                    self.dirty.insert(r);
                }
            }
        }
    }
    pub fn interact(&mut self, w: &mut World, p: Cell, time: u64) -> bool {
        let p = if read(w, p).is_upper_door() {
            offset(p, [0, -1, 0], 1)
        } else {
            p
        };
        let block = read(w, p);
        let id = tag(block);
        if !matches!(id, 25 | 64 | 69 | 77 | 93 | 96 | 107) {
            return false;
        }
        let n = self
            .nodes
            .entry(p)
            .or_insert_with(|| Node::new(Block::from_launch_id(id).unwrap()));
        match id {
            25 => {
                n.setting = (n.setting + 1) % 25;
                self.effects.push(Effect::Note {
                    at: p,
                    pitch: n.setting,
                });
            }
            // A hand action changes the door itself. It lasts until the
            // next power edge, even if the current input is held high.
            64 | 96 | 107 => {
                let open = block.is_open_door() || block.is_open_trapdoor() || block.is_open_gate();
                self.door(w, p, id, !open);
            }
            77 if n.manual => return true,
            77 => {
                n.manual = true;
                n.pending = Some((time + 20, 0));
                self.due.entry(time + 20).or_default().insert(p);
            }
            93 => n.setting = (n.setting + 1) % 4,
            _ => n.manual = !n.manual,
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
        if n.magazine.len() == 9 {
            return false;
        }
        n.magazine.push((id, meta, 1));
        true
    }
    pub fn contact(&mut self, w: &mut World, p: Cell, cart: bool, loose: bool, time: u64) {
        let b = read(w, p);
        if !match tag(b) {
            28 => cart,
            70 => !loose && !cart,
            72 => true,
            _ => false,
        } {
            return;
        }
        let n = self.nodes.entry(p).or_insert_with(|| Node::new(b));
        let changed = !n.manual;
        n.manual = true;
        if n.pending.is_none_or(|(due, _)| due <= time) {
            // Sample on whole seconds from the initial contact. Continued
            // contact at the deadline keeps the signal high without a glitch.
            let due = time + 20;
            n.pending = Some((due, 0));
            self.due.entry(due).or_default().insert(p);
        }
        if changed {
            self.wake(p);
        }
    }
    fn source(&self, p: Cell, target: Cell) -> u8 {
        let Some(n) = self.nodes.get(&p) else {
            return 0;
        };
        match n.id {
            55 | 69 | 70 | 72 | 77 | 28 => n.signal,
            76 if target != offset(p, n.attachment, 1) => n.signal,
            93 if target == offset(p, n.facing, 1) => n.signal,
            _ => 0,
        }
    }
    fn power(&self, w: &mut World, q: Cell, p: Cell) -> u8 {
        let mut best = self.source(q, p);
        if best > 0 || self.nodes.contains_key(&q) {
            return best;
        }
        // A dormant device has no source, but its full cube must not
        // relay a neighbor's signal either. Only passive opaque supports
        // can carry power through to a second cell.
        let support = read(w, q);
        if !support.is_solid()
            || is_device(tag(support))
            || crate::lighting::opacity(support) < 15
            || !crate::shape::at(support, [Block::Air; 4], true).full()
        {
            return 0;
        }
        for d in NEIGHBORS {
            let r = offset(q, d, 1);
            if r == p {
                continue;
            }
            if let Some(n) = self.nodes.get(&r)
                && n.powered_support(r) == Some(q)
                && !(n.id == 55 && self.nodes.get(&p).is_some_and(|target| target.id == 55))
            {
                best = best.max(n.signal);
            }
        }
        best
    }
    pub(crate) fn adjacent(&self, w: &mut World, p: Cell) -> u8 {
        NEIGHBORS
            .into_iter()
            .map(|d| self.power(w, offset(p, d, 1), p))
            .max()
            .unwrap_or(0)
    }
    fn dust(&self, w: &mut World, p: Cell) -> u8 {
        let mut strength = 0;
        for d in NEIGHBORS {
            let q = offset(p, d, 1);
            let wire = self.nodes.get(&q).is_some_and(|n| n.id == 55);
            let raw = self.power(w, q, p);
            strength = strength.max(if wire { raw.saturating_sub(1) } else { raw });
            if d[1] == 0 {
                let level = if read(w, q).is_solid() {
                    if read(w, offset(p, [0, 1, 0], 1)).is_solid() {
                        continue;
                    }
                    1
                } else {
                    -1
                };
                let edge = offset(q, [0, 1, 0], level);
                if let Some(n) = self.nodes.get(&edge)
                    && n.id == 55
                {
                    strength = strength.max(n.signal.saturating_sub(1));
                }
            }
        }
        strength
    }
    fn write(&mut self, w: &mut World, p: Cell, b: Block) {
        if w.set(p[0], p[1], p[2], b) {
            self.changed.insert(p);
        }
    }
    pub fn tick(&mut self, w: &mut World, time: u64) {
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
            if let Some(p) = p {
                let blast = self.detonate(w, p, 4, time);
                self.effects.push(Effect::Blast(blast));
            }
        }
        while let Some((&due, _)) = self.due.first_key_value()
            && due <= time
        {
            self.dirty.extend(self.due.remove(&due).unwrap());
        }
        // A large player machine can yield across ticks without losing queued work.
        for _ in 0..8192 {
            let Some(p) = self.dirty.pop_first() else {
                break;
            };
            let Some(n) = self.nodes.get(&p) else {
                continue;
            };
            let (id, prev, manual, facing, attachment, pending, setting) = (
                n.id,
                n.signal,
                n.manual,
                n.facing,
                n.attachment,
                n.pending,
                n.setting,
            );
            if tag(read(w, p)) != id {
                self.remove_node(p);
                self.wake(p);
                continue;
            }
            let desired = match id {
                55 => self.dust(w, p),
                123 => self.adjacent(w, p),
                64 | 71 => {
                    if self.adjacent(w, p) > 0 || self.adjacent(w, offset(p, [0, 1, 0], 1)) > 0 {
                        15
                    } else {
                        0
                    }
                }
                29 | 33 => {
                    let directly_powered = NEIGHBORS
                        .into_iter()
                        .any(|d| d != facing && self.power(w, offset(p, d, 1), p) != 0);
                    // Launch pistons also sample the neighbours of the air space above.
                    let above = offset(p, [0, 1, 0], 1);
                    let quasi = NEIGHBORS
                        .into_iter()
                        .any(|d| d != [0, -1, 0] && self.power(w, offset(above, d, 1), above) != 0);
                    if directly_powered || quasi { 15 } else { 0 }
                }
                27 if self.adjacent(w, p) == 0 => {
                    // Powered rails pass traction power up to eight connected rails.
                    let mut level = 0;
                    for d in NEIGHBORS.into_iter().filter(|d| d[1] == 0) {
                        let q = offset(p, d, 1);
                        for dy in [-1, 0, 1] {
                            let pos = offset(q, [0, 1, 0], dy);
                            if let Some(n) = self.nodes.get(&pos)
                                && n.id == 27
                                && n.signal >= 8
                            {
                                level = level.max(n.signal - 1);
                            }
                        }
                    }
                    level
                }
                69 | 70 | 72 | 77 | 28 => {
                    if manual {
                        15
                    } else {
                        0
                    }
                }
                76 => {
                    let node = self.nodes.get_mut(&p).unwrap();
                    node.torch_switches
                        .retain(|&off| time.saturating_sub(off) <= 100);
                    if node.torch_switches.len() < 8
                        && self.power(w, offset(p, attachment, 1), p) == 0
                    {
                        15
                    } else {
                        0
                    }
                }
                93 => {
                    if self.power(w, offset(p, facing, -1), p) > 0 {
                        15
                    } else {
                        0
                    }
                }
                _ => {
                    if self.adjacent(w, p) > 0 {
                        15
                    } else {
                        0
                    }
                }
            };
            let mut next = desired;
            if id == 23 {
                // Latch a single four-tick pulse. An input falling early does
                // not cancel the action and a held button never repeats it.
                if pending.is_some_and(|(due, _)| due <= time) {
                    self.nodes.get_mut(&p).unwrap().pending = None;
                    self.transition(w, p, id, true, time);
                } else if pending.is_none() && prev == 0 && desired > 0 {
                    self.nodes.get_mut(&p).unwrap().pending = Some((time + 4, desired));
                    self.due.entry(time + 4).or_default().insert(p);
                }
            } else if matches!(id, 76 | 93) {
                if let Some((due, level)) = pending {
                    if due > time {
                        continue;
                    }
                    next = if id == 76 { desired } else { level };
                    self.nodes.get_mut(&p).unwrap().pending = None;
                    self.dirty.insert(p);
                } else if desired != prev {
                    let delay = if id == 93 {
                        2 * u64::from(setting + 1)
                    } else {
                        2
                    };
                    self.nodes.get_mut(&p).unwrap().pending = Some((time + delay, desired));
                    self.due.entry(time + delay).or_default().insert(p);
                    continue;
                }
            } else if matches!(id, 70 | 72 | 77 | 28) && pending.is_some_and(|(due, _)| due <= time)
            {
                let n = self.nodes.get_mut(&p).unwrap();
                n.pending = None;
                n.manual = false;
                next = 0;
            }
            if next != prev {
                // A blocked stroke doesn't extend a head. Leave the piston
                // retracted so a later neighbor edit can retry it, without
                // scheduling a busy loop or retracting someone else's head.
                if matches!(id, 29 | 33) && !self.piston(w, p, next > 0) {
                    continue;
                }
                let node = self.nodes.get_mut(&p).unwrap();
                node.signal = next;
                if id == 76 && next == 0 {
                    node.torch_switches.push(time);
                    if node.torch_switches.len() == 8 {
                        self.due
                            .entry(node.torch_switches[0] + 101)
                            .or_default()
                            .insert(p);
                    }
                }
                self.wake(p);
                if id != 23 {
                    self.transition(w, p, id, next > 0, time);
                }
            }
        }
    }
}
