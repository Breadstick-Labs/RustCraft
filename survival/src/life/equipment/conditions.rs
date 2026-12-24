//! Carry fractions across hits in this integer-health simulation. A layer
//! of leather or active fire resets cold buildup, not the potion timer.
use super::*;
use crate::alchemy::SHELL;

#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Remainders {
    pub(super) armor: u8,
    resistance: u8,
    cold: u16,
    #[serde(default)]
    live_weakness: bool,
    #[serde(default)]
    hatchlings: u8,
}

pub(super) mod stored {
    use super::*;
    use serde::{Deserializer, Serializer, de::Error};
    pub(in crate::life::equipment) fn serialize<S: Serializer>(
        r: &Remainders,
        ser: S,
    ) -> Result<S::Ok, S::Error> {
        if ser.is_human_readable()
            && (r.cold > 0 || r.resistance > 0 || r.live_weakness || r.hatchlings > 0)
        {
            r.serialize(ser)
        } else {
            r.armor.serialize(ser)
        }
    }
    pub(in crate::life::equipment) fn deserialize<'de, D: Deserializer<'de>>(
        de: D,
    ) -> Result<Remainders, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Stored {
            Old(u8),
            New(Remainders),
        }
        let data = if de.is_human_readable() {
            Stored::deserialize(de)?
        } else {
            Stored::Old(u8::deserialize(de)?)
        };
        let r = match data {
            Stored::Old(armor) => Remainders {
                armor,
                ..Default::default()
            },
            Stored::New(r) => r,
        };
        if r.armor >= 25 || r.resistance >= 5 || r.cold >= 220 || r.hatchlings > 16 {
            return Err(D::Error::custom("invalid damage remainder"));
        }
        Ok(r)
    }
}

pub(in crate::life) fn chill(counter: &mut u16, fragile: bool) -> u8 {
    *counter += 1;
    match *counter {
        180 => {
            if fragile {
                7
            } else {
                1
            }
        }
        220 => {
            *counter = 140;
            if fragile { 8 } else { 2 }
        }
        _ => 0,
    }
}

/// Exposure saturates visibly at 140. The next 40 counts retain the
/// phase of the damage pulse, just as for the stronger freezing potion.
pub(in crate::life) fn powder_chill(counter: &mut u16, inside: bool, fragile: bool) -> u8 {
    if !inside {
        *counter = (*counter).min(140).saturating_sub(2);
    } else {
        *counter += 1;
        if *counter >= 180 {
            *counter = 140;
            return if fragile { 5 } else { 1 };
        }
    }
    0
}

pub(in crate::life) fn resist(damage: u8, amplifier: u8, credit: &mut u8) -> u8 {
    let incoming =
        u16::from(damage) * u16::from(4u8.saturating_sub(amplifier)) + u16::from(*credit);
    *credit = (incoming % 5) as u8;
    (incoming / 5) as u8
}

impl Gear {
    pub(super) fn age(&mut self) {
        if self.effects.is_empty() {
            return;
        }
        let freezing = self.active(Effect::Freezing).is_some();
        age_effects(&mut self.effects);
        if self.active(Effect::Weakness).is_none() {
            self.remainders.live_weakness = false;
        }
        if self.active(Effect::Resistance).is_none() {
            self.remainders.resistance = 0;
        }
        if freezing && self.active(Effect::Freezing).is_none() {
            self.remainders.cold = 0;
        }
    }

    pub(crate) const LIVE_WEAKNESS: u8 = 4;
    pub fn weakness(&self) -> u8 {
        match self.active(Effect::Weakness) {
            None => 0,
            Some(_) if self.remainders.live_weakness => Self::LIVE_WEAKNESS,
            Some(_) => 2,
        }
    }

    pub(in crate::life) fn absorb(&mut self, dose: Dose, modern: bool) {
        if dose.replaces_weakness(&self.effects) {
            self.remainders.live_weakness = modern;
        }
        add_effect(&mut self.effects, dose)
    }

    pub(in crate::life) fn clear_effects(&mut self) {
        self.effects.clear();
        self.remainders = Remainders {
            armor: self.remainders.armor,
            hatchlings: self.remainders.hatchlings,
            ..Default::default()
        };
    }

    pub(in crate::life) fn infested_hit(&mut self, owner: u64, health: u8) {
        if let Some(d) = active_effects(&self.effects).find(|d| d.effect == Effect::Infested) {
            let n = crate::life::splash::conditions::hatch(owner, d.ticks, health.into());
            self.remainders.hatchlings = (self.remainders.hatchlings + n).min(16);
        }
    }

    pub(in crate::life) fn take_hatchlings(&mut self) -> u8 {
        std::mem::take(&mut self.remainders.hatchlings)
    }

    pub fn frost(&self) -> u8 {
        self.remainders.cold.min(140) as u8
    }

    /// Client-side movement prediction needs only the visible buildup.
    pub fn visible_frost(&mut self, amount: u8) {
        self.remainders.cold = u16::from(amount.min(140));
    }

    pub(in crate::life) fn chill(&mut self, burning: bool, powder: bool) -> u8 {
        let leather = self
            .armor
            .iter()
            .flatten()
            .any(|s| matches!(s.id, 298..=301));
        let potion = self.active(Effect::Freezing).is_some();
        if burning || potion && leather {
            self.remainders.cold = 0;
            0
        } else if potion {
            chill(&mut self.remainders.cold, false)
        } else {
            powder_chill(&mut self.remainders.cold, powder && !leather, false)
        }
    }

    pub(super) fn resistance(&mut self, damage: u8) -> u8 {
        if let Some(level) = self.active(Effect::Resistance) {
            resist(damage, level, &mut self.remainders.resistance)
        } else {
            self.remainders.resistance = 0;
            damage
        }
    }

    pub fn jump_level(&self) -> u8 {
        self.active(Effect::JumpBoost)
            .map_or(0, |n| n.saturating_add(1))
    }

    pub fn shell(&mut self, wet: bool) {
        if !wet && self.armor[0].is_some_and(|s| s.id == SHELL && s.valid()) {
            add_effect(
                &mut self.effects,
                Dose {
                    effect: Effect::WaterBreathing,
                    ticks: 200,
                    amplifier: 0,
                    splash: false,
                },
            );
        }
    }

    pub(in crate::life) fn visibility(&self, sneaking: bool) -> f32 {
        if self.active(Effect::Invisibility).is_none() {
            return 1.;
        }
        let pieces = self.armor.iter().flatten().count();
        let range = (pieces as f32 * 0.175).max(0.07);
        if sneaking { range * 0.8 } else { range }
    }
}
