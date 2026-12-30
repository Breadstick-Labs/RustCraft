use super::*;

pub const SHIELD: u16 = 700;
pub const SPYGLASS: u16 = 840;
pub const GUARD_DELAY: u8 = 5;
pub const FIRST_GUARD_POSE: u8 = 22;
pub const LAST_GUARD_POSE: u8 = FIRST_GUARD_POSE + GUARD_DELAY - 1;

/// A ready guard shares the sword pose. Higher values lift the shield over
/// five ticks. Bow draws retain their original range of one through 21.
pub fn guard_lift(pose: Option<u8>) -> f32 {
    match pose {
        Some(0) => 1.,
        Some(n @ FIRST_GUARD_POSE..=LAST_GUARD_POSE) => {
            f32::from(n - FIRST_GUARD_POSE) / f32::from(GUARD_DELAY)
        }
        _ => 0.,
    }
}

/// The host records the first pressed tick and owns ammunition, wear and release.
#[derive(Clone, Copy, Debug)]
pub(super) struct WeaponUse {
    pub hand: Hand,
    pub slot: usize,
    pub item: u16,
    pub since: u64,
}

impl WeaponUse {
    pub(super) fn matches(self, actor: &Explorer, slot: usize) -> bool {
        let stack = actor.stack_in(self.hand, slot);
        self.slot == slot && stack.is_some_and(|s| s.id == self.item)
    }
}

pub fn holdable(item: u16) -> bool {
    item == SPYGLASS
        || matches!(
            crate::equipment(item).kind,
            crate::EquipmentKind::Bow
                | crate::EquipmentKind::Crossbow
                | crate::EquipmentKind::Sword
                | crate::EquipmentKind::Shield
                | crate::EquipmentKind::Trident
                | crate::EquipmentKind::Spear
        )
}

mod attributes;
pub mod spear;
pub use attributes::{Attack, weapon};

/// Mob attributes already include their unarmed damage. Only add the
/// item's modifier, rounding once after Sharpness to a whole health point.
pub(super) fn armed_hit(base: u8, item: Stack) -> u8 {
    let bonus = weapon(item.id).map_or(0., |a| a.damage - 1.);
    let sharpness = item.active_spells().level(16);
    let enchant = if sharpness > 0 {
        (1. + f32::from(sharpness)) * 0.5
    } else {
        0.
    };
    base.saturating_add((bonus + enchant).round() as u8)
}

impl Explorer {
    /// Peer melee is resolved before the normal action pass. A charging
    /// spear owns the attack even if the selected slot is empty.
    pub fn charging_spear(&self, slot: usize) -> bool {
        self.weapon
            .is_some_and(|u| spear::profile(u.item).is_some() && u.matches(self, slot))
    }

    pub fn movement_speed(&self, sprint: bool) -> f32 {
        self.gear.speed()
            * if self
                .weapon
                .is_some_and(|h| spear::profile(h.item).is_none())
                || self.interaction.eating()
            {
                0.2
            } else if sprint {
                1.3
            } else {
                1.
            }
    }

    pub fn blocking(&self) -> bool {
        self.weapon
            .is_some_and(|held| crate::equipment(held.item).kind == crate::EquipmentKind::Sword)
    }

    /// Commands run after the avatar tick. Reconcile a release or changed
    /// stack before observers receive this tick's hands and animation.
    pub fn sync_weapon(&mut self, now: u64, slot: usize) {
        if self.weapon.is_some_and(|held| {
            !held.matches(self, slot)
                || held.item == SPYGLASS
                    && (now.saturating_sub(held.since) >= 1200
                        || self.vitals.health == 0
                        || self.interaction.hand != held.hand
                        || self.station != Station::Closed)
        }) {
            self.weapon = None;
        }
        self.weapon_pose = self.weapon_progress(now);
    }

