//! Host-side head motion. Watching does not replace a destination, and
//! a tempting hand has its own retry timer independent of a steering stick.
use super::*;
use brain::Focus;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Attention {
    updated: u64,
    look: Option<(f32, f32)>,
    watch: Option<(u64, u64)>,
    idle: Option<(Point, u64)>,
    lure: Option<usize>,
    ready: [u64; 2],
    pace: f32,
    pub(super) pursuit: Option<Focus>,
    // A charge can remain suspended until its observer returns. Only
    // that observer may resume it, even if a second player is closer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    confirm_pursuit: bool,
    swelling: bool,
    #[serde(default)]
    resume: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    begging: Option<(u64, u64)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    damp: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) offering: Option<(u64, Point, Point)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) wary_until: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) lounge: Option<felines::Lounge>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) hiss_until: Option<u64>,
}

fn visible(w: &mut World, me: Mob, eye: Point) -> bool {
    terrain::archer_sight(w, above(me.at, me.eye_height()), eye)
}

/// Sensing range includes concealment and a matching disguise. A separate
/// interaction radius, when present, is still a hard upper limit.
pub(super) fn detection_range(me: Mob, p: &Observer, range: f32) -> f32 {
    let disguise = if !me.infected
        && (me.kind.head_item() == Some(p.helmet)
            || me.kind == Creature::PiglinBrute && p.helmet == 4322)
    {
        0.5
    } else {
        1.
    };
    (range * disguise * p.target_visibility).max(2.)
}

pub(super) fn nearest(
    s: &Senses,
    range: f32,
    mut eligible: impl FnMut(Observer) -> bool,
) -> Option<Observer> {
    let me = s.me;
    s.players
        .iter()
        .copied()
        .filter(|p| {
            p.active && dist(me.at, p.feet) <= detection_range(me, p, range).powi(2) && eligible(*p)
        })
        .min_by(|a, b| {
            dist(me.at, a.feet)
                .total_cmp(&dist(me.at, b.feet))
                .then(a.owner.cmp(&b.owner))
        })
}

impl Life {
    /// Early saves kept a timer and a plan without a dedicated fuse target.
    /// Bind the plan once, before a later goal or a new player can replace it.
    pub(in crate::life) fn restore_fuse_targets(&mut self) {
        let night = self.night();
        for e in &self.entities {
            let Some(charge) = self.creepers.get(&e.id) else {
                continue;
            };
            if charge.ignited || charge.fuse_ticks == 0 {
                continue;
            }
            let Some(me) = Mob::snapshot(e, &self.environment, night, self.time) else {
                continue;
            };
            let brain = self
                .brains
                .entry(e.id)
                .or_insert_with(|| Brain::new(me, self.time));
            if brain.attention.is_none() {
                brain.attention = Some(Box::new(Attention {
                    pursuit: brain.plan.focus,
                    confirm_pursuit: true,
                    ..Attention::default()
                }));
            }
        }
    }
}

impl Attention {
    // A turn is measured in the host's aim convention, with yaw zero facing -Z.
    // Reduce to the short arc before applying the per-tick head speed.
    pub(super) fn face(&mut self, s: &Senses, eye: Option<Point>, rapid: bool) {
        let me = s.me;
        if self.updated.checked_add(1) != Some(s.now) {
            self.look = None;
        }
        self.updated = s.now;
        let Some(point) = eye else {
            self.look = None;
            return;
        };
        let dx = point[0] - me.at[0];
        let dz = point[2] - me.at[2];
        let dy = point[1] - me.at[1] - me.eye_height();
        let horizontal = dx.hypot(dz);
        let previous = self.look.unwrap_or((dx.atan2(-dz), 0.));
        let bearing = if horizontal < 0.001 {
            previous.0
        } else {
            dx.atan2(-dz)
        };
        let angle = bearing - previous.0;
        // A tempting hand can turn both the head and the walking body.
        let turn = if rapid { 75_f32 } else { 10_f32 }.to_radians();
        let yaw = previous.0 + angle.sin().atan2(angle.cos()).clamp(-turn, turn);
        let limit = 40_f32.to_radians();
        let pitch = dy.atan2(horizontal).clamp(-limit, limit);
        let tilt = if rapid { 40_f32 } else { 10_f32 }.to_radians();
        self.look = Some((
            yaw.rem_euclid(std::f32::consts::TAU),
            previous.1 + (pitch - previous.1).clamp(-tilt, tilt),
        ));
    }

