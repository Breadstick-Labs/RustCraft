//! Nether herds sense nearby repellents, defend adults and flee as calves.
//! The undead retain their age and equipment but ignore the herd.
use super::*;
use Creature::{Hoglin, Piglin, PiglinBrute, Pigman, Zoglin};
use attention::Mark;

const CHARGE_SPEED: f32 = 0.20;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(in crate::life::wildlife) struct Herd {
    outside: u16,
    run: u64,
    calm_until: u64,
    check: u64,
    avoid: Option<Cell>,
    // A tusked mob attacks its combat focus. Keep a calf's guide separate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(in crate::life::wildlife) adult: Option<u64>,
}

impl Herd {
    fn repelled(&mut self, w: &World, me: Mob, now: u64) -> Option<Plan> {
        let repels = |p| {
            w.loaded_block(p).is_some_and(|b| {
                matches!(
                    b,
                    Block::WarpedFungus | Block::PottedWarpedFungus | Block::NetherPortal
                ) || b.anchor_charges().is_some()
            })
        };
        if self.avoid.is_some_and(|p| !repels(p)) {
            self.avoid = None;
            self.check = now;
        }
        if now >= self.check {
            self.check = now + 20;
            let [x, y, z] = cell(me.at);
            self.avoid = (-8..=8)
                .flat_map(|dx| (-8..=8).map(move |dz| (dx, dz)))
                .flat_map(|(dx, dz)| (-4..=4).map(move |dy| [x + dx, y + dy, z + dz]))
                .filter(|&p| repels(p))
                .min_by(|&a, &b| dist(center(a), me.at).total_cmp(&dist(center(b), me.at)));
            if self.avoid.is_some() {
                self.calm_until = now + 200;
            }
        }
        if let Some(p) = self.avoid
            && dist(center(p), me.at) < 49.
        {
            return Some(Plan::escape(me, center(p), 0.2));
        }
        (now < self.calm_until).then(|| Plan::wait(Goal::Rest, me.at))
    }
}

impl Mob {
    pub(in crate::life::wildlife) fn tusked(self) -> bool {
        matches!(self.kind, Hoglin | Zoglin)
    }
    pub(in crate::life::wildlife) fn tusk_damage(young: bool, id: u64, now: u64) -> u8 {
        if young {
            1
        } else {
            3 + (mix(id.rotate_left(32) ^ now) % 6) as u8
        }
    }
    pub(in crate::life::wildlife) fn reaches(self, feet: Point, height: f32, width: f32) -> bool {
        self.at[1] < feet[1] + height
            && feet[1] < self.at[1] + self.height()
            && (feet[0] - self.at[0])
                .abs()
                .max((feet[2] - self.at[2]).abs())
                < 0.9 + self.radius() + width * 0.5
    }
}

fn launch(id: u64, now: u64, at: Point, target: Point) -> Point {
    let r = mix(now.rotate_left(13) ^ id);
    let x = target[0] - at[0];
    let z = target[2] - at[2];
    let power = (0.35 + 0.55 * (r as u16) as f32 / 65535.) / x.hypot(z).max(0.001);
    [
        x * power,
        0.9 * ((r >> 16) as u16) as f32 / 65535.,
        z * power,
    ]
}

impl Brain {
    pub(in crate::life) fn pacified_hoglin(&self, now: u64) -> bool {
        self.kind == Hoglin && self.herd.as_ref().is_some_and(|h| now < h.calm_until)
    }

    // Conversion counts simulated ticks. Returning to the Nether interrupts
    // exposure completely, including when a save crosses dimensions.
    pub(in crate::life::wildlife) fn exposure(
        &mut self,
        e: &mut Entity,
        me: &mut Mob,
        nether: bool,
        now: u64,
    ) -> bool {
        if nether {
            if let Some(h) = &mut self.herd {
                h.outside = 0;
            }
            e.set_transforming(false);
            return false;
        }
        let herd = self.herd.get_or_insert_with(Default::default);
        herd.outside = herd.outside.saturating_add(1);
        if herd.outside <= 300 {
            e.set_transforming(true);
            return false;
        }
        let kind = if me.kind == Hoglin { Zoglin } else { Pigman };
        e.kit = e.kit.with_weapon(e.weapon());
        e.body = if me.young {
            Body::Young(kind)
        } else {
            Body::Creature(kind)
        };
        e.health = kind.max_hp();
        e.form = Form::Natural;
        me.kind = kind;
        me.threat = kind == Zoglin;
        me.form = Form::Natural;
        let kept = self.converted_gold(me.young);
        *self = Self::new(*me, now);
        self.barter = kept;
        true
    }

