//! Charge records written through 1.5.3. The host used one contact
//! timer and a deadline for retreat. Resume them on the current weapon
//! and vehicle without inventing a previous velocity or another hit.
use super::*;
use std::io;

impl Pursuit {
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
    pub(crate) fn prepare_pursuits(&mut self, legacy: bool) -> io::Result<()> {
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
                (None, None) => continue,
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
            if retreat > h.updated.saturating_add(55) || second && retreat > h.updated {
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
                charge.since = Some(charge.started);
                if second && brain.next_attack > h.updated {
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