    fn watch(&mut self, w: &mut World, s: &Senses, range: f32, rest: bool) -> Option<Point> {
        let me = s.me;
        let roll = s.draw(w);
        if let Some((id, end)) = self.watch.take()
            && s.now < end
            && let Some(p) = s.player(id)
            && dist(me.at, p.feet) <= range * range
            && visible(w, me, p.eye)
        {
            self.watch = Some((id, end));
            return Some(p.eye);
        }
        // Independent two-percent draws on alternate goal ticks. A short
        // glance in empty space does not require a nearby observer.
        let choose = (s.now ^ me.id).is_multiple_of(2);
        if choose
            && roll.is_multiple_of(50)
            && let Some(p) = nearest(s, range, |p| visible(w, me, p.eye))
        {
            self.watch = Some((p.owner, s.now + 40 + ((roll >> 16) % 40)));
            self.idle = None;
            return Some(p.eye);
        }
        if !rest {
            self.idle = None;
            return None;
        }
        if let Some((point, end)) = self.idle
            && end > s.now
        {
            return Some(point);
        }
        self.idle = None;
        if choose && (roll >> 12).is_multiple_of(50) {
            let (dx, dz) = (std::f32::consts::TAU * (roll >> 24) as u16 as f32 / 65536.).sin_cos();
            let point = [me.at[0] + dx, me.at[1] + me.eye_height(), me.at[2] + dz];
            self.idle = Some((point, s.now + 20 + (roll >> 40) % 20));
            return Some(point);
        }
        None
    }

    fn tempt(&mut self, s: &Senses, allow: bool) -> Option<(Plan, Point)> {
        let prior = self.lure.take();
        let mut order = [0, 1];
        if prior == Some(1) {
            order.reverse();
        }
        for i in order {
            if allow
                && self.ready[i] <= s.now
                && let Some(p) = nearest(s, 10., |p| {
                    if i == 0 {
                        p.holds(643)
                    } else {
                        p.offers(|s| Creature::Pig.accepts_food_stack(s))
                    }
                })
            {
                self.lure = Some(i);
                let d = dist(s.me.at, p.feet);
                // Slow over the last half block instead of crossing the
                // target when navigation stops at 2.5 blocks.
                self.pace = if d < 6.25 {
                    self.pace * 0.7
                } else {
                    self.pace * 0.65 + 0.069
                };
                let stop = if d < 6.25 { 2. } else { 2.48 };
                return Some((
                    Plan::go(Goal::Follow, p.feet, self.pace)
                        .within(stop)
                        .target(Focus::Player(p.owner)),
                    p.eye,
                ));
            }
            if prior == Some(i) {
                self.ready[i] = s.now + 100;
                self.pace = 0.;
            }
        }
        None
    }
}

impl Brain {
    pub(super) fn companion_gaze(&mut self, w: &mut World, s: &Senses, plan: Plan) {
        let a = self.attention.get_or_insert_with(Default::default);
        let eye = match plan.focus {
            Some(Focus::Player(_))
                if self.kind == Creature::PolarBear && plan.goal == Goal::Investigate =>
            {
                Some(above(plan.destination, 1.62))
            }
            Some(Focus::Creature(id)) => s
                .neighbors()
                .find(|m| m.id == id)
                .map(|m| above(m.at, m.eye_height())),
            Some(Focus::Player(id)) => s.player(id).map(|p| p.eye),
            None if plan.goal == Goal::Flee => Some(above(plan.destination, s.me.eye_height())),
            None => a.watch(
                w,
                s,
                match s.me.kind {
                    Creature::PolarBear => 6.,
                    Creature::Parrot => 8.,
                    _ => 10.,
                },
                plan.reached(s.me.at),
            ),
        };
        a.face(s, eye, plan.focus.is_some());
    }

