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

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct BrewingStand {
    pub bottles: [Option<Stack>; 3],
    pub ingredient: Option<Stack>,
    pub remaining: u16,
    active_ingredient: Option<u16>,
}

impl BrewingStand {
    pub fn tick(&mut self) {
        let reagent = self.ingredient.filter(|s| s.count > 0).map(|s| s.id);
        let products = self.bottles.map(|stack| {
            stack
                .filter(|s| s.id == 373 && s.count == 1)
                .and_then(|s| mix(s.meta as u16, reagent?))
        });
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
