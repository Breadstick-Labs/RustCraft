//! A visitor has two purchases, two specialty offers and five common offers.
//! Its durable identity fixes the board. Only actual sales need save data.
use super::*;
use crate::progress::Mode;
use std::collections::BTreeMap;

mod catalog;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TraderOffer {
    pub cost: Stack,
    pub goods: Stack,
    /// Maximum transactions before this slot closes for the entire visit.
    pub stock: u8,
    pub sold_out: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Market {
    used: [u8; 9],
    pause: u64,
}

impl Market {
    pub(super) fn sold_out(&self, id: u64) -> u16 {
        let mut mask = 0;
        for (slot, &used) in self.used.iter().enumerate() {
            if used > 0 && used >= catalog::quote(id, slot).stock {
                mask |= 1 << slot;
            }
        }
        mask
    }
}

pub(super) fn read_markets<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<BTreeMap<u64, Market>, D::Error> {
    let markets = BTreeMap::<u64, Market>::deserialize(d)?;
    for (&id, market) in &markets {
        if id == 0
            || market
                .used
                .iter()
                .enumerate()
                .any(|(slot, &used)| used > 0 && used > catalog::quote(id, slot).stock)
        {
            return Err(serde::de::Error::custom("invalid trader stock"));
        }
    }
    Ok(markets)
}

pub(super) fn offer(id: u64, slot: usize, sold_out: u16) -> Option<TraderOffer> {
    if slot >= 9 || id == 0 || sold_out >= 512 {
        return None;
    }
    let mut o = catalog::quote(id, slot);
    o.sold_out = sold_out & (1 << slot) != 0;
    Some(o)
}

impl Life {
    pub(super) fn trading_now(&self, id: u64) -> bool {
        self.families
            .markets
            .get(&id)
            .is_some_and(|m| m.pause == self.time)
    }

    pub(in crate::life) fn trader_use(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        index: usize,
        player: Option<&Player>,
    ) -> bool {
        let e = &self.entities[index];
        if !matches!(e.body, Body::Creature(Creature::WanderingTrader)) {
            return false;
        }
        let Some(quote) = offer(e.id, aim.slot, 0) else {
            return true;
        };
        let Some(hand) = a.pack.items.belt[aim.slot] else {
            return true;
        };
        if a.mode == Mode::Creative
            || e.health == 0
            || !hand.valid()
            || hand.id != quote.cost.id
            || hand.meta != quote.cost.meta
            || hand.count < quote.cost.count
            || self
                .families
                .markets
                .get(&e.id)
                .is_some_and(|m| m.used[aim.slot] >= quote.stock)
        {
            return true;
        }
        let eye = player.map_or_else(|| above(aim.feet, 1.62), |p| p.eye().to_array());
        if !terrain::clear_line(w, eye, above(e.at, 1.)) {
            return true;
        }
        // Payment may release a slot. Commit the inventory and the shared
        // stock together only if the entire shipment fits.
        let mut items = a.pack.items.clone();
        for _ in 0..quote.cost.count {
            consume(&mut items.belt[aim.slot]);
        }
        if items.insert(quote.goods).is_some() {
            return true;
        }
        a.pack.items = items;
        a.journal.use_item(quote.cost.id);
        let market = self.families.markets.entry(e.id).or_default();
        market.used[aim.slot] += 1;
        // Use is instantaneous. Even simultaneous buyers pause the party
        // for just one active tick. Failed payments never extend a visit.
        market.pause = self.time.wrapping_add(1);
        let xp = 3 + (mix(e.id ^ self.time.rotate_left(17)) % 4) as u32;
        self.encounter.drop_experience(xp, e.at, self.time);
        true
    }
}
