//! Shared removal and transformation rules for simulated creatures.
use super::*;
use Creature::*;

impl Creature {
    pub(in crate::life) fn head_item(self) -> Option<u16> {
        let head = match self {
            Creeper => Block::CreeperHead,
            Skeleton => Block::SkeletonSkull,
            WitherSkeleton => Block::WitherSkeletonSkull,
            Zombie => Block::ZombieHead,
            _ => return None,
        };
        Some(head.launch_id())
    }

    pub(super) fn fireproof(self) -> bool {
        matches!(
            self,
            Blaze
                | MagmaCube
                | Ghast
                | Pigman
                | Shulker
                | Strider
                | WitherSkeleton
                | Wither
                | Zoglin
        )
    }
}

impl Mob {
    /// Use the same waterline and basin rim as players, with this animal's
    /// body size. A passive pen must not generate the next column just for
    /// a sample at its edge. An unloaded pen keeps its existing timer.
    pub(super) fn quench(
        self,
        w: &mut World,
        env: &mut crate::environment::Environment,
        now: u64,
        simulated: bool,
    ) -> bool {
        let p @ [x, _, z] = cell(self.at);
        if !simulated && w.loaded(rustcraft_voxel::ChunkPos::at(x, z)).is_none() {
            return false;
        }
        let body =
            rustcraft_voxel::player::body_contact(self.at, self.radius(), self.height(), |q| {
                if simulated {
                    at(w, q)
                } else {
                    w.loaded_block(q).unwrap_or(Block::Air)
                }
            });
        if body.water {
            return true;
        }
        // An animal still alight on entry spends one measure. The vessel
        // and all of its support faces stay in place.
        if body
            .quench(p)
            .is_some_and(|(p, next)| env.set(w, now, p, next))
        {
            return true;
        }
        let top = (self.at[1] + self.height()).ceil() as i32;
        env.weather.precipitation_from(w, [x, top, z])
            == Some(crate::environment::Precipitation::Rain)
    }
}

