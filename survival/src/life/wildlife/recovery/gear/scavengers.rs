//! A natural undead spawn rolls for pickup once. Generated slots live
//! in the kit unless enchanted. Only picked-up stacks always return on death.
use super::*;
use Creature::*;
#[cfg(test)]
mod tests;

impl Creature {
    pub(in crate::life) fn can_scavenge(self) -> bool {
        matches!(
            self,
            Zombie
                | Husk
                | Drowned
                | Frostbite
                | Pigman
                | Skeleton
                | Stray
                | Bogged
                | Parched
                | WitherSkeleton
        )
    }
}

impl VillageView {
    /// Check the sparse cosmetic hints against the same bounded set the
    /// renderer sees. A hint may never replace a weapon or invent armor.
    pub fn equipment_matches(&self, entities: &[crate::life::ActorView]) -> bool {
        // Vehicle IDs come from a different counter and can legitimately
        // coincide with the ID of a wearer in the very same view.
        let carrier = |id| {
            let mut matches = entities
                .iter()
                .take(Life::VIEW_LIMIT)
                .filter_map(|e| match e.body {
                    Body::Creature(kind) | Body::Young(kind) if e.id == id => Some((e, kind)),
                    _ => None,
                });
            let (e, kind) = matches.next()?;
            (matches.next().is_none() && e.health != 0).then_some((e, kind))
        };
        self.equipment.iter().all(|&(id, hand, sheen)| {
            let Some((e, kind)) = carrier(id) else {
                return false;
            };
            if e.zombie_villager().is_some() {
                return hand == 0
                    && self.patient(id).is_some_and(|p| {
                        p.gear
                            .iter()
                            .enumerate()
                            .all(|(i, &item)| sheen & (1 << i) == 0 || item != 0)
                    });
            }
            if hand != 0 {
                if !kind.can_scavenge()
                    || e.weapon() != Weapon::Bare
                    || project(hand) != Weapon::Bare
                {
                    return false;
                }
            } else if !kind.can_scavenge() && !retains_enchantments(kind)
                || sheen & 1 != 0 && e.weapon() == Weapon::Bare
            {
                return false;
            }
            (0..4).all(|i| sheen & (2 << i) == 0 || e.kit.armor(i) != ArmorMaterial::None)
        }) && self.armor_trims.iter().all(|&(id, words)| {
            let Some((e, kind)) = carrier(id) else {
                return false;
            };
            if !kind.can_scavenge() {
                return false;
            }
            // A patient has two representations on the wire. Never let
            // an unrelated or conflicting legacy row redirect a decoration.
            let mut patients = self.patients.iter().filter(|p| p.id == id);
            let patient = patients.next();
            if patient.is_some() != e.zombie_villager().is_some() || patients.next().is_some() {
                return false;
            }
            words.iter().enumerate().all(|(i, &word)| {
                if word == 0 {
                    return true;
                }
                let (piece, style) = crate::trim::worn_piece(word);
                (style.is_some() || crate::trim::worn_dye(word).is_some())
                    && e.kit.armor(i) == material(piece)
                    && patient.map_or_else(
                        || loot::gear::armor(e.kit.armor(i), i) == Some(piece),
                        |p| p.gear[i + 1] == piece,
                    )
            })
        })
    }
}

impl Recovery {
    /// Keep one sparse record per carrier. A successful enchantment roll
    /// cannot give an otherwise ineligible creature pickup permission.
    pub(in crate::life::wildlife) fn enchant_spawn(
        &mut self,
        e: &Entity,
        kind: Creature,
        seed: u64,
        difficulty: Difficulty,
        age: u64,
    ) {
        if !enchants(kind) {
            return;
        }
        let factor = loadout::regional_chance(difficulty, age, 10000);
        if factor == 0 {
            return;
        }
        for slot in 0..5 {
            let draw = mix(seed ^ 0x1bf9_a274 ^ slot as u64);
            let threshold = if slot == 0 { factor / 4 } else { factor / 2 };
            if draw % 10000 >= threshold {
                continue;
            }
            self.enchant_slot(e, slot, draw, factor);
        }
    }

    pub(in crate::life::wildlife) fn enchant_horseman(
        &mut self,
        e: &Entity,
        seed: u64,
        difficulty: Difficulty,
        age: u64,
    ) {
        let factor = loadout::regional_chance(difficulty, age, 10000);
        for slot in 0..2 {
            self.enchant_slot(e, slot, mix(seed ^ 0x5a4d_3b19 ^ slot as u64), factor);
        }
    }