    pub(super) fn weapon_progress(&self, now: u64) -> Option<u8> {
        let held = self.weapon?;
        let elapsed = now.saturating_sub(held.since);
        let pose = match crate::equipment(held.item).kind {
            crate::EquipmentKind::Bow => 1 + elapsed.min(20) as u8,
            crate::EquipmentKind::Crossbow => 1 + (elapsed.min(25) * 4 / 5) as u8,
            crate::EquipmentKind::Trident => 1 + 2 * elapsed.min(10) as u8,
            crate::EquipmentKind::Spear => spear::profile(held.item)?.pose(elapsed),
            crate::EquipmentKind::Shield if elapsed < u64::from(GUARD_DELAY) => {
                FIRST_GUARD_POSE + elapsed as u8
            }
            _ => 0,
        };
        Some(if held.hand == Hand::Off {
            pose | super::offhand::LEFT
        } else {
            pose
        })
    }

    /// Resolve direction per source before selecting the strongest
    /// unblocked hit. A second burst can arrive from behind the guard.
    pub(super) fn blast_hit(
        &mut self,
        now: u64,
        difficulty: Difficulty,
        world: &mut World,
        feet: Point,
        (burst, attacker): (
            &rustcraft_voxel::machines::Blast,
            Option<mechanisms::BlastAttack>,
        ),
        mut launch: impl FnMut(BlastImpulse),
    ) -> u8 {
        let (damage, strength) = burst.player_impact(world, feet);
        if damage == 0 {
            return 0;
        }
        let origin = burst.origin();
        if strength > 0. && self.mount.is_none() {
            // Blast Protection stacks across pieces and affects only this
            // impulse. Do not clear momentum or unground a fully protected player.
            let levels = self.gear.armor_enchantment(3);
            let remaining = 100u16.saturating_sub(15 * u16::from(levels));
            if remaining > 0 {
                self.launched(None);
                launch(BlastImpulse {
                    origin,
                    strength: strength * (f32::from(remaining) / 100.),
                });
            }
        }
        // Difficulty affects only the player hit, not the crater, nearby
        // creatures or the impulse. Scale before shield wear and immunity.
        let damage = arrows::flight::scaled(damage, difficulty.for_mode(self.mode));
        let incoming = std::array::from_fn(|i| feet[i] - origin[i]);
        if self.guard_hit(now, incoming, damage) {
            self.record_block(attacker.map(mechanisms::BlastAttack::source), false);
            0
        } else {
            damage
        }
    }

    pub(super) fn guard_against(
        &mut self,
        now: u64,
        incoming: Point,
        damage: u8,
        source: Combatant,
    ) -> bool {
        if !self.guard_hit(now, incoming, damage) {
            return false;
        }
        self.record_block(Some(source), false);
        true
    }

    /// Incoming points from the source toward the defender. Shield coverage
    /// follows the player's current horizontal view even after a turn. Test
    /// before hurt recovery, armor, knockback and on-hit effects.
    pub(super) fn guard_hit(&mut self, now: u64, incoming: Point, damage: u8) -> bool {
        let Some(held) = self.weapon.filter(|h| h.item == SHIELD) else {
            return false;
        };
        let [dx, _, dz] = incoming;
        let [x, z] = self.guard_facing;
        let dot = dx * x + dz * z;
        if damage == 0
            || self.vitals.health == 0
            || now.saturating_sub(held.since) < u64::from(GUARD_DELAY)
            || !dot.is_finite()
            || dot > 0.
            || dx.hypot(dz) < 1e-6
            || x.hypot(z) < 1e-6
            || !matches!(self.station, Station::Closed)
        {
            return false;
        }
        let survival = self.mode != crate::progress::Mode::Creative;
        let slot = self.stack_in_mut(held.hand, held.slot);
        if slot.is_none_or(|stack| stack.id != SHIELD) {
            return false;
        }
        if damage >= 3 && survival {
            crate::equipment::spend_tool_points(slot, damage.saturating_add(1), now);
        }
        let sound = if slot.is_none() {
            self.weapon = None;
            self.weapon_pose = None;
            ActionSound::ShieldBreak
        } else {
            ActionSound::ShieldBlock
        };
        self.interaction.last_sound = Some((now, sound));
        true
    }

    fn held_rocket(&self, slot: usize) -> bool {
        self.stack_in(self.acting.other(), slot)
            .is_some_and(|s| s.id == crate::fireworks::ROCKET && s.valid())
    }

    fn crossbow_ammunition(&mut self, slot: usize) -> Option<Stack> {
        if !self.held_rocket(slot) {
            return self.ammunition(false);
        }
        let source = self.acting.other();
        if self.mode == crate::progress::Mode::Creative {
            return self.stack_in(source, slot).map(|s| Stack { count: 1, ..s });
        }
        crate::inventory::take_one(self.stack_in_mut(source, slot))
    }

