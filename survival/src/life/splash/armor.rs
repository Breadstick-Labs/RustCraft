//! Creature health is displayed as whole points, rounded up. Keep the
//! missing fraction on the creature, even after its equipment changes.
use super::*;
use wildlife::recovery::Recovery;

// LCM of the possible toughness divisors (8..=20), with room for the
// material and enchantment factors (/25 each) and Resistance (/5).
// The minimum material floor (/5) replaces the toughness divisor.
pub(super) const HP: u64 = 232_792_560 * 25 * 25 * 5;

impl Alchemy {
    /// A stand breaks at half a point. Keep the same saved fraction as
    /// other bodies, without applying material or absorption to fire.
    pub(in crate::life) fn scorch_stand(&mut self, e: &mut Entity, pulse: bool, contacts: u8) {
        if (!pulse && contacts == 0) || self.fireproof(e.id) {
            return;
        }
        let hit = u64::from(pulse) * 4 * HP + u64::from(contacts) * (3 * HP / 20);
        let total = hit + self.armor_wounds.remove(&e.id).unwrap_or_default();
        if total + HP / 2 >= u64::from(e.health) * HP {
            e.health = 0;
            return;
        }
        e.health -= (total / HP) as u16;
        let fraction = total % HP;
        if fraction > 0 {
            self.armor_wounds.insert(e.id, fraction);
        }
    }

    /// Whole health to deduct, and whether a wound landed. A sub-point
    /// wound still provokes retaliation, knockback and kill credit.
    pub(in crate::life) fn physical_hit(
        &mut self,
        e: &Entity,
        raw: u8,
        recovery: &mut Recovery,
    ) -> (u16, bool) {
        if raw == 0
            || e.health == 0
            || e.charging()
            || e.linked_creaking()
            || (matches!(e.body, Body::Creature(Creature::SulfurCube))
                && e.form.swallowed().is_some())
        {
            return (0, false);
        }
        let (armor, toughness, protection, legacy) = recovery.defense(e);
        if armor == 0 && protection == 0 && legacy == 0 {
            return self.hit_without_material(e, raw);
        }
        if legacy != 0 {
            if self
                .active(e.id, Effect::Resistance)
                .is_some_and(|d| d.amplifier >= 4)
            {
                return (0, false);
            }
            recovery.clear_legacy_fraction(e);
        }
        let unit = HP / 25;
        let armor = u64::from(armor) * unit;
        let raw = u64::from(raw);
        let blocked = armor
            .saturating_sub(4 * raw * (unit / (8 + u64::from(toughness))))
            .clamp(armor / 5, 20 * unit);
        let hit =
            raw * (HP - blocked) / 25 * (25 - u64::from(protection)) + u64::from(legacy) * unit;
        self.settle(e, hit)
    }

    pub(super) fn settle(&mut self, e: &Entity, hit: u64) -> (u16, bool) {
        let fifths = self
            .active(e.id, Effect::Resistance)
            .map_or(5, |d| 4u8.saturating_sub(d.amplifier));
        if fifths == 0 {
            return (0, false);
        }
        self.infested_contact(e);
        let mut taken = hit / 5 * u64::from(fifths);
        if let Some(c) = self.conditions.get_mut(&e.id) {
            taken += u64::from(std::mem::take(&mut c.resistance)) * (HP / 5);
            if let Some(h) = &mut c.hearts {
                // On expiry only an unspent shield disappears. Never leave
                // part of a blocked blow waiting to injure the creature.
                let total = taken + h.fraction;
                let spent = total.min(u64::from(h.points) * HP);
                h.fraction = spent % HP;
                self.spend_hearts(e.id, (spent / HP) as u8);
                taken = total - spent;
            }
        }
        if taken == 0 {
            return (0, false);
        }
        let total = taken + self.armor_wounds.remove(&e.id).unwrap_or_default();
        let whole = (total / HP) as u16;
        let fraction = total % HP;
        if fraction > 0 && whole < e.health {
            self.armor_wounds.insert(e.id, fraction);
        }
        (whole, true)
    }
}

#[cfg(test)]
impl Entity {
    /// Compare the first hit against fresh gear without any previous debt.
    pub(in crate::life) fn physical_damage(&self, raw: u8) -> u8 {
        Alchemy::default()
            .physical_hit(self, raw, &mut Recovery::default())
            .0 as u8
    }
}

#[cfg(test)]
mod tests;