    pub(in crate::life) fn wolf_pose(&self, now: u64) -> (bool, Option<u8>, bool, bool) {
        let head = self.attention.as_ref();
        let damp = head.and_then(|a| a.damp);
        (
            damp.is_some(),
            damp.and_then(|n| n.checked_sub(1)),
            self.plan.goal == Goal::Pursue || self.alarm.is_some_and(|a| a.until > now),
            head.is_some_and(|a| a.updated == now && a.begging.is_some()),
        )
    }

    /// Unlike extinguishing fire, a wet coat never drains a basin. Wait
    /// for a grounded pause to shake, and restart if the coat gets soaked.
    pub(super) fn wet_coat(
        &mut self,
        w: &mut World,
        me: Mob,
        weather: crate::environment::Weather,
    ) {
        let a = self.attention.get_or_insert_with(Default::default);
        let [x, _, z] = cell(me.at);
        let top = (me.at[1] + me.height()).ceil() as i32;
        let body = rustcraft_voxel::player::body_contact(me.at, me.radius(), me.height(), |q| {
            w.loaded_block(q).unwrap_or(Block::Air)
        });
        if body.water
            || weather.precipitation_from(w, [x, top, z])
                == Some(crate::environment::Precipitation::Rain)
        {
            a.damp = Some(0);
        } else if let Some(n) = a.damp {
            if n == 0
                && ((self.plan.speed > 0. && !self.plan.reached(me.at))
                    || terrain::floor_here(w, me) != Some(me.at[1]))
            {
                return;
            }
            a.damp = n.checked_add(1).filter(|n| *n <= 41);
        }
    }

    pub(super) fn wolf_gaze(&mut self, w: &mut World, s: &Senses) {
        let mut a = self.attention.take().unwrap_or_default();
        let me = s.me;
        let busy = matches!(self.plan.goal, Goal::Flee | Goal::Pursue | Goal::Court);
        let previous = a.begging.take();
        let mut eye = match self.plan.focus {
            Some(Focus::Creature(id)) => s
                .neighbors()
                .find(|m| m.id == id)
                .map(|m| above(m.at, m.eye_height())),
            Some(Focus::Player(id)) => s.player(id).map(|p| p.eye),
            _ => None,
        };
        // A bone or meat wins a head tilt, never a steering command.
        if !busy {
            let interested =
                |p: Observer| p.offers(|s| s.id == 352 || Creature::Wolf.accepts_food_stack(s));
            if let Some((id, until)) = previous
                && s.now < until
                && let Some(p) = s.player(id)
                && dist(me.at, p.feet) <= 64.
                && interested(p)
                && visible(w, me, p.eye)
            {
                eye = Some(p.eye);
                a.begging = previous;
            } else if previous.is_none()
                && let Some(p) = nearest(s, 8., |p| visible(w, me, p.eye))
                && interested(p)
            {
                eye = Some(p.eye);
                a.begging = Some((p.owner, s.now + 40 + s.draw(w) % 40));
            }
        }
        if eye.is_some() || busy {
            a.watch = None;
            a.idle = None;
        } else {
            eye = a.watch(w, s, 8., self.plan.reached(me.at));
        }
        a.face(s, eye, busy);
        self.attention = Some(a);
    }

    pub(in crate::life) fn gaze(&self, now: u64) -> Option<(f32, f32)> {
        self.attention
            .as_ref()
            .filter(|a| a.updated == now)
            .and_then(|a| a.look)
    }
    pub(in crate::life) fn priming(&self, now: u64) -> bool {
        self.attention
            .as_ref()
            .is_some_and(|a| a.updated == now && a.swelling)
    }

