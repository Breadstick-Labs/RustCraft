//! Placed boxes share chest slots and window tickets. In transit a box
//! owns exactly one private record. Its dye is independent of the ticket.
use super::*;
use crate::{environment::Chest, travel::Dimension};
use std::collections::{BTreeMap, BTreeSet};

const MAX_SERIAL: u64 = (1 << 51) - 1;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Shulkers {
    #[serde(
        serialize_with = "crate::environment::entries::serialize",
        deserialize_with = "super::apiary::distinct"
    )]
    placed: BTreeMap<Cell, (u16, Dimension)>,
    #[serde(
        serialize_with = "crate::environment::entries::serialize",
        deserialize_with = "super::apiary::distinct"
    )]
    pub packed: BTreeMap<u64, Chest>,
    issued: u64,
}

impl Shulkers {
    pub fn unused(&self) -> bool {
        self.issued == 0 && self.placed.is_empty() && self.packed.is_empty()
    }

    pub fn contains(&self, p: Cell) -> bool {
        self.placed.contains_key(&p)
    }

    pub fn accepts(&self, stack: Stack) -> bool {
        !stack.is_shulker_box()
            || stack.valid() && (stack.meta == 0 || self.packed.contains_key(&stack.meta))
    }

    pub fn take(&mut self, stack: Stack) -> Option<Chest> {
        stack
            .is_shulker_box()
            .then(|| self.packed.remove(&stack.meta))
            .flatten()
    }
}

impl Life {
    pub(super) fn register_shulker(&mut self, w: &World, p: Cell, block: Block) {
        self.shulkers
            .placed
            .insert(p, (block.launch_id(), Dimension::of(w)));
        self.environment.chests.entry(p).or_insert([None; 27]);
    }

    pub(super) fn shulker_slot(&self, actor: &Explorer, slot: Slot) -> bool {
        matches!((slot, &actor.station), (Slot::Chest(_), Station::Chest(p)) if !actor.personal && self.shulkers.contains(*p))
    }

    pub(super) fn shulker_filled(&self, p: Cell) -> bool {
        self.chest(p)
            .is_some_and(|slots| slots.iter().any(Option::is_some))
    }

    // Called when the previous station is retired, including direct edits,
    // blasts and piston strokes. Only the first removal owns the payload.
    pub(super) fn detach_shulker(&mut self, p: Cell, replacement: Block, outlet: Cell) {
        let Some(&(id, dimension)) = self.shulkers.placed.get(&p) else {
            return;
        };
        if replacement.launch_id() == id {
            return;
        }
        self.shulkers.placed.remove(&p);
        if let Some(contents) = self.environment.chests.remove(&p)
            && contents.iter().any(Option::is_some)
        {
            if self.shulkers.issued == MAX_SERIAL {
                // A corrupted/exhausted counter must never reuse a ticket.
                for item in contents.into_iter().flatten() {
                    self.drop_stack(center(outlet), item);
                }
                self.drop_stack(center(outlet), Stack::one(id));
                return;
            }
            self.shulkers.issued += 1;
            let meta = self.shulkers.issued << 2 | dimension as u64;
            self.shulkers.packed.insert(meta, contents);
            self.drop_stack(center(outlet), Stack { id, meta, count: 1 });
        }
    }

    pub(super) fn clear_lid(&self, w: &mut World, p: Cell, block: Block) -> bool {
        use rustcraft_voxel::{machines::PressureBody, shape};
        let face = block.shulker_face();
        let q = std::array::from_fn(|i| p[i] + face[i]);
        if !w.contains_y(q[1]) {
            return true;
        }
        let lid = shape::Bounds {
            min: face.map(|d| if d < 0 { 8 } else { 0 }),
            max: face.map(|d| if d > 0 { 8 } else { 16 }),
        };
        // Check neighboring shapes as well. A fence in the cell below
        // can protrude into the travel of a horizontally sliding lid.
        for cell in [q, [q[0], q[1] - 1, q[2]]] {
            if cell == p || !w.contains_y(cell[1]) {
                continue;
            }
            let obstacle = shape::resolve(at(w, cell), cell, true, |r| at(w, r));
            if obstacle.parts().iter().any(|bounds| {
                (0..3).all(|i| {
                    let offset = 16 * (cell[i] - q[i]);
                    offset + i32::from(bounds.min[i]) < i32::from(lid.max[i])
                        && offset + i32::from(bounds.max[i]) > i32::from(lid.min[i])
                })
            }) {
                return false;
            }
        }
        !self.fleet.views().any(|v| {
            v.kind.boat()
                && PressureBody::Boat.intersects_shape(v.at, q, &shape::Shape::from_bounds(lid))
        })
    }
}

// Join all saved layers, including offline players. The issuer may be a
// different dimension from the one that currently holds the inventory.
#[derive(Default)]
pub(super) struct Audit {
    issued: BTreeMap<Dimension, u64>,
    records: BTreeMap<u64, Dimension>,
    seen: BTreeSet<u64>,
}

fn valid_contents(slots: &Chest) -> bool {
    slots
        .iter()
        .flatten()
        .all(|s| !s.is_shulker_box() && s.valid())
}

impl Audit {
    pub fn layer(&mut self, dim: Dimension, life: &Life) -> bool {
        let boxes = &life.shulkers;
        self.issued.insert(dim, boxes.issued);
        boxes.issued <= MAX_SERIAL
            && boxes.placed.iter().all(|(&p, &(id, origin))| {
                dim == origin
                    && super::apiary::in_bounds(p)
                    && Stack::one(id).is_shulker_box()
                    && life.chest(p).is_some_and(valid_contents)
            })
            && boxes.packed.iter().all(|(&ticket, contents)| {
                ticket != 0
                    && Stack {
                        meta: ticket,
                        ..Stack::one(4337)
                    }
                    .valid()
                    && self.records.insert(ticket, dim).is_none()
                    && contents.iter().any(Option::is_some)
                    && valid_contents(contents)
            })
    }

    pub fn holder(&mut self, dim: Dimension, s: Stack) -> bool {
        !s.is_shulker_box()
            || s.valid()
                && (s.meta == 0
                    || self.records.get(&s.meta) == Some(&dim) && self.seen.insert(s.meta))
    }

    pub fn complete(&self) -> bool {
        self.seen.len() == self.records.len()
            && self.records.keys().all(|&id| {
                let origin =
                    [Dimension::Overworld, Dimension::Nether, Dimension::End][(id & 3) as usize];
                self.issued
                    .get(&origin)
                    .is_some_and(|&serial| serial >= id >> 2)
            })
    }
}
