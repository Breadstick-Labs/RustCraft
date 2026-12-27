//! Parrot hearing does not depend on pathfinding or line of sight.
use super::*;
use brain::Focus;
mod shoulders;
pub(super) use shoulders::Perch;

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub(super) struct Bird {
    #[serde(default)]
    ready: u8,
    #[serde(default)]
    pub(super) airborne: bool,
    music: Option<(Cell, u64)>,
    echo: Option<(u8, u64)>,
}

impl Brain {
    pub(super) fn parrot(&self, w: &mut World, s: &Senses, burning: bool) -> Plan {
        let me = s.me;
        let water = w.loaded_block(cell(me.at)).is_some_and(terrain::water);
        if water {
            // Float above the fluid before responding to a sit order.
            return Plan::go(Goal::Swim, above(me.at, 1.), 0.12);
        }
        if burning {
            if self.fleeing_danger() && self.plan.until > s.now && !self.plan.reached(me.at) {
                return self.plan;
            }
            if let Some(water) = Self::cooler(w, me) {
                return Plan::go(Goal::Flee, water, 0.14).until(s.now + 30);
            }
            let mut escape = Self::panic_run(me, s.now, s.draw(w));
            escape.speed = 0.14;
            escape.destination[1] += 2.;
            return escape;
        }
        if let Some(alarm) = self.alarm {
            let mut plan = Plan::escape(me, alarm.origin, 0.13);
            plan.destination[1] += 3.;
            return plan.until(alarm.until);
        }
        if let Some(id) = me.owner {
            let Some(owner) = s.player(id).filter(|_| !s.sitting) else {
                return Plan::wait(Goal::Sit, me.at);
            };
            let following =
                self.plan.goal == Goal::Follow && self.plan.focus == Some(Focus::Player(id));
            let distance = dist(owner.feet, me.at);
            if following
                && self.plan.reached(me.at)
                && (owner.feet[1] - me.at[1]).abs() <= 1.8
                && distance <= 4.
            {
                return Plan::wait(Goal::Rest, me.at);
            }
            if distance >= 25. || following && distance > 1. {
                // Ramp up from the perch and approach at shoulder height.
                let speed = if following {
                    (self.plan.speed + 0.006).min(0.095)
                } else {
                    0.006
                };
                let ready = self.bird.as_ref().is_some_and(|b| b.ready >= 100);
                return Plan::go(Goal::Follow, above(owner.feet, 1.25), speed)
                    .target(Focus::Player(id))
                    .within(if ready { 0.32 } else { 0.8 });
            }
            return Plan::wait(Goal::Rest, me.at);
        }

        // Trail a different species without making it a combat target.
        // The search intersects bounding boxes, the stop distance uses centers.
        let [x, y, z] = me.at;
        if let Some(other) = s.closest(20., |m| {
            m.kind != Creature::Parrot
                && (m.at[0] - x).abs() < 7.25 + m.radius()
                && (m.at[2] - z).abs() < 7.25 + m.radius()
                && y - 7. < m.at[1] + m.height()
                && y + 7.9 > m.at[1]
                && dist(m.at, me.at) > 9.
        }) {
            return Plan::go(Goal::Follow, above(other.at, 0.75), 0.065)
                .within(3.)
                .target(Focus::Creature(other.id));
        }
        self.roam(w, s, 0.07, 12.)
    }

    pub(in crate::life) fn in_flight(&self) -> bool {
        self.bird.as_ref().is_some_and(|b| b.airborne)
    }

    pub(in crate::life) fn parrot_pose(
        &self,
        now: u64,
    ) -> (bool, Option<bool>, Option<ParrotCall>) {
        let Some(bird) = self
            .bird
            .as_deref()
            .filter(|_| self.kind == Creature::Parrot)
        else {
            return (false, None, None);
        };
        let call = bird
            .echo
            .filter(|(_, until)| now < *until)
            .and_then(|(code, _)| ParrotCall::decode(code));
        (bird.music.is_some(), None, call)
    }
}

impl Life {
    fn imitation(
        &self,
        at: Point,
        [radius, height]: [f32; 2],
        mobs: &[(usize, Mob)],
        random: u64,
    ) -> Option<u8> {
        // A perched bird listens from the carrier's box. The twenty-block
        // expansion intersects the speaker's body through intervening walls.
        let audible = |source: Point, width: f32, tall: f32| {
            (at[0] - source[0]).abs() < 20. + radius + width
                && (at[2] - source[2]).abs() < 20. + radius + width
                && at[1] - 20. < source[1] + tall
                && at[1] + height + 20. > source[1]
        };
        let mut selected = None;
        let mut count = 0;
        let mut consider = |call: ParrotCall| {
            if let Some(code) = call.index() {
                count += 1;
                if mix(random ^ count).is_multiple_of(count) {
                    selected = Some(code);
                }
            }
        };
        for &(_, mob) in mobs {
            if mob.kind == Creature::Parrot || !audible(mob.at, mob.radius(), mob.height()) {
                continue;
            }
            consider(if mob.infected {
                ParrotCall::ZombieVillager
            } else {
                ParrotCall::Mob(mob.kind)
            });
        }
        if let Some(dragon) = &self.encounter.dragon
            && dragon.health != 0
            && audible(dragon.position, 8., 8.)
        {
            consider(ParrotCall::EnderDragon);
        }
        selected
    }

    pub(super) fn listen_parrot(&mut self, w: &World, s: &Senses) {
        let now = s.now;
        let me = s.me;
        let random = mix(now ^ mix(me.id));
        // One chance per 400 ticks to listen, then a coin toss to imitate.
        // Most turns do no speaker search, even in crowds.
        let echo = random
            .is_multiple_of(800)
            .then(|| self.imitation(me.at, [me.radius(), me.height()], s.others, random))
            .flatten();
        let brain = self
            .brains
            .entry(me.id)
            .or_insert_with(|| Brain::new(me, now));
        let bird = brain.bird.get_or_insert_with(Default::default);
        bird.ready = bird.ready.saturating_add(1).min(100);
        if let Some(code) = echo
            && bird.echo.is_none_or(|(_, until)| until < now)
        {
            bird.echo = Some((code, now + 8));
        }
        // Remember the start event. Passing a running jukebox later does
        // not start a dance, and a replacement record is a separate event.
        let boxes = &self.furnishings.records;
        let playing = |p: Cell, start: u64| {
            let center = p.map(|x| x as f32 + 0.5);
            dist(me.at, center) < 3.46 * 3.46
                && w.loaded_block(p) == Some(Block::Jukebox)
                && boxes.get(&p).is_some_and(|record| {
                    record.started == start && start <= now && record.playing(now)
                })
        };
        if !bird.music.is_some_and(|(p, start)| playing(p, start)) {
            bird.music = crate::furnishings::within(boxes, me.at, 4)
                .find(|&(&p, record)| {
                    now.saturating_sub(record.started) <= 1 && playing(p, record.started)
                })
                .map(|(&p, record)| (p, record.started));
        }
    }
}