    pub(super) fn armadillo_gaze(&mut self, w: &mut World, s: &Senses) {
        let mut a = self.attention.take().unwrap_or_default();
        let draw = s.draw(w);
        let me = s.me;
        let plan = self.plan;
        let mut eye = match plan.focus {
            Some(Focus::Player(id)) => s.player(id).map(|p| p.eye),
            _ if matches!(plan.goal, Goal::Court | Goal::Follow) => {
                Some(above(plan.destination, me.eye_height()))
            }
            _ => None,
        };
        if eye.is_some() || plan.goal == Goal::Flee {
            a.watch = None;
            a.idle = None;
        } else {
            if let Some((who, end)) = a.watch.take()
                && s.now < end
                && let Some(p) = s.player(who)
                && dist(me.at, p.feet) <= 36.
                && visible(w, me, p.eye)
            {
                eye = Some(p.eye);
                a.watch = Some((who, end));
            }
            if eye.is_none() && s.now >= a.ready[0] {
                a.ready[0] = s.now + 30 + (draw % 31);
                if let Some(p) = nearest(s, 6., |p| visible(w, me, p.eye)) {
                    a.watch = Some((p.owner, s.now + 30));
                    a.idle = None;
                    eye = Some(p.eye);
                }
            }
            if eye.is_none() && (plan.speed == 0. || plan.reached(me.at)) {
                if s.now >= a.ready[1] {
                    a.ready[1] = s.now + 150 + ((draw >> 16) % 101);
                    let theta = std::f32::consts::TAU * ((draw >> 32) as f32 / u32::MAX as f32);
                    let slope = ((draw >> 8) % 61) as f32 - 30.;
                    let [x, y, z] = me.at;
                    a.idle = Some((
                        [
                            x + theta.sin(),
                            y + me.eye_height() + slope.to_radians().tan(),
                            z - theta.cos(),
                        ],
                        s.now + 30,
                    ));
                }
                eye = a
                    .idle
                    .filter(|(_, end)| *end > s.now)
                    .map(|(point, _)| point);
            }
        }
        a.face(s, eye, false);
        self.attention = Some(a);
    }

    pub(super) fn pig(&mut self, w: &mut World, s: &Senses) -> Plan {
        let mut a = self.attention.take().unwrap_or_default();
        let free = self.alarm.is_none() && s.mate.is_none();
        let (plan, eye, rapid) = if let Some((plan, eye)) = a.tempt(s, free) {
            (plan, Some(eye), true)
        } else {
            let plan = self.farm_animal(w, s);
            match plan.goal {
                Goal::Court | Goal::Follow | Goal::Flee => {
                    (plan, Some(above(plan.destination, s.me.eye_height())), true)
                }
                _ => {
                    let eye = a.watch(w, s, 6., plan.speed == 0. || plan.reached(s.me.at));
                    (plan, eye, false)
                }
            }
        };
        if rapid {
            a.watch = None;
            a.idle = None;
        }
        a.face(s, eye, rapid);
        self.attention = Some(a);
        plan
    }
}

// Skeletons and creepers have the same acquisition and retention
// radius. Apply visibility modifiers on acquisition only.
pub(super) const REACH: f32 = 16.;

#[derive(Clone, Copy)]
pub(super) struct Mark {
    pub(super) focus: Focus,
    pub(super) feet: Point,
    pub(super) eye: Point,
    pub(super) height: f32,
}

