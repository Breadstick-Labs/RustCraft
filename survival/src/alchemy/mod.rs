//! A stand progresses once per authoritative game tick. Preserve the
//! original recipe keys and measured doses separately from live effects.
mod formula;
mod launch;
mod recipes;
pub use formula::*;
pub use recipes::brew;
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
    Nausea,
    WaterBreathing,
    NightVision,
    Invisibility,
    JumpBoost,
    Luck,
    Resistance,
    SlowFalling,
    Infested,
    Oozing,
    Weaving,
    WindCharged,
    Freezing,
    Glowing,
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
    /// A replayed launch splash must keep its original penalty. A shorter
    /// reapplication never changes the rule for a dose it cannot replace.
    pub(crate) fn replaces_weakness(self, effects: &[Dose]) -> bool {
        self.effect == Effect::Weakness
            && self.ticks > 0
            && !effects
                .iter()
                .any(|old| old.effect == self.effect && old.ticks >= self.ticks)
    }

    pub(crate) fn pulse(self, interval: u16) -> bool {
        let period = (interval >> self.amplifier.min(15)).max(1);
        self.ticks.is_multiple_of(period)
    }
}

// Keep the measured launch table unchanged. Extend it with the otherwise
// unused low nibble 13, the long duration flag and the splash form.
const BREATHING: &[(u16, u8, u16, u8)] = &[
    (8205, 13, 3600, 0),
    (8269, 13, 9600, 0),
    (16397, 13, 3600, 0),
    (16461, 13, 9600, 0),
];
const AQUATIC: &[(u16, u16, u16)] = &[
    (16, crate::fish::PUFFER, 8205),
    (8205, 289, 16397),
    (8205, 331, 8269),
    (8269, 289, 16461),
    (16397, 331, 16461),
];

pub(crate) fn breathing_bottle(meta: u64) -> bool {
    BREATHING.iter().any(|p| u64::from(p.0) == meta)
}

fn effect_meta(meta: u16) -> Option<(u16, u8, u16, u8)> {
    [launch::EFFECTS, BREATHING].into_iter().find_map(|rows| {
        let idx = rows.binary_search_by_key(&meta, |p| p.0).ok()?;
        Some(rows[idx])
    })
}

/// Recorded launch measurements, including saves with an old bottle in flight.
/// Newly applied effects use Formula::doses for the chosen delivery method.
pub fn dose(meta: u16) -> Option<Dose> {
    let (_, id, ticks, amplifier) = effect_meta(meta)?;
    let effect = match id {
        1 => Effect::Speed,
        2 => Effect::Slowness,
        5 => Effect::Strength,
        6 => Effect::Healing,
        7 => Effect::Harming,
        10 => Effect::Regeneration,
        12 => Effect::FireResistance,
        13 => Effect::WaterBreathing,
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

/// Original metadata-only conversions. Use brew for the live stand.
pub fn mix(bottle: u16, ingredient: u16) -> Option<u16> {
    [launch::BREWS, AQUATIC].into_iter().find_map(|rows| {
        let i = rows
            .binary_search_by_key(&(bottle, ingredient), |p| (p.0, p.1))
            .ok()?;
        Some(rows[i].2)
    })
}

/// The stand accepts all registered bases as well as bottles with a dose.
/// Saved metadata is wider than a recipe key. Never truncate it to fit.
pub(crate) fn bottle_meta(s: Stack) -> Option<u16> {
    if s.id != 373 || s.count != 1 {
        return None;
    }
    let meta = u16::try_from(s.meta).ok()?;
    Formula::read(s)?;
    Some(meta)
}

/// The splash flag also applies to the registered plain water variant.
pub(crate) fn splash_meta(s: Stack) -> Option<u16> {
    bottle_meta(s).filter(|meta| meta & 0x4000 != 0)
}

pub fn throwable(s: Stack) -> bool {
    splash_meta(s).is_some() || s.id == LINGERING && flask(s)
}

/// The body remains understandable to earlier peers. Only a valid
/// one-item payload can extend its appearance and behavior.
pub fn projectile_body(s: Stack) -> Option<u16> {
    if s.count != 1 || !s.valid() {
        return None;
    }
    match s.id {
        TIPPED | SPECTRAL => Some(262),
        ICE_BALL => Some(332),
        BREATH => Some(373),
        _ if throwable(s) => Some(373),
        _ => None,
    }
}

pub fn flask(s: Stack) -> bool {
    s.count == 1 && matches!(s.id, 373 | LINGERING) && Formula::read(s).is_some()
}

pub(crate) fn ingredient(s: Stack) -> bool {
    (s.meta == 0 || s.id == SHELL)
        && s.valid()
        && matches!(
            s.id,
            1 | 30 | 181 | 289 | 331 | 348 | 353 | 370 | 372 | 375
                ..=378
                    | 382
                    | crate::fish::PUFFER
                    | BREATH
                    | GOLDEN_CARROT
                    | FOOT
                    | MEMBRANE
                    | SHELL
                    | ICE_BALL
                    | BREEZE_ROD
        )
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct BrewingStand {
    pub bottles: [Option<Stack>; 3],
    pub ingredient: Option<Stack>,
    pub remaining: u16,
    active_ingredient: Option<u16>,
}

impl BrewingStand {
    pub fn accessible(&self, items: crate::ItemSet) -> bool {
        self.bottles
            .iter()
            .chain([&self.ingredient])
            .flatten()
            .all(|&s| items.allows(s))
            && self
                .products()
                .1
                .into_iter()
                .flatten()
                .all(|s| items.allows(s))
    }

    fn products(&self) -> (Option<u16>, [Option<Stack>; 3]) {
        let reagent = self.ingredient.filter(|s| ingredient(*s)).map(|s| s.id);
        let products = self.bottles.map(|stack| brew(stack?, reagent?));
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
        self.step();
    }

    /// When a stack of dragon's breath is still in the ingredient slot,
    /// return its empty glass bottle to be dropped at the stand.
    pub(crate) fn step(&mut self) -> Option<Stack> {
        // An interrupted batch retains its ingredient identity until the
        // cancellation tick. A replacement can start on the following step.
        if self.remaining == 0 && self.active_ingredient.take().is_some() {
            return None;
        }
        let (reagent, products) = self.products();
        if products.iter().all(Option::is_none)
            || (self.remaining > 0 && self.active_ingredient != reagent)
        {
            self.remaining = 0;
            self.active_ingredient = None;
            return None;
        }
        if self.remaining == 0 {
            self.active_ingredient = reagent;
            self.remaining = 400;
            return None;
        }
        self.remaining -= 1;
        if self.remaining == 0 {
            for (slot, result) in self.bottles.iter_mut().zip(products) {
                if result.is_some() {
                    *slot = result;
                }
            }
            crate::inventory::take_one(&mut self.ingredient);
            self.active_ingredient = None;
            if reagent == Some(BREATH) {
                let bottle = Stack::one(374);
                if self.ingredient.is_some() {
                    return Some(bottle);
                }
                self.ingredient = Some(bottle);
            }
        }
        None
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
