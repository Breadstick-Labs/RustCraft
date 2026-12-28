//! A dry bucket packs one full-sized resident. Health and the actual
//! swallowed item travel together, including on conveyors and across saves.
use super::*;
use Creature::SulfurCube;

impl Stack {
    pub(crate) fn filled_sulfur_bucket(health: u16, item: Option<Stack>) -> Self {
        let payload = item.map_or(0, |s| u64::from(s.id) | s.meta << 13);
        // Older or scripted bodies can still have the pre-size health of 20.
        Self {
            meta: payload | u64::from(8u16.saturating_sub(health)) << 17,
            ..Self::one(523)
        }
    }

    /// Bits 0..12 hold the block ID (zero means no item), 13..16
    /// its variant, and 17..19 missing health. Zero is a healthy,
    /// empty adult. Reject aliases and invalid items on every boundary.
    pub fn sulfur_cube(self) -> Option<(u16, Option<Stack>)> {
        if self.id != 523 || self.count != 1 || self.meta >> 20 != 0 {
            return None;
        }
        let damage = (self.meta >> 17) as u16;
        let hp = 8 - damage;
        let item = if self.meta & 0x1ffff == 0 {
            None
        } else {
            let item = Stack {
                id: (self.meta & 8191) as u16,
                meta: (self.meta >> 13) & 15,
                count: 1,
            };
            Swallowed::of(item)?;
            Some(item)
        };
        Some((hp, item))
    }
}

impl Life {
    pub(in crate::life) fn capture_sulfur_cube(
        &mut self,
        actor: &mut Explorer,
        slot: usize,
        index: usize,
    ) -> bool {
        let e = &self.entities[index];
        if !matches!(e.body, Body::Creature(SulfurCube) | Body::Young(SulfurCube))
            || actor
                .pack
                .items
                .belt
                .get(slot)
                .is_none_or(|s| !s.is_some_and(|s| s.id == 325))
        {
            return false;
        }
        if !matches!(e.body, Body::Creature(SulfurCube))
            || e.health == 0
            || self.families.primer.contains_key(&e.id)
            || !actor.pack.items.belt[slot].is_some_and(Stack::valid)
        {
            return true;
        }
        let bucket = Stack::filled_sulfur_bucket(e.health, self.carried(e));
        let (id, at) = (e.id, e.at);
        self.wild_since.remove(&id);
        self.families.eject(id);
        self.families.pickup_delay.remove(&id);
        self.families.forget(id);
        self.affection.remove(&id);
        self.environment.love.remove(&id);
        self.brains.remove(&id);
        self.burning.remove(&id);
        self.creature_recovery.remove(&id);
        self.alchemy.clear_creature(id);
        self.entities.remove(index);
        self.fill_container(actor, slot, at, bucket);
        actor.journal.use_item(325);
        true
    }

    pub(in crate::life) fn release_sulfur_cube(
        &mut self,
        w: &mut World,
        p: Cell,
        bucket: Stack,
    ) -> Option<u16> {
        let (hp, item) = bucket.sulfur_cube()?;
        let feet = [p[0] as f32 + 0.5, p[1] as f32, p[2] as f32 + 0.5];
        if w.loaded_block(p).is_none() || !self.spawn_room(w, Mob::unowned(SulfurCube, feet, false))
        {
            return None;
        }
        self.entity(feet, Body::Creature(SulfurCube), hp);
        if let Some(item) = item {
            self.give_block(self.entities.len() - 1, item);
        }
        Some(325)
    }
}
