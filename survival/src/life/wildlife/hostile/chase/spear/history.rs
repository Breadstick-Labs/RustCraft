//! Charge records written through 1.5.3. The host used one contact
//! timer and a deadline for retreat. Resume them on the current weapon
//! and vehicle. Keep the current reach, motion and collision checks.
use super::*;
use std::io;

impl Charge {
    // The modern writer refreshes samples but retains each target's
    // deadline. It searches the saved list by victim on the next tick.
    fn valid_checkpoint(&self, now: u64, released: Option<u64>) -> bool {
        // A release made during this draw must still have its victim.
        // The signal lasts eight ticks, the contact lasts ten. Another
        // body can be sampled without being hit or keep an older deadline.
        if let (Some(since), Some(hit)) = (self.since, released)
            && hit >= since
            && matches!(now.checked_sub(hit), Some(0..=7))
            && !self
                .contacts
                .iter()
                .any(|c| c.next == hit.saturating_add(10))
        {
            return false;
        }
        profile(self.tier).is_some()
            && self.started <= now
            && self.since.is_none_or(|t| t <= now)
            && self
                .away
                .is_none_or(|(_, until)| until > now && until - now <= 100)
            && self.contacts.windows(2).all(|w| w[0].victim < w[1].victim)
            && self.contacts.iter().all(|hit| {
                hit.sampled <= now
                    && (hit.next == 0
                        || hit.next > 10 && hit.next <= hit.sampled.saturating_add(10))
            })
    }
}

impl Pursuit {
    fn approaching(&self, me: Mob, plan: Plan) -> bool {
        self.seen == self.updated
            && plan.goal == Goal::Pursue
            && plan.focus == Some(self.focus)
            && plan.destination == self.last
            && (plan.speed - self.pace(me)).abs() < f32::EPSILON
    }

    // The previous attack wrote three related clocks. Only the first
    // contact schedules a second hit ten ticks later. The follow-through
    // disappears after eight turns, even when the victim has moved away.
    fn historical_charge(
        &self,
        kind: Creature,
        retreat: u64,
        second: bool,
        next_attack: u64,
        released: Option<u64>,
    ) -> bool {
        let now = self.updated;
        // The counter stops at u16::MAX, but the first approach can
        // continue indefinitely. Test the full range of possible starts.
        let latest = now - u64::from(self.age.saturating_sub(1));
        let earliest = if self.age == u16::MAX { 1 } else { latest };
        let initial = retreat
            .checked_sub(55)
            .filter(|t| (earliest..=latest).contains(t));
        let contact = |hit: u64, windup: u64| {
            hit <= self.seen
                && hit >= earliest.saturating_add(windup)
                && released == (now - hit < 8).then_some(hit)
        };
        if second {
            // A stored retreat can be from the first approach or an
            // earlier pair. The latter requires both a windup and both hits.
            let first_possible_pair = earliest.saturating_add(13 + 10);
            if retreat != 0 && initial.is_none() && retreat < first_possible_pair.saturating_add(50)
            {
                return false;
            }
            return next_attack
                .checked_sub(10)
                .is_some_and(|first| first >= retreat && contact(first, 13));
        }
        // With a saturated age the same retreat could be either an
        // initial escape or a completed pair. Test both histories.
        if retreat
            .checked_sub(50)
            .is_some_and(|hit| hit.checked_add(20) == Some(next_attack) && contact(hit, 23))
        {
            return true;
        }
        // Before the first strike, changing target or weapon cleared
        // the pair but kept the previous attack clock. An initial
        // escape pins down the start even when age has stopped growing.
        let start = match (retreat, initial) {
            (0, _) => latest,
            (_, Some(start)) => start,
            _ => return false,
        };
        let cooldown = match kind {
            Creature::Bogged | Creature::Parched => 70,
            Creature::Skeleton | Creature::Stray => 40,
            Creature::Ravager => 29,
            _ => 20,
        };
        let previous = start.saturating_sub(1);
        next_attack <= previous.saturating_add(cooldown)
            && released.is_none_or(|t| t < start && now - t < 8)
    }

    // These bounds describe the old writer. A newer zombie can remember
    // a reported target before the first pursuit tick, so do not apply
    // them to a record without the historical pair.
    fn historical_clock(&self, kind: Creature, now: u64) -> bool {
        if self.seen > self.updated
            || self.updated > now
            || u64::from(self.age.max(self.locked)) > self.updated
            || self.locked > 0 && self.seen != self.updated
            || self.frozen != (self.age == 0)
        {
            return false;
        }
        // A stare resets only age. Sight can stay locked as the
        // Enderman unfreezes, even after many ticks of standing still.
        if kind != Creature::Enderman && (self.frozen || self.locked > self.age)
            || self.frozen && (self.locked == 0 || !matches!(self.focus, Focus::Player(_)))
        {
            return false;
        }
        match self.throw {
            None => true,
            Some((shot, left)) => {
                self.style == Style::Cast(shot)
                    && matches!(
                        (shot, left),
                        (ShotKind::Trident, 1..=40) | (ShotKind::IceBall, 1..=60)
                    )
            }
        }
    }
}

