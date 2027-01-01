//! Dedicated posts keep their offers across restocks and cures.
//! Clients reconstruct the board from the career level, draw variant and sold-out slots.
use super::*;
use crate::Inventory;

mod listings;
mod prices;
use listings::listings;
#[cfg(test)]
mod tests;

// Keep the original food and cleric arrays readable. New rows use a named
// field so two jobs with the same number of offers cannot share stock.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Counters {
    Farmer([u8; 14]),
    Butcher([u8; 11]),
    Fisherman([u8; 12]),
    OriginalCleric([u8; 2]),
    Cleric {
        #[serde(deserialize_with = "read_cleric_stock")]
        cleric: [u8; 11],
    },
    Armorer {
        armorer: [u8; 18],
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        expanded: bool,
    },
    Toolsmith {
        toolsmith: [u8; 16],
    },
    Fletcher {
        fletcher: [u8; 12],
    },
    Librarian {
        librarian: [u8; 15],
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        expanded: bool,
    },
    Cartographer {
        #[serde(deserialize_with = "read_chart_stock")]
        cartographer: [u8; 10],
    },
    // Keep the old board and depleted banners for established customers.
    // A new resident draws from thirteen possible rows, ten at most active.
    RegionalCartographer {
        cartographer: [u8; 13],
    },
    Leatherworker {
        leatherworker: [u8; 12],
    },
    Mason {
        mason: [u8; 16],
    },
    Shepherd {
        shepherd: [u8; 16],
    },
    Weaponsmith {
        weaponsmith: [u8; 9],
    },
}

// Only the added master's bottle starts at full stock.
fn read_cleric_stock<'de, D: serde::Deserializer<'de>>(de: D) -> Result<[u8; 11], D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Saved {
        Current([u8; 11]),
        Earlier([u8; 10]),
    }
    Ok(match Saved::deserialize(de)? {
        Saved::Current(stock) => stock,
        Saved::Earlier(old) => {
            let mut stock = [0; 11];
            stock[..10].copy_from_slice(&old);
            stock
        }
    })
}

// Preserve the first six trade positions, including depleted offers.
// Only accept the two actual array lengths. The new four rows start fresh.
fn read_chart_stock<'de, D: serde::Deserializer<'de>>(de: D) -> Result<[u8; 10], D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Saved {
        Current([u8; 10]),
        Earlier([u8; 6]),
    }
    Ok(match Saved::deserialize(de)? {
        Saved::Current(stock) => stock,
        Saved::Earlier(old) => {
            let mut stock = [0; 10];
            stock[..6].copy_from_slice(&old);
            stock
        }
    })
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
            Counters::Cleric { .. } | Counters::OriginalCleric(_) => Profession::Cleric,
            Counters::Armorer { .. } => Profession::Armorer,
            Counters::Toolsmith { .. } => Profession::Toolsmith,
            Counters::Fletcher { .. } => Profession::Fletcher,
            Counters::Librarian { .. } => Profession::Librarian,
            Counters::Cartographer { .. } | Counters::RegionalCartographer { .. } => {
                Profession::Cartographer
            }
            Counters::Leatherworker { .. } => Profession::Leatherworker,
            Counters::Mason { .. } => Profession::Mason,
            Counters::Shepherd { .. } => Profession::Shepherd,
            Counters::Weaponsmith { .. } => Profession::Weaponsmith,
        }
    }

    fn used(&self) -> &[u8] {
        match &self.0 {
            Counters::Farmer(n) => n,
            Counters::Butcher(n) => n,
            Counters::Fisherman(n) => n,
            Counters::OriginalCleric(n) => n,
            Counters::Cleric { cleric } => cleric,
            Counters::Armorer { armorer, .. } => armorer,
            Counters::Toolsmith { toolsmith } => toolsmith,
            Counters::Fletcher { fletcher } => fletcher,
            Counters::Librarian { librarian, .. } => librarian,
            Counters::Cartographer { cartographer } => cartographer,
            Counters::RegionalCartographer { cartographer } => cartographer,
            Counters::Leatherworker { leatherworker } => leatherworker,
            Counters::Mason { mason } => mason,
            Counters::Shepherd { shepherd } => shepherd,
            Counters::Weaponsmith { weaponsmith } => weaponsmith,
        }
    }

    fn used_mut(&mut self) -> &mut [u8] {
        match &mut self.0 {
            Counters::Farmer(n) => n,
            Counters::Butcher(n) => n,
            Counters::Fisherman(n) => n,
            Counters::OriginalCleric(n) => n,
            Counters::Cleric { cleric } => cleric,
            Counters::Armorer { armorer, .. } => armorer,
            Counters::Toolsmith { toolsmith } => toolsmith,
            Counters::Fletcher { fletcher } => fletcher,
            Counters::Librarian { librarian, .. } => librarian,
            Counters::Cartographer { cartographer } => cartographer,
            Counters::RegionalCartographer { cartographer } => cartographer,
            Counters::Leatherworker { leatherworker } => leatherworker,
            Counters::Mason { mason } => mason,
            Counters::Shepherd { shepherd } => shepherd,
            Counters::Weaponsmith { weaponsmith } => weaponsmith,
        }
    }

    pub(super) fn restock(&mut self) {
        self.used_mut().fill(0);
    }
}

