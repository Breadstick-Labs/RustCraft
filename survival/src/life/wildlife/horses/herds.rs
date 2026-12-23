//! Admission paths share one allocation. The entity owns its coat and
//! current hit points. Traits and gear stay keyed by that same identity.
use super::super::{Block, Body, Creature, Life, Mob, Point, World, cell, dist, mix, terrain};
use super::{Coat, Herd, Horse, Traits};
use rustcraft_voxel::climate::Biome;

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

    /// Reserve a whole herd together. A narrow patch cannot spawn isolated
    /// individuals, and a full pasture must not consume the whole mob budget.
    pub(in crate::life::wildlife) fn horse_herd(&mut self, w: &mut World, feet: Point, roll: u64) {
        let herd = Herd::new(roll);
        if !self.rules.spawn_animals
            || self.night()
            || self.entities.len() + usize::from(herd.size) > 256
            || self.entities.iter().any(|e| {
                e.health > 0
                    && matches!(
                        e.body,
                        Body::Creature(Creature::Horse) | Body::Young(Creature::Horse)
                    )
                    && dist(e.at, feet) < 48. * 48.
            })
        {
            return;
        }
        let [px, _, pz] = cell(feet);
        let axis = |draw: u64| (10 + (draw % 5) as i32) * if draw & 8 == 0 { 1 } else { -1 };
        let x = px + axis(mix(roll ^ 0x91ea_4fc2));
        let z = pz + axis(mix(roll ^ 0x72c3_1795));
        let sky = (self.daylight() * 15.).round() as u8;
        let mut seats = Vec::with_capacity(usize::from(herd.size));
        // Two-block spacing always clears the largest adult body. Use
        // actual terrain and lighting, including edits, at every site.
        for [dx, dz] in [
            [0, 0],
            [2, 0],
            [0, 2],
            [-2, 0],
            [0, -2],
            [2, 2],
            [-2, -2],
            [-2, 2],
            [2, -2],
        ] {
            let (x, z) = (x + dx, z + dz);
            let column = w.surface(x, z);
            if !matches!(column.biome, Biome::Plains | Biome::Savanna) {
                continue;
            }
            let Some(floor) = ((column.height - 5).max(w.min_y() + 1)
                ..=(column.height + 8).min(w.max_y() - 2))
                .rev()
                .find(|&y| {
                    let block = w.get(x, y, z);
                    block.is_fluid() || block.is_solid()
                })
            else {
                continue;
            };
            let p = [x, floor + 1, z];
            if w.get(x, floor, z) != Block::Grass || w.light_at(p, sky) < 9 {
                continue;
            }
            let Some(at) = terrain::spawn_point(w, p, Creature::Horse) else {
                continue;
            };
            if self.spawn_room(w, Mob::unowned(Creature::Horse, at, false)) {
                seats.push(at);
                if seats.len() == usize::from(herd.size) {
                    for (i, at) in seats.into_iter().enumerate() {
                        let member = mix(roll ^ (i as u64 + 1).rotate_left(27));
                        let (coat, young) = herd.member(member);
                        self.horse_arrival(at, young, coat, Traits::wild(member));
                    }
                    return;
                }
            }
        }
    }
}

impl Life {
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
