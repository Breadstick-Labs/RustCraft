use super::*;

/// The host records the first pressed tick and owns ammunition, wear and release.
#[derive(Clone, Copy, Debug)]
pub(super) struct WeaponUse {
    pub slot: usize,
    pub item: u16,
    pub since: u64,
}

pub fn holdable(item: u16) -> bool {
    matches!(item, 261 | 267 | 268 | 272 | 276 | 283)
}

impl Explorer {
    pub fn movement_speed(&self, sprint: bool) -> f32 {
        self.gear.speed()
            * if self.weapon.is_some() {
                0.2
            } else if sprint {
                1.3
            } else {
                1.
            }
    }

    pub fn blocking(&self) -> bool {
        self.weapon.is_some_and(|held| held.item != 261)
    }

    pub fn melee_damage(&self, base: u8) -> u8 {
        if self.falling && !self.blocking() {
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
                if held.item != 261 || item != held.item || self.entities.len() >= 256 {
                    return true;
                }
                let ticks = self.time.saturating_sub(held.since).min(20) as f32 / 20.;
                let power = (ticks * ticks + 2. * ticks) / 3.;
                if power < 0.1 {
                    return true;
                }
                let creative = actor.mode == crate::progress::Mode::Creative;
                if !creative {
                    let Some(ammo) = actor
                        .pack
                        .items
                        .belt
                        .iter_mut()
                        .chain(&mut actor.pack.items.bag)
                        .find(|s| s.is_some_and(|s| s.id == 262))
                    else {
                        return true;
                    };
                    crate::inventory::take_one(ammo);
                    crate::wear_tool(&mut actor.pack.items.belt[aim.slot], 1);
                }
                let origin = [aim.feet[0], aim.feet[1] + 1.62, aim.feet[2]];
                let id = self.launch_projectile(
                    origin,
                    aim.direction.map(|n| n * 3. * power),
                    262,
                    Some(actor.owner),
                );
                self.drawn_arrows.insert(id, (ticks == 1., !creative));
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

pub(super) fn creature_hit(
    recovery: &mut std::collections::BTreeMap<u64, (u64, u8)>,
    id: u64,
    tick: u64,
    raw: u8,
) -> u8 {
    if raw == 0 {
        return 0;
    }
    if let Some((last, previous)) = recovery.get_mut(&id)
        && tick.saturating_sub(*last) < 10
    {
        let extra = raw.saturating_sub(*previous);
        *previous = (*previous).max(raw);
        return extra;
    }
    recovery.insert(id, (tick, raw));
    raw
}