impl Life {
    pub(crate) fn prepare_pursuits(&mut self, world: &World, legacy: bool) -> io::Result<()> {
        let mut actors = None;
        let mut mounts = None;
        for (&id, brain) in &mut self.brains {
            let Some(h) = brain.pursuit.as_deref_mut() else {
                continue;
            };
            let invalid = || {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "Inconsistent pursuit timing for actor {id}. Restore a complete checkpoint."
                    ),
                )
            };
            let (retreat, second) = match (h.legacy_retreat.take(), h.legacy_second.take()) {
                (None, None) => {
                    if let Some(charge) = &h.spear
                        && (h.style != Style::Charge
                            || h.updated > self.time
                            || !charge
                                .valid_checkpoint(h.updated, brain.release.map(|(tick, _)| tick)))
                    {
                        return Err(invalid());
                    }
                    continue;
                }
                (Some(t), Some(s))
                    if legacy
                        && h.historical_clock(brain.kind, self.time)
                        && h.spear.is_none()
                        && !h.zombie_arrived
                        && h.zombie_endpoint.is_none() =>
                {
                    (t, s)
                }
                _ => return Err(invalid()),
            };
            if h.style != Style::Charge {
                if second || retreat != 0 {
                    return Err(invalid());
                }
                continue;
            }
            if !h.historical_charge(
                brain.kind,
                retreat,
                second,
                brain.next_attack,
                brain.release.map(|(tick, _)| tick),
            ) {
                return Err(invalid());
            }
            // Timers can outlive a resident or an equipment change. The
            // next decision discards a pursuit whose weapon no longer fits.
            let residents = actors.get_or_insert_with(|| {
                self.entities
                    .iter()
                    .map(|e| (e.id, e))
                    .collect::<BTreeMap<_, _>>()
            });
            let Some(&actor) = residents.get(&id) else {
                continue;
            };
            let weapon = if actor.zombie_villager().is_some() {
                self.recovery.patient_kit(id, actor.kit).weapon(brain.kind)
            } else {
                actor.weapon()
            };
            if !weapon.spear() {
                continue;
            }
            let seats = mounts.get_or_insert_with(|| {
                self.jockeys
                    .iter()
                    .map(|seat| (seat.rider, seat.mount))
                    .collect::<BTreeMap<_, _>>()
            });
            let root = seats
                .get(&id)
                .and_then(|mount| residents.get(mount).copied())
                .unwrap_or(actor);
            let mut charge = Charge::new(
                weapon,
                root.id,
                root.at,
                h.updated.saturating_sub(u64::from(h.age.saturating_sub(1))),
            );
            if retreat > h.updated {
                // The second strike sets the deadline before the next
                // decision computes the first escape destination.
                let destination =
                    if brain.plan.goal == Goal::Skirmish && brain.plan.until == retreat {
                        brain.plan.destination
                    } else {
                        let mut me = actor.collision_body().ok_or_else(invalid)?;
                        me.id = id;
                        Plan::escape(me, h.last, 0.).destination
                    };
                charge.away = Some((destination, retreat));
            } else {
                // Through 1.5.3 the approach could last indefinitely.
                // Its draw signal stopped at 20 ticks. Keep that pose
                // without exhausting the weapon before the next hit.
                charge.since = Some(charge.started.max(h.updated.saturating_sub(20)));
                if second && brain.next_attack > h.updated {
                    // A strike due on the very next decision won't have
                    // a movement sample yet. Recover the last step only
                    // on foot with an unchanged, unobstructed approach.
                    if self.time == h.updated
                        && brain.next_attack == self.time + 1
                        && root.id == id
                        && actor.health > 0
                        && let Some(me) = actor.collision_body()
                        && me.kind == brain.kind
                        && h.approaching(me, brain.plan)
                        && self.alchemy.terrain_speed(Block::Air, actor, me.kind) == 1.
                        && let Some(origin) =
                            brain.navigation.direct_step_origin(world, me, brain.plan)
                    {
                        charge.at = origin;
                    }
                    charge.contacts.push(Contact {
                        victim: h.focus,
                        feet: h.last,
                        sampled: h.updated,
                        next: brain.next_attack,
                        impact: None,
                    });
                }
            }
            h.spear = Some(charge);
        }
        Ok(())
    }
}