    pub(in crate::life::wildlife) fn herd_plan(&mut self, w: &mut World, s: &Senses) -> Plan {
        let me = s.me;
        // Only renew the guide if the calf still has an idle walk this tick.
        let following = self.herd.as_mut().and_then(|herd| herd.adult.take());
        if me.kind == Hoglin {
            if let Some(retreat) = self
                .herd
                .get_or_insert_with(Default::default)
                .repelled(w, me, s.now)
            {
                self.last_seen = None;
                return retreat;
            }
            if me.young
                && let Some(alarm) = self.alarm
            {
                return Plan::escape(me, alarm.origin, 0.24);
            }
        }
        let enemy = self
            .defend
            .and_then(|(id, t)| (s.now < t).then_some(id))
            .filter(|id| s.seats.get(id) != Some(&me.id))
            .and_then(|id| Mark::within(s, Focus::Creature(id), 16.))
            .filter(|m| m.visible(w, me));
        if me.kind == Hoglin
            && let Some(threat) = enemy
        {
            let mut pigs = 0;
            let mut hogs = 1;
            for m in s
                .neighbors()
                .filter(|m| m.id != me.id && !m.young && dist(me.at, m.at) < 256.)
            {
                match m.kind {
                    Piglin | PiglinBrute => pigs += 1,
                    Hoglin => hogs += 1,
                    _ => {}
                }
            }
            if me.young || pigs > hogs {
                return Plan::escape(me, threat.feet, 0.24);
            }
        }
        if me.kind == Hoglin
            && enemy.is_none()
            && self.alarm.is_none()
            && let Some(mate) = s.mate
        {
            self.last_seen = None;
            return herd::court(me, mate);
        }
        let prey = enemy.or_else(|| {
            if me.kind == Hoglin
                && let Some(a) = self.alarm
                && let Some(mark) = Mark::within(s, Focus::Player(a.owner), 16.)
                && mark.visible(w, me)
            {
                return Some(mark);
            }
            let player = attention::nearest(s, 16., |p| {
                p.vulnerable
                    && !s.lead.is_some_and(|lead| dist(lead, p.feet) < 1.)
                    && Mark::player(p).visible(w, me)
            })
            .map(Mark::player);
            if me.kind == Hoglin {
                return player;
            }
            let other = s
                .visible_mob(w, 16., |m| {
                    m.id != me.id
                        && s.seats.get(&m.id) != Some(&me.id)
                        && !matches!(m.kind, Zoglin | Creature::Ghast | Creature::Creeper)
                })
                .map(Mark::creature);
            player
                .into_iter()
                .chain(other)
                .min_by(|a, b| dist(me.at, a.feet).total_cmp(&dist(me.at, b.feet)))
        });
        if let Some(mark) = prey {
            self.last_seen = Some((mark.feet, s.now + 60));
            let herd = self.herd.get_or_insert_with(Default::default);
            if self.plan.focus != Some(mark.focus) {
                herd.run = s.now + 6;
            }
            let speed = if s.now < herd.run { 0. } else { CHARGE_SPEED };
            return Plan::go(Goal::Follow, mark.feet, speed)
                .within(1.1)
                .target(mark.focus);
        }
        if let Some((p, end)) = self.last_seen
            && s.now < end
            && dist(me.at, p) > 1.
        {
            return Plan::go(Goal::Investigate, p, 0.17).until(end);
        }
        if me.kind == Hoglin
            && me.young
            && let Some(plan) = self.follow_hoglin(w, s, following)
        {
            return plan;
        }
        self.roam(w, s, 0.08, 12.)
    }

