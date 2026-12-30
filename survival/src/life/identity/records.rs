//! A timer may outlive a departure. It must never predate a birth.
//! Check the issuing dimension's counter, independently of live membership.
use super::{BTreeMap, BTreeSet, Dimension, Life, damaged, io};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
pub(in crate::life) struct Issued {
    dimension: Dimension,
    last: u64,
}

impl Issued {
    pub(in crate::life) fn actor(self, id: u64) -> io::Result<()> {
        if (1..=self.last).contains(&id) {
            Ok(())
        } else {
            Err(damaged(
                self.dimension,
                id,
                "resident record uses an unissued handle",
            ))
        }
    }

    // Sorted keys only need two probes, even for a world full of animals.
    fn bounds<'a>(self, mut keys: impl DoubleEndedIterator<Item = &'a u64>) -> io::Result<()> {
        if let Some(&first) = keys.next() {
            self.actor(first)?;
        }
        if let Some(&last) = keys.next_back() {
            self.actor(last)?;
        }
        Ok(())
    }

    pub(in crate::life) fn map<T>(self, records: &BTreeMap<u64, T>) -> io::Result<()> {
        self.bounds(records.keys())
    }

    pub(in crate::life) fn set(self, records: &BTreeSet<u64>) -> io::Result<()> {
        self.bounds(records.iter())
    }
}

impl Life {
    pub(super) fn check_records(&self, dimension: Dimension) -> io::Result<()> {
        let ids = Issued {
            dimension,
            last: self.next_id,
        };
        let env = &self.environment;
        ids.map(&self.names)?;
        ids.map(&self.displays)?;
        for (&owner, &id) in &self.fishing_hooks {
            ids.actor(id)?;
            if !self
                .furnishings
                .lines
                .get(&owner)
                .is_some_and(|l| l.hooked())
            {
                return Err(damaged(dimension, id, "fishing target without a line"));
            }
        }
        if self
            .furnishings
            .lines
            .iter()
            .any(|(owner, l)| l.hooked() && !self.fishing_hooks.contains_key(owner))
        {
            return Err(damaged(dimension, 0, "hooked line without a target"));
        }
        ids.map(&env.owner)?;
        ids.set(&env.sitting)?;
        ids.map(&env.love)?;
        ids.map(&env.cooldown)?;
        ids.map(&env.angry)?;
        ids.map(&self.brains)?;
        for memory in self.brains.values() {
            memory.check_records(ids)?;
        }
        ids.map(&self.careers)?;
        ids.map(&self.wild_since)?;
        ids.map(&self.passengers)?;
        ids.map(&self.cart_ejections)?;
        ids.map(&self.gate_delay)?;
        ids.map(&self.saddles)?;
        ids.map(&self.horses)?;
        ids.map(&self.swimmers)?;
        ids.map(&self.glow_squids)?;
        ids.map(&self.burning)?;
        ids.map(&self.creature_recovery)?;
        ids.map(&self.helmet_wear)?;
        ids.map(&self.copper_cargo)?;
        ids.map(&self.copper_weather)?;
        ids.map(&self.apiary.flight)?;
        for bee in self.apiary.flight.values() {
            bee.check_records(ids)?;
        }
        ids.map(&self.apiary.shooters)?;
        ids.map(&self.arrow_starts)?;
        ids.map(&self.drawn_arrows)?;
        ids.map(&self.tridents)?;
        ids.map(&self.throwers)?;
        ids.map(&self.arrow_flights)?;
        // Throwers, deflecting players, cart tickets and accounts have their
        // own namespace. Hostile shooters and reflecting mobs live here.
        for (&id, shot) in &self.arrow_flights {
            if shot.mechanical_fire
                && (shot.source.is_some() || shot.wind.is_some() || shot.crossed.is_some())
            {
                return Err(damaged(dimension, id, "conflicting fire charge origins"));
            }
            if let Some((shooter, _)) = shot.source {
                ids.actor(shooter)?;
            }
            if let Some(id) = shot.bounced {
                ids.actor(id)?;
            }
            if let Some(id) = shot.shell {
                ids.actor(id)?;
            }
        }
        self.horde.check_records(ids)?;
        for &id in self
            .conduit_targets
            .values()
            .chain(self.apiary.shooters.values())
        {
            ids.actor(id)?;
        }
        if let Some(mill) = &self.mill {
            for id in mill
                .trader
                .into_iter()
                .chain(mill.herd.into_iter().flatten())
            {
                ids.actor(id)?;
            }
        }
        for id in self.encounter.reward_victims() {
            ids.actor(id)?;
        }
        for lead in &self.leads {
            lead.check_records(ids)?;
        }
        for seat in &self.jockeys {
            ids.actor(seat.mount)?;
            ids.actor(seat.rider)?;
        }
        self.pickups.check_records(ids)?;
        self.recent_hits.check_records(ids)?;
        self.flowers.check_records(ids)?;
        self.families.check_records(ids)?;
        self.alchemy.check_records(ids)?;
        self.sentries.check_records(ids)?;
        self.recovery.check_records(ids)?;
        self.raids.check_records(ids)?;
        self.waves.check_records(ids)?;
        Ok(())
    }
}