    fn enchant_slot(&mut self, e: &Entity, slot: usize, draw: u64, factor: u64) {
        let id = if slot == 0 {
            loot::gear::hand(e)
        } else {
            loot::gear::armor(e.kit.armor(slot - 1), slot - 1)
        };
        let Some(id) = id else { return };
        let fraction = (mix(draw) % 10000) as f32 / 10000.;
        let levels = 5 + (18. * fraction * factor as f32 / 10000.) as u8;
        let Some(spells) = crate::enchant::spawn_roll(id, levels, mix(draw ^ 0x62ed)) else {
            return;
        };
        let mut stack = Stack::one(id);
        stack.enchant(spells);
        if !stack.valid() || stack.spells().0 == 0 {
            return;
        }
        let gear = self.scavengers.entry(e.id).or_insert_with(|| Worn {
            generated_only: true,
            ..Worn::default()
        });
        if gear.taken & (1 << slot) == 0 {
            gear.items[slot] = Some(stack);
        }
    }

    /// Jockey admission and conversion can replace the original hand. Never
    /// leave the old weapon's bonuses or loot attached to the rider.
    pub(in crate::life::wildlife) fn replace_spawn_hand(&mut self, e: &mut Entity, hand: Weapon) {
        if let Some(gear) = self.scavengers.get_mut(&e.id) {
            if gear.taken & 1 != 0 {
                return;
            }
            gear.items[0] = None;
            if gear.generated_only && gear.items.iter().all(Option::is_none) {
                self.scavengers.remove(&e.id);
            }
        }
        e.kit = e.kit.with_weapon(hand);
    }

    pub(in crate::life) fn restore_enchantments(&self, id: u64, index: usize, dropped: &mut Stack) {
        if let Some(stored) = self.scavengers.get(&id).and_then(|gear| gear.items[index])
            && stored.id == dropped.id
        {
            dropped.enchant(stored.spells());
        }
    }

    pub(in crate::life) fn spend_totem(&mut self, e: &mut Entity) -> bool {
        let worn = if let Some(patient) = self.patients.get_mut(&e.id) {
            &mut patient.gear
        } else if let Some(worn) = self.scavengers.get_mut(&e.id) {
            worn
        } else {
            return false;
        };
        if worn.taken & 1 == 0 || worn.items[0] != Some(Stack::one(rescue::TOTEM)) {
            return false;
        }
        worn.items[0] = None;
        worn.taken &= !1;
        e.kit = e.kit.with_weapon(Weapon::Bare);
        true
    }

    pub(in crate::life::wildlife) fn worn_hand(&self, id: u64) -> Option<Stack> {
        self.scavengers.get(&id)?.items[0]
    }

    pub(in crate::life::wildlife) fn lose_gear(&mut self, id: u64, lost: &mut Vec<Stack>) {
        if let Some(p) = self.patients.remove(&id) {
            lost.extend(p.gear.acquired());
        }
        if let Some(g) = self.scavengers.remove(&id) {
            lost.extend(g.acquired());
        }
    }

    pub(in crate::life::wildlife) fn roll_scavenger(
        &mut self,
        id: u64,
        kind: Creature,
        seed: u64,
        difficulty: Difficulty,
        age: u64,
    ) {
        if !kind.can_scavenge() {
            return;
        }
        let chance = loadout::regional_chance(difficulty, age, 5500);
        if mix(seed ^ 0xd838) % 10_000 < chance {
            self.scavengers.entry(id).or_default();
        }
    }

    pub(in crate::life) fn acquired_stacks(&self) -> impl Iterator<Item = Stack> + '_ {
        self.scavengers
            .values()
            .flat_map(Worn::acquired)
            .chain(self.patients.values().flat_map(|p| p.gear.acquired()))
    }

    pub(in crate::life) fn acquired_slot(&self, id: u64, i: usize) -> bool {
        self.scavengers
            .get(&id)
            .is_some_and(|g| g.taken & (1 << i) != 0)
    }

    pub(in crate::life::wildlife) fn has_acquired(&self, id: u64) -> bool {
        self.scavengers.get(&id).is_some_and(|g| g.taken != 0)
    }

    pub(in crate::life::wildlife) fn wear_acquired_helmet(
        &mut self,
        e: &mut Entity,
        wear: bool,
    ) -> bool {
        let Some(gear) = self.scavengers.get_mut(&e.id) else {
            return false;
        };
        if gear.items[1].is_none() {
            return false;
        }
        if wear {
            wear_tool(&mut gear.items[1], 1);
            if gear.items[1].is_none() {
                e.kit = e.kit.with_armor(0, ArmorMaterial::None);
                gear.taken &= !2;
                if gear.generated_only && gear.items.iter().all(Option::is_none) {
                    self.scavengers.remove(&e.id);
                }
            }
        }
        true
    }
}

