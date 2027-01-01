//! An explicit dispenser action may equip one resident even when autonomous
//! ground pickup is disabled. Failed offers leave the stack at the outlet.
use super::*;

pub(in crate::life) fn outlet_order(at: Point, id: u64) -> (i32, u32, u32, u64) {
    let [x, y, z] = cell(at).map(|c| c.div_euclid(16));
    (x, z as u32, y as u32, id)
}

impl Life {
    /// Query once per action. A large body can reach across a section
    /// boundary. Search sections in packed X/Z/Y order, then residents
    /// in creation order within a section. Merely touching a face is clear.
    pub(in crate::life) fn outlet_residents(
        &self,
        at: Cell,
        accepts: impl Fn(Creature, bool) -> bool,
    ) -> Vec<(usize, Creature)> {
        let mut choices: Vec<_> = self
            .entities
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                let (kind, young) = match e.body {
                    Body::Creature(k) => (k, false),
                    Body::Young(k) => (k, true),
                    _ => return None,
                };
                (e.health > 0
                    && accepts(kind, young)
                    && e.pressure_body().intersects(e.at, at, Block::Stone))
                .then_some((i, kind))
            })
            .collect();
        choices.sort_unstable_by_key(|&(i, _)| {
            let e = &self.entities[i];
            outlet_order(e.at, e.id)
        });
        choices
    }

    #[cfg(test)]
    pub(super) fn dispense_resident(&mut self, w: &World, at: Cell, piece: Stack) -> bool {
        self.dispense_resident_before(w, at, None, piece)
    }

    pub(in crate::life) fn dispense_resident_before(
        &mut self,
        w: &World,
        at: Cell,
        player: Option<(Point, u64)>,
        piece: Stack,
    ) -> bool {
        if piece.count != 1 || !piece.valid_for_transfer() {
            return false;
        }
        let armor = piece.armor_slot().map(usize::from);
        if armor.is_none() && piece != Stack::one(54) && horses::TackSlot::payload(piece).is_none()
        {
            return false;
        }
        let choices = self.outlet_residents(at, |kind, young| {
            if armor.is_some() {
                kind.can_scavenge() || !young && kind.is_display()
            } else {
                !young && (kind.tack_mount() || kind == Creature::Pig)
            }
        });
        let cutoff = player.map(|(feet, owner)| outlet_order(feet, owner));
        for (index, kind) in choices {
            let resident = &self.entities[index];
            let id = resident.id;
            // Player and resident IDs come from different counters. A player
            // wins an exact tie, but never skips an earlier section.
            if cutoff.is_some_and(|key| key <= outlet_order(resident.at, id)) {
                break;
            }
            let equipped = match armor {
                Some(slot) if kind.is_display() => self.dress_display(id, slot, piece),
                Some(slot) => self.dress_scavenger(w.seed(), index, kind, slot, piece),
                None if kind == Creature::Pig && piece == Stack::one(329) => {
                    if let std::collections::btree_map::Entry::Vacant(entry) =
                        self.saddles.entry(id)
                    {
                        entry.insert(None);
                        true
                    } else {
                        false
                    }
                }
                None => self.dress_mount(w.seed(), id, kind, piece),
            };
            if equipped {
                self.wild_since.remove(&id);
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests;