impl TryFrom<Counters> for Supply {
    type Error = &'static str;
    fn try_from(value: Counters) -> Result<Self, Self::Error> {
        let supply = match value {
            Counters::OriginalCleric(pair) => {
                let mut cleric = [0; 11];
                cleric[..2].copy_from_slice(&pair);
                Self(Counters::Cleric { cleric })
            }
            other => Self(other),
        };
        if supply
            .used()
            .iter()
            .zip(listings(supply.job()))
            .any(|(&n, l)| n > l.limit)
        {
            return Err("invalid market stock");
        }
        Ok(supply)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketStock {
    pub id: u64,
    level: u8,
    sold_out: u16,
    // Compact frames keep the same positional bit. The job determines
    // whether to expand armor, map or enchanted book sales.
    #[serde(default, rename = "expanded_armorer")]
    expanded_draw: bool,
    #[serde(default)]
    prices: Option<[i8; 10]>,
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
    /// Keep saved rows and hotbar positions stable in worlds without landmarks.
    /// The ordinary blank map still works there.
    pub fn available_in(self, generator: rustcraft_voxel::Generator) -> bool {
        generator.has_landmarks() || self.goods.explorer_landmark().is_none()
    }

    /// An emerald selects a sale. Draw the second stack from
    /// the customer's belt and bag. Apply nothing until all goods fit.
    pub fn exchange(self, items: &Inventory, slot: usize) -> Option<Inventory> {
        let hand = (*items.belt.get(slot)?)?;
        if self.sold_out || !hand.covers(self.cost) {
            return None;
        }
        let mut result = items.clone();
        for _ in 0..self.cost.count {
            consume(&mut result.belt[slot]);
        }
        self.deliver(&mut result).then_some(result)
    }

    /// A price can be paid from the offhand only when the selected slot
    /// is empty. That slot remains available for the goods, even if the
    /// payment leaves change in the offhand.
    pub fn payable(self, items: &Inventory, slot: usize, offhand: Option<Stack>) -> bool {
        match items.belt.get(slot) {
            Some(None) => {
                !self.sold_out
                    && offhand.is_some_and(|s| s.covers(self.cost))
                    && self.deliver(&mut items.clone())
            }
            Some(Some(_)) => self.exchange(items, slot).is_some(),
            None => false,
        }
    }

    pub(super) fn deliver(self, result: &mut Inventory) -> bool {
        if let Some(mut needed) = self.ingredient {
            // Prefer a stack we can finish. Otherwise a partial withdrawal
            // from a larger stack can leave no room for the result.
            if let Some(held) = result.belt.iter_mut().chain(&mut result.bag).find(|slot| {
                slot.is_some_and(|s| s.valid() && s.matches(needed) && s.count <= needed.count)
            }) {
                needed.count -= held.take().unwrap().count;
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
                return false;
            }
        }
        result.insert(self.goods).is_none()
    }
}

fn sold_bit(job: Profession, choices: u32, row: usize) -> u16 {
    if job == Profession::Armorer {
        1 << prices::position(choices, row)
    } else {
        1 << row
    }
}

impl MarketStock {
    fn choices(self, job: Profession) -> u32 {
        if !(1..=5).contains(&self.level) {
            return 0;
        }
        // Two distinct listings from the novice and apprentice pools.
        // Preserve the established draw sequence for farmers.
        let (salt, count, higher) = match job {
            Profession::Farmer => (0x5280_ff96_0a42_8d77, 5u64, [0, 0, 2, 4, 6]),
            Profession::Butcher => (0x1a1e_5de0_2456_020a, 4, [0, 0, 2, 3, 4]),
            Profession::Fisherman => (0x6965_8343_f26b_f5b7, 4, [0, 0, 2, 3, 5]),
            Profession::Librarian => return listings::lectern(self.id, self.level).into(),
            Profession::Weaponsmith => return listings::grindstone(self.id, self.level).into(),
            Profession::Cartographer if self.expanded_draw => {
                return listings::guild::regional(self.id, self.level);
            }
            Profession::Mason | Profession::Shepherd | Profession::Cartographer => {
                return listings::guild::draw(job, self.id, self.level);
            }
            _ => return listings::forge::draw(job, self.id, self.level, self.expanded_draw),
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
        novice | apprentice | (((1u32 << unlocked) - 1) << (count + 3))
    }

    // Send the variant only when it changes a currently visible row.
    fn alternative(self, job: Profession) -> bool {
        match job {
            Profession::Armorer => {
                (3..=5).contains(&self.level)
                    && listings::forge::draw(job, self.id, self.level, true)
                        != listings::forge::draw(job, self.id, self.level, false)
            }
            Profession::Cartographer => (2..=5).contains(&self.level),
            // The four lectern tiers can each omit their book sale.
            Profession::Librarian => {
                self.choices(job) & ((1 << 1) | (1 << 4) | (1 << 7) | (1 << 10)) != 0
            }
            _ => false,
        }
    }

    fn fits(self, job: Profession) -> bool {
        if self.expanded_draw && !self.alternative(job) {
            return false;
        }
        let choices = self.choices(job);
        // Armorers have eighteen possible rows but at most ten actual
        // offers. Send only the chosen rows in their stable promotion order.
        let mask = if job == Profession::Armorer {
            (1 << choices.count_ones()) - 1
        } else {
            choices
        };
        self.id != 0
            && choices != 0
            && u32::from(self.sold_out) & !mask == 0
            && self.prices.is_none_or(|d| {
                d != [0; 10]
                    && d.iter().enumerate().all(|(n, &v)| {
                        v == 0 || n < choices.count_ones() as usize && (-63..=65).contains(&v)
                    })
            })
    }

    pub(in crate::life::wildlife) fn well_formed(self) -> bool {
        [
            Profession::Farmer,
            Profession::Fisherman,
            Profession::Butcher,
            Profession::Cleric,
            Profession::Armorer,
            Profession::Toolsmith,
            Profession::Fletcher,
            Profession::Librarian,
            Profession::Cartographer,
            Profession::Leatherworker,
            Profession::Mason,
            Profession::Shepherd,
            Profession::Weaponsmith,
        ]
        .into_iter()
        .any(|job| self.fits(job))
    }

    pub fn valid(self, entities: &[crate::life::ActorView]) -> bool {
        entities
            .iter()
            .take(Life::VIEW_LIMIT)
            .any(|e| self.matches_trader(e))
    }

    pub(in crate::life::wildlife) fn matches_trader(self, e: &crate::life::Actor) -> bool {
        e.id == self.id
            && e.health > 0
            && matches!(e.body, Body::Creature(Creature::Villager))
            && e.villager().is_some_and(|look| self.fits(look.profession))
    }

    /// Holding a requested item selects it directly. Empty slots browse
    /// requests, emerald slots browse sales. Keep the depleted listings
    /// stable when another customer takes the last item.
    #[cfg(test)]
    pub(in crate::life::wildlife) fn quote(
        self,
        look: Outfit,
        slot: usize,
        hand: Option<Stack>,
    ) -> Option<(usize, MarketOffer)> {
        self.quote_with_hero(look, slot, hand, 0, false)
    }

    pub(in crate::life::wildlife) fn quote_with_hero(
        self,
        look: Outfit,
        slot: usize,
        hand: Option<Stack>,
        hero: u8,
        sneaking: bool,
    ) -> Option<(usize, MarketOffer)> {
        if slot >= 9 || !self.fits(look.profession) {
            return None;
        }
        let choices = self.choices(look.profession);
        let mut offers =
            listings::offers(look, self.id, self.sold_out, choices, self.expanded_draw);
        let sales = hand.is_some_and(|s| s.id == EMERALD);
        offers
            .clone()
            .find(|(_, l)| !sales && hand.is_some_and(|s| s.matches(l.cost)))
            .or_else(|| {
                let mut matching = offers
                    .clone()
                    .filter(|(_, l)| (l.cost.id == EMERALD) == sales);
                let len = matching.clone().count();
                if (len == 0 && !sales || len == 10 && sales) && offers.clone().count() == 10 {
                    // On the all-sale board even an empty slot previews the
                    // same piece it will select once filled with emeralds.
                    // Never substitute a cheaper piece for a blocked sale.
                    offers.nth(if slot == 8 && sneaking { 9 } else { slot })
                } else if len == 0 {
                    offers.next()
                } else if sales && look.profession == Profession::Cleric && slot >= len {
                    // Unused old brewing stand slots still buy redstone.
                    matching.next()
                } else if sales {
                    // A promotion appends sales. Never wrap an earlier order
                    // onto different goods when a second customer levels us up.
                    matching.nth(slot)
                } else {
                    matching.nth(slot % len)
                }
            })
            .map(|(i, offer)| {
                let change = self.prices.map_or(0, |d| d[prices::position(choices, i)]);
                (i, offer.priced(change, hero))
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
                    (Profession::Cleric, 117) => Some(Supply(Counters::Cleric { cleric: [0; 11] })),
                    (Profession::Armorer, 4294) => {
                        if self.produce.as_ref().is_some_and(|s| s.job() == job) {
                            return;
                        }
                        Some(Supply(Counters::Armorer {
                            armorer: [0; 18],
                            expanded: true,
                        }))
                    }
                    (Profession::Toolsmith, 4300) => {
                        Some(Supply(Counters::Toolsmith { toolsmith: [0; 16] }))
                    }
                    (Profession::Fletcher, 4292) => {
                        Some(Supply(Counters::Fletcher { fletcher: [0; 12] }))
                    }
                    (Profession::Librarian, 4290) => Some(Supply(Counters::Librarian {
                        librarian: [0; 15],
                        expanded: true,
                    })),
                    (Profession::Cartographer, 4291) => {
                        Some(Supply(Counters::RegionalCartographer {
                            cartographer: [0; 13],
                        }))
                    }
                    (Profession::Leatherworker, 118) => Some(Supply(Counters::Leatherworker {
                        leatherworker: [0; 12],
                    })),
                    (Profession::Mason, 149) => Some(Supply(Counters::Mason { mason: [0; 16] })),
                    (Profession::Shepherd, 4293) => {
                        Some(Supply(Counters::Shepherd { shepherd: [0; 16] }))
                    }
                    (Profession::Weaponsmith, 4299) => Some(Supply(Counters::Weaponsmith {
                        weaponsmith: [0; 9],
                    })),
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
            expanded_draw: false,
            prices: None,
        };
        stock.expanded_draw = matches!(
            supply.0,
            Counters::Armorer { expanded: true, .. }
                | Counters::RegionalCartographer { .. }
                | Counters::Librarian { expanded: true, .. }
        ) && stock.alternative(job);
        let choices = stock.choices(job);
        for (i, (&used, listing)) in supply.used().iter().zip(listings(job)).enumerate() {
            if choices & (1 << i) != 0 && used >= listing.limit {
                stock.sold_out |= sold_bit(job, choices, i);
            }
        }
        Some(stock)
    }

    pub(super) fn fill_order(&mut self, index: usize) -> bool {
        let supply = self.produce.as_mut().expect("market supply");
        let xp = listings(supply.job())[index].xp;
        supply.used_mut()[index] += 1;
        self.earn(xp)
    }
}
