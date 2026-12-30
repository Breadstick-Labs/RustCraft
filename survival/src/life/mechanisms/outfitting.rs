//! Take one snapshot of the players in front of the nozzles. Players
//! take their individual turns only after the shared simulation finishes.
use super::*;
use rustcraft_voxel::machines::PressureBody;

pub(in crate::life) struct Fitting {
    owner: u64,
    stack: Stack,
    outlet: Point,
}

impl Life {
    pub(super) fn dispense_equipment(
        &mut self,
        fittings: &mut Vec<Fitting>,
        players: &[wildlife::Observer],
        w: &mut World,
        at: Cell,
        direction: Cell,
        stack: Stack,
    ) -> bool {
        if stack.count != 1 || !stack.valid_for_transfer() {
            return false;
        }
        let player = stack.armor_slot().and_then(|slot| {
            players
                .iter()
                .filter(|p| {
                    p.active
                        && !p.position_only
                        && p.empty_armor[usize::from(slot)]
                        && !fittings
                            .iter()
                            .any(|f| f.owner == p.owner && f.stack.armor_slot() == Some(slot))
                })
                .map(|p| (w.after_push(p.feet), p.owner))
                .filter(|&(feet, _)| PressureBody::Player.intersects(feet, at, Block::Stone))
                .min_by_key(|&(feet, owner)| wildlife::outlet_order(feet, owner))
        });
        if self.dispense_resident_before(w, at, player, stack) {
            return true;
        }
        let Some((_, owner)) = player else {
            return false;
        };
        fittings.push(Fitting {
            owner,
            stack,
            outlet: loose_outlet(w, at, direction),
        });
        true
    }

    /// Issue actual drops after hoppers and scavengers have had their turn.
    /// A checkpoint between world and player turns, or a missed turn, leaves
    /// exactly one ordinary pickup. No second copy lives in the claim list.
    pub(in crate::life) fn stage_armor(&mut self, fittings: Vec<Fitting>) {
        self.dispensed_armor.clear();
        for fitting in fittings {
            self.drop_stack(fitting.outlet, fitting.stack);
            self.dispensed_armor.push((fitting.owner, self.next_id));
        }
    }

    pub(in crate::life) fn equip_dispensed_armor(&mut self, actor: &mut Explorer) {
        self.dispensed_armor.retain(|&(owner, id)| {
            if actor.owner != owner {
                return true;
            }
            if actor.vitals.health > 0
                && let Some(i) = self.entities.iter().position(|e| e.id == id)
                && let Body::Drop(piece) = self.entities[i].body
                && let Some(slot) = piece.armor_slot()
                && actor.gear.armor[usize::from(slot)].is_none()
            {
                let before = actor.holdings();
                actor.gear.armor[usize::from(slot)] = Some(piece);
                before.changed(actor, None);
                self.entities.remove(i);
            }
            false
        });
    }
}

#[cfg(test)]
mod tests;