impl Mark {
    pub(super) fn player(p: Observer) -> Self {
        Self {
            focus: Focus::Player(p.owner),
            feet: p.feet,
            eye: p.eye,
            height: 1.8,
        }
    }
    pub(super) fn creature(m: Mob) -> Self {
        Self {
            focus: Focus::Creature(m.id),
            feet: m.at,
            eye: above(m.at, m.eye_height()),
            height: m.height(),
        }
    }
    pub(super) fn find(s: &Senses, focus: Focus) -> Option<Self> {
        Self::within(s, focus, REACH)
    }
    pub(super) fn within(s: &Senses, focus: Focus, range: f32) -> Option<Self> {
        Self::present(s, focus).filter(|m| dist(s.me.at, m.feet) <= range * range)
    }
    fn present(s: &Senses, focus: Focus) -> Option<Self> {
        match focus {
            Focus::Player(owner) => s.player(owner).filter(|p| p.vulnerable).map(Self::player),
            Focus::Creature(id) => s
                .neighbors()
                .find(|m| m.id == id && !m.feigning())
                .map(Self::creature),
        }
    }
    pub(super) fn visible(self, w: &mut World, me: Mob) -> bool {
        if matches!(me.kind, Creature::Enderman | Creature::Endermite)
            && matches!(self.focus, Focus::Creature(_))
        {
            return terrain::loaded_sight(w, above(me.at, me.eye_height()), self.eye);
        }
        visible(w, me, self.eye)
    }
    pub(super) fn acquire_player(w: &mut World, s: &Senses) -> Option<Self> {
        nearest(s, REACH, |p| p.vulnerable && visible(w, s.me, p.eye)).map(Self::player)
    }
}

impl Brain {
    /// Both steering rods share the same inclusive duration. Leave
    /// already running boosts, including older saves, untouched.
    pub(in crate::life) fn start_boost(&mut self, id: u64, now: u64) -> bool {
        if now < self.boost_until {
            return false;
        }
        self.boost_start = Some(now);
        self.boost_until = now.saturating_add(140 + crate::environment::mix(id ^ now) % 561);
        true
    }

    // Keep the original constant speed for an in-progress boost from a
    // save that contains only its end time. New boosts ease in and out.
    pub(super) fn ridden_pace(&self, now: u64) -> f32 {
        const WALK: f32 = 2.42 / 20.;
        WALK * self.boost_factor(now)
    }

    pub(super) fn boost_factor(&self, now: u64) -> f32 {
        if now >= self.boost_until {
            return 1.;
        }
        let Some(start) = self.boost_start.filter(|&t| t <= now) else {
            return 0.24 / (2.42 / 20.);
        };
        let progress = (now - start) as f32 / (self.boost_until - start) as f32;
        1. + 1.15 * (std::f32::consts::PI * progress).sin()
    }

    pub(super) fn steer(&mut self, s: &Senses, p: Observer) {
        let a = self.attention.get_or_insert_with(Default::default);
        a.tempt(s, false);
        a.idle = None;
        a.watch = None;
        let [dx, dy, dz] = p.gaze;
        a.look = Some((dx.atan2(-dz), dy.atan2(dx.hypot(dz)) * 0.5));
        a.updated = s.now;
    }

