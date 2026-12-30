//! Keep provenance per slot. An acquired item must be returned exactly once,
//! and can never roll the spawned gear bonus.
use super::*;
mod rewards;
mod scavengers;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Worn {
    items: [Option<Stack>; 5],
    taken: u8,
    remainder: u8,
    // Old ordinary entries always represented a successful pickup roll.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    generated_only: bool,
}

impl Life {
    pub(in crate::life::wildlife) fn transfer_gear(
        &mut self,
        source: crate::travel::Dimension,
        id: u64,
        dest: &mut Self,
        new_id: u64,
    ) {
        if let Some(mut gear) = self.recovery.scavengers.remove(&id) {
            self.bind_departing_maps(source, gear.items.iter_mut().flatten());
            dest.bring_cargo(self.take_cargo(|| gear.items.into_iter().flatten()));
            dest.recovery.scavengers.insert(new_id, gear);
        }
    }
}

pub(super) fn slot(id: u16) -> Option<usize> {
    let profile = crate::item(id)?.equipment;
    Some(profile.armor_slot().map_or(0, |i| 1 + usize::from(i)))
}

fn weapon(id: u16) -> u8 {
    match id {
        533..=539 => crate::life::combat::spear::profile(id).map_or(0, |t| t.damage),
        276 => 7,
        663 => 8,
        267 | 279 => 6,
        272 | 258 | 278 | 761 => 5,
        268 | 283 | 275 | 257 | 277 | 764 => 4,
        271 | 286 | 274 | 256 | 762 => 3,
        270 | 285 | 273 | 763 => 2,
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

impl Worn {
    /// Only project the silhouette when the normal kit has no hand mesh.
    /// A parcel exposes neither the item nor its contents, count or wear.
    pub(super) fn appearance(&self, bare: bool) -> (u16, u8) {
        let hand = self.items[0]
            .filter(|_| bare)
            .map_or(0, |item| match item.id {
                256..=258 | 267..=279 | 283..=286 | 663..=667 | 678 | 761..=764 => item.id,
                _ => 1,
            });
        let mut sheen = 0;
        for (index, stack) in self.items.iter().enumerate() {
            // A parcel may carry arbitrary item metadata in the same
            // high bits used for enchantments on wearable equipment.
            if stack.is_some_and(|s| (s.id == 403 || s.durability().is_some()) && s.spells().0 != 0)
            {
                sheen |= 1 << index;
            }
        }
        (hand, sheen)
    }

    /// Use the player appearance words only for decorated armor. The
    /// ordinary kit and patient IDs remain authoritative for each mesh.
    pub(super) fn trims(&self) -> [u16; 4] {
        std::array::from_fn(|i| {
            self.items[i + 1]
                .filter(|s| s.trim().is_some() || s.leather_tint().is_some())
                .map_or(0, Stack::worn_appearance)
        })
    }

    pub(super) fn ids(&self) -> [u16; 5] {
        self.items.map(|s| s.map_or(0, |s| s.id))
    }

    pub(super) fn spawn(difficulty: Difficulty, roll: u64) -> Self {
        let mut gear = Self::default();
        let hard = difficulty == Difficulty::Hard;
        // The launch rules have no regional difficulty. Choose fixed points
        // within each difficulty's range and use only craftable materials.
        if mix(roll ^ 0x1849) % 100 < if hard { 5 } else { 1 } {
            // Split only the old sword roll. Shovel and armor draws stay stable.
            gear.items[0] = Some(Stack::one(match mix(roll ^ 0x097a) % 6 {
                0 => 267,
                3 => 536,
                _ => 256,
            }));
        }
        let percent = match difficulty {
            Difficulty::Hard => 15,
            Difficulty::Normal => 8,
            _ => 0,
        };
        if mix(roll ^ 0x6a02) % 100 < percent {
            let material = loadout::armor_material(mix(roll ^ 0xc091) % 10000);
            for i in 0..4 {
                gear.items[i + 1] = loot::gear::armor(material, i).map(Stack::one);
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

    // Generated gear is excluded from physical custody. It may only
    // contain equipment that could have come from a spawn roll.
    fn valid_patient(&self) -> bool {
        self.remainder < 25
            && self.taken <= 31
            && !self.generated_only
            && self.items.iter().enumerate().all(|(i, item)| {
                let acquired = self.taken & (1 << i) != 0;
                let Some(piece) = item else {
                    // Older worlds kept the bit after sunlight broke a helmet.
                    return !acquired || i == 1;
                };
                slot(piece.id) == Some(i)
                    && (piece.valid() || piece.opaque_legacy_bottle())
                    && (acquired
                        || if i == 0 {
                            matches!(piece.id, 256 | 267 | 536)
                        } else {
                            material(piece.id) != ArmorMaterial::None
                        })
            })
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
        kit = kit.with_weapon(Weapon::patient_hand(ids[0]));
        for (i, &id) in ids[1..].iter().enumerate() {
            kit = kit.with_armor(i, material(id));
        }
        kit
    }
}

impl Weapon {
    /// Decode an infected resident's saved hand before or after projection.
    pub fn patient_hand(id: u16) -> Weapon {
        match id {
            267 => Weapon::IronSword,
            256 => Weapon::IronShovel,
            283 => Weapon::GoldenSword,
            276 => Weapon::DiamondSword,
            272 => Weapon::StoneSword,
            268 => Weapon::WoodenSword,
            258 => Weapon::IronAxe,
            286 => Weapon::GoldenAxe,
            533 => Weapon::WoodenSpear,
            534 => Weapon::StoneSpear,
            535 => Weapon::CopperSpear,
            536 => Weapon::IronSpear,
            537 => Weapon::GoldenSpear,
            538 => Weapon::DiamondSpear,
            539 => Weapon::NetheriteSpear,
            _ => Weapon::Bare,
        }
    }
}

fn material(id: u16) -> ArmorMaterial {
    match id {
        298..=301 => ArmorMaterial::Leather,
        302..=305 => ArmorMaterial::Chain,
        306..=309 => ArmorMaterial::Iron,
        310..=313 => ArmorMaterial::Diamond,
        314..=317 => ArmorMaterial::Gold,
        668..=671 => ArmorMaterial::Netherite,
        725..=728 => ArmorMaterial::Copper,
        _ => ArmorMaterial::None,
    }
}

impl Recovery {
    /// Use a patient's real inventory instead of counting the projected
    /// materials a second time. Recover old unspent 25ths once.
    pub(in crate::life) fn defense(&self, e: &Entity) -> (u8, u8, u8, u8) {
        let patient = e.zombie_villager().is_some();
        let kit = if patient { MobKit::default() } else { e.kit };
        let (mut points, mut hard) = e.armor_stats(kit);
        let worn = if patient {
            self.patients.get(&e.id).map(|p| &p.gear)
        } else {
            self.scavengers.get(&e.id)
        };
        let Some(worn) = worn else {
            return (points, hard, 0, 0);
        };
        let mut gear = equipment::Gear::default();
        gear.armor.copy_from_slice(&worn.items[1..]);
        if patient {
            // Shells have no material in the public kit. Count every actual
            // piece once, on top of the zombie's natural two armor points.
            points += gear.armor_points();
            hard += gear
                .armor
                .iter()
                .flatten()
                .map(|s| s.armor_toughness())
                .sum::<u8>();
        }
        (
            points,
            hard,
            gear.armor_enchantment(0).min(20),
            worn.remainder,
        )
    }

    pub(in crate::life) fn clear_legacy_fraction(&mut self, e: &Entity) {
        if let Some(p) = self.patients.get_mut(&e.id) {
            p.gear.remainder = 0;
        } else if let Some(worn) = self.scavengers.get_mut(&e.id) {
            worn.remainder = 0;
        }
    }

    pub(in crate::life::wildlife) fn spear_damage(&self, id: u64, kinetic: u8) -> u8 {
        // Kinetic damage already includes the weapon. Push-only contacts
        // cannot be turned into hits by a bonus on the held stack.
        if kinetic == 0 {
            return 0;
        }
        let hand = self
            .patients
            .get(&id)
            .and_then(|p| p.gear.items[0])
            .or_else(|| self.worn_hand(id));
        let rank = hand
            .filter(|s| (533..=539).contains(&s.id))
            .map_or(0, |s| s.spells().level(16));
        // Round 0.5 + 0.5 per rank once, like the ordinary melee path.
        kinetic.saturating_add(if rank == 0 { 0 } else { 1 + rank / 2 })
    }

    fn armed_damage(&self, id: u64, base: u8) -> u8 {
        let bonus = self
            .patients
            .get(&id)
            .and_then(|p| p.gear.items[0])
            .map_or(0, |s| {
                let damage = weapon(s.id);
                if damage == 0 {
                    0
                } else if (533..=539).contains(&s.id) {
                    // The charge already includes the spear's kinetic damage.
                    s.spells().level(16)
                } else {
                    damage + s.spells().level(16)
                }
            });
        base.saturating_add(bonus)
    }

    pub(in crate::life::wildlife) fn attack(
        &self,
        alchemy: &splash::Alchemy,
        id: u64,
        base: u8,
    ) -> u8 {
        alchemy.attack(
            id,
            self.armed_damage(id, base),
            self.patients.get(&id).is_some_and(|p| p.cure.is_some()),
        )
    }

    pub(in crate::life::wildlife) fn shaded(&mut self, id: u64, wear: bool) -> bool {
        let Some(p) = self.patients.get_mut(&id) else {
            return false;
        };
        let helmet = &mut p.gear.items[1];
        if helmet.is_none() {
            return false;
        }
        if wear {
            wear_tool(helmet, 1);
            if helmet.is_none() {
                p.gear.taken &= !2;
            }
        }
        true
    }
}

impl Life {
    // Recovery equipment contributes to an attack before the first prune.
    // Keep a stale patient from granting another carrier a second weapon.
    pub(in crate::life) fn valid_patients(&self) -> bool {
        let patients = &self.recovery.patients;
        if patients.is_empty() {
            return true;
        }
        if patients.values().any(|p| !p.gear.valid_patient()) {
            return false;
        }
        let mut seen = BTreeSet::new();
        for e in &self.entities {
            if patients.contains_key(&e.id)
                && (e.id == 0
                    || e.id > self.next_id
                    || e.zombie_villager().is_none()
                    || !seen.insert(e.id))
            {
                return false;
            }
        }
        seen.len() == patients.len()
    }

    fn patient_can_pick_up(&self, seed: u64, id: u64) -> bool {
        let chance = match self.rules.difficulty {
            Difficulty::Hard => 55,
            Difficulty::Normal => 25,
            _ => return false,
        };
        mix(seed ^ id.rotate_left(33) ^ 0x2805) % 100 < chance
    }

    pub(in crate::life::wildlife) fn scavenge(
        &mut self,
        w: &mut World,
        mobs: &[(usize, Mob)],
        collected: &mut BTreeSet<u64>,
    ) {
        if !self.rules.mob_griefing {
            return;
        }
        self.equip_scavengers(w, mobs, collected);
        if !mobs.iter().any(|(_, m)| m.infected) {
            return;
        }
        let mut replaced = Vec::new();
        for &(index, m) in mobs {
            if !m.infected || !self.patient_can_pick_up(w.seed(), m.id) {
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
                    collected.insert(e.id);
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
        if let Some(gear) = self.recovery.scavengers.remove(&e.id) {
            for item in gear.acquired() {
                self.drop_stack(e.at, item);
            }
        }
        if death.is_some() {
            self.recovery.grateful.remove(&e.id);
            self.recovery.dizzy.remove(&e.id);
        }
        let Some(patient) = self.recovery.patients.remove(&e.id) else {
            return;
        };
        for (i, s) in patient.gear.items.into_iter().enumerate() {
            let Some(mut item) = s else {
                continue;
            };
            if patient.gear.taken & (1 << i) == 0 {
                let draw = mix(e.id.rotate_left(37) ^ self.time ^ i as u64);
                if !patient.credited
                    || !death.is_some_and(|looting| crate::life::loot::gear::drops(draw, looting))
                {
                    continue;
                }
                item = crate::life::loot::gear::worn(item, draw);
            }
            self.drop_stack(e.at, item);
        }
    }
}

#[cfg(test)]
mod tests;
