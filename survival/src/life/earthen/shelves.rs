use super::*;
use crate::furnishings::Shelf;

/// Read no further than the two adjacent members of the targeted chain.
/// A torn chain during an edit must not cause a partial hotbar exchange.
fn group(w: &mut World, p: Cell, b: Block) -> Option<Vec<(Cell, u16)>> {
    let right = b.shelf_right();
    let member = |w: &mut World, n: i32| {
        let at_cell = std::array::from_fn(|i| p[i].saturating_add(n * right[i]));
        let other = at(w, at_cell);
        (other.is_wood_shelf() && other.storage_turn() == b.storage_turn())
            .then(|| (at_cell, other.launch_id(), other.shelf_power()))
    };
    let start = match b.shelf_power() {
        0 | 1 => return Some(vec![(p, b.launch_id())]),
        2 => 0,
        3 => -1,
        _ if member(w, -1)?.2 == 3 => -2,
        _ => -1,
    };
    let (left, id, 2) = member(w, start)? else {
        return None;
    };
    let (next, second, pose) = member(w, start + 1)?;
    let mut cells = vec![(left, id), (next, second)];
    if pose == 3 {
        let (last, third, 4) = member(w, start + 2)? else {
            return None;
        };
        cells.push((last, third));
    } else if pose != 4 {
        return None;
    }
    Some(cells)
}

impl Life {
    pub(super) fn shelf_insert(&mut self, p: Cell, b: Block, s: Stack) -> bool {
        let shelf = self.furnishings.shelves.entry(p).or_insert(Shelf {
            id: b.launch_id(),
            slots: [None; 3],
        });
        shelf.id == b.launch_id()
            && shelf
                .slots
                .iter_mut()
                .any(|slot| hoppers::insert(slot, s, s.stack_limit().unwrap_or(0)))
    }

    pub(super) fn shelf_take(
        &mut self,
        p: Cell,
        b: Block,
        fits: impl Fn(Stack) -> bool,
    ) -> Option<Stack> {
        let shelf = self.furnishings.shelves.get_mut(&p)?;
        if shelf.id != b.launch_id() {
            return None;
        }
        let slot = shelf.slots.iter_mut().find(|s| s.is_some_and(&fits))?;
        let s = (*slot)?;
        consume(slot);
        if shelf.slots.iter().all(Option::is_none) {
            self.furnishings.shelves.remove(&p);
        }
        Some(Stack { count: 1, ..s })
    }

    pub(super) fn swap_shelves(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        col: usize,
        b: Block,
    ) -> Option<Cell> {
        let (p, _) = aim.hit?;
        let cells = group(w, p, b)?;
        let belt = &mut a.pack.items.belt;
        let powered = b.shelf_power() != 0;
        let (first, slots) = if !powered {
            (aim.slot, col..col + 1)
        } else {
            (belt.len() - cells.len() * 3, 0..3)
        };
        if !belt[first..first + slots.len() * cells.len()]
            .iter()
            .flatten()
            .all(|&s| self.storable(s))
        {
            return None;
        }
        let shelves = &mut self.furnishings.shelves;
        if cells
            .iter()
            .any(|(q, id)| shelves.get(q).is_some_and(|s| s.id != *id))
        {
            return None;
        }
        let mut swapped = false;
        for (i, (q, id)) in cells.into_iter().enumerate() {
            let shelf = shelves.entry(q).or_insert(Shelf {
                id,
                slots: [None; 3],
            });
            let start = first + i * 3;
            let offered = &mut belt[start..start + slots.len()];
            let stored = &mut shelf.slots[slots.clone()];
            swapped |= offered.iter().chain(stored.iter()).any(Option::is_some);
            // Only a single empty slot can take a Creative copy. Packed
            // cargo, written books and finite grants retain one owner.
            if !powered
                && a.mode == crate::progress::Mode::Creative
                && stored[0].is_none()
                && offered[0].is_some_and(Stack::creative_copyable)
            {
                stored[0] = offered[0];
            } else {
                offered.swap_with_slice(stored);
            }
            if powered {
                self.machines.vibrate(w, q, self.time, 6, false);
            } else if offered[0].is_none_or(|s| combat::spear::profile(s.id).is_none()) {
                // A spear returned to the selected hand suppresses the
                // ordinary item interaction vibration.
                self.machines.vibrate(w, q, self.time, 3, false);
            }
            if shelf.slots.iter().all(Option::is_none) {
                shelves.remove(&q);
            }
        }
        swapped.then_some(p)
    }
}