    pub fn melee_damage(&self, base: u8) -> u8 {
        if self.falling && !self.blocking() && !self.protected_from_falls() {
            base.saturating_add(base / 2)
        } else {
            base
        }
    }
}

impl Life {
    pub(super) fn finish_loading(&self, a: &mut Explorer) {
        let Some(held) = a.weapon else { return };
        if held.item != 532 || self.time.saturating_sub(held.since) < 25 {
            return;
        }
        a.weapon = None;
        let load = |actor: &mut Explorer| {
            if actor
                .held(held.slot)
                .is_some_and(|s| s.id == 532 && s.loaded_arrow().is_none() && s.valid())
                && let Some(arrow) = actor.crossbow_ammunition(held.slot)
                && let Some(tool) = actor.held_mut(held.slot)
            {
                tool.load_arrow(arrow);
            }
        };
        a.with_hand(held.hand, load);
    }

    fn discharge(&mut self, a: &mut Explorer, aim: Aim, motion: Point, arrow: Stack) {
        if self.entities.len() >= 256 {
            return;
        }
        a.weapon = None;
        let creative = a.mode == crate::progress::Mode::Creative;
        let height = a.eye_height(false);
        let slot = a.held_mut(aim.slot);
        if let Some(tool) = slot {
            tool.unload_arrow();
        }
        let mut origin = aim.feet;
        origin[1] += height - 0.1;
        if arrow.id == crate::fireworks::ROCKET {
            if !creative {
                crate::equipment::spend_tool_points(slot, 3, self.time);
            }
            let velocity = self.projectile_velocity(aim.direction, 1.6, 1., motion);
            self.fire_rocket(arrow, origin, velocity, Some(a.owner));
            a.achieve(crate::progress::Goal::ShootCrossbow);
            a.journal.use_item(532);
            return;
        }
        if !creative {
            crate::use_tool(a.held_mut(aim.slot), self.time);
        }
        let velocity = std::array::from_fn(|i| aim.direction[i] * 3.15 + motion[i]);
        let id = self.launch_projectile(origin, velocity, 262, Some(a.owner));
        self.drawn_arrows.insert(id, (true, !creative));
        if creative {
            self.arrow_flights.entry(id).or_default().creative_shot = true;
        }
        if arrow.id != 262 {
            self.alchemy.payloads.insert(id, arrow);
        }
        self.arrow_flights.entry(id).or_default().crossbow = true;
        a.achieve(crate::progress::Goal::ShootCrossbow);
        a.journal.use_item(532);
    }

