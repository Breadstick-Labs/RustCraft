use super::*;

/// Bounded visual hints for the local explorer or a multiplayer scene.
/// Visible samples include their appearance, never owner IDs or cargo.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VillageView {
    pub cages: Vec<Cell>,
    pub patients: Vec<Patient>,
    pub grateful: Vec<u64>,
    pub dizzy: Vec<u64>,
    pub orders: Vec<villagers::MasonOrders>,
    #[serde(default)]
    pub traders: Vec<TraderStock>,
    #[serde(default)]
    pub names: Vec<(u64, String)>,
    #[serde(default)]
    pub allay_items: Vec<(u64, Stack)>,
    #[serde(default)]
    pub wolf_armor: Vec<(u64, Stack)>,
    #[serde(default)]
    // Historical field name and wire layout. The resident's appearance
    // identifies the profession for all three dedicated food posts.
    pub farmers: Vec<villagers::MarketStock>,
}

/// One bit per hotbar slot. Offers themselves are reconstructed locally.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraderStock {
    pub id: u64,
    pub sold_out: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Patient {
    pub id: u64,
    pub weak: bool,
    pub remaining: u16,
    /// Weapon, helmet, chest, legs and boots. Zero denotes an empty slot.
    pub gear: [u16; 5],
}

impl VillageView {
    pub fn wolf_armor(&self, id: u64) -> Option<Stack> {
        let i = self
            .wolf_armor
            .binary_search_by_key(&id, |entry| entry.0)
            .ok()?;
        Some(self.wolf_armor[i].1)
    }
    pub fn allay_item(&self, id: u64) -> Option<Stack> {
        let i = self.allay_items.binary_search_by_key(&id, |s| s.0).ok()?;
        Some(self.allay_items[i].1)
    }

    pub fn name_for(&self, id: u64) -> Option<&str> {
        let index = self.names.binary_search_by_key(&id, |p| p.0).ok()?;
        Some(&self.names[index].1)
    }

    /// Zero-based hotbar slots 0–1 are purchases, 2–3 specialty sales and
    /// 4–8 common sales. A missing visitor row never implies fresh stock.
    pub fn trader_offer(&self, e: &Entity, slot: usize) -> Option<TraderOffer> {
        if e.health == 0 || !matches!(e.body, Body::Creature(Creature::WanderingTrader)) {
            return None;
        }
        let i = self.traders.binary_search_by_key(&e.id, |t| t.id).ok()?;
        trader::offer(e.id, slot, self.traders[i].sold_out)
    }

    pub fn market_offer(
        &self,
        e: &Entity,
        slot: usize,
        hand: Option<Stack>,
    ) -> Option<villagers::MarketOffer> {
        let i = self.farmers.binary_search_by_key(&e.id, |t| t.id).ok()?;
        let stock = self.farmers[i];
        if !stock.valid(std::slice::from_ref(e)) {
            return None;
        }
        stock
            .quote(e.villager()?, slot, hand, self.grateful.contains(&e.id))
            .map(|(_, q)| q)
    }

    pub fn orders_for(&self, id: u64) -> Option<villagers::MasonOrders> {
        self.orders.iter().find(|o| o.id == id).copied()
    }

    pub fn patient(&self, id: u64) -> Option<&Patient> {
        self.patients.iter().find(|p| p.id == id)
    }

