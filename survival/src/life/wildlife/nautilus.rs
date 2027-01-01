//! Wild nautili look for puffers occasionally. Retaliation has a separate
//! clock and target. Once a charge starts the shell cannot steer after prey.
use super::*;
use crate::life::identity::Issued;
use attention::Mark;
use brain::Focus;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Charge {
    focus: Focus,
    direction: Point,
    remaining: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Hunt {
    search: u16,
    angry: Option<(Focus, u16)>,
    rest: u8,
    charge: Option<Charge>,
}

fn interval(draw: u64) -> u16 {
    2400 + (draw % 1201) as u16
}

impl Hunt {
    fn new(draw: u64) -> Self {
        Self {
            search: interval(draw),
            angry: None,
            rest: 0,
            charge: None,
        }
    }

    fn stop(&mut self) {
        self.charge = None;
        self.rest = 80;
    }

    pub(super) fn check_records(&self, kind: Creature, ids: Issued) -> std::io::Result<()> {
        if !kind.nautilus() || self.charge.is_some_and(|c| c.remaining > duration(kind)) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "invalid nautilus hunt",
            ));
        }
        if let Some((focus, _)) = self.angry {
            focus.check_record(ids)?;
        }
        if let Some(c) = self.charge {
            c.focus.check_record(ids)?;
        }
        Ok(())
    }
}

pub(super) fn restore<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<Box<Hunt>>, D::Error> {
    let hunt = Option::<Box<Hunt>>::deserialize(d)?;
    if hunt.as_ref().is_some_and(|h| {
        h.search > 3600
            || h.rest > 80
            || h.angry.is_some_and(|(_, t)| !(1..=400).contains(&t))
            || h.charge.is_some_and(|c| {
                h.rest > 0
                    || !(1..=24).contains(&c.remaining)
                    || !(0.999..=1.001).contains(&dist(c.direction, [0.; 3]))
            })
    }) {
        return Err(serde::de::Error::custom("invalid nautilus charge"));
    }
    Ok(hunt)
}

// Both kinds cover at most twelve blocks. The younger living form never
// attacks, and the undead adult takes four more ticks to travel that far.
fn duration(kind: Creature) -> u8 {
    if kind == Creature::Nautilus { 20 } else { 24 }
}

fn wet(w: &World, at: Point) -> bool {
    w.loaded_block(cell(at)).is_some_and(terrain::water)
}

fn sight(w: &mut World, me: Mob, m: Mark) -> bool {
    terrain::loaded_sight(w, above(me.at, me.eye_height()), m.eye)
}

fn prey(w: &mut World, s: &Senses) -> Option<Focus> {
    s.neighbors()
        .filter(|m| {
            m.kind == Creature::Pufferfish
                && dist(m.at, s.me.at) <= 16. * 16.
                && wet(w, m.at)
                && sight(w, s.me, Mark::creature(*m))
        })
        .min_by(|a, b| {
            dist(a.at, s.me.at)
                .total_cmp(&dist(b.at, s.me.at))
                .then(a.id.cmp(&b.id))
        })
        .map(|m| Focus::Creature(m.id))
}

fn target(s: &Senses, w: &World, focus: Focus, difficulty: Difficulty) -> Option<(Mark, f32)> {
    let (mark, radius) = match focus {
        Focus::Player(owner) => {
            let p = s.player(owner)?;
            if !p.vulnerable || difficulty == Difficulty::Peaceful {
                return None;
            }
            let mut mark = Mark::player(p);
            if p.swimming {
                mark.height = 0.6;
            }
            (mark, 0.3)
        }
        Focus::Creature(id) => {
            let m = s
                .neighbors()
                .find(|m| m.id == id && id != s.me.id && !m.feigning())?;
            (Mark::creature(m), m.radius())
        }
    };
    wet(w, mark.feet).then_some((mark, radius))
}

fn touches(me: Mob, feet: Point, height: f32, radius: f32) -> bool {
    me.at[1] < feet[1] + height
        && feet[1] < me.at[1] + me.height()
        && [0, 2]
            .into_iter()
            .all(|i| (me.at[i] - feet[i]).abs() < me.radius() + radius)
}

impl Life {
    pub(super) fn provoke_nautilus(&mut self, me: Mob, source: Focus) {
        if me.young || me.owner.is_some() || source == Focus::Creature(me.id) {
            return;
        }
        let brain = self
            .brains
            .entry(me.id)
            .or_insert_with(|| Brain::new(me, self.time));
        let hunt = brain
            .nautilus
            .get_or_insert_with(|| Box::new(Hunt::new(mix(me.id ^ self.time))));
        hunt.angry = Some((source, 400));
    }
}

impl Brain {
    pub(in crate::life) fn nautilus_aggravated(&self) -> bool {
        self.nautilus
            .as_ref()
            .is_some_and(|h| h.angry.is_some() || h.charge.is_some())
    }