    fn follow_hoglin(&mut self, w: &mut World, s: &Senses, following: Option<u64>) -> Option<Plan> {
        let me = s.me;
        if self.plan.goal == Goal::Roam && self.plan.until > s.now && !self.plan.reached(me.at) {
            return None;
        }
        let following = following.filter(|_| {
            self.plan.goal == Goal::Follow && self.plan.focus.is_none() && self.plan.until >= s.now
        });
        let adult = if let Some(id) = following {
            // A second adult crossing the path cannot steal a walk in progress.
            let adult =
                s.closest_matching(ACTIVE_RADIUS, Some(Hoglin), |m| !m.young && m.id == id)?;
            // Keep a detour around a corner, but release a guide hidden
            // behind a wall once the navigator has no path to follow.
            if self.navigation.waiting_for_route(s.now)
                && !terrain::loaded_sight(
                    w,
                    above(me.at, me.eye_height()),
                    above(adult.at, adult.eye_height()),
                )
            {
                return None;
            }
            adult
        } else {
            // The sensor includes its outer boundary. The walk starts below
            // 17 blocks, only if the nearest visible adult is at least 5 away.
            let reach = f32::from(me.kind.species().follow_range).next_up().min(17.);
            let eye = above(me.at, me.eye_height());
            let adult = s.closest_matching(reach, Some(Hoglin), |m| {
                !m.young && terrain::loaded_sight(w, eye, above(m.at, m.eye_height()))
            })?;
            if dist(me.at, adult.at) < 5. * 5. {
                return None;
            }
            adult
        };
        // The sensor measures in three dimensions. The ground navigator
        // can finish the walk while the two hoglins stand on different steps.
        let mut plan = Plan::go(Goal::Follow, adult.at, CHARGE_SPEED * 0.6)
            .within(4.)
            .until(s.now + 1);
        if plan.reached(me.at) {
            return following.map(|_| Plan::wait(Goal::Rest, me.at).until(s.now + 1));
        }
        self.herd.get_or_insert_with(Default::default).adult = Some(adult.id);
        self.attention.get_or_insert_with(Default::default).face(
            s,
            Some(above(adult.at, adult.eye_height())),
            false,
        );
        // Track the adult with the head every tick. Refresh the route once
        // its block has moved more than two blocks from the last destination.
        let block = |p: Point| p.map(f32::floor);
        if following.is_none()
            || self.plan.reached(me.at)
            || dist(block(adult.at), block(self.plan.destination)) > 4.
        {
            self.navigation.clear_route();
        } else {
            plan.destination = self.plan.destination;
        }
        Some(plan)
    }

    pub(in crate::life::wildlife) fn tusk_hit(&mut self, now: u64, young: bool, at: Point) {
        self.release = Some((now, at));
        self.next_attack = now + if young { 16 } else { 41 };
    }

    pub(in crate::life) fn toss(&self, entity: &Entity, feet: Point, now: u64) -> Option<Point> {
        if matches!(entity.body, Body::Creature(Creature::IronGolem)) {
            return self
                .release
                .is_some_and(|(tick, _)| tick == now)
                .then_some([0., 16., 0.]);
        }
        (matches!(entity.body, Body::Creature(Hoglin | Zoglin))
            && self.release.is_some_and(|(tick, _)| tick == now))
        .then(|| launch(entity.id, now, entity.at, feet).map(|v| v * 20.))
    }

    pub(in crate::life::wildlife) fn receive_tusk(
        &mut self,
        target: &Entity,
        source: Mob,
        now: u64,
    ) {
        if !source.young
            && !target.creaking_frozen()
            && !matches!(self.kind, Creature::Shulker | Creature::IronGolem)
        {
            self.navigation.recoil = Some(launch(source.id, now, source.at, target.at));
        }
        if matches!(self.kind, Hoglin | Piglin | PiglinBrute) {
            self.defend = Some((source.id, now + 200));
        }
    }
}

impl Life {
    pub(in crate::life::wildlife) fn warn_herd(&mut self, victim: Mob, attacker: u64) {
        for e in &self.entities {
            if e.health == 0 || e.id == attacker {
                continue;
            }
            if e.id != victim.id
                && (victim.young
                    || !matches!(e.body, Body::Creature(Hoglin))
                    || dist(e.at, victim.at) >= 256.)
            {
                continue;
            }
            if let Some(brain) = self.brains.get_mut(&e.id) {
                brain.defend = Some((attacker, self.time + 200));
            }
        }
    }
}
