//! The simulation owns completion, including effects that resolve between
//! player turns. A viewer of a shared station or a nearby kill gets no credit.
use super::{Explorer, Life};
use crate::progress::Goal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod building;
mod combat;
mod edit;
mod exploration;
mod husbandry;
mod inventory;
pub(super) use combat::Combatant;
pub use edit::{AchievementEdit, Selection};
pub(super) use exploration::JourneyMarks;

#[cfg(test)]
impl Life {
    pub(super) fn witnesses_at(&mut self, players: &[(u64, Option<super::Point>)]) {
        let observers: Vec<_> = players
            .iter()
            .map(|&(owner, feet)| {
                let mut body = super::wildlife::Observer::at(feet.unwrap_or_default());
                body.position_only = false;
                body.owner = owner;
                body.active = feet.is_some();
                body
            })
            .collect();
        self.observe_bodies(&observers);
    }
}

impl Explorer {
    pub(crate) fn achieve(&mut self, goal: Goal) -> bool {
        debug_assert_eq!(goal.required(), 1);
        self.criterion(goal, 0)
    }

    pub(crate) fn criterion(&mut self, goal: Goal, index: u8) -> bool {
        if self.journal.criterion(goal, index) {
            // A projectile or a breeding pair can finish after its owner
            // dies. Credit the event immediately, but keep the reward out
            // of the gear that respawn is about to clear.
            if self.vitals.health == 0 {
                self.marks.pending_xp = self.marks.pending_xp.saturating_add(goal.xp());
            } else if goal.xp() != 0 {
                self.gear.gain(goal.xp());
            }
            true
        } else {
            false
        }
    }

    pub(super) fn settle_achievement_xp(&mut self) {
        self.gear.gain(std::mem::take(&mut self.marks.pending_xp));
    }
}

/// World systems often only know the owner's ID. Coalesce repeated evidence
/// and checkpoint it with the world until that player takes their turn.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Pending(BTreeMap<u64, BTreeMap<Goal, u64>>);

impl Life {
    /// During the death animation the original entity still exists for
    /// criteria that resolve an attacker or a dropped item's thrower.
    pub(super) fn loaded_creatures(&self) -> impl Iterator<Item = &super::Entity> {
        self.entities
            .iter()
            .filter(|e| matches!(e.body, super::Body::Creature(_) | super::Body::Young(_)))
            .chain(
                self.defeated
                    .iter()
                    .filter(|e| self.time < e.until)
                    .map(|e| &e.resident),
            )
    }

    /// A shared world may finish a kill or a birth after its owner has
    /// already taken a turn, or while the owner is in another dimension.
    pub fn has_pending_progress(&self) -> bool {
        !self.achievements.is_empty()
            || self
                .ranged_kills
                .values()
                .any(|&(_, snipe, reflected)| snipe || reflected)
    }

    /// Settle delayed credit without sampling movement, inventory or time.
    pub fn deliver_progress(&mut self, actor: &mut Explorer) {
        self.achievements.deliver(actor);
        if let Some((kills, snipe, deflected)) = self.ranged_kills.remove(&actor.owner) {
            actor.journal.kills = actor.journal.kills.saturating_add(kills);
            if snipe {
                actor.achieve(Goal::Snipe);
            }
            if deflected {
                actor.achieve(Goal::ReturnFire);
            }
        }
    }

    /// Call only after offering this tick's events to every online player.
    /// Preserve the older deferred kill statistic, but never replay an award
    /// for something that finished while the player was disconnected.
    pub fn discard_offline_awards(&mut self) {
        self.achievements.0.clear();
        for (_, snipe, reflected) in self.ranged_kills.values_mut() {
            *snipe = false;
            *reflected = false;
        }
    }

