//! Dedicated food posts keep their offers across restocks and cures.
//! Only their career level and sold-out slots travel to the client.
use super::*;
use crate::Inventory;

mod listings;
use listings::listings;
#[cfg(test)]
mod tests;

// Keep the original array shape for farmer saves. Each profession has a
// distinct array length so a counter cannot silently change its meaning.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
enum Counters {
    Farmer([u8; 14]),
    Butcher([u8; 11]),
    Fisherman([u8; 12]),
    Cleric([u8; 2]),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(try_from = "Counters")]
pub(super) struct Supply(Counters);

impl Supply {
    fn job(&self) -> Profession {
        match self.0 {
            Counters::Farmer(_) => Profession::Farmer,
            Counters::Butcher(_) => Profession::Butcher,
            Counters::Fisherman(_) => Profession::Fisherman,
            Counters::Cleric(_) => Profession::Cleric,
        }
    }

    fn used(&self) -> &[u8] {
        match &self.0 {
            Counters::Farmer(n) => n,
            Counters::Butcher(n) => n,
            Counters::Fisherman(n) => n,
            Counters::Cleric(n) => n,
        }
    }

    fn used_mut(&mut self) -> &mut [u8] {
        match &mut self.0 {
            Counters::Farmer(n) => n,
            Counters::Butcher(n) => n,
            Counters::Fisherman(n) => n,
            Counters::Cleric(n) => n,
        }
    }

    pub(super) fn restock(&mut self) {
        self.used_mut().fill(0);
    }
}