    pub(crate) fn wield(
        &mut self,
        actor: &mut Explorer,
        aim: Aim,
        cmd: Option<Command>,
        motion: Point,
    ) -> bool {
        let item = actor.held(aim.slot).map_or(0, |s| s.id);
        match cmd {
            Some(Command::Use) if holdable(item) => {
                // A placement into air can still succeed on a later repeat.
                // An offhand scope must agree with the owner's targeting hand.
                if item == SPYGLASS
                    && actor.acting == Hand::Off
                    && actor
                        .targeting_stack(aim.slot)
                        .is_none_or(|s| s.id != SPYGLASS)
                {
                    return false;
                }
                if let Some(arrow) = actor.held(aim.slot).and_then(Stack::loaded_arrow) {
                    self.discharge(actor, aim, motion, arrow);
                    return true;
                }
                if item == 531
                    && actor
                        .held(aim.slot)
                        .is_none_or(|s| !arrows::Trident::ready(s))
                {
                    return true;
                }
                // A later pickup cannot charge a draw that never started.
                if matches!(
                    crate::equipment(item).kind,
                    crate::EquipmentKind::Bow | crate::EquipmentKind::Crossbow
                ) && actor.mode != crate::progress::Mode::Creative
                    && !(item == 532 && actor.held_rocket(aim.slot))
                    && actor.arrow_slot().is_none()
                {
                    return true;
                }
                if item == SHIELD {
                    if self.afflictions.disabled(actor.owner, self.time) {
                        return true;
                    }
                    actor.guard_facing = [aim.direction[0], aim.direction[2]];
                }
                if item == SPYGLASS && actor.weapon.is_none() {
                    actor.journal.use_item(SPYGLASS);
                }
                actor.weapon.get_or_insert(WeaponUse {
                    hand: actor.acting,
                    slot: aim.slot,
                    item,
                    since: self.time,
                });
                true
            }
            Some(Command::ReleaseWeapon) => {
                if item == 532
                    && actor
                        .weapon
                        .is_some_and(|h| h.slot == aim.slot && h.item == item)
                {
                    self.finish_loading(actor);
                    actor.weapon = None;
                    return true;
                }
                let Some(held) = actor.weapon.take() else {
                    return true;
                };
                if item != held.item || held.slot != aim.slot || self.entities.len() >= 256 {
                    return true;
                }
                if item == 531 {
                    if self.time.saturating_sub(held.since) >= 10 {
                        self.throw_trident(actor, aim, motion);
                    }
                    return true;
                }
                if crate::equipment(held.item).kind != crate::EquipmentKind::Bow {
                    return true;
                }
                let ticks = self.time.saturating_sub(held.since).min(20) as f32 / 20.;
                let power = (ticks * ticks + 2. * ticks) / 3.;
                if power < 0.1 {
                    return true;
                }
                let creative = actor.mode == crate::progress::Mode::Creative;
                let Some(weapon) = actor.held(aim.slot) else {
                    return true;
                };
                let infinity = weapon.spells().level(crate::enchant::INFINITY) != 0;
                let Some(ammo) = actor.ammunition(infinity) else {
                    return true;
                };
                if !creative {
                    crate::use_tool(actor.held_mut(aim.slot), self.time);
                }
                let origin = [
                    aim.feet[0],
                    aim.feet[1] + actor.eye_height(false),
                    aim.feet[2],
                ];
                let id = self.launch_projectile(
                    origin,
                    aim.direction.map(|n| n * 3. * power),
                    262,
                    Some(actor.owner),
                );
                let physical = !(creative || infinity && ammo.id == 262);
                self.drawn_arrows.insert(id, (ticks == 1., physical));
                if creative {
                    self.arrow_flights.entry(id).or_default().creative_shot = true;
                }
                if weapon.spells().0 != 0 {
                    self.arrow_flights.entry(id).or_default().bow =
                        arrows::flight::BowShot::capture(weapon, self.entities.last_mut().unwrap());
                }
                if ammo.id != 262 {
                    self.alchemy.payloads.insert(id, ammo);
                }
                true
            }
            _ => false,
        }
    }
}

pub const HURT_TICKS: u64 = 10;

// Gate arrivals may predate the destination's first tick. Storm riders
// instead store a protected interval starting up to 50 ticks in the future.
pub(super) fn recovering(tick: u64, last: u64, damage: u8) -> bool {
    tick.wrapping_sub(last) < HURT_TICKS
        || damage == u8::MAX && last.wrapping_sub(tick) <= 60 - HURT_TICKS
}

// Environmental hits bypass normal injury cooldowns, but must respect
// the shared 60-tick protection of newly summoned horsemen and mounts.
pub(super) fn storm_protected(
    recovery: &std::collections::BTreeMap<u64, (u64, u8)>,
    e: &Entity,
    tick: u64,
) -> bool {
    matches!(
        e.body,
        Body::Creature(Creature::Skeleton | Creature::SkeletonHorse)
    ) && recovery
        .get(&e.id)
        .is_some_and(|&(last, damage)| damage == u8::MAX && recovering(tick, last, damage))
}

pub(super) fn creature_hit(
    recovery: &mut std::collections::BTreeMap<u64, (u64, u8)>,
    id: u64,
    tick: u64,
    raw: u8,
) -> u8 {
    creature_impact(recovery, id, tick, raw).0
}

/// Return damage and whether the hit starts a new knockback interval.
pub(super) fn creature_impact(
    recovery: &mut std::collections::BTreeMap<u64, (u64, u8)>,
    id: u64,
    tick: u64,
    raw: u8,
) -> (u8, bool) {
    if raw == 0 {
        return (0, false);
    }
    if let Some((last, previous)) = recovery.get_mut(&id)
        && recovering(tick, *last, *previous)
    {
        let extra = raw.saturating_sub(*previous);
        *previous = (*previous).max(raw);
        return (extra, false);
    }
    recovery.insert(id, (tick, raw));
    (raw, true)
}