fn enchants(kind: Creature) -> bool {
    matches!(
        kind,
        Zombie
            | Husk
            | Pigman
            | Drowned
            | Skeleton
            | Stray
            | Bogged
            | Parched
            | Vex
            | Piglin
            | Vindicator
    )
}

// Powder snow transforms a Zombie with its gear intact. A new Frostbite
// does not roll enchantments, but a converted one can still be wearing them.
fn retains_enchantments(kind: Creature) -> bool {
    kind == Frostbite || enchants(kind)
}

fn project(id: u16) -> Weapon {
    match id {
        261 => Weapon::Bow,
        532 => Weapon::Crossbow,
        346 => Weapon::FishingRod,
        531 => Weapon::Trident,
        707 => Weapon::FungusRod,
        _ => Weapon::patient_hand(id),
    }
}

fn attack_value(id: u16) -> f32 {
    // The unarmed player's single point is not part of the item.
    crate::life::combat::weapon(id).map_or(0., |attack| attack.damage - 1.)
}

fn can_replace(kind: Creature, old: Stack, new: Stack) -> bool {
    if slot(new.id) != Some(0) {
        return upgrade(old, new);
    }
    if matches!(kind, Skeleton | Stray | Bogged | Parched) && (old.id == 261) != (new.id == 261) {
        return new.id == 261;
    }
    if kind == Drowned && (old.id == 531) != (new.id == 531) {
        return new.id == 531;
    }
    let a = attack_value(old.id);
    let b = attack_value(new.id);
    if a != b {
        return b > a;
    }
    (b > 0. || old.id == new.id && old.durability().is_some())
        && (new.damage() < old.damage() || new.spells().0 > 0 && old.spells().0 == 0)
}

impl Worn {
    pub(in crate::life::wildlife::recovery) fn acquired(&self) -> impl Iterator<Item = Stack> + '_ {
        self.items
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.filter(|_| self.taken & (1 << i) != 0))
    }

    fn equip(
        &mut self,
        e: &Entity,
        kit: &mut MobKit,
        kind: Creature,
        item: Stack,
    ) -> Option<Option<Stack>> {
        let i = slot(item.id)?;
        if !item.valid()
            || (kind == WitherSkeleton && matches!(item.id, 261 | 532))
            || (matches!(
                kind,
                Drowned | Skeleton | Stray | Bogged | Parched | WitherSkeleton
            ) && matches!(item.id, 533..=539))
        {
            return None;
        }
        let prior = self.items[i].or_else(|| {
            if i == 0 {
                loot::gear::hand(e).map(Stack::one)
            } else {
                loot::gear::armor(kit.armor(i - 1), i - 1).map(Stack::one)
            }
        });
        if prior.is_some_and(|old| !can_replace(kind, old, item)) {
            return None;
        }
        if i == 0 {
            *kit = kit.with_weapon(project(item.id));
        } else {
            let piece = material(item.id);
            if piece == ArmorMaterial::None {
                return None;
            }
            *kit = kit.with_armor(i - 1, piece);
        }
        let previous = self.items[i].replace(item);
        let acquired = self.taken & (1 << i) != 0;
        self.taken |= 1 << i;
        Some(previous.filter(|_| acquired))
    }
}

