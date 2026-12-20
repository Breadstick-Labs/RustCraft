//! A batch belongs to the stand. Rearranging the wells cannot create fuel
//! or transfer a partly completed batch to a different reagent.
use super::{BREATH, brew, flask, ingredient};
use crate::{ItemSet, Stack, inventory::take_one, item};
use serde::{Deserialize, Serialize};

mod storage;

pub const BREW_TICKS: u16 = 400;
pub const BREWS_PER_POWDER: u8 = 20;
pub(crate) const GLASS: u16 = 374;
pub(crate) const POWDER: u16 = 377;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BrewFuel {
    pub powder: Option<Stack>,
    pub charges: u8,
}

pub(crate) fn powder(s: Stack) -> bool {
    s.id == POWDER && s.meta == 0 && s.valid()
}

/// Glass can be stacked in a pack. Each well holds at most one.
pub(crate) fn holder(s: Stack) -> bool {
    flask(s) || (s.id == GLASS && s.meta == 0 && s.valid())
}

impl BrewFuel {
    pub fn valid(self) -> bool {
        self.charges <= BREWS_PER_POWDER && self.powder.is_none_or(powder)
    }

    pub fn ready(self) -> bool {
        self.valid() && (self.charges != 0 || self.powder.is_some())
    }

    fn spend(&mut self) -> bool {
        if !self.ready() {
            return false;
        }
        // Keep powder available for withdrawal until a recipe can start.
        if self.charges == 0 {
            take_one(&mut self.powder);
            self.charges = BREWS_PER_POWDER;
        }
        self.charges -= 1;
        true
    }
}

pub(crate) struct Batch {
    pub remainder: Option<Stack>,
}

#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct BrewingStand {
    pub bottles: [Option<Stack>; 3],
    pub ingredient: Option<Stack>,
    pub remaining: u16,
    pub(super) active_ingredient: Option<u16>,
    pub fuel: BrewFuel,
}

impl BrewingStand {
    pub(crate) fn slot(&mut self, index: u8) -> Option<&mut Option<Stack>> {
        match index {
            0..=2 => Some(&mut self.bottles[usize::from(index)]),
            3 => Some(&mut self.ingredient),
            4 => Some(&mut self.fuel.powder),
            _ => None,
        }
    }

    pub fn occupancy(&self) -> u8 {
        self.bottles
            .iter()
            .enumerate()
            .fold(0, |mask, (i, well)| mask | (u8::from(well.is_some()) << i))
    }

    pub fn contents(&self) -> impl Iterator<Item = Stack> {
        self.bottles
            .into_iter()
            .chain([self.ingredient, self.fuel.powder])
            .flatten()
    }

    /// Fullness is relative to the stack size of each item. One potion
    /// fills a whole slot, one empty glass bottle contributes only 1/64.
    pub fn signal(&self) -> u8 {
        let units = self
            .contents()
            .filter_map(|s| {
                let limit = u16::from(item(s.id)?.limit);
                (limit != 0).then(|| 64 * u16::from(s.count).min(limit) / limit)
            })
            .sum::<u16>();
        if units == 0 {
            0
        } else {
            (1 + units * 14 / (5 * 64)) as u8
        }
    }

    pub fn accessible(&self, items: ItemSet) -> bool {
        self.contents().all(|s| items.allows(s))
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
        self.advance()?.remainder
    }

    pub(crate) fn advance(&mut self) -> Option<Batch> {
        // An interrupted batch retains its ingredient identity until the
        // cancellation tick. A replacement can start on the following step.
        if self.remaining == 0 && (self.active_ingredient.take().is_some() || !self.fuel.ready()) {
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
            if self.fuel.spend() {
                self.active_ingredient = reagent;
                self.remaining = BREW_TICKS;
            }
            return None;
        }
        self.remaining -= 1;
        if self.remaining == 0 {
            for (slot, result) in self.bottles.iter_mut().zip(products) {
                if result.is_some() {
                    *slot = result;
                }
            }
            take_one(&mut self.ingredient);
            self.active_ingredient = None;
            if reagent == Some(BREATH) {
                let bottle = Stack::one(GLASS);
                if self.ingredient.is_some() {
                    return Some(Batch {
                        remainder: Some(bottle),
                    });
                }
                self.ingredient = Some(bottle);
            }
            return Some(Batch { remainder: None });
        }
        None
    }
}
