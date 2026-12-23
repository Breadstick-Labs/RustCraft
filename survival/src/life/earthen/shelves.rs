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
    fn shelf_stack(&self, s: Stack) -> bool {
        s.valid() && self.exact_home(s) && (s.id != 386 || self.library.available(s))
    }

    pub(super) fn shelf_insert(&mut self, p: Cell, b: Block, s: Stack) -> bool {
        if !self.shelf_stack(s) {
            return false;
        }
        let shelf = self.furnishings.shelves.entry(p).or_insert(Shelf {
            id: b.launch_id(),
            slots: [None; 3],
        });
        shelf.id == b.launch_id()
            && shelf
                .slots
                .iter_mut()
                .any(|slot| hoppers::insert(slot, s, crate::item(s.id).unwrap().limit))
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
        if a.item_set != crate::ItemSet::Current {
            return None;
        }
        let cells = group(w, p, b)?;
        let belt = &mut a.pack.items.belt;
        let (first, slots) = if b.shelf_power() == 0 {
            (aim.slot, col..col + 1)
        } else {
            (belt.len() - cells.len() * 3, 0..3)
        };
        if !belt[first..first + slots.len() * cells.len()]
            .iter()
            .flatten()
            .all(|&s| self.shelf_stack(s))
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
        // Exchange entire stacks even in Creative. A packed hive or book
        // must keep exactly one physical owner, including on an empty click.
        for (i, (q, id)) in cells.into_iter().enumerate() {
            let shelf = shelves.entry(q).or_insert(Shelf {
                id,
                slots: [None; 3],
            });
            let start = first + i * 3;
            belt[start..start + slots.len()].swap_with_slice(&mut shelf.slots[slots.clone()]);
            if shelf.slots.iter().all(Option::is_none) {
                shelves.remove(&q);
            }
        }
        Some(p)
    }
}