impl Life {
    pub(in crate::life) fn strike_anvils(&mut self) {
        for entity in &mut self.entities {
            let (Body::Creature(kind) | Body::Young(kind)) = entity.body else {
                continue;
            };
            if kind == Creature::SulfurCube && self.families.carried.contains_key(&entity.id) {
                continue;
            }
            let mob = Mob::unowned(kind, entity.at, matches!(entity.body, Body::Young(_)));
            let [x, y, z] = entity.at;
            let r = mob.radius();
            for &(cell, damage) in &self.environment.anvil_impacts {
                let [cx, cy, cz] = cell.map(|c| c as f32);
                if x + r > cx
                    && x - r < cx + 1.
                    && z + r > cz
                    && z - r < cz + 1.
                    && y + mob.height() > cy
                    && y < cy + 1.
                {
                    entity.health = entity
                        .health
                        .saturating_sub(self.alchemy.damage(entity, damage));
                }
            }
        }
    }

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
            if kind == SulfurCube
                && (self.families.prime_cube(id, 120) || self.families.primer.contains_key(&id))
            {
                continue;
            }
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
                self.alchemy.infect(id);
                entity.body = Body::Creature(Pigman);
                entity.health = Pigman.max_hp();
                continue;
            }
            if kind == Creeper {
                self.charged_creepers.insert(id);
            }
            entity.health = entity.health.saturating_sub(self.alchemy.damage(entity, 5));
            if !kind.fireproof() {
                self.burning.insert(id, self.time + 60);
            }
        }
    }

    pub(in crate::life) fn sculk_death(
        &mut self,
        w: &mut World,
        at: Cell,
        victim: Option<u64>,
        xp: u32,
    ) {
        self.machines
            .vibrate(w, at, self.time, 15, victim.is_none());
        let catalyst = w
            .sculk_near(at)
            .filter(|&(_, b, d)| b.launch_id() == 4331 && d <= 64)
            .min_by_key(|&(p, _, d)| (d, p))
            .map(|(p, _, _)| p);
        if let Some(p) = catalyst {
            self.machines.sculk_bloom(w, p, self.time);
            let charge = victim
                .and_then(|id| self.encounter.consume_creature_reward(id))
                .unwrap_or(xp);
            self.environment.seed_sculk(w, self.time, at, charge);
        }
    }

    /// Called once, after removal. Ownership of the hit and its experience
    /// are resolved by the caller. Environmental losses have no owner.
    pub(in crate::life) fn finish_creature(&mut self, w: &mut World, e: Entity, looting: u8) {
        self.finish_loss(w, e, looting, None);
    }

    pub(super) fn finish_loss(
        &mut self,
        w: &mut World,
        mut e: Entity,
        looting: u8,
        meal: Option<Stack>,
    ) {
        let id = e.id;
        if matches!(e.body, Body::Creature(SkeletonHorse | Skeleton)) {
            self.release_jockey(id);
        }
        let xp = e.sized_cube_xp().unwrap_or_else(|| match e.body {
            Body::Creature(k) => crate::encounter::Encounter::creature_xp(k, self.time),
            _ => 0,
        });
        self.sculk_death(w, cell(e.at), Some(id), xp);
        let until = self.time + u64::from(DEATH_TICKS);
        self.alchemy.shed(&e);
        // Keep the markings on the short defeat animation. Losing the
        // side channel here would also invalidate the whole client frame.
        if let Some(crate::fish::Fish::Tropical(fish)) = self.fish_at(&e) {
            self.defeated_patterns.insert(id, (until, fish.pattern));
        }
        if e.glow_squid() {
            self.glow_squids.remove(&id);
        }
        if let Some(drop) = meal {
            self.forget_attacker(id);
            self.burning.remove(&id);
            self.drop_stack(e.at, drop);
        } else {
            self.creature_loot(&e, looting);
        }
        self.release_gear(&e, Some(looting));
        if let Some(piece) = self.alchemy.wolf_armor.remove(&e.id) {
            self.drop_stack(e.at, piece);
        }
        if matches!(e.body, Body::Creature(Allay)) {
            self.spill_allay(&e);
        }
        if let Some(mouth) = self.families.mouths.remove(&e.id) {
            self.drop_stack(e.at, mouth.item);
        }
        if matches!(e.body, Body::Creature(SulfurCube)) {
            for side in [-0.25, 0.25] {
                let mut at = e.at;
                at[0] += side;
                self.entity(at, Body::Young(SulfurCube), 4);
                if let Some(name) = self.names.get(&id).cloned() {
                    self.names.insert(self.next_id, name);
                } else {
                    self.wild_since.insert(self.next_id, self.time);
                }
            }
        }
        if let Body::Creature(kind @ (Slime | MagmaCube)) = e.body {
            self.split_cube(w, kind, &e);
        }
        self.names.remove(&id);
        self.environment.love.remove(&id);
        self.environment.cooldown.remove(&id);
        self.environment.angry.remove(&id);
        self.environment.owner.remove(&id);
        self.environment.sitting.remove(&id);
        self.environment.shorn.remove(&id);
        self.families.forget(id);
        self.careers.remove(&id);
        self.creature_recovery.remove(&id);
        self.creeper_fuses.remove(&id);
        let recoil = self.brains.remove(&id).and_then(|b| b.navigation.recoil);
        // A swallowed cube disappears immediately, with no death animation.
        if meal.is_some() {
            return;
        }
        if self.charged_creepers.remove(&id) {
            e.body = Body::ChargedCreeper;
        }
        e.health = 0;
        self.defeated.push((until, e, recoil));
    }

    pub(in crate::life) fn advance_defeated(&mut self, w: &mut World) {
        self.defeated.retain_mut(|(until, e, recoil)| {
            if *until <= self.time {
                return false;
            }
            if recoil.is_some()
                && let Some(me) = e.collision_body()
            {
                navigation::advance_recoil(recoil, w, e, me);
            }
            true
        });
    }

    fn split_cube(&mut self, w: &mut World, kind: Creature, parent: &Entity) {
        let at = parent.at;
        let id = parent.id;
        // Match the simulation's per-individual draw. Removing a different
        // parent first must not change the size of this group.
        let draw = mix(w.seed() ^ id.rotate_left(31) ^ self.time);
        let mut remaining = 2 + draw % 3;
        let child_size = parent.cube_size().unwrap() / 2;
        if child_size == 0 {
            return;
        }
        let child = Mob::sized_cube(kind, at, child_size);
        // Allow a parent grazing a wall to split on its unobstructed
        // side. Never emerge from inside a solid block.
        let [x, y, z] = cell(at);
        if w.get(x, y, z).is_solid() {
            return;
        }
        // Separate siblings by at least a full body width. Include axial
        // positions for one-block lanes and account for f32 rounding.
        let step = child.radius() + 0.02;
        for [dx, dz] in [
            [-step, -step],
            [step, step],
            [step, -step],
            [-step, step],
            [-step, 0.],
            [step, 0.],
            [0., -step],
            [0., step],
            [0., 0.],
        ] {
            let candidate = Mob {
                at: [at[0] + dx, at[1], at[2] + dz],
                ..child
            };
            if terrain::fits(w, candidate, candidate.at) && self.room_for(candidate) {
                if parent.fleece & 3 == 0 {
                    self.entity(candidate.at, Body::Young(kind), 2);
                } else {
                    self.cube_arrival(candidate);
                }
                if let Some(name) = self.names.get(&id).cloned() {
                    self.names.insert(self.next_id, name);
                    self.wild_since.remove(&self.next_id);
                }
                remaining -= 1;
                if remaining == 0 {
                    break;
                }
            }
        }
    }
}

#[test]
fn sculk_nearest_catalyst_claims_only_its_victim_and_blooms_even_without_xp() {
    use rustcraft_voxel::machines::DeviceSound;
    let mut l = Life::default();
    let mut w = World::new(45);
    let feet = [15.5, 116., 0.5];
    w.set(15, 115, 0, Block::Stone);
    w.set(16, 116, 0, Block::SculkCatalyst);
    w.set(13, 116, 0, Block::SculkCatalyst);
    l.spawn_creature(feet, Zombie);
    let e = l.entities.pop().unwrap();
    l.encounter.drop_experience(1, feet, l.time);
    l.recovery.reward(&mut l.encounter, &e, l.time);
    assert_eq!(l.encounter.view(feet).rewards.len(), 2);
    l.finish_creature(&mut w, e, 0);
    assert_eq!(l.encounter.view(feet).rewards.len(), 1);
    assert_eq!(w.get(15, 115, 0), Block::Sculk);
    assert_eq!(w.get(13, 116, 0), Block::SculkCatalyst);
    assert_eq!(w.get(16, 116, 0), Block::SculkCatalystBloom);
    let sound = l
        .machines
        .audible_devices(0, feet)
        .find(|e| e.sound == DeviceSound::SculkBloom)
        .unwrap();
    assert_eq!((sound.radius(), sound.sound.volume()), (12., 0.5));
    l.machines.tick(&mut w, 8);
    assert_eq!(w.get(16, 116, 0), Block::SculkCatalyst);
    w.set(15, 115, 0, Block::Dirt);
    l.spawn_creature(feet, Villager);
    let e = l.entities.pop().unwrap();
    l.finish_creature(&mut w, e, 0);
    assert_eq!(w.get(16, 116, 0), Block::SculkCatalystBloom);
    assert_eq!(w.get(15, 115, 0), Block::Dirt);
}