    // Only the player selected by this turn's host-side collision can be
    // hit. The transient contact does not replay on a later frame or reload.
    pub(super) fn shell_impact(&self, e: &Entity, feet: Point, now: u64) -> bool {
        self.nautilus.is_some()
            && self.strike.is_some_and(|(tick, _)| tick == now)
            && self.plan.goal == Goal::Pursue
            && e.collision_body()
                .is_some_and(|me| touches(me, feet, 1.8, 0.3))
    }

    pub(super) fn swim_nautilus(
        &mut self,
        w: &mut World,
        s: &Senses,
        e: &mut Entity,
        difficulty: Difficulty,
        actions: &mut Vec<Action>,
    ) -> Plan {
        let me = s.me;
        let wet = wet(w, me.at);
        let lure = wet
            .then(|| {
                attention::nearest(s, 10., |p| {
                    p.offers(|item| me.kind.accepts_food_stack(item))
                })
            })
            .flatten();
        if me.young || me.owner.is_some() {
            self.nautilus = None;
        } else {
            let draw = s.draw(w);
            let hunt = self
                .nautilus
                .get_or_insert_with(|| Box::new(Hunt::new(draw)));
            let angry = hunt.angry;
            hunt.angry = angry.and_then(|(f, t)| (t > 1).then_some((f, t - 1)));
            hunt.search = hunt.search.saturating_sub(1);
            let resting = hunt.rest > 0;
            hunt.rest = hunt.rest.saturating_sub(1);
            if !wet || s.ridden || s.mate.is_some() || s.lead.is_some() || lure.is_some() {
                if hunt.charge.is_some() {
                    hunt.stop();
                }
            } else if !resting {
                let focus = hunt
                    .charge
                    .map(|c| c.focus)
                    .or_else(|| {
                        angry
                            .map(|(f, _)| f)
                            .filter(|&f| target(s, w, f, difficulty).is_some())
                    })
                    .or_else(|| {
                        if hunt.search != 0 {
                            return None;
                        }
                        hunt.search = interval(mix(draw));
                        if draw & 1 == 0 {
                            return None;
                        }
                        prey(w, s)
                    });
                if let Some(focus) = focus {
                    if let Some((mark, radius)) = target(s, w, focus, difficulty)
                        && dist(me.at, mark.feet) < 11. * 11.
                        && sight(w, me, mark)
                    {
                        return self.rush(w, s, e, mark, radius, actions);
                    }
                    hunt.stop();
                }
            }
        }
        if let Some(mate) = s.mate {
            return herd::court(me, mate);
        }
        if let Some(p) = lure {
            let pace = if me.kind == Creature::Nautilus {
                0.13
            } else {
                0.09
            };
            return Plan::go(Goal::Follow, p.feet, pace)
                .within(if me.young { 2.5 } else { 3.5 })
                .target(Focus::Player(p.owner))
                .until(s.now + 1);
        }
        self.squid(w, s)
    }

    fn rush(
        &mut self,
        w: &mut World,
        s: &Senses,
        e: &mut Entity,
        mark: Mark,
        radius: f32,
        actions: &mut Vec<Action>,
    ) -> Plan {
        let hunt = self.nautilus.as_mut().unwrap();
        let ticks = duration(s.me.kind);
        let charge = hunt.charge.get_or_insert_with(|| {
            let distance = dist(mark.feet, e.at).sqrt().max(0.0001);
            Charge {
                focus: mark.focus,
                direction: std::array::from_fn(|i| (mark.feet[i] - e.at[i]) / distance),
                remaining: ticks,
            }
        });
        charge.remaining -= 1;
        let plan = Plan::wait(Goal::Pursue, above(mark.eye, -1.62))
            .target(mark.focus)
            .until(s.now + 1);
        // A diagonal step can cross a thin pane or a small pufferfish.
        // Test the body along the entire segment and stop at the first hit.
        for step in 0..=8 {
            let at = std::array::from_fn(|i| {
                s.me.at[i] + charge.direction[i] * (12. / f32::from(ticks)) * step as f32 / 8.
            });
            if step != 0
                && (!wet(w, at) || !terrain::fits_read(w, s.me, at, terrain::TerrainRead::Loaded))
            {
                hunt.stop();
                return plan;
            }
            e.at = at;
            let moved = Mob { at, ..s.me };
            if touches(moved, mark.feet, mark.height, radius) {
                hunt.stop();
                self.strike = Some((s.now, plan.destination));
                self.release = self.strike;
                match mark.focus {
                    Focus::Player(_) => self.next_attack = s.now,
                    Focus::Creature(id) => actions.push(Action::Strike(id, moved)),
                }
                return plan;
            }
        }
        if charge.remaining == 0 {
            hunt.stop();
        }
        plan
    }
}

#[cfg(test)]
mod tests;
