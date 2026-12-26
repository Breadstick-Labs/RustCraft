//! A composter in an emerald market offers two listings per career level.
//! Their identity follows the resident, even across restocks and cures.
use super::*;
use crate::alchemy::{CARROT, Effect, GOLDEN_CARROT};
use crate::orchard::{BEETROOT, POTATO, PUMPKIN_PIE};
use recovery::TraderOffer;

#[derive(Clone, Copy)]
struct Listing {
    cost: Stack,
    goods: Stack,
    limit: u8,
    xp: u8,
}

const fn buy(id: u16, count: u8, limit: u8, xp: u8) -> Listing {
    Listing {
        cost: stack(id, count),
        goods: Stack::one(EMERALD),
        limit,
        xp,
    }
}
const fn sell(id: u16, count: u8, price: u8, limit: u8, xp: u8) -> Listing {
    Listing {
        cost: stack(EMERALD, price),
        goods: stack(id, count),
        limit,
        xp,
    }
}

// Index is the durable stock counter and the corresponding public bit.
const LISTINGS: [Listing; 14] = [
    buy(296, 20, 16, 2),
    buy(POTATO, 26, 16, 2),
    buy(CARROT, 22, 16, 2),
    buy(BEETROOT, 15, 16, 2),
    sell(BREAD, 6, 1, 16, 1),
    buy(86, 6, 12, 10),
    sell(PUMPKIN_PIE, 4, 1, 12, 5),
    sell(260, 4, 1, 16, 5),
    sell(357, 18, 3, 12, 10),
    buy(103, 4, 12, 20),
    sell(354, 1, 1, 12, 15),
    sell(682, 1, 1, 12, 15),
    sell(GOLDEN_CARROT, 3, 3, 12, 30),
    sell(382, 3, 4, 12, 30),
];

fn stew(id: u64) -> Stack {
    let (effect, ticks) = match mix(id ^ 0x10b8_6457_bfe2_023e) % 6 {
        0 => (Effect::NightVision, 100),
        1 => (Effect::JumpBoost, 160),
        2 => (Effect::Weakness, 140),
        3 => (Effect::Blindness, 120),
        4 => (Effect::Poison, 280),
        _ => (Effect::Saturation, 7),
    };
    Stack::stew_with(effect, ticks).expect("farmer stew duration")
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(try_from = "[u8; 14]")]
pub(super) struct Supply([u8; 14]);

impl TryFrom<[u8; 14]> for Supply {
    type Error = &'static str;
    fn try_from(used: [u8; 14]) -> Result<Self, Self::Error> {
        if used
            .into_iter()
            .zip(LISTINGS)
            .any(|(n, listing)| n > listing.limit)
        {
            return Err("invalid farmer stock");
        }
        Ok(Self(used))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FarmerStock {
    pub id: u64,
    level: u8,
    sold_out: u16,
}

impl FarmerStock {
    fn choices(self) -> u16 {
        let draw = mix(self.id ^ 0x5280_ff96_0a42_8d77);
        // Two of five distinct novice listings and two of three apprentice ones.
        let first = draw % 5;
        let other = draw / 5 % 4;
        let second = other + u64::from(other >= first);
        let novice = (1 << first) | (1 << second);
        let apprentice = (0b111 << 5) ^ (1 << (5 + draw / 20 % 3));
        let higher = match self.level {
            1 => return novice,
            2 => 0,
            3 => 0b11,
            4 => 0b1111,
            5 => 0b111111,
            _ => return 0,
        };
        novice | apprentice | (higher << 8)
    }

    pub(in crate::life::wildlife) fn well_formed(self) -> bool {
        self.id != 0 && (1..=5).contains(&self.level) && self.sold_out & !self.choices() == 0
    }

    pub fn valid(self, entities: &[Entity]) -> bool {
        self.well_formed()
            && entities.iter().take(Life::VIEW_LIMIT).any(|e| {
                e.id == self.id
                    && e.health > 0
                    && matches!(e.body, Body::Creature(Creature::Villager))
                    && e.villager()
                        .is_some_and(|look| look.profession == Profession::Farmer)
            })
    }

    /// Holding a requested crop selects it directly. Empty slots browse
    /// requests, emerald slots browse sales. Depleted listings keep their
    /// slot across promotions and when another customer buys the last item.
    pub(in crate::life::wildlife) fn quote(
        self,
        slot: usize,
        hand: Option<Stack>,
        grateful: bool,
    ) -> Option<(usize, TraderOffer)> {
        if slot >= 9 {
            return None;
        }
        let choices = self.choices();
        let mut offers = LISTINGS
            .iter()
            .copied()
            .enumerate()
            .filter(|(i, _)| choices & (1 << i) != 0);
        let sales = hand.is_some_and(|s| s.id == EMERALD);
        let selected = offers
            .clone()
            .find(|(_, listing)| !sales && hand.is_some_and(|s| s.id == listing.cost.id));
        let (i, mut listing) = selected.or_else(|| {
            let mut matching = offers
                .clone()
                .filter(|(_, l)| (l.cost.id == EMERALD) == sales);
            let len = matching.clone().count();
            if len == 0 {
                // Some novices only buy crops.
                offers.next()
            } else if sales {
                // Promotions append sales. Keep each pending order in its slot.
                matching.nth(slot)
            } else {
                matching.nth(slot % len)
            }
        })?;
        if grateful {
            listing.cost.count = listing.cost.count.saturating_sub(1).max(1);
        }
        if listing.goods.id == 682 {
            listing.goods = stew(self.id);
        }
        Some((
            i,
            TraderOffer {
                cost: listing.cost,
                goods: listing.goods,
                stock: listing.limit,
                sold_out: self.sold_out & (1 << i) != 0,
            },
        ))
    }
}

impl Career {
    pub(super) fn update_farm_offers(&mut self, w: &World, job: Profession) {
        // Preserve traded legacy farmers, including the older workbench
        // and pumpkin post. Untraded residents can still change work.
        if !self.traded {
            if job != Profession::Farmer || !w.generator().has_emeralds() {
                self.produce = None;
            } else if let Some(post) = self.site.and_then(|p| w.loaded_block(p)) {
                self.produce = (post.launch_id() == 4289).then(Supply::default);
            }
        }
    }

    pub(in crate::life::wildlife) fn farmer_stock(&self, id: u64) -> Option<FarmerStock> {
        let used = self.produce.as_ref()?.0;
        let level = 1 + PROMOTIONS
            .into_iter()
            .filter(|&min| self.experience >= min)
            .count() as u8;
        let mut stock = FarmerStock {
            id,
            level,
            sold_out: 0,
        };
        for (i, listing) in LISTINGS.into_iter().enumerate() {
            if used[i] >= listing.limit {
                stock.sold_out |= 1 << i;
            }
        }
        stock.sold_out &= stock.choices();
        Some(stock)
    }

    pub(super) fn fill_order(&mut self, index: usize) -> bool {
        self.produce.as_mut().expect("farmer supply").0[index] += 1;
        self.earn(LISTINGS[index].xp)
    }
}

#[cfg(test)]
mod tests;
