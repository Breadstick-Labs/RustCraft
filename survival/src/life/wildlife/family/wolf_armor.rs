//! A single owned piece moves between the hand, the wolf and the ground.
//! The caller checks for a live companion, an authorized owner and a valid hand.
use super::*;

impl Life {
    pub(super) fn wolf_gear_use(&mut self, a: &mut Explorer, slot: usize, index: usize) -> bool {
        let e = &self.entities[index];
        let id = e.id;
        let Some(hand) = a.held(slot) else {
            return false;
        };
        if !matches!(e.body, Body::Creature(Creature::Wolf)) {
            return false;
        }
        let armor = &mut self.alchemy.wolf_armor;
        let survival = a.mode != crate::progress::Mode::Creative;
        match hand.id {
            703 if !armor.contains_key(&id) => {
                armor.insert(id, hand);
                if survival {
                    consume(a.held_mut(slot));
                }
            }
            702 if self.environment.sitting.contains(&id) => {
                let Some(piece) = armor.get_mut(&id).filter(|s| s.damage() > 0) else {
                    return false;
                };
                piece.repair(8);
                if piece.damage() == 0 {
                    a.achieve(crate::progress::Goal::RepairWolf);
                }
                consume(a.held_mut(slot));
            }
            359 => {
                let Some(piece) = armor.remove(&id) else {
                    return false;
                };
                if survival {
                    crate::use_tool(a.held_mut(slot), self.time);
                }
                self.drop_stack(e.at, piece);
                a.achieve(crate::progress::Goal::ShearWolf);
                a.interaction.tell(Feedback::Sheared, self.time);
            }
            _ => return false,
        }
        a.journal.use_item(hand.id);
        true
    }
    pub(in crate::life) fn valid_wolf_armor(&self) -> bool {
        let armor = &self.alchemy.wolf_armor;
        if armor.is_empty() {
            return true;
        }
        let mut seen = std::collections::BTreeSet::new();
        for e in &self.entities {
            if let Some(piece) = armor.get(&e.id)
                && (e.id == 0
                    || e.id > self.next_id
                    || !seen.insert(e.id)
                    || !matches!(e.body, Body::Creature(Creature::Wolf))
                    || !self.environment.owner.contains_key(&e.id)
                    || piece.id != 703
                    || !piece.valid())
            {
                return false;
            }
        }
        seen.len() == armor.len()
    }
}
#[cfg(test)]
mod tests;
