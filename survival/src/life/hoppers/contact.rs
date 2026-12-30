//! Bucket moving cargo once per step. Only a cart's actual footprint
//! intersects the outlet. Drops retain chunk arrival order across saves.
use super::*;
use rustcraft_voxel::{
    ChunkPos,
    vehicles::{CART_HALF_WIDTH, occupied_cells},
};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub(super) struct Visit {
    chunk: [i32; 2],
    tick: u64,
}

#[derive(Default)]
pub(super) struct Contact {
    carts: HashMap<Cell, Vec<u64>>,
    loose: HashMap<[i32; 2], Vec<usize>>,
    drops: HashMap<Cell, Vec<(u64, u64, usize)>>,
}

impl Contact {
    pub(super) const PICKUP_RADIUS: f32 = CART_HALF_WIDTH + 0.25 + 0.125;

    pub(super) fn storage(life: &Life) -> Self {
        let mut contact = Self::default();
        for v in life.fleet.views() {
            if !v.kind.has_storage() || !v.at.into_iter().all(f32::is_finite) {
                continue;
            }
            let [x, y, z] = v.at;
            for a in occupied_cells(x, -CART_HALF_WIDTH..CART_HALF_WIDTH) {
                for b in occupied_cells(y, 0.0..0.7) {
                    for c in occupied_cells(z, -CART_HALF_WIDTH..CART_HALF_WIDTH) {
                        contact.carts.entry([a, b, c]).or_default().push(v.id);
                    }
                }
            }
        }
        contact
    }

    pub(super) fn index(life: &mut Life, gathering: &[(u64, Point)]) -> Self {
        let mut contact = Self::storage(life);
        let drops = life.entities.iter().enumerate().filter(|(_, e)| {
            e.health != 0 && matches!(e.body, Body::Drop(_)) && e.at.into_iter().all(f32::is_finite)
        });
        if !gathering.is_empty() {
            contact.index_cart_drops(gathering, drops.clone());
        }
        if life.hoppers.cells.is_empty() {
            life.hoppers.visits.clear();
            return contact;
        }

        let previous = &mut life.hoppers.visits;
        let mut visits = BTreeMap::new();
        for (i, e) in drops {
            let [x, y, z] = e.at;
            let column = ChunkPos::at(x.floor() as i32, z.floor() as i32);
            let chunk = [column.x, column.z];
            let entry = previous
                .get(&e.id)
                .copied()
                .filter(|v| v.chunk == chunk && v.tick <= life.time)
                .unwrap_or(Visit {
                    chunk,
                    tick: life.time,
                });
            visits.insert(e.id, entry);
            for a in occupied_cells(x, -0.125..0.125) {
                for b in occupied_cells(y, -1.0..(0.25 - 11. / 16.)) {
                    for c in occupied_cells(z, -0.125..0.125) {
                        let p = [a, b, c];
                        if life.hoppers.cells.contains_key(&p) {
                            contact
                                .drops
                                .entry(p)
                                .or_default()
                                .push((entry.tick, e.id, i));
                        }
                    }
                }
            }
        }
        life.hoppers.visits = visits;
        for group in contact.drops.values_mut() {
            group.sort_unstable();
        }
        contact
    }

    fn index_cart_drops<'a>(
        &mut self,
        gathering: &[(u64, Point)],
        drops: impl Iterator<Item = (usize, &'a Entity)> + Clone,
    ) {
        // When carts outnumber drops, indexing each drop's footprint avoids
        // building a table for a whole fleet to collect a single item.
        let sparse = gathering.len() > 1 && drops.clone().nth(gathering.len() - 1).is_none();
        for (i, e) in drops {
            let [x, _, z] = e.at;
            let xs = occupied_cells(x, -Self::PICKUP_RADIUS..Self::PICKUP_RADIUS);
            let zs = occupied_cells(z, -Self::PICKUP_RADIUS..Self::PICKUP_RADIUS);
            if xs.is_empty() || zs.is_empty() {
                continue;
            }
            // Only collecting carts query loose drops. Seed their x/z buckets
            // on first use, sharing one list for carts on different levels.
            if !sparse && self.loose.is_empty() {
                self.loose.reserve(gathering.len());
                for &(_, at) in gathering {
                    let [a, _, c] = cell(at);
                    self.loose.entry([a, c]).or_default();
                }
            }
            // Keep entity order. Each cart tests the exact item box later.
            for a in xs {
                for c in zs.clone() {
                    if sparse {
                        self.loose.entry([a, c]).or_default().push(i);
                    } else if let Some(group) = self.loose.get_mut(&[a, c]) {
                        group.push(i);
                    }
                }
            }
        }
    }

