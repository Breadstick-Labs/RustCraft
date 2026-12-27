//! Extra resource orders are independent of the ordinary clay and brick supply.
//! The customer selects one only by holding the requested raw material.
use super::*;

const SUPPLIES: [u8; 4] = [16, 16, 16, 12];

/// Public availability only. Experience, stock counts and discounts stay local.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MasonOrders {
    pub id: u64,
    open: u8,
}

fn index(hand: Stack) -> Option<usize> {
    match (hand.id, hand.meta) {
        (161, 0..=2) => Some(hand.meta as usize),
        (560, 0) => Some(3),
        _ => None,
    }
}

// Pick two distinct listings from each tier. Three of seven journeyman
// listings are raw stone, and one of 33 expert listings is quartz.
// Stable resident IDs preserve orders across restocks, cures and saves.
pub(super) fn stone_draw(id: u64) -> u8 {
    let draw = mix(id ^ 0xa67a_9e04_e351_8f41);
    let first = draw % 7;
    let other = (draw / 7) % 6;
    let second = other + u64::from(other >= first);
    (1 << first) | (1 << second) | if mix(draw) % 33 < 2 { 128 } else { 0 }
}

fn choices(id: u64) -> u8 {
    let draw = stone_draw(id);
    (draw & 7) | ((draw >> 7) << 3)
}

impl MasonOrders {
    pub fn valid(self, entities: &[crate::life::ActorView]) -> bool {
        self.open != 0
            && self.open & !choices(self.id) == 0
            && entities.iter().any(|e| {
                e.id == self.id
                    && matches!(e.body, Body::Creature(Creature::Villager))
                    && e.villager()
                        .is_some_and(|look| look.profession == Profession::Mason)
            })
    }

    fn request(self, hand: Stack) -> Option<Stack> {
        let i = index(hand)?;
        (self.open & (1 << i) != 0).then_some(Stack {
            count: if i == 3 { 12 } else { 16 },
            ..hand
        })
    }
}

impl Profession {
    /// Use the same quote before and during an exchange. The ordinary pair
    /// remains the default for empty hands, other materials and currency.
    pub fn offer_with_orders(
        self,
        hand: Option<Stack>,
        orders: Option<MasonOrders>,
        emeralds: bool,
        sold_out: bool,
    ) -> Option<Offer> {
        let mut offer = self.offer_for(hand)?;
        if self == Self::Mason
            && emeralds
            && let (Some(hand), Some(orders)) = (hand, orders)
            && let Some(request) = orders.request(hand)
        {
            offer.buys = request;
        } else if sold_out {
            return None;
        }
        Some(offer)
    }
}

impl Career {
    pub(in crate::life::wildlife) fn orders(&self, id: u64) -> Option<MasonOrders> {
        if self.produce.is_some() || self.experience < 70 {
            return None;
        }
        let mut open = choices(id) & if self.experience < 150 { 7 } else { 15 };
        for (i, limit) in SUPPLIES.into_iter().enumerate() {
            if self.filled[i] >= limit {
                open &= !(1 << i);
            }
        }
        (open != 0).then_some(MasonOrders { id, open })
    }

    pub(super) fn record(&mut self, payment: Stack) {
        if let Some(i) = index(payment) {
            self.filled[i] += 1;
        } else {
            self.used += 1;
        }
    }
}

#[cfg(test)]
mod tests;
