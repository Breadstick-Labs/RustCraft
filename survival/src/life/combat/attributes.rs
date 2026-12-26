//! Main-hand totals for an ordinary player. Harvest speed is a separate
//! property. Store half points and tenths per second to preserve exact
//! decimal values when applying modifiers and formatting them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attack {
    pub damage: f32,
    pub speed: f32,
}

impl Attack {
    const HAND: Self = Self {
        damage: 1.,
        speed: 4.,
    };

    pub fn period(self) -> f32 {
        20. / self.speed
    }
}

pub fn weapon(id: u16) -> Option<Attack> {
    // Each pair is added to the unarmed player's 1 damage and 4 attacks/s.
    let (damage, speed) = match id {
        268 | 283 => (6, -24),
        272 => (8, -24),
        267 => (10, -24),
        276 => (12, -24),
        663 => (14, -24),
        678 => (10, -34),
        270 | 285 => (2, -28),
        274 => (4, -28),
        257 => (6, -28),
        278 => (8, -28),
        664 => (10, -28),
        269 | 284 => (3, -30),
        273 => (5, -30),
        256 => (7, -30),
        277 => (9, -30),
        665 => (11, -30),
        271 => (12, -32),
        275 => (16, -32),
        286 => (12, -30),
        258 => (16, -31),
        279 => (16, -30),
        666 => (18, -30),
        290 | 294 => (0, -30),
        291 | 722 => (0, -20),
        292 => (0, -10),
        293 | 667 => (0, 0),
        _ => return None,
    };
    Some(Attack {
        damage: Attack::HAND.damage + damage as f32 / 2.,
        speed: (Attack::HAND.speed * 10. + speed as f32) / 10.,
    })
}

impl super::Explorer {
    /// Sample half a tick ahead, independently of swing animation and a
    /// victim's own recovery. A second target shares the attacker's clock.
    pub(crate) fn contact_damage(&self, id: u16, tick: u64, bonus: u8, critical: bool) -> u8 {
        let attack = weapon(id).unwrap_or(Attack::HAND);
        let charge = self
            .last_attack
            .and_then(|start| tick.checked_sub(start))
            .map_or(1., |elapsed| {
                ((elapsed as f32 + 0.5) / attack.period()).min(1.)
            });
        let base = (attack.damage + f32::from(self.gear.strength())
            - f32::from(self.gear.weakness()))
        .max(0.);
        let damage = base * (0.2 + 0.8 * charge * charge) + f32::from(bonus) * charge;
        // Health and injury history are whole points. Keep a positive hit
        // effective even at minimum charge. Preserve existing critical rules.
        let points = if damage > 0. {
            (damage.round() as u8).max(1)
        } else {
            0
        };
        if critical && charge > 0.9 {
            self.melee_damage(points)
        } else {
            points
        }
    }

    // Wear and stack count changes don't change the equipped item.
    pub(crate) fn track_hand(&mut self, id: u16, tick: u64) {
        if self
            .last_hand
            .replace(id)
            .is_some_and(|previous| previous != id)
        {
            self.record_attack(tick);
        }
    }

    pub(crate) fn record_attack(&mut self, tick: u64) {
        self.last_attack = Some(tick);
    }

    /// Call only after the authority has resolved a melee target.
    pub fn strike_damage(&mut self, id: u16, tick: u64, bonus: u8) -> u8 {
        // PvP resolves the strike before the ordinary action loop.
        self.track_hand(id, tick);
        let damage = self.contact_damage(id, tick, bonus, true);
        self.record_attack(tick);
        damage
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EquipmentKind, ITEMS, life::Explorer};

    #[test]
    fn weapon_totals_cover_each_melee_family_only() {
        for def in ITEMS {
            use EquipmentKind::*;
            assert_eq!(
                weapon(def.id).is_some(),
                matches!(def.equipment.kind, Pick | Shovel | Hoe | Axe | Sword | Mace),
                "{}",
                def.name
            );
        }
        for (id, damage, speed) in [
            (272, 5., 1.6),
            (275, 9., 0.8),
            (258, 9., 0.9),
            (277, 5.5, 1.),
            (664, 6., 1.2),
            (678, 6., 0.6),
            (667, 1., 4.),
            (722, 1., 2.),
        ] {
            assert_eq!(weapon(id), Some(Attack { damage, speed }));
        }
    }

    #[test]
    fn a_sword_recharges_across_targets() {
        let mut actor = Explorer::default();
        assert_eq!(weapon(272).unwrap().period(), 12.5);
        assert_eq!(actor.strike_damage(272, 100, 0), 5);
        assert_eq!(actor.strike_damage(272, 106, 0), 2);
        assert_eq!(actor.strike_damage(272, 116, 0), 4);
        assert_eq!(actor.strike_damage(272, 128, 0), 5);
        let saved = serde_json::to_vec(&actor).unwrap();
        let mut restored: Explorer = serde_json::from_slice(&saved).unwrap();
        assert_eq!(restored.strike_damage(272, 128, 0), 5);
    }
}
