//! Guarded storage and gold. Only a successful opening needs a witness.
//! Losing sight of the player after the event does not erase their identity.
use super::*;

impl Life {
    pub(in crate::life) fn anger_piglins(
        &mut self,
        w: &mut World,
        actor: &Explorer,
        feet: Point,
        player: Option<&Player>,
        opening: bool,
    ) {
        if self.rules.difficulty == Difficulty::Peaceful
            || actor.mode == crate::progress::Mode::Creative
            || actor.vitals.health == 0
            || actor.journey.ending == crate::encounter::Ending::Reading
        {
            return;
        }
        let eye = player.map_or_else(
            || above(feet, actor.eye_height(false)),
            |p| p.eye().to_array(),
        );
        let visibility = actor.gear.visibility(false)
            * if player.is_some_and(|p| p.sneaking) {
                0.8
            } else {
                1.
            };
        let range = (16. * visibility).clamp(2., 16.);
        let night = self.night();
        for e in &self.entities {
            if e.health == 0
                || !matches!(e.body, Body::Creature(Creature::Piglin))
                || dist(e.at, feet) > range * range
                || w.loaded_block(cell(e.at)).is_none()
            {
                continue;
            }
            let Some(me) = Mob::snapshot(e, &self.environment, night, self.time) else {
                continue;
            };
            if self.brains.get(&e.id).is_some_and(|b| {
                b.inspecting_gold()
                    || b.plan.focus.is_some()
                    || b.alarm.is_some_and(|a| a.until > self.time)
                    || matches!(b.plan.goal, Goal::Flee | Goal::Gather)
            }) || opening && !terrain::loaded_sight(w, above(me.at, me.eye_height()), eye)
            {
                continue;
            }
            let brain = self
                .brains
                .entry(e.id)
                .or_insert_with(|| Brain::new(me, self.time));
            brain.anger_at(actor.owner, feet, self.time);
        }
    }
}

impl Brain {
    pub(in crate::life::wildlife) fn anger_at(&mut self, owner: u64, origin: Point, now: u64) {
        self.alarm = Some(brain::Alarm {
            owner,
            origin,
            until: now.saturating_add(600),
        });
        self.next_thought = now;
    }
}

impl Life {
    pub(in crate::life::wildlife) fn warn_piglins(
        &mut self,
        w: &World,
        hit: Mob,
        owner: u64,
        origin: Point,
    ) {
        // Ally calls originate at the victim. Death must still notify the
        // group, without confiscating payment that belongs in the drops.
        let night = self.night();
        for e in &self.entities {
            if e.health == 0
                || !matches!(
                    e.body,
                    Body::Creature(Creature::Piglin | Creature::PiglinBrute)
                        | Body::Young(Creature::Piglin)
                )
            {
                continue;
            }
            if e.id != hit.id
                && (dist(e.at, hit.at) > 16. * 16. || w.loaded_block(cell(e.at)).is_none())
            {
                continue;
            }
            let Some(me) = Mob::snapshot(e, &self.environment, night, self.time) else {
                continue;
            };
            let b = self
                .brains
                .entry(e.id)
                .or_insert_with(|| Brain::new(me, self.time));
            if me.kind == Creature::Piglin && me.id == hit.id {
                b.interrupt_barter(me.young, true);
            }
            if !me.young {
                b.anger_at(owner, origin, self.time);
            }
        }
    }
}
