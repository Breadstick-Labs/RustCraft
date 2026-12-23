use super::*;

pub const SHIELD: u16 = 700;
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
    pub slot: usize,
    pub item: u16,
    pub since: u64,
}

pub fn holdable(item: u16) -> bool {
    matches!(
        crate::equipment(item).kind,
        crate::EquipmentKind::Bow | crate::EquipmentKind::Sword | crate::EquipmentKind::Shield
    )
}

/// Direct hits against a cart use ordinary weapon damage without a
/// falling critical or a bonus for a particular class of creature.
pub(super) fn base_hit(
    held: u16,
    spells: crate::enchant::Enchantments,
    gear: &equipment::Gear,
) -> u8 {
    let damage: u8 = match held {
        268 | 283 => 4,
        272 => 5,
        267 | 678 => 6,
        276 => 7,
        663 => 8,
        _ => 1,
    };
    damage
        .saturating_add(spells.level(16))
        .saturating_add(gear.strength())
        .saturating_sub(gear.weakness())
}

impl Explorer {
    pub fn movement_speed(&self, sprint: bool) -> f32 {
        self.gear.speed()
            * if self.weapon.is_some() || self.interaction.eating() {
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

    pub(super) fn weapon_progress(&self, now: u64) -> Option<u8> {
        let held = self.weapon?;
        let elapsed = now.saturating_sub(held.since);
        Some(match crate::equipment(held.item).kind {
            crate::EquipmentKind::Bow => 1 + elapsed.min(20) as u8,
            crate::EquipmentKind::Shield if elapsed < u64::from(GUARD_DELAY) => {
                FIRST_GUARD_POSE + elapsed as u8
            }
            _ => 0,
        })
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
        let slot = &mut self.pack.items.belt[held.slot];
        if slot.is_none_or(|stack| stack.id != SHIELD) {
            return false;
        }
        if damage >= 3 && self.mode != crate::progress::Mode::Creative {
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

    pub fn melee_damage(&self, base: u8) -> u8 {
        if self.falling && !self.blocking() && !self.protected_from_falls() {
            base.saturating_add(base / 2)
        } else {
            base
        }
    }
}

impl Life {
    pub(crate) fn wield(&mut self, actor: &mut Explorer, aim: Aim, cmd: Option<Command>) -> bool {
        let item = actor.pack.items.belt[aim.slot].map_or(0, |s| s.id);
        match cmd {
            Some(Command::Use) if holdable(item) => {
                // A later pickup cannot charge a draw that never started.
                if crate::equipment(item).kind == crate::EquipmentKind::Bow
                    && actor.mode != crate::progress::Mode::Creative
                    && actor.arrow_slot().is_none()
                {
                    return true;
                }
                if item == SHIELD {
                    actor.guard_facing = [aim.direction[0], aim.direction[2]];
                }
                actor.weapon.get_or_insert(WeaponUse {
                    slot: aim.slot,
                    item,
                    since: self.time,
                });
                true
            }
            Some(Command::ReleaseWeapon) => {
                let Some(held) = actor.weapon.take() else {
                    return true;
                };
                if crate::equipment(held.item).kind != crate::EquipmentKind::Bow
                    || item != held.item
                    || self.entities.len() >= 256
                {
                    return true;
                }
                let ticks = self.time.saturating_sub(held.since).min(20) as f32 / 20.;
                let power = (ticks * ticks + 2. * ticks) / 3.;
                if power < 0.1 {
                    return true;
                }
                let creative = actor.mode == crate::progress::Mode::Creative;
                let Some(ammo) = actor.ammunition() else {
                    return true;
                };
                if !creative {
                    crate::use_tool(&mut actor.pack.items.belt[aim.slot], self.time);
                }
                let origin = [aim.feet[0], aim.feet[1] + 1.62, aim.feet[2]];
                let id = self.launch_projectile(
                    origin,
                    aim.direction.map(|n| n * 3. * power),
                    262,
                    Some(actor.owner),
                );
                self.drawn_arrows.insert(id, (ticks == 1., !creative));
                if ammo.id != 262 {
                    self.alchemy.payloads.insert(id, ammo);
                }
                true
            }
            _ => false,
        }
    }
}

pub(super) fn arrow_damage(velocity: Point, critical: bool, roll: u64) -> u8 {
    let damage = (velocity.iter().map(|v| v * v).sum::<f32>().sqrt() * 2.).ceil() as u8;
    if critical {
        damage.saturating_add((crate::environment::mix(roll) % u64::from(damage / 2 + 2)) as u8)
    } else {
        damage
    }
}

pub const HURT_TICKS: u64 = 10;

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
        && tick.saturating_sub(*last) < HURT_TICKS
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
    let mut near = 0f32;
    let mut far = 4f32;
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
        use Creature::*;
        self.entities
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
                    Body::Creature(HappyGhast | Frog | Sniffer | Turtle)
                    | Body::Young(HappyGhast | Frog | Sniffer | Turtle) => {
                        let rustcraft_voxel::machines::PressureBody::Creature { radius, height } =
                            e.pressure_body()
                        else {
                            return None;
                        };
                        (radius, height)
                    }
                    Body::Creature(kind) => match kind {
                        kind if kind.fish() => schools::dimensions(kind, e.fleece),
                        Horse => (horses::radius(false), horses::height(false)),
                        Chicken | Silverfish => (0.25, 0.7),
                        Spider => (0.7, 0.9),
                        CaveSpider | Wolf => (0.4, 0.8),
                        Pig | Squid => (0.45, 0.95),
                        Cow | Mooshroom | Sheep => (0.45, 1.4),
                        Enderman => (0.3, 2.9),
                        Villager => (0.3, 1.95),
                        Zombie if e.zombie_villager().is_some() => (0.3, 1.95),
                        Ghast => (2., 4.),
                        Slime | MagmaCube => (0.55, 1.1),
                        _ => (0.3, 1.9),
                    },
                    Body::Young(Slime | MagmaCube) => (0.3, 0.55),
                    Body::Young(Horse) => (horses::radius(true), horses::height(true)),
                    Body::Young(Villager) => (0.245, 0.98),
                    Body::Young(Zombie) if e.zombie_villager().is_some() => (0.245, 0.98),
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