    /// The first tame binds a solo player to a permanent ID. Keep delayed
    /// events and their sources together, including in parked dimensions.
    /// Zero is a real solo thrower. A dispenser has no thrower at all.
    pub fn assign_solo_owner(&mut self, owner: u64) {
        // Until the end of this turn a guest can still have a hit from
        // owner zero, while a newly fired shot already uses the bound ID.
        if self.combat_roster.contains(&0) && !self.combat_roster.contains(&owner) {
            self.combat_roster.push(owner);
        }
        self.restore_local_records(owner);
        self.assign_solo_leads(owner);
        if let Some(line) = self.furnishings.lines.remove(&0) {
            self.furnishings.lines.insert(owner, line);
        }
        if let Some(hook) = self.fishing_hooks.remove(&0) {
            self.fishing_hooks.insert(owner, hook);
        }
        if let Some(feet) = self.arrivals.remove(&0) {
            self.arrivals.insert(owner, feet);
        }
        for seat in self.furnishings.cushions.values_mut() {
            if seat.rider == Some(0) {
                seat.rider = Some(owner);
            }
        }
        self.assign_solo_hero(owner);
        self.families.assign_solo_owner(owner);
        self.recovery.assign_solo_owner(owner);
        self.raids.assign_solo_owner(owner);
        self.pickups.assign_solo_owner(owner);
        self.recent_hits.assign_solo_owner(owner);
        self.machines.assign_solo_fuses(owner);
        self.alchemy.assign_solo_owner(owner);
        self.relics.assign_solo_owner(owner);
        self.afflictions.assign_solo_owner(owner);
        if let Some(end) = self.shell_breath.remove(&0) {
            self.shell_breath.insert(owner, end);
        }
        for source in [
            &mut self.flowers.players,
            &mut self.flowers.struck_players,
            &mut self.flowers.skull_players,
        ] {
            let remaining = source.pause(0, self.time);
            if remaining > 0 {
                source.expose(owner, self.time, u64::from(remaining));
            }
        }
        for id in self
            .throwers
            .values_mut()
            .chain(self.tridents.values_mut().map(|shot| &mut shot.owner))
            .chain(self.growth_slots.iter_mut().map(|slot| &mut slot.owner))
            .chain(self.acting_player.iter_mut().map(|player| &mut player.0))
            .chain(
                self.encounter
                    .crystal_owners
                    .iter_mut()
                    .map(|(_, owner)| owner),
            )
        {
            if *id == 0 {
                *id = owner;
            }
        }
        for flight in self.arrow_flights.values_mut() {
            if let Some(super::wind::Origin::Hand { owner: id @ 0, .. }) = &mut flight.wind {
                *id = owner;
            }
            if flight.deflected == Some(0) {
                flight.deflected = Some(owner);
            }
            if let Some((_, id @ 0)) = &mut flight.pending {
                *id = owner;
            }
        }
        for death in &mut self.environment.player_deaths {
            if death.2 == Some(0) {
                death.2 = Some(owner);
            }
        }
        if let Some((kills, snipe, reflected)) = self.ranged_kills.remove(&0) {
            let totals = self.ranged_kills.entry(owner).or_default();
            totals.0 = totals.0.saturating_add(kills);
            totals.1 |= snipe;
            totals.2 |= reflected;
        }
        if let Some(events) = self.achievements.0.remove(&0) {
            let pending = self.achievements.0.entry(owner).or_default();
            for (goal, bits) in events {
                *pending.entry(goal).or_default() |= bits;
            }
        }
    }
}

impl Pending {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn award(&mut self, owner: u64, goal: Goal) {
        debug_assert_eq!(goal.required(), 1);
        self.criterion(owner, goal, 0);
    }

    pub(super) fn criterion(&mut self, owner: u64, goal: Goal, index: u8) {
        if index < goal.required() {
            *self.0.entry(owner).or_default().entry(goal).or_default() |= 1 << index;
        }
    }

    pub(super) fn deliver(&mut self, actor: &mut Explorer) {
        if let Some(entries) = self.0.remove(&actor.owner) {
            for (goal, mut bits) in entries {
                while bits != 0 {
                    actor.criterion(goal, bits.trailing_zeros() as u8);
                    bits &= bits - 1;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_offline_ranged_kill_keeps_the_statistic_without_awarding_on_reconnect() {
        let mut l = Life::default();
        let mut a = Explorer {
            owner: 17,
            ..Default::default()
        };
        l.ranged_kills.insert(a.owner, (2, true, true));
        l.achievements.award(a.owner, Goal::Enemy);
        assert!(l.has_pending_progress());
        l.discard_offline_awards();
        assert!(!l.has_pending_progress());
        l.deliver_progress(&mut a);
        assert_eq!(a.journal.kills, 2);
        assert!(!a.journal.has(Goal::Snipe));
        assert!(!a.journal.has(Goal::ReturnFire));
        assert!(!a.journal.has(Goal::Enemy));
    }

    #[test]
    fn delayed_completion_is_personal_and_rewards_once_across_saves() {
        let mut events = Pending::default();
        for i in 0..9 {
            events.criterion(75, Goal::WolfPack, i);
            events.criterion(75, Goal::WolfPack, i);
        }
        events.award(75, Goal::Snipe);
        let mut events: Pending =
            serde_json::from_slice(&serde_json::to_vec(&events).unwrap()).unwrap();
        let mut other = Explorer::default();
        events.deliver(&mut other);
        assert_eq!(other.journal.count(Goal::WolfPack), 0);
        let mut a = Explorer {
            owner: 75,
            ..Default::default()
        };
        events.deliver(&mut a);
        assert!(events.is_empty());
        assert!(a.journal.has(Goal::WolfPack));
        assert!(a.journal.has(Goal::Snipe));
        let mut expected = Explorer::default();
        expected.gear.gain(100);
        let mut a: Explorer = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
        assert!(!a.criterion(Goal::WolfPack, 1));
        assert!(!a.achieve(Goal::Snipe));
        assert_eq!(
            (a.gear.levels, a.gear.progress),
            (expected.gear.levels, expected.gear.progress)
        );
    }
}