    pub(super) fn cart(&self, p: Cell, except: Option<u64>) -> Option<u64> {
        self.carts
            .get(&p)?
            .iter()
            .copied()
            .find(|id| Some(*id) != except)
    }

    pub(super) fn nearby(&self, [x, _, z]: Cell) -> &[usize] {
        self.loose.get(&[x, z]).map_or(&[], Vec::as_slice)
    }

    pub(super) fn finish(self, life: &mut Life) {
        if !self.drops.is_empty() || !self.loose.is_empty() {
            life.entities
                .retain(|e| e.health != 0 || !matches!(e.body, Body::Drop(s) if s.count == 0));
        }
    }
}

impl Life {
    pub(super) fn gather(
        &mut self,
        p: Cell,
        above: bool,
        contact: &Contact,
        slots: &mut Slots,
    ) -> bool {
        let Some(group) = contact.drops.get(&p) else {
            return false;
        };
        for &(_, id, i) in group {
            let e = &mut self.entities[i];
            if e.health == 0 || (!above && e.at[1] >= p[1] as f32 + 1.) {
                continue;
            }
            debug_assert_eq!(id, e.id);
            if self.take_drop(i, slots, None) {
                return true;
            }
        }
        false
    }

    pub(super) fn take_drop(&mut self, i: usize, slots: &mut Slots, cart: Option<u64>) -> bool {
        let e = &mut self.entities[i];
        let id = e.id;
        if e.health == 0 {
            return false;
        }
        let Body::Drop(stack) = e.body else {
            return false;
        };
        // The world ages drops after this pass. On the last tick only a
        // cart that joined first gets a turn before expiry. Legacy drops
        // keep cart priority. Wildlife still retires any nested contents.
        let lifetime = pickups::lifetime(stack.id);
        let earlier_cart = cart.is_some_and(|id| e.fleet_at_drop.is_none_or(|last| id <= last));
        if e.age >= lifetime || (e.age == lifetime - 1 && !earlier_cart) {
            return false;
        }
        if !stack.valid() {
            return false;
        }
        let mut left = stack.count;
        let capacity = limit(stack);
        for dest in &mut *slots {
            if open(*dest, stack, capacity) {
                let slot = dest.get_or_insert(Stack { count: 0, ..stack });
                let count = (capacity - slot.count).min(left);
                slot.count += count;
                left -= count;
                if left == 0 {
                    break;
                }
            }
        }
        if left == stack.count {
            return false;
        }
        if left == 0 {
            // Only retire items actually taken by a hopper. Other dead
            // drops can still own a box that must spill after a blast.
            e.body = Body::Drop(Stack { count: 0, ..stack });
            e.health = 0;
            self.pickups.remove(id);
            self.hoppers.visits.remove(&id);
        } else {
            e.body = Body::Drop(Stack {
                count: left,
                ..stack
            });
        }
        true
    }
}

#[test]
fn loose_drops_keep_entity_order_in_only_the_cells_queried_by_carts() {
    let mut life = Life::default();
    let carts = [
        (1, [-0.5, 20., 0.5]),
        (2, [-0.5, 23., 0.5]),
        (3, [0.5, 20., 0.5]),
        (4, [6.5, 20., -0.5]),
    ];
    assert!(Contact::index(&mut life, &carts).loose.is_empty());
    for x in [-0.865, -0.125, 0., 0.865, 2.] {
        life.drop_stack([x, 20.5, 0.5], Stack::one(4));
    }
    life.drop_stack([6.25, 20.5, -0.25], Stack::one(1));
    life.entities.swap(1, 2);
    for i in 0..512 {
        life.drop_stack([10. + i as f32, 20.5, 0.5], Stack::one(4));
    }
    let contact = Contact::index(&mut life, &carts);
    // The two outer items just touch the neighboring face. Carts
    // stacked at the same x and z share one copy of each candidate.
    assert_eq!(contact.nearby([-1, 21, 0]), [0, 1, 2]);
    assert_eq!(contact.nearby([0, 21, 0]), [1, 2, 3]);
    assert_eq!(contact.nearby([6, 21, -1]), [5]);
    assert_eq!(contact.loose.len(), 3);
}

#[test]
fn a_single_drop_does_not_allocate_a_bucket_for_each_cart() {
    let mut life = Life::default();
    let carts: Vec<_> = (0..128)
        .map(|id| (id, [id as f32 + 0.5, 20., 0.5]))
        .collect();
    life.drop_stack([0.5, 20.5, 0.5], Stack::one(4));
    let contact = Contact::index(&mut life, &carts);
    assert_eq!(contact.nearby([0, 21, 0]), [0]);
    assert!(contact.nearby([2, 21, 0]).is_empty());
    assert!(contact.loose.len() <= 9);
}