    pub fn valid(&self) -> bool {
        [
            self.cages.len(),
            self.patients.len(),
            self.grateful.len(),
            self.dizzy.len(),
            self.orders.len(),
            self.farmers.len(),
            self.traders.len(),
            self.names.len(),
            self.allay_items.len(),
            self.wolf_armor.len(),
        ]
        .iter()
        .all(|&len| len <= Life::VIEW_LIMIT)
            && self
                .names
                .iter()
                .all(|(id, text)| *id != 0 && TagName::new(text).is_some())
            && self
                .allay_items
                .iter()
                .all(|(id, s)| *id != 0 && s.count == 1 && s.valid())
            && self.allay_items.windows(2).all(|p| p[0].0 < p[1].0)
            && self
                .wolf_armor
                .iter()
                .all(|(id, s)| *id != 0 && s.id == 703 && s.valid())
            && self.wolf_armor.windows(2).all(|p| p[0].0 < p[1].0)
            && self.names.windows(2).all(|p| p[0].0 < p[1].0)
            && self.farmers.iter().all(|s| s.well_formed())
            && self.farmers.windows(2).all(|p| p[0].id < p[1].id)
            && self.traders.iter().all(|o| o.id != 0 && o.sold_out < 512)
            && self.traders.windows(2).all(|p| p[0].id < p[1].id)
            && self.patients.iter().all(|p| {
                p.remaining <= 6000
                    && p.gear
                        .iter()
                        .enumerate()
                        .all(|(slot, &id)| id == 0 || gear::slot(id) == Some(slot))
            })
    }
}

impl Life {
    pub fn village_view(&self, feet: Point, owner: u64, entities: &[Entity]) -> VillageView {
        let mut view = VillageView::default();
        let x = cell(feet)[0];
        view.cages.extend(
            self.recovery
                .cages
                .range(
                    [x.saturating_sub(17), i32::MIN, i32::MIN]
                        ..=[x.saturating_add(17), i32::MAX, i32::MAX],
                )
                .copied()
                .filter(|&p| dist(center(p), feet) < 16. * 16.)
                .take(Life::VIEW_LIMIT),
        );
        for e in entities.iter().take(Life::VIEW_LIMIT) {
            if e.can_be_named()
                && let Some(text) = self.names.get(&e.id)
            {
                view.names.push((e.id, text.clone()));
            }
            if e.health > 0
                && matches!(e.body, Body::Creature(Creature::Allay))
                && let Some(sample) = self.allay_sample(e.id)
            {
                view.allay_items.push((e.id, sample));
            } else if e.health > 0
                && matches!(e.body, Body::Creature(Creature::Wolf))
                && let Some(&armor) = self.alchemy.wolf_armor.get(&e.id)
            {
                view.wolf_armor.push((e.id, armor));
            } else if e.health > 0 && matches!(e.body, Body::Creature(Creature::WanderingTrader)) {
                view.traders.push(TraderStock {
                    id: e.id,
                    sold_out: self
                        .families
                        .markets
                        .get(&e.id)
                        .map_or(0, |m| m.sold_out(e.id)),
                });
            } else if e.zombie_villager().is_some() {
                let p = self.recovery.patients.get(&e.id);
                view.patients.push(Patient {
                    id: e.id,
                    weak: self.alchemy.weak(e.id),
                    remaining: p.and_then(|p| p.cure.as_ref()).map_or(0, |c| c.left),
                    gear: p.map_or([0; 5], |p| p.gear.ids()),
                });
            } else if let Some(look) = e.villager() {
                if look.profession == Profession::Mason
                    && let Some(orders) = self.careers.get(&e.id).and_then(|c| c.orders(e.id))
                {
                    view.orders.push(orders);
                }
                if e.health > 0
                    && matches!(e.body, Body::Creature(Creature::Villager))
                    && let Some(stock) = self
                        .careers
                        .get(&e.id)
                        .and_then(|c| c.market_stock(e.id, look.profession))
                {
                    view.farmers.push(stock);
                }
                if self.recovery.grateful(e.id, owner) {
                    view.grateful.push(e.id);
                }
                if self
                    .recovery
                    .dizzy
                    .get(&e.id)
                    .is_some_and(|&t| t > self.time)
                {
                    view.dizzy.push(e.id);
                }
            }
        }
        view.names.sort_unstable_by_key(|p| p.0);
        view.allay_items.sort_unstable_by_key(|p| p.0);
        view.wolf_armor.sort_unstable_by_key(|p| p.0);
        view.farmers.sort_unstable_by_key(|s| s.id);
        view.orders.sort_unstable_by_key(|o| o.id);
        view.traders.sort_unstable_by_key(|t| t.id);
        view
    }
}
