//! Shared removal and transformation rules for simulated creatures.
use super::*;
use Creature::*;

impl Creature {
    pub(super) fn fireproof(self) -> bool {
        matches!(self, Blaze | MagmaCube | Ghast | Pigman)
    }
}

impl Entity {
    /// A clear destination alone could put a whole group on the other side
    /// of a wall. Keep the original center if the parent cannot move there.
    pub(in crate::life) fn clear_split_path(&self, w: &mut World, target: Point) -> bool {
        let Body::Creature(kind @ (Slime | MagmaCube)) = self.body else {
            return true;
        };
        let parent = Mob::unowned(kind, self.at, false);
        // At most 2.4 blocks of displacement, sampled inside the body radius.
        (1..=12).all(|step| {
            let at = std::array::from_fn(|i| {
                self.at[i] + (target[i] - self.at[i]) * (step as f32 / 12.)
            });
            terrain::fits(w, parent, at)
        })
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
            self.split_cube(w, kind, e.at, id);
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

    fn split_cube(&mut self, w: &mut World, kind: Creature, at: Point, id: u64) {
        // Match the simulation's per-individual draw. Removing a different
        // parent first must not change the size of this group.
        let draw = mix(w.seed() ^ id.rotate_left(31) ^ self.time);
        let mut remaining = 2 + draw % 3;
        let child = Mob::unowned(kind, at, true);
        if !terrain::fits(w, child, at) {
            return;
        }
        // Four non-overlapping corners fit inside the original footprint.
        // Prefer opposite corners, then try edges and center in a tight space.
        for [dx, dz] in [
            [-0.22, -0.22],
            [0.22, 0.22],
            [0.22, -0.22],
            [-0.22, 0.22],
            [-0.22, 0.],
            [0.22, 0.],
            [0., -0.22],
            [0., 0.22],
            [0., 0.],
        ] {
            let candidate = Mob {
                at: [at[0] + dx, at[1], at[2] + dz],
                ..child
            };
            if terrain::fits(w, candidate, candidate.at) && self.room_for(candidate) {
                self.entity(candidate.at, Body::Young(kind), 2);
                remaining -= 1;
                if remaining == 0 {
                    break;
                }
            }
        }
    }
}
