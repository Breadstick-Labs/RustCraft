//! Each hopper owns its five slots and countdown. The cell stores its
//! direction and enabled state so breaks, saves and viewers all agree.
use super::*;
use std::collections::BTreeMap;

mod automation;
mod contact;
mod freight;
mod ports;
use contact::{Contact, Visit};
use ports::Port;

type Slots = [Option<Stack>; 5];

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
struct Hopper {
    slots: Slots,
    cooldown: u8,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub(super) struct Network {
    #[serde(
        serialize_with = "crate::environment::entries::serialize",
        deserialize_with = "restore"
    )]
    cells: BTreeMap<Cell, Hopper>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    visits: BTreeMap<u64, Visit>,
}

fn restore<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<Cell, Hopper>, D::Error> {
    let mut cells = BTreeMap::new();
    for (p, h) in Vec::<(Cell, Hopper)>::deserialize(d)? {
        if !crate::life::saved_cell(p[1])
            || h.cooldown > 8
            || !h.slots.iter().flatten().all(|s| s.valid())
            || cells.insert(p, h).is_some()
        {
            return Err(serde::de::Error::custom("invalid or duplicate hopper"));
        }
    }
    Ok(cells)
}

impl Network {
    pub(super) fn stacks(&self) -> impl Iterator<Item = Stack> + '_ {
        self.cells
            .values()
            .flat_map(|h| h.slots.iter().flatten().copied())
    }

    pub(super) fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    pub(super) fn register(&mut self, p: Cell) {
        self.cells.entry(p).or_default();
    }

    pub(super) fn slot(&mut self, p: Cell, i: u8) -> Option<&mut Option<Stack>> {
        self.cells.get_mut(&p)?.slots.get_mut(usize::from(i))
    }

    pub(super) fn retire(&mut self, p: Cell) -> Option<Slots> {
        let old = self.cells.remove(&p)?;
        if self.cells.is_empty() {
            self.visits.clear();
        }
        Some(old.slots)
    }
}

fn offset(p: Cell, d: Cell) -> Cell {
    std::array::from_fn(|i| p[i].saturating_add(d[i]))
}

fn limit(s: Stack) -> u8 {
    crate::item(s.id).map_or(0, |def| def.limit)
}

fn open(slot: Option<Stack>, s: Stack, capacity: u8) -> bool {
    capacity > 0 && slot.is_none_or(|v| v.matches(s) && v.count < capacity)
}

// A hopper visits slots left to right. It does not skip an empty slot
// to merge with a later stack as a player's quick move does.
pub(super) fn insert(slot: &mut Option<Stack>, s: Stack, capacity: u8) -> bool {
    if !open(*slot, s, capacity) {
        return false;
    }
    slot.get_or_insert(Stack { count: 0, ..s }).count += 1;
    true
}

fn room(slots: &Slots, s: Stack) -> bool {
    s.valid() && slots.iter().any(|slot| open(*slot, s, limit(s)))
}

fn transfer(from: &mut Option<Stack>, slots: &mut Slots) -> bool {
    let Some(s) = from.filter(|s| s.valid()) else {
        return false;
    };
    if slots.iter_mut().any(|slot| insert(slot, s, limit(s))) {
        consume(from);
        return true;
    }
    false
}

impl Life {
    pub fn hopper(&self, p: Cell) -> Option<&[Option<Stack>; 5]> {
        self.hoppers.cells.get(&p).map(|h| &h.slots)
    }

    pub fn hopper_signal(&self, p: Cell) -> Option<u8> {
        let occupied = self
            .hopper(p)?
            .iter()
            .flatten()
            .map(|&s| u16::from(s.count) * 64 / u16::from(limit(s).max(1)))
            .sum::<u16>();
        Some(if occupied == 0 {
            0
        } else {
            1 + (14 * occupied / 320) as u8
        })
    }

    fn record_lock(&self, w: &World, p: Cell) -> bool {
        !self.furnishings.records.is_empty()
            && [
                [1, 0, 0],
                [-1, 0, 0],
                [0, 1, 0],
                [0, -1, 0],
                [0, 0, 1],
                [0, 0, -1],
            ]
            .into_iter()
            .any(|d| {
                let q = offset(p, d);
                self.furnishings.records.get(&q).is_some_and(|r| {
                    r.playing(self.time) && w.loaded_block(q) == Some(Block::Jukebox)
                })
            })
    }

    pub(super) fn tick_hoppers(&mut self, w: &mut World, players: &[Point]) {
        let gathering = self.gathering_carts(players);
        if self.hoppers.is_empty() && gathering.is_empty() {
            return;
        }
        // Charge elapsed ticks before moving any items. This keeps the
        // receiver's seven-tick delay independent of coordinate order.
        let mut stale = Vec::new();
        let mut loaded = Vec::new();
        for (&p, owner) in &mut self.hoppers.cells {
            match w.loaded_block(p) {
                Some(b) if b.outlet().is_some() => {
                    owner.cooldown = owner.cooldown.saturating_sub(1);
                    loaded.push((p, b));
                }
                Some(b) => stale.push((p, b)),
                None => {
                    if let Some(b) = w.edited_block(p)
                        && b.outlet().is_none()
                    {
                        stale.push((p, b));
                    }
                }
            }
        }
        for (p, b) in stale {
            self.reconcile_station(p, b);
        }
        if loaded.is_empty() && gathering.is_empty() {
            return;
        }
        let checks = Contact::index(self, &gathering);
        for (p, b) in loaded {
            let enabled = self.machines.signal(p) == 0 && !self.record_lock(w, p);
            let face = b.outlet().unwrap();
            if enabled != b.hopper_enabled() {
                self.environment
                    .set(w, self.time, p, Block::hopper(face, enabled));
            }
            let owner = self.hoppers.cells.get_mut(&p).unwrap();
            if !enabled || owner.cooldown != 0 {
                continue;
            }
            // Temporarily borrow these slots by value. No port operation
            // runs player code or crosses back into its origin.
            let mut slots = std::mem::take(&mut owner.slots);
            let to = offset(p, face);
            let mut moved = false;
            if to != p && slots.iter().any(Option::is_some) {
                let target = self.hopper_port(w, to, &checks);
                moved = slots.iter_mut().any(|slot| {
                    if let Some(s) = *slot
                        && s.valid()
                        && self.send_one(w, target, s, face[1] < 0)
                    {
                        consume(slot);
                        true
                    } else {
                        false
                    }
                });
            }
            if slots.iter().any(|s| s.is_none_or(|s| s.count < limit(s))) {
                let above = offset(p, [0, 1, 0]);
                let source = self.hopper_port(w, above, &checks);
                if self.pull_one(w, source, &mut slots)
                    || self.gather(w, p, source == Port::Free, &checks, &mut slots)
                {
                    moved = true;
                }
            }
            let owner = self.hoppers.cells.get_mut(&p).unwrap();
            owner.slots = slots;
            if moved {
                owner.cooldown = 8;
            }
        }
        for (id, position) in gathering {
            self.collect_freight(w, id, position, &checks);
        }
        checks.finish(self);
    }
}

#[cfg(test)]
mod tests;
