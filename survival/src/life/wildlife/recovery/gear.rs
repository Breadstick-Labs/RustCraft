//! Keep provenance per slot. An acquired item must be returned exactly once,
//! and can never roll the spawned gear bonus.
use super::*;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Worn {
    items: [Option<Stack>; 5],
    taken: u8,
    remainder: u8,
}

pub(super) fn slot(id: u16) -> Option<usize> {
    let profile = crate::item(id)?.equipment;
    Some(profile.armor_slot().map_or(0, |i| 1 + usize::from(i)))
}

fn weapon(id: u16) -> u8 {
    match id {
        276 => 7,
        663 => 8,
        267 | 279 => 6,
        272 | 258 | 278 => 5,
        268 | 283 | 275 | 257 | 277 => 4,
        271 | 286 | 274 | 256 => 3,
        270 | 285 | 273 => 2,
        269 | 284 => 1,
        _ => 0,
    }
}

fn value(item: Stack) -> u8 {
    if matches!(slot(item.id), Some(1..=4)) {
        let mut armor = equipment::Gear::default();
        armor.armor[0] = Some(item);
        armor.armor_points()
    } else {
        weapon(item.id)
    }
}

fn upgrade(old: Stack, new: Stack) -> bool {
    let (a, b) = (value(old), value(new));
    b > a
        || (b > 0
            && a == b
            && (new.damage() < old.damage() || (new.spells().0 > 0 && old.spells().0 == 0)))
}

fn drops(draw: u64, looting: u8) -> bool {
    draw % 1000 < 85 + u64::from(looting.min(3)) * 10
}

fn iron(draw: u64, looting: u8) -> bool {
    // One of three equal rare rolls. The other crops are not in this catalog.
    draw % 3000 < 25 + 10 * u64::from(looting.min(3))
}

impl Worn {
    pub(super) fn ids(&self) -> [u16; 5] {
        self.items.map(|s| s.map_or(0, |s| s.id))
    }

    pub(super) fn spawn(difficulty: Difficulty, roll: u64) -> Self {
        let mut gear = Self::default();
        let hard = difficulty == Difficulty::Hard;
        // The launch rules have no regional difficulty. Choose fixed points
        // within each difficulty's range and use only craftable materials.
        if mix(roll ^ 0x1849) % 100 < if hard { 5 } else { 1 } {
            gear.items[0] = Some(Stack::one(if mix(roll ^ 0x097a).is_multiple_of(3) {
                267
            } else {
                256
            }));
        }
        let percent = match difficulty {
            Difficulty::Hard => 15,
            Difficulty::Normal => 8,
            _ => 0,
        };
        if mix(roll ^ 0x6a02) % 100 < percent {
            let first = match mix(roll ^ 0xc091) % 10000 {
                0..=2359 => 298,    // leather
                2360..=8912 => 314, // gold, also used where copper is unavailable
                8913..=9885 => 302,
                9886..=9995 => 306,
                _ => 310,
            };
            for i in 0..4 {
                gear.items[i + 1] = Some(Stack::one(first + i as u16));
                if mix(roll ^ 0x6493 ^ i as u64) % 100 >= if hard { 90 } else { 75 } {
                    break;
                }
            }
        }
        if percent > 0 {
            for (i, piece) in gear.items.iter_mut().enumerate() {
                let draw = mix(roll ^ 0xacbb ^ i as u64);
                let chance = if hard { 50 } else { 24 };
                if let Some(item) = piece
                    && draw % 100 < if i == 0 { chance / 2 } else { chance }
                    && let Some(spells) =
                        crate::enchant::roll(item.id, 5 + (draw >> 16) as u8 % 16, draw)
                {
                    item.enchant(spells);
                }
            }
        }
        gear
    }

    fn take(&mut self, s: Stack) -> Option<Option<Stack>> {
        let i = slot(s.id)?;
        if !s.valid() || self.items[i].is_some_and(|old| !upgrade(old, s)) {
            return None;
        }
        let previous = self.items[i].replace(s);
        // Return acquired items on a swap. Generated items roll only on death.
        let acquired = self.taken & (1 << i) != 0;
        self.taken |= 1 << i;
        Some(previous.filter(|_| acquired))
    }
}

impl Recovery {
    pub(in crate::life) fn patient_kit(&self, id: u64, mut kit: MobKit) -> MobKit {
        let Some(patient) = self.patients.get(&id) else {
            return kit;
        };
        let ids = patient.gear.ids();
        kit = kit.with_weapon(match ids[0] {
            267 => Weapon::IronSword,
            256 => Weapon::IronShovel,
            283 => Weapon::GoldenSword,
            276 => Weapon::DiamondSword,
            272 => Weapon::StoneSword,
            268 => Weapon::WoodenSword,
            258 => Weapon::IronAxe,
            286 => Weapon::GoldenAxe,
            _ => Weapon::Bare,
        });
        for (i, id) in ids[1..].iter().enumerate() {
            kit = kit.with_armor(
                i,
                match id {
                    298..=301 => ArmorMaterial::Leather,
                    302..=305 => ArmorMaterial::Chain,
                    306..=309 => ArmorMaterial::Iron,
                    310..=313 => ArmorMaterial::Diamond,
                    314..=317 => ArmorMaterial::Gold,
                    668..=671 => ArmorMaterial::Netherite,
                    _ => ArmorMaterial::None,
                },
            );
        }
        kit
    }