impl Life {
    pub(in crate::life) fn valid_scavengers(&self) -> bool {
        let saved = &self.recovery.scavengers;
        if saved.is_empty() {
            return true;
        }
        let mut seen = BTreeSet::new();
        for e in &self.entities {
            let Some(g) = saved.get(&e.id) else { continue };
            if e.id == 0
                || e.id > self.next_id
                || !seen.insert(e.id)
                || e.zombie_villager().is_some()
                || !matches!(e.body, Body::Creature(k) | Body::Young(k)
                    if (g.generated_only && retains_enchantments(k)) || (!g.generated_only && k.can_scavenge()))
                // A converted juvenile's ingot occupies its hand. It cannot
                // independently acquire a second hand through a pickup roll.
                || !g.generated_only && self.brains.get(&e.id).is_some_and(|b| b.barter.is_some())
                || g.generated_only && (g.taken != 0 || g.items.iter().all(Option::is_none))
                || g.remainder >= 25
                || g.taken > 31
            {
                return false;
            }
            for (i, item) in g.items.iter().enumerate() {
                let taken = g.taken & (1 << i) != 0;
                if taken && item.is_none() {
                    return false;
                }
                if let Some(s) = item
                    && (!s.valid()
                        || !taken
                            && (s.spells().0 == 0
                                || s.count != 1
                                || !matches!(e.body, Body::Creature(k) | Body::Young(k) if retains_enchantments(k))
                                || i == 0 && loot::gear::hand(e) != Some(s.id))
                        || slot(s.id) != Some(i)
                        || if i == 0 {
                            e.weapon() != project(s.id)
                        } else {
                            material(s.id) == ArmorMaterial::None
                                || material(s.id) != e.kit.armor(i - 1)
                        })
                {
                    return false;
                }
            }
        }
        seen.len() == saved.len()
    }

    /// A dispenser uses the same pickup roll and custody as loose armor.
    /// It can fill a vacancy but must never trade for a better piece.
    pub(in crate::life::wildlife) fn dress_scavenger(
        &mut self,
        seed: u64,
        index: usize,
        kind: Creature,
        armor: usize,
        piece: Stack,
    ) -> bool {
        let e = &self.entities[index];
        let id = e.id;
        let i = armor + 1;
        if slot(piece.id) != Some(i)
            || material(piece.id) == ArmorMaterial::None
            || e.kit.armor(armor) != ArmorMaterial::None
        {
            return false;
        }
        if e.zombie_villager().is_some() {
            if !self.patient_can_pick_up(seed, id) {
                return false;
            }
            let gear = &mut self.recovery.patients.entry(id).or_default().gear;
            return gear.items[i].is_none() && gear.take(piece).is_some();
        }
        let Some(gear) = self.recovery.scavengers.get_mut(&id) else {
            return false;
        };
        let mut kit = e.kit;
        if gear.generated_only
            || gear.items[i].is_some()
            || gear.equip(e, &mut kit, kind, piece).is_none()
        {
            return false;
        }
        self.entities[index].kit = kit;
        if armor == 0 {
            self.helmet_wear.remove(&id);
        }
        true
    }

    pub(super) fn equip_scavengers(
        &mut self,
        w: &mut World,
        mobs: &[(usize, Mob)],
        collected: &mut BTreeSet<u64>,
    ) {
        if self.recovery.scavengers.is_empty()
            || !self
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Drop(_)) && e.health > 0)
        {
            return;
        }
        let mut returned = Vec::new();
        for &(index, m) in mobs {
            let Some(gear) = self.recovery.scavengers.get_mut(&m.id) else {
                continue;
            };
            if gear.generated_only {
                continue;
            }
            let (before, rest) = self.entities.split_at_mut(index);
            let (owner, after) = rest.split_first_mut().unwrap();
            if owner.health == 0
                || m.infected
                || !matches!(owner.body, Body::Creature(k)|Body::Young(k) if k==m.kind)
            {
                continue;
            }
            let mut kit = owner.kit;
            for e in before.iter_mut().chain(after) {
                let Body::Drop(item) = e.body else {
                    continue;
                };
                if e.health == 0
                    || !self.pickups.can_collect(e, owner.at)
                    || !terrain::loaded_line(w, above(owner.at, 0.5), e.at)
                {
                    continue;
                }
                let old_helmet = kit.armor(0);
                if let Some(old) = gear.equip(owner, &mut kit, m.kind, item) {
                    e.health = 0;
                    collected.insert(e.id);
                    self.pickups.remove(e.id);
                    self.wild_since.remove(&m.id);
                    if old_helmet != kit.armor(0) {
                        self.helmet_wear.remove(&m.id);
                    }
                    if let Some(s) = old {
                        returned.push((owner.at, s));
                    }
                }
            }
            owner.kit = kit;
        }
        for (at, s) in returned {
            self.drop_stack(at, s);
        }
    }
}
