//! Launch-era brewing. A stand progresses once per authoritative game tick.
mod launch;
#[cfg(test)]
mod validation;
use crate::Stack;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Effect {
    Speed,
    Slowness,
    Strength,
    Healing,
    Harming,
    Regeneration,
    FireResistance,
    Weakness,
    Poison,
    Hunger,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dose {
    pub effect: Effect,
    pub ticks: u16,
    pub amplifier: u8,
    pub splash: bool,
}

/// Keep a shorter, stronger effect in front of any weaker dose that will
/// outlast it. The original clock keeps running while the dose is covered.
pub(crate) fn add_effect(effects: &mut Vec<Dose>, dose: Dose) {
    if dose.ticks == 0
        || effects.iter().any(|old| {
            old.effect == dose.effect && old.amplifier >= dose.amplifier && old.ticks >= dose.ticks
        })
    {
        return;
    }
    effects.retain(|old| {
        old.effect != dose.effect || old.amplifier > dose.amplifier || old.ticks > dose.ticks
    });
    let index = effects
        .iter()
        .position(|old| old.effect == dose.effect && old.amplifier < dose.amplifier)
        .unwrap_or(effects.len());
    effects.insert(index, dose);
}

pub(crate) fn active_effects(effects: &[Dose]) -> impl Iterator<Item = &Dose> {
    effects.iter().enumerate().filter_map(|(i, dose)| {
        (dose.ticks > 0
            && !effects[..i]
                .iter()
                .any(|old| old.effect == dose.effect && old.ticks > 0))
        .then_some(dose)
    })
}

pub(crate) fn age_effects(effects: &mut Vec<Dose>) {
    effects.retain_mut(|dose| {
        dose.ticks = dose.ticks.saturating_sub(1);
        dose.ticks > 0
    });
}

impl Dose {
    pub(crate) fn pulse(self, interval: u16) -> bool {
        let period = (interval >> self.amplifier.min(15)).max(1);
        self.ticks.is_multiple_of(period)
    }
}

pub fn dose(meta: u16) -> Option<Dose> {
    let idx = launch::EFFECTS.binary_search_by_key(&meta, |p| p.0).ok()?;
    let (_, id, ticks, amplifier) = launch::EFFECTS[idx];
    let effect = match id {
        1 => Effect::Speed,
        2 => Effect::Slowness,
        5 => Effect::Strength,
        6 => Effect::Healing,
        7 => Effect::Harming,
        10 => Effect::Regeneration,
        12 => Effect::FireResistance,
        18 => Effect::Weakness,
        19 => Effect::Poison,
        _ => return None,
    };
    Some(Dose {
        effect,
        ticks,
        amplifier,
        splash: meta & 0x4000 != 0,
    })
}

pub fn mix(bottle: u16, ingredient: u16) -> Option<u16> {
    let i = launch::BREWS
        .binary_search_by_key(&(bottle, ingredient), |p| (p.0, p.1))
        .ok()?;
    Some(launch::BREWS[i].2)
}

/// The stand accepts all registered bases as well as bottles with a dose.
/// Saved metadata is wider than a recipe key. Never truncate it to fit.
pub(crate) fn bottle_meta(s: Stack) -> Option<u16> {
    if s.id != 373 || s.count != 1 {
        return None;
    }
    let meta = u16::try_from(s.meta).ok()?;
    launch::EFFECTS.binary_search_by_key(&meta, |b| b.0).ok()?;
    Some(meta)
}

/// The splash flag also applies to the registered plain water variant.
pub(crate) fn splash_meta(s: Stack) -> Option<u16> {
    bottle_meta(s).filter(|meta| meta & 0x4000 != 0)
}

pub(crate) fn ingredient(s: Stack) -> bool {
    s.meta == 0 && s.valid() && launch::BREWS.iter().any(|&(_, id, _)| id == s.id)
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct BrewingStand {
    pub bottles: [Option<Stack>; 3],
    pub ingredient: Option<Stack>,
    pub remaining: u16,
    active_ingredient: Option<u16>,
}

impl BrewingStand {
    fn products(&self) -> (Option<u16>, [Option<u16>; 3]) {
        let reagent = self
            .ingredient
            .filter(|s| s.meta == 0 && s.valid())
            .map(|s| s.id);
        let products = self
            .bottles
            .map(|stack| mix(bottle_meta(stack?)?, reagent?));
        (reagent, products)
    }

    /// Number of bottles that would change with the current ingredient.
    pub fn brewable_bottles(&self) -> usize {
        self.products().1.iter().flatten().count()
    }

    /// An atomic compatible swap keeps the batch. Two separate gestures
    /// cannot carry work across a missing reagent or an empty stand, even
    /// when both arrive in one host tick.
    pub(crate) fn contents_changed(&mut self) {
        if self.remaining > 0 {
            let (reagent, products) = self.products();
            if self.active_ingredient != reagent || products.iter().all(Option::is_none) {
                self.remaining = 0;
            }
        }
    }

    pub fn tick(&mut self) {
        // An interrupted batch retains its ingredient identity until the
        // cancellation tick. A replacement can start on the following step.
        if self.remaining == 0 && self.active_ingredient.take().is_some() {
            return;
        }
        let (reagent, products) = self.products();
        if products.iter().all(Option::is_none)
            || (self.remaining > 0 && self.active_ingredient != reagent)
        {
            self.remaining = 0;
            self.active_ingredient = None;
            return;
        }
        if self.remaining == 0 {
            self.active_ingredient = reagent;
            self.remaining = 400;
            return;
        }
        self.remaining -= 1;
        if self.remaining == 0 {
            for (b, result) in self.bottles.iter_mut().zip(products) {
                if let (Some(stack), Some(meta)) = (b, result) {
                    stack.meta = u64::from(meta)
                }
            }
            crate::inventory::take_one(&mut self.ingredient);
            self.active_ingredient = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn brew_awkward_then_healing_then_splash() {
        let mut b = BrewingStand {
            bottles: [Some(Stack::one(373)), Some(Stack::one(373)), None],
            ..Default::default()
        };
        for ingredient in [372, 382, 289] {
            b.ingredient = Some(Stack::one(ingredient));
            for _ in 0..=400 {
                b.tick()
            }
            assert!(b.ingredient.is_none());
        }
        let a = b.bottles[0].unwrap().meta;
        assert_eq!(b.bottles[1].unwrap().meta, a);
        let actual = dose(a as u16).unwrap();
        assert_eq!(actual.effect, Effect::Healing);
        assert!(actual.splash);
    }
    #[test]
    fn release_bottles_are_reachable_from_water() {
        let mut seen = std::collections::BTreeSet::from([0]);
        loop {
            let before = seen.len();
            for &(a, _, b) in launch::BREWS {
                if seen.contains(&a) {
                    seen.insert(b);
                }
            }
            if seen.len() == before {
                break;
            }
        }
        assert_eq!(seen.len(), 69);
        assert_eq!(launch::BREWS.len(), 156);
    }
}