/// Entry distance along the view ray. The small selection margin keeps
/// narrow, moving creatures selectable without hitting through walls.
pub fn contact(eye: Point, dir: Point, feet: Point, radius: f32, height: f32) -> Option<f32> {
    interval(eye, dir, feet, radius, height, 0., 4.)
}

fn interval(
    eye: Point,
    dir: Point,
    feet: Point,
    radius: f32,
    height: f32,
    mut near: f32,
    mut far: f32,
) -> Option<f32> {
    for axis in 0..3 {
        let delta = feet[axis] - eye[axis];
        let (lo, hi) = if axis == 1 {
            (delta, delta + height)
        } else {
            (delta - radius, delta + radius)
        };
        if dir[axis].abs() < 1e-6 {
            if lo > 0. || hi < 0. {
                return None;
            }
        } else {
            let (a, b) = (lo / dir[axis], hi / dir[axis]);
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
    }
    (near <= far).then_some(near)
}

impl Life {
    pub fn creature_target(&self, eye: Point, dir: Point, limit: f32) -> Option<(usize, f32)> {
        self.creature_target_except(eye, dir, limit, None)
    }
    pub(in crate::life) fn creature_target_except(
        &self,
        eye: Point,
        dir: Point,
        limit: f32,
        ignore: Option<u64>,
    ) -> Option<(usize, f32)> {
        Actor::ray(&self.entities, eye, dir, limit, ignore)
    }
}

impl ActorView {
    /// Read-only picking on the same snapshot the viewer can see.
    pub fn aimed(entities: &[Self], eye: Point, dir: Point, limit: f32) -> Option<&Self> {
        let (index, _) = Actor::ray(entities, eye, dir, limit, None)?;
        entities.get(index)
    }
}

impl Actor {
    pub(super) fn ray(
        entities: &[impl std::ops::Deref<Target = Self>],
        eye: Point,
        dir: Point,
        limit: f32,
        ignore: Option<u64>,
    ) -> Option<(usize, f32)> {
        use Creature::*;
        entities
            .iter()
            .enumerate()
            .filter_map(|(index, e)| {
                if Some(e.id) == ignore {
                    return None;
                }
                let (radius, height) = match e.body {
                    Body::ShulkerBullet { .. } => {
                        let r = wildlife::sentries::BULLET_RADIUS + 0.15;
                        let mut base = e.at;
                        base[1] -= r;
                        return contact(eye, dir, base, r, 2. * r)
                            .filter(|&d| d < limit && e.health > 0)
                            .map(|d| (index, d));
                    }
                    Body::Creature(Shulker) => {
                        return std::iter::once(e.at)
                            .chain(e.lid())
                            .filter_map(|p| contact(eye, dir, p, 0.5, 1.))
                            .min_by(f32::total_cmp)
                            .filter(|&d| d < limit && e.health > 0)
                            .map(|d| (index, d));
                    }
                    Body::Creature(Bee) | Body::Young(Bee) => {
                        let scale = if matches!(e.body, Body::Young(_)) {
                            0.5
                        } else {
                            1.
                        };
                        return contact(eye, dir, e.at, 0.275 * scale, 0.5 * scale)
                            .filter(|&d| d < limit && e.health > 0)
                            .map(|d| (index, d));
                    }
                    Body::Creature(GlowSquid) | Body::Young(GlowSquid) => {
                        let size = e.glow_size();
                        // Tentacles trail below the hittable body.
                        return contact(eye, dir, e.at, size * 0.5, size)
                            .filter(|&d| d < limit && e.health > 0)
                            .map(|d| (index, d));
                    }
                    Body::Creature(_) | Body::Young(_) => {
                        let rustcraft_voxel::machines::PressureBody::Creature { radius, height } =
                            e.pressure_body()
                        else {
                            return None;
                        };
                        (radius, height)
                    }
                    _ => return None,
                };
                let d = contact(eye, dir, e.at, radius + 0.1, height + 0.1)?;
                (d < limit && e.health > 0).then_some((index, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }
}

#[cfg(test)]
mod shield;