impl TryFrom<Counters> for Supply {
    type Error = &'static str;
    fn try_from(value: Counters) -> Result<Self, Self::Error> {
        let supply = Self(value);
        if supply
            .used()
            .iter()
            .zip(listings(supply.job()))
            .any(|(&n, l)| n > l.limit)
        {
            return Err("invalid food market stock");
        }
        Ok(supply)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketStock {
    pub id: u64,
    level: u8,
    sold_out: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarketOffer {
    pub cost: Stack,
    pub goods: Stack,
    pub ingredient: Option<Stack>,
    pub stock: u8,
    pub sold_out: bool,
}

impl MarketOffer {
    /// An emerald selects a sale. Cooking also draws raw fish from the
    /// customer's own belt and bag. Apply nothing until all goods fit.
    pub fn exchange(self, items: &Inventory, slot: usize) -> Option<Inventory> {
        let hand = (*items.belt.get(slot)?)?;
        if self.sold_out
            || !hand.valid()
            || !hand.matches(self.cost)
            || hand.count < self.cost.count
        {
            return None;
        }
        let mut result = items.clone();
        for _ in 0..self.cost.count {
            consume(&mut result.belt[slot]);
        }
        if let Some(mut needed) = self.ingredient {
            // Prefer a stack we can finish. Otherwise a partial withdrawal
            // from a larger stack can leave no room for the cooked fish.
            if let Some(held) = result.belt.iter_mut().chain(&mut result.bag).find(|slot| {
                slot.is_some_and(|s| s.valid() && s.matches(needed) && s.count <= needed.count)
            }) {
                needed.count -= held.take()?.count;
            }
            for held in result.belt.iter_mut().chain(&mut result.bag) {
                if needed.count == 0 {
                    break;
                }
                if let Some(s) = held
                    && s.valid()
                    && s.matches(needed)
                {
                    let take = s.count.min(needed.count);
                    s.count -= take;
                    needed.count -= take;
                    if s.count == 0 {
                        *held = None;
                    }
                }
            }
            if needed.count > 0 {
                return None;
            }
        }
        result.insert(self.goods).is_none().then_some(result)
    }
}

impl MarketStock {
    fn choices(self, job: Profession) -> u16 {
        if !(1..=5).contains(&self.level) {
            return 0;
        }
        // Two distinct listings from the novice and apprentice pools.
        // Preserve the established draw sequence for farmers.
        let (salt, count, higher) = match job {
            Profession::Farmer => (0x5280_ff96_0a42_8d77, 5u64, [0, 0, 2, 4, 6]),
            Profession::Butcher => (0x1a1e_5de0_2456_020a, 4, [0, 0, 2, 3, 4]),
            Profession::Fisherman => (0x6965_8343_f26b_f5b7, 4, [0, 0, 2, 3, 5]),
            Profession::Cleric => return 0b11,
            _ => return 0,
        };
        let draw = mix(self.id ^ salt);
        let first = draw % count;
        let other = draw / count % (count - 1);
        let second = other + u64::from(other >= first);
        let novice = (1 << first) | (1 << second);
        if self.level == 1 {
            return novice;
        }
        let excluded = draw / (count * (count - 1)) % 3;
        let apprentice = (0b111 ^ (1 << excluded)) << count;
        let unlocked = higher[usize::from(self.level - 1)];
        novice | apprentice | (((1u16 << unlocked) - 1) << (count + 3))
    }

    fn fits(self, job: Profession) -> bool {
        let choices = self.choices(job);
        self.id != 0 && choices != 0 && self.sold_out & !choices == 0
    }

    pub(in crate::life::wildlife) fn well_formed(self) -> bool {
        [
            Profession::Farmer,
            Profession::Fisherman,
            Profession::Butcher,
            Profession::Cleric,
        ]
        .into_iter()
        .any(|job| self.fits(job))
    }

    pub fn valid(self, entities: &[Entity]) -> bool {
        entities.iter().take(Life::VIEW_LIMIT).any(|e| {
            e.id == self.id
                && e.health > 0
                && matches!(e.body, Body::Creature(Creature::Villager))
                && e.villager().is_some_and(|look| self.fits(look.profession))
        })
    }

    /// Holding a requested item selects it directly. Empty slots browse
    /// requests, emerald slots browse sales. Keep the depleted listings
    /// stable when another customer takes the last item.
    pub(in crate::life::wildlife) fn quote(
        self,
        look: Outfit,
        slot: usize,
        hand: Option<Stack>,
        grateful: bool,
    ) -> Option<(usize, MarketOffer)> {
        if slot >= 9 || !self.fits(look.profession) {
            return None;
        }
        let choices = self.choices(look.profession);
        let mut offers = listings::offers(look, self.id, grateful, self.sold_out)
            .filter(|(i, _)| choices & (1 << i) != 0);
        let sales = hand.is_some_and(|s| s.id == EMERALD);
        offers
            .clone()
            .find(|(_, l)| !sales && hand.is_some_and(|s| s.id == l.cost.id))
            .or_else(|| {
                let mut matching = offers
                    .clone()
                    .filter(|(_, l)| (l.cost.id == EMERALD) == sales);
                let len = matching.clone().count();
                if len == 0 {
                    offers.next()
                } else if sales && look.profession != Profession::Cleric {
                    // A promotion appends sales. Never wrap an earlier order
                    // onto different goods when a second customer levels us up.
                    matching.nth(slot)
                } else {
                    matching.nth(slot % len)
                }
            })
    }
}

impl Career {
    pub(super) fn update_market(&mut self, w: &World, job: Profession) {
        // Traded legacy residents keep their original offers. Combined
        // posts and nugget economies retain the basic shop.
        if !self.traded {
            if !w.generator().has_emeralds() || listings(job).is_empty() {
                self.produce = None;
            } else if let Some(post) = self.site.and_then(|p| w.loaded_block(p)) {
                self.produce = match (job, post.launch_id()) {
                    (Profession::Cleric, 117) => Some(Supply(Counters::Cleric([0; 2]))),
                    (Profession::Farmer, 4289) => Some(Supply(Counters::Farmer([0; 14]))),
                    (Profession::Butcher, 4295) => Some(Supply(Counters::Butcher([0; 11]))),
                    (Profession::Fisherman, 4250) => Some(Supply(Counters::Fisherman([0; 12]))),
                    _ => None,
                };
            }
        }
    }

    pub(in crate::life::wildlife) fn market_stock(
        &self,
        id: u64,
        job: Profession,
    ) -> Option<MarketStock> {
        let supply = self.produce.as_ref().filter(|s| s.job() == job)?;
        let level = 1 + PROMOTIONS
            .into_iter()
            .filter(|&min| self.experience >= min)
            .count() as u8;
        let mut stock = MarketStock {
            id,
            level,
            sold_out: 0,
        };
        for (i, (&used, listing)) in supply.used().iter().zip(listings(job)).enumerate() {
            if used >= listing.limit {
                stock.sold_out |= 1 << i;
            }
        }
        stock.sold_out &= stock.choices(job);
        Some(stock)
    }

    pub(super) fn fill_order(&mut self, index: usize) -> bool {
        let supply = self.produce.as_mut().expect("food market supply");
        let xp = listings(supply.job())[index].xp;
        supply.used_mut()[index] += 1;
        self.earn(xp)
    }
}
