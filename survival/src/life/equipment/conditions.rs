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

// Legacy saves store [points, ticks] for enchanted apples, including spent
// hearts. A later ordinary apple ages underneath the stronger effect.
#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(try_from = "SavedAbsorption")]
pub(super) struct Absorption {
    points: u8,
    ticks: u16,
    regular_ticks: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedAbsorption {
    points: u8,
    ticks: u16,
    #[serde(default)]
    regular_ticks: u16,
}

impl TryFrom<SavedAbsorption> for Absorption {
    type Error = &'static str;

    fn try_from(saved: SavedAbsorption) -> Result<Self, Self::Error> {
        let SavedAbsorption {
            points,
            ticks,
            regular_ticks,
        } = saved;
        let cap = if ticks > 0 { 16 } else { 4 };
        if points > cap || !(1..=2400).contains(&ticks.max(regular_ticks)) {
            return Err("invalid absorption");
        }
        Ok(Self {
            points,
            ticks,
            regular_ticks,
        })
    }
}

impl Gear {
    pub(in crate::life) fn golden_hearts(&mut self, enchanted: bool) {
        let a = self.absorption.get_or_insert_default();
        if enchanted {
            a.points = 16;
            a.ticks = 2400;
            a.regular_ticks = 0;
        } else {
            a.points = a.points.max(4);
            a.regular_ticks = 2400;
        }
    }

    pub fn absorption(&self) -> u8 {
        self.absorption.map_or(0, |a| a.points)
    }

    pub fn absorption_ticks(&self) -> u16 {
        self.absorption.map_or(0, |a| {
            if a.ticks > 0 {
                a.ticks
            } else {
                a.regular_ticks
            }
        })
    }

    pub(in crate::life) fn absorption_label(&self) -> &'static str {
        if self.absorption.is_some_and(|a| a.ticks > 0) {
            "Absorption IV"
        } else {
            "Absorption"
        }
    }

    pub(in crate::life) fn spend_absorption(&mut self, damage: u8) -> u8 {
        let Some(a) = &mut self.absorption else {
            return damage;
        };
        let paid = damage.min(a.points);
        a.points -= paid;
        damage - paid
    }