    pub(in crate::life) fn protect(&mut self, id: u64, damage: u8) -> u8 {
        let Some(patient) = self.patients.get_mut(&id) else {
            return damage;
        };
        let worn = &mut patient.gear;
        let mut armor = equipment::Gear::default();
        armor.armor.copy_from_slice(&worn.items[1..]);
        let points = (2 + armor.armor_points() + armor.armor_enchantment(0)).min(20);
        let scaled = u16::from(damage) * u16::from(25 - points) + u16::from(worn.remainder);
        worn.remainder = (scaled % 25) as u8;
        (scaled / 25) as u8
    }

    pub(in crate::life::wildlife) fn attack(
        &self,
        alchemy: &splash::Alchemy,
        id: u64,
        base: u8,
    ) -> u8 {
        let p = self.patients.get(&id);
        let bonus = p.and_then(|p| p.gear.items[0]).map_or(0, |s| {
            let damage = weapon(s.id);
            if damage == 0 {
                0
            } else {
                damage + s.spells().level(16)
            }
        });
        alchemy.attack(
            id,
            base.saturating_add(bonus),
            p.is_some_and(|p| p.cure.is_some()),
        )
    }

    pub(in crate::life::wildlife) fn shaded(&mut self, w: &mut World, m: Mob, now: u64) -> bool {
        if !m.infected {
            return false;
        }
        let Some(p) = self.patients.get_mut(&m.id) else {
            return false;
        };
        let helmet = &mut p.gear.items[1];
        if helmet.is_none() {
            return false;
        }
        if mix(now ^ m.id).is_multiple_of(2)
            && !terrain::water(at(w, cell(m.at)))
            && terrain::exposed(w, m.at)
        {
            wear_tool(helmet, 1);
        }
        true
    }

    pub(in crate::life) fn reward(
        &mut self,
        encounter: &mut crate::encounter::Encounter,
        e: &Entity,
        time: u64,
    ) {
        if e.zombie_villager().is_none() {
            if let Some(xp) = e.sized_cube_xp() {
                encounter.creature_reward(e.id, xp, e.at, time);
            } else if let Body::Creature(kind) = e.body {
                let xp = crate::encounter::Encounter::creature_xp(kind, time);
                encounter.creature_reward(e.id, xp, e.at, time);
            }
            return;
        }
        let mut xp = if matches!(e.body, Body::Young(_)) {
            12
        } else {
            5
        };
        let patient = self.patients.entry(e.id).or_default();
        if patient.credited {
            return;
        }
        patient.credited = true;
        for (i, item) in patient.gear.items.iter().enumerate() {
            if item.is_some() && patient.gear.taken & (1 << i) == 0 {
                xp += 1 + (mix(e.id.rotate_left(41) ^ time ^ i as u64) % 3) as u32;
            }
        }
        encounter.creature_reward(e.id, xp, e.at, time);
    }
}

impl Life {
    pub(in crate::life::wildlife) fn scavenge(&mut self, w: &mut World, mobs: &[(usize, Mob)]) {
        let chance = match self.rules.difficulty {
            Difficulty::Hard => 55,
            Difficulty::Normal => 25,
            _ => return,
        };
        if !mobs.iter().any(|(_, m)| m.infected) {
            return;
        }
        let mut replaced = Vec::new();
        for &(index, m) in mobs {
            if !m.infected || mix(w.seed() ^ m.id.rotate_left(33) ^ 0x2805) % 100 >= chance {
                continue;
            }
            let feet = self.entities[index].at;
            for e in &mut self.entities {
                let Body::Drop(stack) = e.body else {
                    continue;
                };
                if e.health == 0
                    || !self.pickups.can_collect(e, feet)
                    || !clear_line(w, above(feet, 0.5), e.at)
                {
                    continue;
                }
                let p = self.recovery.patients.entry(m.id).or_default();
                if let Some(old) = p.gear.take(stack) {
                    e.health = 0;
                    self.pickups.remove(e.id);
                    if let Some(item) = old {
                        replaced.push((feet, item));
                    }
                }
            }
        }
        for (pos, s) in replaced {
            self.drop_stack(pos, s);
        }
    }

    pub(in crate::life::wildlife) fn release_gear(&mut self, e: &Entity, death: Option<u8>) {
        if death.is_some() {
            self.recovery.grateful.remove(&e.id);
            self.recovery.dizzy.remove(&e.id);
        }
        let Some(patient) = self.recovery.patients.remove(&e.id) else {
            return;
        };
        if patient.credited
            && death.is_some_and(|looting| {
                iron(mix(e.id.rotate_left(17) ^ self.time ^ 0x59e1), looting)
            })
        {
            self.drop_stack(e.at, Stack::one(265));
        }
        for (i, s) in patient.gear.items.into_iter().enumerate() {
            let Some(mut item) = s else {
                continue;
            };
            if patient.gear.taken & (1 << i) == 0 {
                let draw = mix(e.id.rotate_left(37) ^ self.time ^ i as u64);
                if !death.is_some_and(|looting| drops(draw, looting)) {
                    continue;
                }
                if let Some(points) = item.durability() {
                    item.meta = (item.meta & !8191) | ((draw >> 16) % u64::from(points.total));
                }
            }
            self.drop_stack(e.at, item);
        }
    }
}

#[cfg(test)]
mod tests;
