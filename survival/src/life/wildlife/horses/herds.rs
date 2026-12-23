//! Admission paths share one allocation. The entity owns its coat and
//! current hit points. Traits and gear stay keyed by that same identity.
use super::super::{Body, Creature, Life, Mob, Point, World, cell, terrain};
use super::{Coat, Horse, Traits};

impl Life {
    pub(in crate::life) fn horse_arrival(
        &mut self,
        at: Point,
        young: bool,
        coat: Coat,
        traits: Traits,
    ) {
        let body = if young {
            Body::Young(Creature::Horse)
        } else {
            Body::Creature(Creature::Horse)
        };
        self.append_entity(at, body, traits.health);
        self.entities.last_mut().unwrap().fleece = coat.code();
        self.horses.insert(self.next_id, Horse::new(traits));
    }

    pub(in crate::life::wildlife) fn wild_horse(&mut self, at: Point, young: bool, roll: u64) {
        self.horse_arrival(at, young, Coat::wild(roll), Traits::wild(roll));
    }

    /// Reserve adult bodies in stable identity order. Two foals growing
    /// side by side must not both claim the same extra space on one tick.
    pub(in crate::life::wildlife) fn horse_growth(
        &self,
        w: &mut World,
        players: &[super::super::Observer],
    ) -> std::collections::BTreeSet<u64> {
        use super::super::{DAY, active};
        use rustcraft_voxel::machines::PressureBody;
        let mut growing = std::collections::BTreeSet::new();
        if self.horses.is_empty() {
            return growing;
        }
        let mut ready = self
            .entities
            .iter()
            .filter(|e| {
                e.health > 0
                    && matches!(e.body, Body::Young(Creature::Horse))
                    && e.age >= DAY as u32 - 1
            })
            .collect::<Vec<_>>();
        ready.sort_unstable_by_key(|e| e.id);
        for e in ready {
            let adult = Mob::unowned(Creature::Horse, e.at, false);
            let [x, y, z] = cell(e.at);
            if !active(e.at, players)
                && [-1, 1].into_iter().any(|i| {
                    [-1, 1]
                        .into_iter()
                        .any(|j| w.loaded_block([x + i, y, z + j]).is_none())
                })
            {
                continue;
            }
            if self.growth_players.iter().any(|&feet| {
                adult
                    .pressure_body()
                    .overlaps(e.at, PressureBody::Player, feet)
            }) || self.entities.iter().any(|o| {
                o.health > 0
                    && o.id != e.id
                    && o.collision_body().is_some_and(|mut other| {
                        if growing.contains(&o.id) {
                            other.young = false;
                        }
                        adult.overlaps(other)
                    })
            }) || !terrain::fits(w, adult, e.at)
            {
                continue;
            }
            growing.insert(e.id);
        }
        growing
    }
}
