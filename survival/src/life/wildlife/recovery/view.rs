use super::*;

/// Bounded visual hints for the local explorer or a multiplayer scene.
/// Visible samples include their appearance, never owner IDs or cargo.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VillageView {
    pub cages: Vec<Cell>,
    #[serde(default)]
    pub assigned_cages: Vec<(Cell, u16)>,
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
    pub fox_items: Vec<(u64, Stack)>,
    #[serde(default)]
    pub wolf_armor: Vec<(u64, Stack)>,
    #[serde(default)]
    // Historical field name and wire layout. The resident's appearance
    // identifies the profession for all three dedicated food posts.
    pub farmers: Vec<villagers::MarketStock>,
    /// Sorted carrier, fallback hand mesh and enchanted slots (hand first).
    #[serde(default)]
    pub equipment: Vec<(u64, u16, u8)>,
    /// Personal village discount, zero when the effect is absent.
    #[serde(default)]
    pub hero_level: u8,
    /// Sorted by visible carrier. Each entry is helmet through boots,
    /// with zero for both absent and undecorated pieces.
    #[serde(default)]
    pub armor_trims: Vec<(u64, [u16; 4])>,
}

/// One bit per hotbar slot. Offers themselves are reconstructed locally.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraderStock {
    pub id: u64,
    pub sold_out: u16,
    /// None when free, otherwise whether the viewer is the customer.
    #[serde(default)]
    pub browsing: Option<bool>,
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
    pub fn dragon_cage(&self, p: Cell) -> bool {
        self.assigned_cages
            .binary_search(&(p, crate::eggs::DRAGON))
            .is_ok()
    }

    pub fn assigned_egg(&self, at: Cell) -> Option<crate::eggs::Egg> {
        let i = self
            .assigned_cages
            .binary_search_by_key(&at, |entry| entry.0)
            .ok()?;
        crate::eggs::from_meta(self.assigned_cages[i].1.into()).filter(|egg| egg.shared_cage())
    }

    pub fn trims_for(&self, id: u64) -> [u16; 4] {
        self.armor_trims
            .binary_search_by_key(&id, |row| row.0)
            .map_or([0; 4], |i| self.armor_trims[i].1)
    }

    pub fn equipment_for(&self, id: u64) -> (u16, u8) {
        self.equipment
            .binary_search_by_key(&id, |row| row.0)
            .map_or((0, 0), |i| {
                let (_, hand, sheen) = self.equipment[i];
                (hand, sheen)
            })
    }

    pub fn wolf_armor(&self, id: u64) -> Option<Stack> {
        let i = self
            .wolf_armor
            .binary_search_by_key(&id, |entry| entry.0)
            .ok()?;
        Some(self.wolf_armor[i].1)
    }
    pub fn fox_item(&self, id: u64) -> Option<Stack> {
        let i = self.fox_items.binary_search_by_key(&id, |s| s.0).ok()?;
        Some(self.fox_items[i].1)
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
        self.market_offer_with_stance(e, slot, hand, false)
    }

    /// Sneaking selects sale ten on a full board while holding emeralds
    /// in the last physical slot. All other quotes stay put.
    pub fn market_offer_with_stance(
        &self,
        e: &Entity,
        slot: usize,
        hand: Option<Stack>,
        sneaking: bool,
    ) -> Option<villagers::MarketOffer> {
        let i = self.farmers.binary_search_by_key(&e.id, |t| t.id).ok()?;
        let stock = self.farmers[i];
        if !stock.valid(std::slice::from_ref(e)) {
            return None;
        }
        stock
            .quote_with_hero(e.villager()?, slot, hand, self.hero_level, sneaking)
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
            self.assigned_cages.len(),
            self.patients.len(),
            self.grateful.len(),
            self.dizzy.len(),
            self.orders.len(),
            self.farmers.len(),
            self.traders.len(),
            self.names.len(),
            self.fox_items.len(),
            self.allay_items.len(),
            self.wolf_armor.len(),
            self.equipment.len(),
            self.armor_trims.len(),
        ]
        .iter()
        .all(|&len| len <= Life::VIEW_LIMIT)
            && self.hero_level <= 5
            && self
                .assigned_cages
                .windows(2)
                .all(|pair| pair[0].0 < pair[1].0)
            && self.assigned_cages.iter().all(|&(p, meta)| {
                crate::life::saved_cell(p[1])
                    && (meta == crate::eggs::DRAGON
                        || crate::eggs::from_meta(meta.into()).is_some_and(|e| e.shared_cage()))
            })
            && self.armor_trims.windows(2).all(|p| p[0].0 < p[1].0)
            && self.armor_trims.iter().all(|&(id, words)| {
                id != 0
                    && words != [0; 4]
                    && words.iter().enumerate().all(|(slot, &word)| {
                        let (piece, style) = crate::trim::worn_piece(word);
                        word == 0 || (style.is_some() && gear::slot(piece) == Some(slot + 1))
                    })
            })
            && self.equipment.windows(2).all(|p| p[0].0 < p[1].0)
            && self.equipment.iter().all(|&(id, hand, sheen)| {
                id != 0
                    && (hand != 0 || sheen != 0)
                    && sheen < 32
                    && matches!(hand, 0 | 1 | 256..=258 | 267..=279 | 283..=286 | 663..=667 | 678)
            })
            && self
                .names
                .iter()
                .all(|(id, text)| *id != 0 && TagName::new(text).is_some())
            && self
                .allay_items
                .iter()
                .all(|(id, s)| *id != 0 && s.count == 1 && s.valid())
            && self
                .fox_items
                .iter()
                .all(|(id, s)| *id != 0 && s.count == 1 && s.valid())
            && self.fox_items.windows(2).all(|p| p[0].0 < p[1].0)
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
            && self
                .traders
                .iter()
                .filter(|t| t.browsing == Some(true))
                .count()
                <= 1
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
        let mut view = VillageView {
            hero_level: self.relics.hero_level(owner),
            ..VillageView::default()
        };
        let x = cell(feet)[0];
        view.assigned_cages.extend(
            self.spawner_ticks
                .range(
                    [x.saturating_sub(17), i32::MIN, i32::MIN]
                        ..=[x.saturating_add(17), i32::MAX, i32::MAX],
                )
                .filter_map(|(&p, count)| match count {
                    crate::life::wildlife::spawners::Countdown::Assigned { egg, .. } => {
                        Some((p, *egg))
                    }
                    _ => None,
                })
                .filter(|&(p, _)| super::super::spawners::in_range(p, feet))
                .take(Life::VIEW_LIMIT),
        );
        view.cages.extend(
            self.recovery
                .cages
                .range(
                    [x.saturating_sub(17), i32::MIN, i32::MIN]
                        ..=[x.saturating_add(17), i32::MAX, i32::MAX],
                )
                .copied()
                .filter(|&p| super::super::spawners::in_range(p, feet))
                .take(Life::VIEW_LIMIT),
        );
        for e in entities.iter().take(Life::VIEW_LIMIT) {
            if e.health > 0 && matches!(e.body, Body::Creature(_) | Body::Young(_)) {
                let patient = e.zombie_villager().is_some();
                let gear = if patient {
                    self.recovery.patients.get(&e.id).map(|p| &p.gear)
                } else {
                    self.recovery.scavengers.get(&e.id)
                };
                if let Some(gear) = gear {
                    let (hand, sheen) = gear.appearance(!patient && e.weapon() == Weapon::Bare);
                    if (hand, sheen) != (0, 0) {
                        view.equipment.push((e.id, hand, sheen));
                    }
                    let trims = gear.trims();
                    if trims != [0; 4] {
                        view.armor_trims.push((e.id, trims));
                    }
                }
            }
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
                && matches!(
                    e.body,
                    Body::Creature(Creature::Fox) | Body::Young(Creature::Fox)
                )
                && let Some(item) = self.carried(e)
            {
                view.fox_items.push((e.id, item));
            } else if e.health > 0
                && matches!(e.body, Body::Creature(Creature::Wolf))
                && let Some(&armor) = self.alchemy.wolf_armor.get(&e.id)
            {
                view.wolf_armor.push((e.id, armor));
            } else if e.health > 0 && matches!(e.body, Body::Creature(Creature::WanderingTrader)) {
                view.traders.push(TraderStock {
                    browsing: self.families.browsing.get(&e.id).map(|c| c.owner == owner),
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
                    && let Some(stock) = self.careers.get(&e.id).and_then(|c| {
                        c.buyer_stock(e.id, look, self.recovery.reputation(e.id, owner, self.time))
                    })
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
        view.armor_trims.sort_unstable_by_key(|p| p.0);
        view.equipment.sort_unstable_by_key(|p| p.0);
        view.names.sort_unstable_by_key(|p| p.0);
        view.fox_items.sort_unstable_by_key(|p| p.0);
        view.allay_items.sort_unstable_by_key(|p| p.0);
        view.wolf_armor.sort_unstable_by_key(|p| p.0);
        view.farmers.sort_unstable_by_key(|s| s.id);
        view.orders.sort_unstable_by_key(|o| o.id);
        view.traders.sort_unstable_by_key(|t| t.id);
        view
    }
}
