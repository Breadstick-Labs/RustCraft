//! Shared removal and transformation rules for simulated creatures.
use super::*;
use Creature::*;

impl Creature {
    pub(super) fn fireproof(self) -> bool {
        matches!(self, Blaze | MagmaCube | Ghast | Pigman)
    }
}

impl Life {
    /// Lightning can change a pig's body without creating a second resident.
    /// Keep the hit and the burn when a monster cannot occupy that space.
    pub(in crate::life) fn strike_creatures(
        &mut self,
        w: &mut World,
        strike: crate::environment::Lightning,
    ) {
        for entity in &mut self.entities {
            let kind = match entity.body {
                Body::Creature(k) | Body::Young(k) => k,
                _ => continue,
            };
            if entity.health == 0 || !strike.hits(w, entity.at) {
                continue;
            }
            let id = entity.id;
            if kind == Pig
                && self.rules.allows_monsters()
                && terrain::fits(w, Mob::unowned(Pigman, entity.at, false), entity.at)
            {
                self.environment.love.remove(&id);
                self.environment.cooldown.remove(&id);
                self.families.forget(id);
                self.burning.remove(&id);
                self.creature_recovery.remove(&id);
                self.brains.remove(&id);
                entity.body = Body::Creature(Pigman);
                entity.health = Pigman.max_hp();
                continue;
            }
            if kind == Creeper {
                self.charged_creepers.insert(id);
            }
            entity.health = entity.health.saturating_sub(5);
            if !kind.fireproof() {
                self.burning.insert(id, self.time + 60);
            }
        }
    }

    /// Called once, after removal. Ownership of the hit and its experience
    /// are resolved by the caller. Environmental losses have no owner.
    pub(in crate::life) fn finish_creature(&mut self, w: &mut World, mut e: Entity, looting: u8) {
        let id = e.id;
        self.creature_loot(&e, looting);
        if let Body::Creature(kind @ (Slime | MagmaCube)) = e.body {
            self.split_cube(w, kind, e.at);
        }
        self.environment.love.remove(&id);
        self.environment.cooldown.remove(&id);
        self.environment.angry.remove(&id);
        self.environment.owner.remove(&id);
        self.environment.sitting.remove(&id);
        self.environment.shorn.remove(&id);
        self.families.forget(id);
        self.creature_recovery.remove(&id);
        self.creeper_fuses.remove(&id);
        self.brains.remove(&id);
        if self.charged_creepers.remove(&id) {
            e.body = Body::ChargedCreeper;
        }
        self.defeated.push((self.time + 4, e));
    }

    fn split_cube(&mut self, w: &mut World, kind: Creature, at: Point) {
        // Keep the children inside the parent's footprint. Prefer opposite
        // sides but check actual clearance after knockback or a world edit.
        let child = Mob::unowned(kind, at, true);
        let mut first = None;
        for [dx, dz] in [
            [-0.22, 0.],
            [0.22, 0.],
            [0., -0.22],
            [0., 0.22],
            [-0.22, -0.22],
            [0.22, 0.22],
            [0.22, -0.22],
            [-0.22, 0.22],
            [0., 0.],
        ] {
            let candidate = Mob {
                at: [at[0] + dx, at[1], at[2] + dz],
                ..child
            };
            if first.is_some_and(|old| candidate.overlaps(old))
                || !terrain::fits(w, candidate, candidate.at)
            {
                continue;
            }
            self.entity(candidate.at, Body::Young(kind), 2);
            if first.is_some() {
                break;
            }
            first = Some(candidate);
        }
    }
}
