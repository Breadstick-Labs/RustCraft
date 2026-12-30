//! Shared removal and transformation rules for simulated creatures.
use super::*;
use Creature::*;

impl Creature {
    pub(in crate::life) fn head_item(self) -> Option<u16> {
        let head = match self {
            Creeper => Block::CreeperHead,
            Piglin => Block::PiglinHead,
            Skeleton => Block::SkeletonSkull,
            WitherSkeleton => Block::WitherSkeletonSkull,
            Zombie => Block::ZombieHead,
            _ => return None,
        };
        Some(head.launch_id())
    }

    pub(in crate::life) fn fireproof(self) -> bool {
        matches!(
            self,
            Blaze
                | MagmaCube
                | Ghast
                | Pigman
                | Shulker
                | Strider
                | Vex
                | Warden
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
        contact: Option<rustcraft_voxel::player::Contact>,
    ) -> bool {
        let p @ [x, _, z] = cell(self.at);
        if w.loaded(rustcraft_voxel::ChunkPos::at(x, z)).is_none() {
            return false;
        }
        let body = contact.unwrap_or_else(|| {
            rustcraft_voxel::player::body_contact(self.at, self.radius(), self.height(), |q| {
                w.loaded_block(q).unwrap_or(Block::Air)
            })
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
    /// The attacker's family determines this drop, regardless of weapon.
    pub(super) fn creeper_record(&mut self, w: &World, id: u64, point: Point, killer: Creature) {
        use crate::furnishings::Record;
        if matches!(
            killer,
            Skeleton | Stray | Bogged | Parched | WitherSkeleton | SkeletonHorse
        ) {
            let roll = mix(w.seed() ^ self.time ^ id) % Record::CREEPER_DISCS.len() as u64;
            let disc = *Record::CREEPER_DISCS.start() + roll as u16;
            self.drop_stack(point, Stack::one(disc));
        }
    }

    pub(in crate::life) fn strike_anvils(&mut self) {
        for entity in &mut self.entities {
            let (Body::Creature(kind) | Body::Young(kind)) = entity.body else {
                continue;
            };
            if kind == Creature::SulfurCube && self.families.carried.contains_key(&entity.id)
                || combat::storm_protected(&self.creature_recovery, entity, self.time)
            {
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
                    rescue::hands!(self).injure(
                        entity,
                        self.alchemy.damage(entity, damage),
                        &mut self.alchemy,
                    );
                }
            }
        }
    }

    /// Keep a transformed resident's identity, including names and passengers.
    pub(in crate::life) fn strike_creatures(
        &mut self,
        w: &mut World,
        strike: crate::environment::Lightning,
    ) {
        let mut bowls = Vec::new();
        for entity in &mut self.entities {
            let kind = match entity.body {
                Body::Creature(k) | Body::Young(k) => k,
                _ => continue,
            };
            if entity.health == 0 {
                continue;
            }
            let id = entity.id;
            let young = matches!(entity.body, Body::Young(_));
            if kind == Villager {
                // Intersect the villager's original body with the bolt. Cover
                // and space for an adult do not shield a child from conversion.
                // Widen before adding body dimensions. Rounding back to a
                // world coordinate can erase the last sliver of overlap.
                let [x, y, z] = entity.at.map(f64::from);
                let [sx, sy, sz] = strike.at.map(f64::from);
                let mob = Mob::unowned(Villager, entity.at, young);
                let reach = 3. + f64::from(mob.radius());
                if (x - (sx + 0.5)).abs() >= reach
                    || (z - (sz + 0.5)).abs() >= reach
                    || y + f64::from(mob.height()) <= sy - 3.
                    || y >= sy + 9.
                    || w.loaded_block(cell(entity.at)).is_none()
                {
                    continue;
                }
                // The staffed counter reserves its trader, as for infection.
                if self.rules.allows_monsters()
                    && !self.mill.as_ref().is_some_and(|m| m.trader == Some(id))
                {
                    self.careers.remove(&id);
                    self.families.forget(id);
                    self.environment.love.remove(&id);
                    self.environment.cooldown.remove(&id);
                    self.wild_since.remove(&id);
                    self.recent_hits.forget(id);
                    self.creature_recovery.remove(&id);
                    self.burning.remove(&id);
                    self.brains.remove(&id);
                    self.alchemy.clear_witch(id);
                    entity.form = Form::Natural;
                    entity.age = 0;
                    entity.body = Body::Creature(Witch);
                    entity.health = Witch.max_hp();
                    continue;
                }
            } else if !strike.hits(w, entity.at) {
                continue;
            }
            if kind == Turtle {
                // A bolt is lethal to a turtle. Keep its ordinary seagrass
                // roll in the death pass. Only this strike can add the bowl.
                let damage = self.alchemy.damage(entity, u8::MAX);
                rescue::hands!(self).injure(entity, damage, &mut self.alchemy);
                if !young && entity.health == 0 {
                    bowls.push(entity.at);
                }
                continue;
            }
            if kind == CopperGolem
                && !young
                && entity.form.coat() != 0
                && self.copper_weather.get(&id) != Some(&Patina::Waxed)
            {
                let stage = entity.form.coat();
                entity.set_patina(stage - 1);
                self.copper_weather.remove(&id);
            }
            if kind == Mooshroom {
                // Change only the coat. A separate fire can still hurt it.
                let coat = entity.form.coat();
                entity.paint(1 - coat);
                continue;
            }
            if kind == SulfurCube
                && (self.families.prime_cube(id, 120) || self.families.primer.contains_key(&id))
            {
                continue;
            }
            let rider = self
                .saddles
                .get(&id)
                .copied()
                .flatten()
                .filter(|(_, last)| !young && self.time.checked_sub(*last).is_some_and(|n| n <= 5));
            if kind == Pig
                && self.rules.allows_monsters()
                && terrain::fits(w, Mob::unowned(Pigman, entity.at, young), entity.at)
                && (rider.is_none() || horses::room_for_passenger(w, above(entity.at, 2.)))
            {
                self.wild_since.remove(&id);
                self.recent_hits.forget(id);
                entity.kit = loadout::pigman_kit(w.seed() ^ strike.tick ^ id.rotate_left(21));
                self.saddles.remove(&id);
                if let Some(seat) = rider {
                    self.pigman_riders.insert(id, seat);
                }
                self.environment.love.remove(&id);
                self.environment.cooldown.remove(&id);
                self.families.forget(id);
                self.burning.remove(&id);
                self.creature_recovery.remove(&id);
                self.brains.remove(&id);
                self.alchemy.infect(id);
                entity.form = Form::Natural;
                entity.body = if young {
                    Body::Young(Pigman)
                } else {
                    Body::Creature(Pigman)
                };
                entity.health = Pigman.max_hp();
                continue;
            }
            if kind == Creeper {
                // The bolt charges the creeper. Only the resulting fire can hurt it.
                self.creepers.entry(id).or_default().powered = true;
            } else if !combat::storm_protected(&self.creature_recovery, entity, self.time) {
                rescue::hands!(self).injure(
                    entity,
                    self.alchemy.damage(entity, 5),
                    &mut self.alchemy,
                );
            }
            if !kind.fireproof() {
                // Lightning adds a tick to an ongoing fire. A new fire
                // keeps its own duration, including when the old timer
                // expired on this turn before the wildlife sweep.
                let until = self.burning.entry(id).or_default();
                *until = if *until > self.time {
                    until.saturating_add(1)
                } else {
                    self.time.saturating_add(60)
                };
            }
        }
        for at in bowls {
            self.drop_stack(at, Stack::one(281));
        }
    }

    pub(in crate::life) fn sculk_death(
        &mut self,
        w: &mut World,
        at: Cell,
        victim: Option<u64>,
        xp: u32,
    ) -> bool {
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
            return charge > 0;
        }
        false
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
        // Player credit takes precedence over the last hostile attacker.
        let rose = self
            .flowers
            .rose_mobs
            .remove(&id)
            .filter(|_| !self.recent_hits.player_priority(id, self.time));
        let credit = self.recent_hits.claim(id, self.time);
        if let Some(hit) = credit.filter(|hit| !hit.paid()) {
            if let Some(owner) = hit.owner() {
                self.achievements.defeated(owner, w, &e);
            }
            self.recovery.reward(&mut self.encounter, &e, self.time);
            self.player_loot(&e, 0);
        } else {
            self.rose_for(w, e.at, rose);
        }
        if matches!(e.body, Body::Creature(SkeletonHorse | Skeleton)) {
            // The storm mount's own loot consumes its horse record.
            self.release_jockey(id);
        }
        let xp = self.recovery.base_reward(&e, self.time);
        if self.sculk_death(w, cell(e.at), Some(id), xp)
            && let Some(owner) = credit.and_then(|hit| hit.direct())
        {
            self.achievements
                .award(owner, crate::progress::Goal::SculkKill);
        }
        let until = self.time + u64::from(DEATH_TICKS);
        if matches!(e.body, Body::Creature(Evoker)) {
            self.waves.fallen_evoker(id, until);
        }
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
        // Mounted loot queries the original pair before either survivor walks away.
        self.release_passenger_mob(id);
        self.recovery.jockey_chickens.remove(&id);
        self.release_gear(&e, Some(looting));
        if matches!(e.body, Body::Creature(kind) if kind.tack_mount() && !kind.horse_mount())
            && let Some(h) = self.horses.remove(&id)
        {
            for piece in [h.tack.saddle, h.tack.armor].into_iter().flatten() {
                self.drop_stack(e.at, piece);
            }
        }
        if let Some(state) = self.displays.remove(&id) {
            for piece in state.stacks() {
                self.drop_stack(e.at, piece);
            }
        }
        if let Some(piece) = self.alchemy.wolf_armor.remove(&e.id) {
            self.drop_stack(e.at, piece);
        }
        if matches!(e.body, Body::Creature(CopperGolem)) {
            self.copper_weather.remove(&id);
            self.spill_copper_cargo(id, e.at);
        }
        if matches!(e.body, Body::Creature(Allay)) {
            self.spill_allay(&e);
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
        self.families.forget(id);
        self.careers.remove(&id);
        self.creature_recovery.remove(&id);
        let powered = self.creepers.remove(&id).is_some_and(|c| c.powered);
        let recoil = self.brains.remove(&id).and_then(|b| b.navigation.recoil);
        // Swallowed cubes and broken stands have no death animation.
        if meal.is_some() || matches!(e.body, Body::Creature(ArmorStand)) {
            return;
        }
        e.health = 0;
        self.defeated.push(Defeated {
            until,
            resident: e,
            recoil,
            powered,
        });
    }

    pub(in crate::life) fn advance_defeated(&mut self, w: &mut World) {
        self.defeated.retain_mut(
            |Defeated {
                 until,
                 resident: e,
                 recoil,
                 ..
             }| {
                if *until <= self.time {
                    return false;
                }
                if recoil.is_some()
                    && let Some(me) = e.collision_body()
                {
                    // This short-lived view must not stream terrain after the
                    // resident has gone and its rewards have been settled.
                    navigation::advance_recoil(recoil, w, e, me, terrain::TerrainRead::Loaded);
                }
                true
            },
        );
    }

    fn split_cube(&mut self, w: &mut World, kind: Creature, parent: &Entity) {
        let at = parent.at;
        let id = parent.id;
        // Match the simulation's per-individual draw. Removing a different
        // parent first must not change the size of this group.
        let draw = mix(w.seed() ^ id.rotate_left(31) ^ self.time);
        let mut remaining = 2 + draw % 3;
        let size = parent.cube_size().unwrap();
        let child_size = size / 2;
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
        // Marked cubes start a half block up, a quarter parent-width
        // either side of center. Preserve the old split for unmarked saves.
        let legacy = parent.form == Form::Natural;
        let step = if legacy {
            child.radius() + 0.02
        } else {
            f32::from(size) * 0.13
        };
        let y = if legacy { at[1] } else { at[1] + 0.5 };
        // Rounding towards the center would make adjacent siblings overlap.
        let offset = |axis: f32, delta: f32| {
            let edge = axis + delta;
            if legacy || (edge - axis).abs() >= delta.abs() {
                edge
            } else if delta < 0. {
                edge.next_down()
            } else {
                edge.next_up()
            }
        };
        let mut quadrants = [[-step, -step], [step, -step], [-step, step], [step, step]];
        if legacy {
            quadrants[1..].rotate_right(1);
        }
        // Keep axial alternatives for a clear side or a one-block lane.
        let fallback = [[-step, 0.], [step, 0.], [0., -step], [0., step], [0., 0.]];
        for [dx, dz] in quadrants.into_iter().chain(fallback) {
            let candidate = Mob {
                at: [offset(at[0], dx), y, offset(at[2], dz)],
                ..child
            };
            if terrain::fits(w, candidate, candidate.at) && self.room_for(candidate) {
                if legacy {
                    self.entity(candidate.at, Body::Young(kind), 2);
                } else {
                    self.cube_arrival(candidate);
                }
                if let Some(name) = self.names.get(&id).cloned() {
                    self.names.insert(self.next_id, name);
                    self.wild_since.remove(&self.next_id);
                } else if self.wild_since.contains_key(&id) {
                    self.wild_since.insert(self.next_id, self.time);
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
