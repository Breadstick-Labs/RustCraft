//! A visitor has two purchases, two specialty offers and five common offers.
//! Its durable identity fixes the board. Only actual sales need save data.
use super::*;
use crate::progress::Mode;
use std::collections::BTreeMap;

mod catalog;
mod drinks;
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

#[derive(Clone, Copy, Debug)]
pub(super) struct Customer {
    pub(super) owner: u64,
    health: u16,
}

fn at_counter(w: &mut World, e: &Entity, feet: Point) -> bool {
    let Some(m) = e.collision_body() else {
        return false;
    };
    let y = e.at[1];
    dist(feet, e.at) <= 16.
        && terrain::surface_contact_read(
            w,
            e.at,
            m.radius(),
            y - 0.001,
            y + 0.001,
            terrain::TerrainRead::Loaded,
        )
        .is_some()
        && !rustcraft_voxel::player::body_contact(e.at, m.radius(), m.height(), |p| {
            w.loaded_block(p).unwrap_or(Block::Stone)
        })
        .water
}

impl Life {
    pub(in crate::life) fn leave_trader(&mut self, owner: u64) {
        self.families.browsing.retain(|_, c| c.owner != owner);
    }

    // The hotbar is the offer window. Keep it open through slot changes,
    // but release the counter as soon as its customer loses the target.
    pub(super) fn refresh_traders(&mut self, w: &mut World, players: &[Observer]) {
        if self.families.browsing.is_empty() {
            return;
        }
        let mut open = std::mem::take(&mut self.families.browsing);
        open.retain(|id, c| {
            let Some(p) = players.iter().find(|p| {
                p.owner == c.owner && p.vulnerable && !p.position_only && p.sleep.is_none()
            }) else {
                return false;
            };
            let Some(i) = self.nearest_animal(w, p.feet, p.eye, p.gaze, None) else {
                return false;
            };
            let e = &self.entities[i];
            if e.health < c.health {
                return false;
            }
            c.health = e.health;
            e.id == *id
                && matches!(e.body, Body::Creature(Creature::WanderingTrader))
                && at_counter(w, e, p.feet)
                && terrain::loaded_line(w, p.eye, above(e.at, 1.))
        });
        self.families.browsing = open;
    }

    pub(super) fn trading_now(&self, id: u64) -> bool {
        self.families.browsing.contains_key(&id)
            || self
                .families
                .markets
                .get(&id)
                .is_some_and(|m| m.pause == self.time)
    }

    // The empty-hand action opens or closes the counter. A second hand
    // only takes its place when it can pay for the selected, stocked row.
    pub(in crate::life) fn trader_payment(
        &self,
        a: &Explorer,
        slot: usize,
        id: u64,
        payment: Stack,
    ) -> bool {
        a.mode != Mode::Creative
            && self
                .families
                .browsing
                .get(&id)
                .is_none_or(|c| c.owner == a.owner)
            && offer(id, slot, 0).is_some_and(|q| {
                payment.covers(q.cost)
                    && self
                        .families
                        .markets
                        .get(&id)
                        .is_none_or(|m| m.used[slot] < q.stock)
            })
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
        let customer = self.families.browsing.get(&e.id);
        if a.mode == Mode::Creative || e.health == 0 || customer.is_some_and(|c| c.owner != a.owner)
        {
            return true;
        }
        let eye = player.map_or_else(|| above(aim.feet, 1.62), |p| p.eye().to_array());
        let Some(hand) = a.held(aim.slot) else {
            if customer.is_some() {
                self.families.browsing.remove(&e.id);
            } else if at_counter(w, e, aim.feet) && terrain::loaded_line(w, eye, above(e.at, 1.)) {
                let (id, health) = (e.id, e.health);
                self.leave_trader(a.owner);
                self.families.browsing.insert(
                    id,
                    Customer {
                        owner: a.owner,
                        health,
                    },
                );
            }
            return true;
        };
        if !hand.covers(quote.cost)
            || self
                .families
                .markets
                .get(&e.id)
                .is_some_and(|m| m.used[aim.slot] >= quote.stock)
        {
            return true;
        }
        if !terrain::clear_line(w, eye, above(e.at, 1.)) {
            return true;
        }
        // Payment may release a slot. Commit the inventory and the shared
        // stock together only if the entire shipment fits.
        if !a.exchange_held(aim.slot, quote.cost.count, |items| {
            items.insert(quote.goods).is_none()
        }) {
            return true;
        }
        a.traded(aim.feet[1]);
        a.journal.use_item(quote.cost.id);
        let market = self.families.markets.entry(e.id).or_default();
        market.used[aim.slot] += 1;
        // Direct payments outside the offer window still pause the party
        // for just one active tick. Failed payments never extend a visit.
        market.pause = self.time.wrapping_add(1);
        let xp = 3 + (mix(e.id ^ self.time.rotate_left(17)) % 4) as u32;
        self.encounter.drop_experience(xp, e.at, self.time);
        true
    }
}

#[cfg(test)]
mod achievement_tests {
    use super::*;
    use crate::progress::Goal as Award;

    #[test]
    fn a_mountain_trade_must_be_paid_in_full_at_the_height_limit() {
        for height in [318.99, 319.] {
            let mut w = World::new(61);
            let mut l = Life::default();
            let mut a = Explorer::default();
            let aim = Aim {
                feet: [0.5, height, 2.5],
                direction: [0., 0., -1.],
                slot: 0,
                hit: None,
                can_place: false,
            };
            l.entity(
                [0.5, height, 0.5],
                Body::Creature(Creature::WanderingTrader),
                20,
            );
            let order = offer(l.next_id, 0, 0).unwrap();
            a.pack.items.belt[0] = Some(Stack::one(1));
            l.trader_use(&mut w, &mut a, aim, 0, None);
            assert!(!a.journal.has(Award::Trade));
            assert!(!a.journal.has(Award::HighTrade));
            a.pack.items.belt[0] = Some(order.cost);
            l.trader_use(&mut w, &mut a, aim, 0, None);
            assert!(a.journal.has(Award::Trade));
            assert_eq!(a.journal.has(Award::HighTrade), height >= 319.);
        }
    }
}
