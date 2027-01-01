//! Credit the killing player at the point where death is final. Population
//! classes also include peaceful or command-only mobs and are not the list.
use super::{Explorer, Goal, Life, Pending};
use crate::life::{
    Body, Creature, Entity, Point, World, mechanisms::shooter_distance, wildlife::Observer,
};

use crate::progress::checklists::{DRAGON, INFECTED, SPECIES};
use crate::travel::Dimension;
use serde::{Deserialize, Serialize};

/// Only sessions, never saved owner IDs or the observers in just one
/// dimension, decide who can deal an attributed hit this turn.
#[derive(Clone, Debug, Default)]
pub(in crate::life) struct CombatRoster(Vec<u64>);

impl CombatRoster {
    pub(in crate::life) fn online(&self, owner: u64) -> bool {
        // Standalone combat calls may have no session table.
        self.0.is_empty() || self.0.contains(&owner)
    }

    pub(in crate::life) fn resolve(&self, owner: Option<u64>) -> Option<u64> {
        owner.filter(|&id| self.online(id))
    }

    pub(super) fn bind(&mut self, owner: u64) {
        // Guests can still have hits from zero until the end of this turn.
        if self.0.contains(&0) && !self.0.contains(&owner) {
            self.0.push(owner);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(in crate::life) enum Combatant {
    Player(u64),
    Mob(u64),
    // Some old projectiles and shared effects have no entity handle.
    UnidentifiedMob,
}

/// A player can die from a fall or fire shortly after an attack. Keep the
/// credit in personal ticks so a layer change does not reset the clock.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(in crate::life) struct Attacker {
    tick: u64,
    player: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mob: Option<(Dimension, u64)>,
}

impl Explorer {
    /// The local player can have wounded a LAN guest just before their first tame.
    pub fn assign_solo_attacker(&mut self, owner: u64) {
        if let Some(hit) = &mut self.marks.attacker
            && hit.player == Some(0)
        {
            hit.player = Some(owner);
        }
    }

    /// Called only for accepted hits with a living source. Environmental
    /// damage neither starts nor extends the combat window.
    pub(in crate::life) fn attacked_by(&mut self, source: Combatant) {
        let (player, mob) = match source {
            Combatant::Player(owner) if owner == self.owner => return,
            Combatant::Player(owner) => (Some(owner), None),
            Combatant::Mob(id) => (None, Some((self.journey.dimension, id))),
            Combatant::UnidentifiedMob => (None, None),
        };
        self.marks.attacker = Some(Attacker {
            tick: self.journal.ticks,
            player,
            mob,
        });
    }

    /// A shield can wear even if hurt recovery rejects a second hit. The
    /// first block reaches the damage criteria despite costing no hearts.
    pub(in crate::life) fn record_block(&mut self, source: Option<Combatant>, projectile: bool) {
        let tick = self.journal.ticks;
        if self.mode == crate::progress::Mode::Creative
            || self.vitals.hurt_phase() > 0.
            || self
                .marks
                .last_block
                .is_some_and(|last| tick.saturating_sub(last) < 10)
        {
            return;
        }
        self.marks.last_block = Some(tick);
        if let Some(source) = source {
            self.attacked_by(source);
        }
        if projectile {
            self.achieve(Goal::DeflectArrow);
        }
    }
}

impl Life {
    /// A shared tick supplies connected players from every dimension.
    pub fn set_combat_roster(&mut self, owners: impl Iterator<Item = u64>) {
        self.combat_roster.0.clear();
        self.combat_roster.0.extend(owners);
    }

    pub(in crate::life) fn player_died(&mut self, victim: &mut Explorer) -> Option<u64> {
        victim.marks.last_block = None;
        if let Some(hit) = victim.marks.attacker.take()
            && victim.journal.ticks.saturating_sub(hit.tick) <= 100
            && hit.player.is_none_or(|id| self.combat_roster.online(id))
            && hit.mob.is_none_or(|(dimension, id)| {
                // Entity IDs are local to a realm.
                dimension == victim.journey.dimension && self.loaded_creatures().any(|e| e.id == id)
            })
        {
            victim.achieve(Goal::Adventure);
            if let Some(owner) = hit.player {
                self.achievements.award(owner, Goal::Adventure);
                return Some(owner);
            }
        }
        None
    }
}

fn defeated(world: &World, victim: &Entity, mut record: impl FnMut(Goal, u8)) {
    let (Body::Creature(kind) | Body::Young(kind)) = victim.body else {
        return;
    };
    // As for melee, breaking a display does not defeat a creature.
    if kind.is_display() {
        return;
    }
    record(Goal::Adventure, 0);
    let index = if victim.zombie_villager().is_some() {
        Some(INFECTED)
    } else {
        SPECIES.iter().position(|&k| k == kind).map(|i| i as u8 + 2)
    };
    if let Some(index) = index {
        record(Goal::Enemy, 0);
        record(Goal::Monsters, index);
    }
    if victim.raid_captain() {
        record(Goal::VoluntaryExile, 0);
    }
    if kind == Creature::Ghast && world.generator().is_overworld() {
        record(Goal::UneasyAlliance, 0);
    }
}

fn dragon_killed(mut record: impl FnMut(Goal, u8)) {
    record(Goal::Adventure, 0);
    record(Goal::Enemy, 0);
    record(Goal::Monsters, DRAGON);
    record(Goal::DragonKill, 0);
}

impl Explorer {
    pub(in crate::life) fn defeated(&mut self, w: &World, e: &Entity) {
        defeated(w, e, |g, i| {
            self.criterion(g, i);
        });
    }

    pub(crate) fn defeated_dragon(&mut self) {
        dragon_killed(|g, i| {
            self.criterion(g, i);
        });
    }
}

impl Pending {
    pub(in crate::life) fn defeated(&mut self, owner: u64, w: &World, e: &Entity) {
        defeated(w, e, |g, i| self.criterion(owner, g, i));
    }

    pub(in crate::life) fn dragon_projectile(
        &mut self,
        contact: crate::encounter::DragonContact,
        shooter: Option<u64>,
        trident: bool,
        difficulty: crate::Difficulty,
        observers: &[Observer],
    ) {
        if contact.direct_damage > 0
            && let Some(owner) = shooter
        {
            self.shaft_hit(owner, trident);
        }
        if !contact.killed {
            return;
        }
        // Only lethal healing-crystal recoil falls back to the nearest
        // eligible player. The crystal's own blast remains unclaimed.
        let closest = || {
            let at = contact.crystal?.map(|n| n as f32);
            if difficulty == crate::Difficulty::Peaceful {
                return None;
            }
            let distance = |p: &Observer| crate::life::dist(p.feet, at);
            observers
                .iter()
                .filter(|p| p.vulnerable && !p.position_only)
                .min_by(|a, b| distance(a).total_cmp(&distance(b)))
                .map(|p| p.owner)
        };
        if let Some(owner) = shooter.or_else(closest) {
            dragon_killed(|g, i| self.criterion(owner, g, i));
        }
    }

    /// Sniper Duel checks the source of the killing blow, then measures
    /// the skeleton's distance from the player receiving kill credit.
    pub(in crate::life) fn skeleton_shot(
        &mut self,
        owner: u64,
        observers: &[Observer],
        victim: Point,
        start: Option<&Point>,
    ) {
        if shooter_distance(observers, owner, victim, start) >= 50. {
            self.award(owner, Goal::Snipe);
        }
    }

    pub(in crate::life) fn shaft_hit(&mut self, owner: u64, trident: bool) {
        self.award(
            owner,
            if trident {
                Goal::ThrowTrident
            } else {
                Goal::ShootArrow
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::life::{Form, villagers::Outfit};

    #[test]
    fn damaging_a_display_cannot_earn_a_delayed_combat_kill() {
        let world = World::new(7);
        let mut life = Life::default();
        let mut hunter = Explorer::default();
        for kind in [Creature::Mannequin, Creature::ArmorStand] {
            life.entity([0.; 3], Body::Creature(kind), 1);
            let victim = life.entities.pop().unwrap();
            life.achievements.defeated(hunter.owner, &world, &victim);
        }
        life.deliver_progress(&mut hunter);
        assert!(!hunter.journal.has(Goal::Adventure));
        assert!(!hunter.journal.has(Goal::Enemy));
    }

    #[test]
    fn monster_list_separates_infected_villagers_and_does_not_include_every_spawn_category() {
        let world = World::new(7);
        let mut life = Life::default();
        let mut hunter = Explorer::default();
        for kind in [
            Creature::Chicken,
            Creature::Giant,
            Creature::Illusioner,
            Creature::Warden,
            Creature::SulfurCube,
        ] {
            life.entity([0.; 3], Body::Creature(kind), 1);
            hunter.defeated(&world, &life.entities.pop().unwrap());
        }
        assert!(hunter.journal.has(Goal::Adventure));
        assert!(!hunter.journal.has(Goal::Enemy));
        for (i, &kind) in SPECIES.iter().enumerate() {
            life.entity([0.; 3], Body::Creature(kind), 1);
            let e = life.entities.pop().unwrap();
            hunter.defeated(&world, &e);
            hunter.defeated(&world, &e);
            assert_eq!(
                hunter.journal.count(Goal::Monsters),
                i as u32 + 1,
                "{kind:?}"
            );
        }
        assert!(hunter.journal.has(Goal::Enemy));
        life.entity([0.; 3], Body::Young(Creature::Zombie), 1);
        let mut zombie = life.entities.pop().unwrap();
        hunter.defeated(&world, &zombie);
        assert_eq!(hunter.journal.count(Goal::Monsters), 40);
        zombie.form = Form::Infected(Outfit::from_code(1, true));
        hunter.defeated(&world, &zombie);
        assert_eq!(hunter.journal.count(Goal::Monsters), 41);
        let mut hunter: Explorer =
            serde_json::from_slice(&serde_json::to_vec(&hunter).unwrap()).unwrap();
        assert!(!hunter.journal.has(Goal::Monsters));
        hunter.defeated_dragon();
        assert!(hunter.journal.has(Goal::Monsters));
        let xp = (hunter.gear.levels, hunter.gear.progress);
        hunter.defeated_dragon();
        assert_eq!(xp, (hunter.gear.levels, hunter.gear.progress));
        let mut reference = Explorer::default();
        reference.gear.gain(200); // includes the Overworld ghast
        assert_eq!(xp, (reference.gear.levels, reference.gear.progress));
    }
}
