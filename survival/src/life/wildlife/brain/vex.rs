//! Summoned helpers have an active lifetime independent of their caster.
//! A standalone Vex has neither a clock nor a caster.
use super::*;
use attention::Mark;
use std::collections::BTreeMap;

const MAX_TICKS: u16 = 119 * 20;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(in crate::life::wildlife) struct Summoned {
    pub(super) caster: u64,
    #[serde(deserialize_with = "remaining")]
    ticks: u16,
    #[serde(skip)]
    order: Option<Focus>,
}

fn remaining<'de, D: serde::Deserializer<'de>>(de: D) -> Result<u16, D::Error> {
    let left = u16::deserialize(de)?;
    if !(1..=MAX_TICKS).contains(&left) {
        return Err(serde::de::Error::custom("invalid Vex lifetime"));
    }
    Ok(left)
}

impl Mob {
    pub(in crate::life::wildlife) fn vex_reaches(
        self,
        feet: Point,
        radius: f32,
        height: f32,
    ) -> bool {
        // Sum half widths in double precision. The player and Vex still
        // overlap by a fraction at exactly half a block of separation.
        let width = f64::from(self.radius()) + f64::from(radius);
        self.at[1] < feet[1] + height
            && feet[1] < self.at[1] + self.height()
            && f64::from(
                (self.at[0] - feet[0])
                    .abs()
                    .max((self.at[2] - feet[2]).abs()),
            ) < width
    }
}

fn aim(s: &Senses, mark: Mark) -> Point {
    if let Focus::Creature(id) = mark.focus
        && let Some(m) = s.neighbors().find(|m| m.id == id)
        && matches!(m.kind, Creature::Villager | Creature::WanderingTrader)
    {
        return above(mark.feet, m.kind.species().dimensions(m.young)[2]);
    }
    mark.eye
}

impl Brain {
    pub(in crate::life::wildlife) fn vex_plan(
        &self,
        w: &World,
        s: &Senses,
        age: u32,
        target: Option<Mark>,
    ) -> Plan {
        let air = |p: Cell| w.contains_y(p[1]) && w.loaded_block(p) == Some(Block::Air);
        let me = s.me;
        let mut draw = s.draw(w);
        let choose = age == 1 || (u64::from(age) ^ me.id).is_multiple_of(2);
        if self.navigation.vex_moving() && self.plan.until == u64::MAX {
            // Keep the initial aim until the target is near enough to
            // steer at its eyes again. A new target needs its own charge.
            if let Some(mark) = target
                && self.plan.goal == Goal::Pursue
                && self.plan.focus == Some(mark.focus)
            {
                let point = if dist(me.at, mark.feet) < 9. {
                    aim(s, mark)
                } else {
                    self.plan.destination
                };
                return Plan::go(Goal::Pursue, point, 0.05);
            }
            if self.plan.goal == Goal::Roam && air(cell(self.plan.destination)) {
                return Plan::go(Goal::Roam, self.plan.destination, 0.0125);
            }
        }
        if choose
            && (draw >> 32).is_multiple_of(4)
            && let Some(mark) = target
            && dist(me.at, mark.feet) > 4.
        {
            return Plan::go(Goal::Pursue, aim(s, mark), 0.05);
        }
        // A bound helper orbits its own summon site. A free one can wander
        // indefinitely. Only the destination has to be air, not the path.
        if choose && draw.is_multiple_of(4) {
            let anchor = cell(if self.summoned.is_some() {
                self.home
            } else {
                me.at
            });
            for _ in 0..3 {
                draw = mix(draw.wrapping_add(1));
                let offsets = [
                    (draw % 15) as i32 - 7,
                    ((draw >> 20) % 11) as i32 - 5,
                    ((draw >> 40) % 15) as i32 - 7,
                ];
                let p = std::array::from_fn(|i| anchor[i].saturating_add(offsets[i]));
                if air(p) {
                    return Plan::go(Goal::Roam, p.map(|v| v as f32 + 0.5), 0.0125);
                }
            }
        }
        Plan::wait(Goal::Rest, me.at).until(s.now + 1)
    }

    pub(in crate::life::wildlife) fn vex_owner(&self) -> Option<u64> {
        self.summoned.as_ref().map(|helper| helper.caster)
    }

    pub(in crate::life::wildlife) fn bind_vex(&mut self, caster: u64, ticks: u16) {
        self.summoned = Some(Box::new(Summoned {
            caster,
            ticks,
            order: None,
        }));
    }

    // Snapshot the last complete order before the rotating decision pass.
    // Passengers skip movement decisions, but their clocks still run.
    pub(in crate::life::wildlife) fn vex_step(
        brains: &mut BTreeMap<u64, Self>,
        e: &mut Entity,
        now: u64,
    ) -> bool {
        let Some(brain) = brains.get(&e.id) else {
            return false;
        };
        if brain.summoned.is_none() && brain.wake_at.is_none() {
            return false;
        }
        let order = brain
            .summoned
            .as_ref()
            .and_then(|v| brains.get(&v.caster))
            .filter(|b| b.kind == Creature::Evoker)
            .and_then(|b| b.ritual.as_ref()?.order(now));
        let brain = brains.get_mut(&e.id).unwrap();
        // Older saves only recorded a deadline. The caster cannot be
        // recovered from the old alarm, which names the victim.
        if let Some(end) = brain.wake_at.take()
            && brain.summoned.is_none()
        {
            let ticks = end.saturating_sub(now).min(u64::from(MAX_TICKS - 1)) as u16 + 1;
            brain.bind_vex(0, ticks);
        }
        let v = brain.summoned.as_mut().unwrap();
        v.order = order;
        v.ticks -= 1;
        if v.ticks == 0 {
            v.ticks = 20;
            e.health = e.health.saturating_sub(1);
        }
        e.health == 0
    }

    pub(in crate::life::wildlife) fn vex_target(
        &self,
        s: &Senses,
        previous: Option<Focus>,
        range: f32,
    ) -> Option<Mark> {
        let v = self.summoned.as_ref()?;
        let order = v.order?;
        // A dead caster may still have a brain pending cleanup. Only
        // accept new instructions from a live participant in this step.
        if Some(order) == previous
            || !s
                .neighbors()
                .any(|m| m.id == v.caster && m.kind == Creature::Evoker)
        {
            return None;
        }
        match order {
            Focus::Player(_) => Mark::within(s, order, range),
            // A sheep selected for a dye spell is never an attack order.
            Focus::Creature(id) => s
                .neighbors()
                .find(|m| {
                    m.id == id && hostile::Ritual::prey(*m) && dist(s.me.at, m.at) <= range * range
                })
                .map(Mark::creature),
        }
    }
}
