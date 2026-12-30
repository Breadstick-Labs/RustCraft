//! Demand belongs to the listing, while discounts and penalties belong
//! to the customer. Send only the resulting adjustments in draw order.
use super::*;
use crate::alchemy::TIPPED;

pub(super) fn first_input<'a>(
    goods: u16,
    cost: &'a mut Stack,
    ingredient: &'a mut Option<Stack>,
) -> &'a mut Stack {
    // The belt selects the sale by emerald, even where the first
    // payment is actually the raw fish or gravel in the bag.
    match ingredient {
        Some(raw) if !matches!(goods, 403 | TIPPED | 820..=835) => raw,
        _ => cost,
    }
}

impl listings::Listing {
    fn divisor(self, job: Profession) -> i32 {
        if self.cost.id == EMERALD
            && (matches!(
                job,
                Profession::Armorer
                    | Profession::Weaponsmith
                    | Profession::Toolsmith
                    | Profession::Leatherworker
            ) || self.goods.id == 403
                || self.goods.id == 346
                || (820..=835).contains(&self.goods.id))
        {
            5
        } else {
            20
        }
    }
}

impl MarketOffer {
    pub(super) fn priced(mut self, change: i8, hero: u8) -> Self {
        let first = first_input(self.goods.id, &mut self.cost, &mut self.ingredient);
        // Cure gratitude is already included in this buyer's adjustment.
        let discount = Offer::discount(first.count, false, hero);
        let price = i16::from(first.count) + i16::from(change) - i16::from(discount);
        let limit = crate::item(first.id).map_or(1, |i| i.limit);
        first.count = price.clamp(1, i16::from(limit)) as u8;
        self
    }
}

impl Career {
    pub(in crate::life::wildlife::villagers::work) fn refill(&mut self, id: u64, job: Profession) {
        let Some(stock) = self.market_stock(id, job) else {
            return;
        };
        let supply = self.produce.as_mut().unwrap();
        // Claiming a new counter is not a restock. Decay only the rows
        // that have been offered since the last shift, never future tiers.
        if self.demand.is_some() || supply.used().iter().any(|&n| n != 0) {
            let demand = self.demand.get_or_insert_with(Default::default);
            let choices = stock.choices(job);
            for (i, (&used, row)) in supply.used().iter().zip(listings(job)).enumerate() {
                if choices & (1 << i) != 0 {
                    let delta = 2 * i32::from(used) - i32::from(row.limit);
                    demand[i] = demand[i].saturating_add(delta);
                }
            }
        }
        supply.restock();
    }

    pub(in crate::life::wildlife) fn buyer_stock(
        &self,
        id: u64,
        look: Outfit,
        reputation: i32,
    ) -> Option<MarketStock> {
        let mut stock = self.market_stock(id, look.profession)?;
        if reputation == 0
            && self
                .demand
                .as_ref()
                .is_none_or(|d| d.iter().all(|&v| v <= 0))
        {
            return Some(stock);
        }
        let choices = stock.choices(look.profession);
        let mut prices = [0; 10];
        for (i, row) in listings(look.profession).iter().enumerate() {
            if choices & (1 << i) == 0 {
                continue;
            }
            let divisor = row.divisor(look.profession);
            let mut change = -reputation.div_euclid(divisor);
            if let Some(demand) = &self.demand
                && demand[i] > 0
            {
                let base = i32::from(row.first_count(id, i, stock.expanded_draw));
                change += base.saturating_mul(demand[i]) / divisor;
            }
            // Keep the existing wire bounds. Even a one-item base with
            // a Hero discount reaches the largest stack at +65.
            prices[position(choices, i)] = change.clamp(-63, 65) as i8;
        }
        stock.prices = (prices != [0; 10]).then_some(prices);
        Some(stock)
    }
}

pub(super) fn position(choices: u32, row: usize) -> usize {
    (choices & ((1 << row) - 1)).count_ones() as usize
}