    // An explicit ignition runs even without a target. A natural charge
    // belongs to the original target, including the very last tick. A
    // second observer cannot inherit lethal progress on a disconnect.
    pub(super) fn prime(
        &mut self,
        w: &mut World,
        s: &Senses,
        ignited: bool,
        fuse: &mut u8,
    ) -> bool {
        let mut a = self.attention.take().unwrap_or_default();
        let confirm = std::mem::take(&mut a.confirm_pursuit);
        let me = s.me;
        let now = s.now;
        if confirm && !ignited {
            // An anonymous charge can only resume in the position-only
            // simulation, inside the ordinary start radius.
            a.pursuit = a.pursuit.or_else(|| {
                s.players
                    .iter()
                    .find(|p| p.position_only && dist(p.feet, me.at) < 9.)
                    .map(|p| Focus::Player(p.owner))
            });
            a.swelling = a.pursuit.is_some();
            if !a.swelling {
                *fuse = 0;
            }
        } else if !ignited && a.updated.checked_add(1) != Some(now) {
            // An unloaded natural charge cannot finish on the first frame
            // after the area becomes active again.
            *fuse = 0;
            a.swelling = false;
            a.resume = 0;
            a.pursuit = None;
            self.last_seen = None;
        }
        let previous = a
            .pursuit
            .filter(|_| confirm || self.last_seen.is_some_and(|(_, until)| until >= now))
            .and_then(|id| Mark::present(s, id));
        let current = previous.filter(|m| dist(me.at, m.feet) <= REACH * REACH);
        let target = current
            .filter(|p| matches!(p.focus, Focus::Player(_)))
            .or_else(|| Mark::acquire_player(w, s))
            .or(current)
            .or_else(|| {
                self.defend
                    .filter(|&(_, until)| until >= now)
                    .and_then(|(id, _)| Mark::find(s, Focus::Creature(id)))
                    .filter(|t| visible(w, me, t.eye))
            });
        let watching = target.filter(|t| visible(w, me, t.eye));
        let same = a.pursuit == target.map(|t| t.focus);
        let primed = a.swelling;
        let can_start = same || *fuse == 0;
        let near = watching.is_some_and(|t| {
            let d = dist(me.at, t.feet);
            if primed && same { d <= 49. } else { d < 9. }
        });
        a.swelling = ignited || (can_start && near);
        // The previous decision advances the fuse before sight and
        // distance can reverse it, even on the last tick. Require the
        // original target to still be active, even outside pursuit range.
        if primed && !a.swelling {
            a.resume = now + 2;
        }
        if ignited || (primed && previous.is_some()) {
            *fuse = fuse.saturating_add(1);
        } else {
            *fuse = fuse.saturating_sub(1);
        }
        if *fuse >= 30 {
            *fuse = 0;
            return true;
        }
        if !same && *fuse == 0 {
            self.last_seen = None;
        }
        if let Some(t) = watching {
            self.last_seen = Some((t.feet, now + 60));
        }
        if *fuse == 0 || same || a.pursuit.is_none() {
            a.pursuit = target.map(|t| t.focus);
        }
        let threat = if a.swelling || now < a.resume {
            None
        } else {
            s.visible_mob(w, 6_f32.next_up(), |m| {
                matches!(m.kind, Creature::Cat | Creature::Ocelot)
            })
        };
        let mut plan = if let Some(cat) = threat {
            Plan::escape(me, cat.at, 0.148)
        } else if a.swelling || now < a.resume {
            Plan::wait(Goal::Rest, me.at).until(now + 1)
        } else if let Some(t) = watching {
            a.pace = (a.pace * 0.65 + 0.0483).min(0.138);
            Plan::go(Goal::Pursue, t.feet, a.pace).within(2.45)
        } else if let Some((point, until)) = self.last_seen
            && until >= now
        {
            Plan::go(Goal::Investigate, point, 0.11)
                .within(3.)
                .until(until)
        } else {
            if *fuse == 0 {
                a.pursuit = None;
            }
            self.roam(w, s, 0.048, 15.)
        };
        if a.swelling || watching.is_none() {
            a.pace = 0.;
        }
        let gaze = if threat.is_some() {
            a.pace = 0.;
            Some(above(plan.destination, me.eye_height()))
        } else if let Some(t) = watching {
            plan.focus = Some(t.focus);
            a.watch = None;
            a.idle = None;
            Some(t.eye)
        } else if let Some((feet, until)) = self.last_seen
            && until >= now
        {
            Some(above(feet, 1.62))
        } else {
            a.watch(w, s, 8., plan.speed == 0. || plan.reached(me.at))
        };
        a.face(s, gaze, false);
        self.attention = Some(a);
        if self.plan.goal != plan.goal || dist(self.plan.destination, plan.destination) > 9. {
            self.navigation.clear_route();
        }
        self.plan = plan;
        false
    }
}