    pub(super) fn age(&mut self) {
        if let Some(a) = &mut self.absorption {
            a.ticks = a.ticks.saturating_sub(1);
            a.regular_ticks = a.regular_ticks.saturating_sub(1);
            if a.ticks == 0 {
                a.points = a.points.min(4);
            }
            if a.points == 0 || (a.ticks == 0 && a.regular_ticks == 0) {
                self.absorption = None;
            }
        }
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
        self.absorption = None;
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

#[cfg(test)]
mod absorption_tests {
    use super::*;
    use serde_json::{from_value, json, to_value};

    fn fortified() -> Explorer {
        let mut a = Explorer::default();
        a.pack.items.belt[0] = Some(Stack::one(701));
        a.consume_meal(0, 701, 64);
        assert_eq!(a.pack.items.belt[0], None);
        assert_eq!(a.gear.active(Effect::Regeneration), Some(1));
        assert_eq!(a.gear.active(Effect::Resistance), Some(0));
        assert_eq!(a.gear.active(Effect::FireResistance), Some(0));
        assert_eq!((a.gear.absorption(), a.gear.absorption_ticks()), (16, 2400));
        assert!(a.condition_label().unwrap().contains("Absorption IV 120s"));
        a
    }

    #[test]
    fn starvation_spends_absorption_before_health_and_bypasses_resistance() {
        for (difficulty, floor) in [
            (Difficulty::Normal, 1),
            (Difficulty::Peaceful, 10),
            (Difficulty::Easy, 10),
            (Difficulty::Hard, 0),
        ] {
            let mut a = fortified();
            a.vitals.food = 0;
            a.vitals.saturation = 0.;
            let (mut world, mut life) = (World::new(64), Life::default());
            life.rules.difficulty = difficulty;
            life.rules.natural_regeneration = false;
            for tick in 1..=37 * 80 {
                life.time += 1;
                life.tick_actor(&mut world, &mut a, [8.5, 116., 10.5], false);
                let pulses = (tick / 80) as u8;
                let shield = 16u8.saturating_sub(pulses);
                let health = 20u8.saturating_sub(pulses.saturating_sub(16)).max(floor);
                assert_eq!(
                    (a.gear.absorption(), a.vitals.health),
                    (shield, health),
                    "{difficulty:?} tick {tick}"
                );
                if tick == 79 {
                    a = from_value(to_value(&a).unwrap()).unwrap();
                }
            }
            assert_eq!(a.journal.deaths, u32::from(floor == 0));
        }
    }

    #[test]
    fn absorption_is_spent_after_resistance_and_never_refills_on_reload() {
        let mut a = fortified();
        a.hurt(5, 0, false);
        assert_eq!((a.vitals.health, a.gear.absorption()), (20, 12));
        a.gear = from_value(to_value(&a.gear).unwrap()).unwrap();
        assert_eq!(a.gear.absorption(), 12);
        assert_eq!(a.gear.spend_absorption(15), 3);
        a.gear = from_value(to_value(&a.gear).unwrap()).unwrap();
        assert_eq!(a.gear.absorption(), 0);
        assert_eq!(a.gear.spend_absorption(1), 1);
        a.gear.golden_hearts(true);
        assert_eq!(a.gear.absorption(), 16);
        a.pack.items.belt[0] = Some(Stack::one(335));
        a.consume_meal(0, 335, 64);
        assert_eq!((a.gear.absorption(), a.gear.absorption_ticks()), (0, 0));
        assert!(a.condition_label().is_none());
    }

    #[test]
    fn overlapping_apples_preserve_spent_hearts_and_count_down_both_ranks() {
        let mut a = fortified();
        let mut saved = to_value(&a.gear).unwrap();
        saved["absorption"] = json!([2, 9]);
        a.gear = from_value(saved.clone()).unwrap();
        assert_eq!(a.gear.absorption(), 2);
        assert!(a.condition_label().unwrap().contains("Absorption IV 1s"));

        a.pack.items.belt[0] = Some(Stack::one(322));
        a.consume_meal(0, 322, 64);
        assert_eq!((a.gear.absorption(), a.gear.absorption_ticks()), (4, 9));
        a.gear.spend_absorption(1);
        a.gear = from_value(to_value(&a.gear).unwrap()).unwrap();
        for _ in 0..9 {
            a.gear.age();
        }
        assert_eq!((a.gear.absorption(), a.gear.absorption_ticks()), (3, 2391));
        assert!(a.condition_label().unwrap().contains("Absorption 120s"));
        a.gear.golden_hearts(false);
        assert_eq!((a.gear.absorption(), a.gear.absorption_ticks()), (4, 2400));
        a.gear.spend_absorption(4);
        a.gear.age();
        assert_eq!(a.gear.absorption_ticks(), 0);
        for invalid in [[5, 0, 10], [1, 0, 2401], [0, 0, 0]] {
            saved["absorption"] = json!(invalid);
            assert!(from_value::<Gear>(saved.clone()).is_err());
        }
    }

    #[test]
    fn absorption_expires_even_without_other_doses_and_checks_saved_bounds() {
        let mut a = fortified();
        for _ in 0..2399 {
            a.gear.age();
        }
        assert_eq!((a.gear.absorption(), a.gear.absorption_ticks()), (16, 1));
        assert!(a.condition_label().unwrap().contains("Absorption IV 1s"));
        assert_eq!(a.gear.active(Effect::Regeneration), None);
        a.gear.effects.clear();
        let mut saved = to_value(&a.gear).unwrap();
        a.gear.age();
        assert_eq!((a.gear.absorption(), a.gear.absorption_ticks()), (0, 0));
        assert!(a.condition_label().is_none());
        saved.as_object_mut().unwrap().remove("absorption").unwrap();
        let old = from_value::<Gear>(saved.clone()).unwrap();
        assert_eq!((old.absorption(), old.absorption_ticks()), (0, 0));
        for invalid in [[17, 2400], [1, 2401], [1, 0]] {
            saved["absorption"] = json!(invalid);
            assert!(from_value::<Gear>(saved.clone()).is_err());
        }
    }
}
