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
    if let Some(tier) = super::spear::profile(id) {
        return Some(Attack {
            damage: f32::from(tier.damage),
            speed: 20. / f32::from(tier.period),
        });
    }
    // Each pair is added to the unarmed player's 1 damage and 4 attacks/s.
    let (damage, speed) = match id {
        268 | 283 => (6, -24),
        272 | 761 => (8, -24),
        267 => (10, -24),
        276 => (12, -24),
        663 => (14, -24),
        678 => (10, -34),
        531 => (16, -29),
        270 | 285 => (2, -28),
        274 | 762 => (4, -28),
        257 => (6, -28),
        278 => (8, -28),
        664 => (10, -28),
        269 | 284 => (3, -30),
        273 | 763 => (5, -30),
        256 => (7, -30),
        277 => (9, -30),
        665 => (11, -30),
        271 => (12, -32),
        275 | 764 => (16, -32),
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

use crate::life::AttackClock;

impl super::Explorer {
    /// An offline player returning to a running host has the same first
    /// equipped tick as a player loaded from a checkpoint.
    pub fn rejoin_combat(&mut self) {
        self.attack_clock = AttackClock::Rejoining;
    }

    pub(crate) fn attack_elapsed(&self, tick: u64) -> Option<u64> {
        match self.attack_clock {
            AttackClock::Ready => None,
            AttackClock::Rejoining => Some(0),
            AttackClock::Active { start, carried } => {
                Some(tick.saturating_sub(start).saturating_add(carried))
            }
            AttackClock::Crossing(elapsed) => Some(elapsed),
        }
    }

    pub(crate) fn depart_combat(&mut self, tick: u64) {
        if matches!(self.attack_clock, AttackClock::Active { .. })
            && let Some(elapsed) = self.attack_elapsed(tick)
        {
            self.attack_clock = AttackClock::Crossing(elapsed);
        }
    }

    /// Rebase after a portal crossing or host teleport. A player who
    /// hasn't yet equipped a hand still starts on their first live tick.
    pub fn arrive_combat(&mut self, tick: u64) {
        if let AttackClock::Crossing(carried) = self.attack_clock {
            self.attack_clock = AttackClock::Active {
                start: tick,
                carried,
            };
        }
    }

    /// Sample half a tick ahead, independently of swing animation and a
    /// victim's own recovery. A second target shares the attacker's clock.
    pub(crate) fn contact_damage(&self, id: u16, tick: u64, bonus: u8, critical: bool) -> u8 {
        let attack = weapon(id).unwrap_or(Attack::HAND);
        let charge = self.attack_elapsed(tick).map_or(1., |elapsed| {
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
        let changed = self
            .last_hand
            .replace(id)
            .is_some_and(|previous| previous != id);
        if matches!(self.attack_clock, AttackClock::Rejoining) || changed {
            self.record_attack(tick);
        }
    }

    pub(crate) fn record_attack(&mut self, tick: u64) {
        self.attack_clock = AttackClock::Active {
            start: tick,
            carried: 0,
        };
    }

    /// Only a free main hand can disable another player's shield. Read
    /// this before a strike interrupts a serving or changes either grip.
    pub fn melee_disables_shield(&self, slot: usize) -> bool {
        let Some(item) = self.pack.items.belt.get(slot).copied().flatten() else {
            return false;
        };
        crate::equipment(item.id).kind == crate::EquipmentKind::Axe
            && item.valid()
            && !self.holding_meal()
            && self.weapon.is_none_or(|held| !held.matches(self, slot))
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
                matches!(
                    def.equipment.kind,
                    Pick | Shovel | Hoe | Axe | Sword | Mace | Trident | Spear
                ),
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
            (531, 9., 1.1),
            (667, 1., 4.),
            (722, 1., 2.),
            (761, 5., 1.6),
            (762, 3., 1.2),
            (763, 3.5, 1.),
            (764, 9., 0.8),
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
        assert_eq!(restored.strike_damage(272, 128, 0), 1);
        assert_eq!(restored.strike_damage(272, 140, 0), 5);
    }

    #[test]
    fn the_first_hand_after_loading_starts_recharge_even_when_saved_ready() {
        let mut actor = Explorer::default();
        actor.track_hand(272, 20);
        assert_eq!(actor.contact_damage(272, 100, 0, false), 5);
        let saved = serde_json::to_vec(&actor).unwrap();
        for (tick, damage) in [(0, 1), (6, 2), (12, 5)] {
            let mut restored: Explorer = serde_json::from_slice(&saved).unwrap();
            for time in 100..=100 + tick {
                restored.track_hand(272, time);
            }
            assert_eq!(restored.strike_damage(272, 100 + tick, 0), damage);
        }
    }
}
