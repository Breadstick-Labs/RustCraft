//! The ordinary crafting grid cannot allocate a world-owned manuscript.
//! Resolve a book copy only after checking the source at the live station.
use super::*;

use crate::stonecutting::Target;

impl Life {
    fn copy_source(&self, actor: &Explorer) -> Option<(&Volume, u8)> {
        if !matches!(actor.station, Station::Table(_) | Station::Pack)
            || self.library.books.is_empty()
        {
            return None;
        }
        let mut source = None;
        let mut blanks = 0;
        for (i, cell) in actor.pack.grid.slots.iter().enumerate() {
            let Some(s) = *cell else { continue };
            if actor.station == Station::Pack && !matches!(i, 0 | 1 | 3 | 4) {
                return None;
            }
            if s == book(0) {
                blanks += 1;
            } else if source.is_none() && s.id == 845 && self.library.available(s) {
                let volume = self.library.books.get(&s.meta)?;
                if volume.signature.as_ref()?.generation >= 2 {
                    return None;
                }
                source = Some(volume);
            } else {
                return None;
            }
        }
        (blanks > 0).then_some((source?, blanks))
    }

    /// A book copy needs fresh tickets and an enlarged map needs a fresh
    /// sheet. Neither kind of preview allocates or reveals the new IDs.
    pub fn paper_result(&self, actor: &Explorer) -> Option<Stack> {
        if let Some((_, blanks)) = self.copy_source(actor) {
            return Stack::checked(845, 0, blanks);
        }
        let grid = match actor.station {
            Station::Table(_) => &actor.pack.grid.slots,
            Station::Crafter(p, _) => &self.automation.get(&p).filter(|d| d.crafter)?.slots,
            _ => return None,
        };
        self.map_to_extend(grid, actor.journey.dimension)
    }

    pub(in crate::life) fn try_book_copy(
        &mut self,
        world: &World,
        actor: &mut Explorer,
        destination: Target,
    ) -> bool {
        let Some((src, count)) = self.copy_source(actor) else {
            return false;
        };
        if actor.vitals.health == 0 || actor.journey.ending == crate::encounter::Ending::Reading {
            return true;
        }
        let mut volume = src.clone();
        volume.signature.as_mut().unwrap().generation += 1;
        // A single slot can hold just one authored item. Put additional
        // copies in the pack and commit only if every copy has a home.
        let mut next = actor.pack.clone();
        let mut issued = self.library.issued;
        let mut tickets = Vec::with_capacity(count.into());
        for i in 0..count {
            let Some(id) = PayloadId::issue(&mut issued, crate::travel::Dimension::of(world))
            else {
                return true;
            };
            let item = Stack {
                id: 845,
                ..book(id.raw())
            };
            let dest = match destination {
                Target::Inventory => None,
                _ if i > 0 => None,
                Target::Cursor => Some(&mut next.cursor),
                Target::Slot(Slot::Belt(index)) => next.items.belt.get_mut(usize::from(index)),
                Target::Slot(Slot::Bag(index)) => next.items.bag.get_mut(usize::from(index)),
                Target::Slot(_) => return true,
            };
            if let Some(slot) = dest {
                if slot.is_some() {
                    return true;
                }
                *slot = Some(item);
            } else if i == 0 && !matches!(destination, Target::Inventory)
                || next.items.insert(item).is_some()
            {
                return true;
            }
            tickets.push(id.raw());
        }
        for cell in &mut next.grid.slots {
            if *cell == Some(book(0)) {
                *cell = None;
            }
        }
        self.library.issued = issued;
        for ticket in tickets {
            self.library.books.insert(ticket, volume.clone());
        }
        actor.pack = next;
        actor.journal.record_output(845, count);
        true
    }
}
