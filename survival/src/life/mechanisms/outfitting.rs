//! Take one snapshot of the players in front of the nozzles. Players
//! take their individual turns only after the shared simulation finishes.
use super::*;

pub(in crate::life) struct Fitting {
    owner: u64,
    stack: Stack,
    outlet: Point,
}

// A dispenser can equip a shield in an empty offhand. Other hand items
// are ordinary cargo, even if the player could use them from that hand.
fn player_slot(stack: Stack) -> Option<Slot> {
    if stack.id == combat::SHIELD {
        Some(Slot::Offhand)
    } else {
        stack.armor_slot().map(Slot::Armor)
    }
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
        let player = player_slot(stack).and_then(|slot| {
            players
                .iter()
                .filter(|p| {
                    p.active
                        && !p.position_only
                        && p.equipment_vacant(slot)
                        && !fittings
                            .iter()
                            .any(|f| f.owner == p.owner && player_slot(f.stack) == Some(slot))
                })
                .filter_map(|p| {
                    let body = p.pushed_body(w);
                    body.pressure_body()
                        .intersects(body.feet, at, Block::Stone)
                        .then_some((body.feet, p.owner))
                })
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
            if actor.vitals.health == 0 {
                return false;
            }
            let Some(i) = self.entities.iter().position(|e| e.id == id) else {
                return false;
            };
            let Body::Drop(piece) = self.entities[i].body else {
                return false;
            };
            let slot = player_slot(piece);
            if slot == Some(Slot::Offhand) && actor.gear.offhand.is_none() {
                actor.gear.offhand = Some(piece);
                self.entities.remove(i);
            } else if let Some(Slot::Armor(slot)) = slot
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
