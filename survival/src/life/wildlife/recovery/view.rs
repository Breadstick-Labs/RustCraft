use super::*;

/// Bounded visual hints for the local explorer or a negotiated scene.
/// No private trade histories, owner IDs or item metadata leave the host.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VillageView {
    pub cages: Vec<Cell>,
    pub patients: Vec<Patient>,
    pub grateful: Vec<u64>,
    pub dizzy: Vec<u64>,
    /// A separate negotiated packet keeps the original village layout stable.
    #[serde(skip)]
    pub orders: Vec<villagers::MasonOrders>,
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
        ]
        .iter()
        .all(|&len| len <= Life::VIEW_LIMIT)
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
            if e.zombie_villager().is_some() {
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
        view.orders.sort_unstable_by_key(|o| o.id);
        view
    }
}
