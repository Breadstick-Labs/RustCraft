//! A pursuit owns one target. Cover preserves the last observed position,
//! never the live position of a player behind a wall. Release and contact
//! are separate events, so replacing a target cannot transfer a wind-up.
use super::*;
use crate::alchemy::{Dose, Effect};
use attention::Mark;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(in crate::life::wildlife) struct Pursuit {
    focus: Focus,
    last: Point,
    eye: Point,
    seen: u64,
    updated: u64,
    age: u16,
    style: Style,
    locked: u16,
    throw: Option<(ShotKind, u16)>,
    retreat: u64,
    second: bool,
    frozen: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
enum Style {
    Melee,
    Charge,
    Cast(ShotKind),
}

impl From<Weapon> for Style {
    fn from(weapon: Weapon) -> Self {
        match weapon {
            Weapon::Trident => Self::Cast(ShotKind::Trident),
            Weapon::IceBall => Self::Cast(ShotKind::IceBall),
            w if w.spear() => Self::Charge,
            _ => Self::Melee,
        }
    }
}

impl Pursuit {
    fn new(m: Mark, now: u64, weapon: Weapon) -> Self {
        Self {
            focus: m.focus,
            last: m.feet,
            eye: m.eye,
            seen: now,
            updated: now,
            age: 0,
            style: Style::from(weapon),
            locked: 0,
            throw: None,
            retreat: 0,
            second: false,
            frozen: false,
        }
    }

    pub(in crate::life::wildlife) fn signal(&self, now: u64) -> Option<(MobSignal, Point)> {
        if self.updated != now {
            return None;
        }
        let pose = if let Some((_, left @ 1..=20)) = self.throw {
            MobSignal::Draw(20 - left as u8)
        } else if self.style == Style::Charge && self.retreat <= now {
            MobSignal::Draw(self.age.saturating_sub(1).min(20) as u8)
        } else {
            MobSignal::Follow
        };
        Some((pose, above(self.eye, -1.62)))
    }

    fn throw_kind(&self, d: f32) -> Option<ShotKind> {
        match self.style {
            Style::Cast(ShotKind::Trident) => Some(ShotKind::Trident),
            Style::Cast(ShotKind::IceBall)
                if d <= 16. && d > if self.throw.is_some() { 3. } else { 4. } =>
            {
                Some(ShotKind::IceBall)
            }
            _ => None,
        }
    }
    fn interval(kind: ShotKind, difficulty: Difficulty, d: f32) -> u16 {
        if kind == ShotKind::Trident {
            return 40;
        }
        match difficulty {
            Difficulty::Normal => 20 + (d * 1.25) as u16,
            Difficulty::Hard => 14 + d as u16,
            _ => 60,
        }
    }
    fn pace(&self, me: Mob) -> f32 {
        use Creature::*;
        let speed = match me.kind {
            Spider | CaveSpider | WitherSkeleton => 0.199,
            Enderman => 0.446,
            Endermite => 0.138,
            Piglin | PiglinBrute => 0.173,
            Vindicator => 0.26,
            Ravager => 0.232,
            Vex => 0.12,
            Pigman if !me.young => 0.173,
            Frostbite => 0.0971,
            _ => 0.11652,
        };
        let scale = if me.young { 2.25 } else { 1. };
        speed * scale * (1. - 0.65f32.powi(i32::from(self.age.min(20))))
    }
    pub(super) fn blink(&self, now: u64, at: Point) -> bool {
        !self.frozen && dist(at, self.last) > 16. * 16. && self.age > 30 && self.seen == now
    }
    pub(in crate::life::wildlife) fn permits_contact(&self, now: u64) -> bool {
        self.updated == now
            && self.seen == now
            && self.throw.is_none()
            && self.retreat <= now
            && !self.frozen
            && (self.style != Style::Charge || self.age >= 14)
    }
}

impl Mob {
    pub(in crate::life::wildlife) fn hunter(self) -> bool {
        use Creature::*;
        matches!(
            self.kind,
            Zombie
                | Husk
                | Frostbite
                | Drowned
                | Pigman
                | Piglin
                | PiglinBrute
                | Vex
                | Vindicator
                | Ravager
                | WitherSkeleton
                | Spider
                | CaveSpider
                | Enderman
                | Endermite
        )
    }
}

fn staring(me: Mob, p: Observer) -> bool {
    if p.helmet == 4256 {
        return false;
    }
    let eye = above(me.at, me.eye_height());
    let len = dist(eye, p.eye).sqrt();
    let dot = (0..3).map(|i| (eye[i] - p.eye[i]) * p.gaze[i]).sum::<f32>();
    len > 0.1 && dot > len - 0.025
}

impl Brain {
    pub(in crate::life::wildlife) fn watch_gaze(
        &mut self,
        w: &mut World,
        s: &Senses,
        angry: &mut BTreeMap<u64, u64>,
    ) {
        if self.alarm.is_some_and(|a| a.until > s.now) {
            self.stare = None;
            return;
        }
        let prev = self.stare.take();
        let Some(p) = attention::nearest(s, 64., |p| {
            p.vulnerable && staring(s.me, p) && Mark::player(p).visible(w, s.me)
        }) else {
            return;
        };
        let since = prev
            .filter(|&(id, _, updated)| id == p.owner && updated.checked_add(1) == Some(s.now))
            .map_or(s.now, |(_, first, _)| first);
        if s.now - since < 4 {
            self.stare = Some((p.owner, since, s.now));
            self.last_seen = Some((p.feet, s.now));
            return;
        }
        let until = s.now + 800;
        self.alarm = Some(Alarm {
            owner: p.owner,
            origin: p.feet,
            until,
        });
        angry.insert(s.me.id, until);
    }

    fn quarry(&self, w: &mut World, s: &Senses, previous: Option<&Pursuit>) -> Option<Mark> {
        use Creature::*;
        let me = s.me;
        let range = f32::from(me.kind.species().follow_range);
        let eligible =
            |w: &mut World, m: Mark| me.kind != Drowned || s.night || water(at(w, cell(m.feet)));
        let find = |f| Mark::within(s, f, range);
        if let Some(m) = self
            .alarm
            .and_then(|a| find(Focus::Player(a.owner)))
            .or_else(|| {
                self.defend
                    .filter(|(_, until)| *until > s.now)
                    .and_then(|(id, _)| find(Focus::Creature(id)))
            })
            && eligible(w, m)
            && m.visible(w, me)
        {
            return Some(m);
        }
        if matches!(me.kind, Pigman | Enderman) && self.alarm.is_none() && self.defend.is_none()
            || matches!(me.kind, Spider | CaveSpider) && !me.threat && self.alarm.is_none()
            || self.stare.is_some()
        {
            return None;
        }
        let willing = |m: Mark| {
            me.kind != Piglin
                || !matches!(m.focus,Focus::Player(owner) if s.player(owner).is_some_and(|p|p.gold))
        };
        if let Some(h) = previous
            && s.now.saturating_sub(h.seen) <= 60
            && let Some(mark) = find(h.focus)
            && willing(mark)
            && eligible(w, mark)
        {
            return Some(mark);
        }
        if matches!(me.kind, Pigman | Enderman) {
            return None;
        }
        if let Some(p) = attention::nearest(s, range, |p| {
            let mark = Mark::player(p);
            p.vulnerable && willing(mark) && eligible(w, mark) && mark.visible(w, me)
        }) {
            return Some(Mark::player(p));
        }
        if me.kind == Endermite {
            return None;
        }
        if matches!(me.kind, Vex | Vindicator | Ravager)
            && let Some(target) = s.closest(range, |m| {
                !m.young
                    && matches!(m.kind, Villager | WanderingTrader)
                    && Mark::creature(*m).visible(w, me)
            })
        {
            return Some(Mark::creature(target));
        }
        s.closest(range, |m| {
            (m.kind == IronGolem && !matches!(me.kind, Piglin | PiglinBrute)
                || matches!(me.kind, Piglin | PiglinBrute)
                    && matches!(m.kind, WitherSkeleton | Wither)
                || me.kind == WitherSkeleton && matches!(m.kind, Piglin | PiglinBrute)
                || matches!(me.kind, Zombie | Husk | Drowned | Frostbite)
                    && matches!(m.kind, Villager | WanderingTrader)
                || matches!(
                    me.kind,
                    Zombie | Husk | Drowned | Frostbite | WitherSkeleton
                ) && m.kind == Turtle
                    && m.young
                    && !water(at(w, cell(m.at))))
                && eligible(w, Mark::creature(*m))
                && Mark::creature(*m).visible(w, me)
        })
        .or_else(|| {
            if me.kind != Vindicator || !self.johnny {
                return None;
            }
            s.closest(range, |m| {
                !matches!(m.kind, Ghast | Vindicator | Pillager | Evoker | Illusioner)
                    && Mark::creature(*m).visible(w, me)
            })
        })
        .map(Mark::creature)
    }

    pub(in crate::life::wildlife) fn hunt(
        &mut self,
        w: &mut World,
        s: &Senses,
        weapon: Weapon,
        difficulty: Difficulty,
        actions: &mut Vec<Action>,
    ) -> Plan {
        use Creature::*;
        let now = s.now;
        let me = s.me;
        self.release = self
            .release
            .filter(|(t, _)| matches!(now.checked_sub(*t), Some(0..=7)));
        self.defend = self.defend.filter(|(_, end)| *end > now);
        self.barrage = None;
        self.bow = None;
        if matches!(me.kind, Spider | CaveSpider)
            && let Some(m) = s.visible_mob(w, 6., |m| m.kind == Armadillo && m.appearance & 3 == 0)
        {
            self.pursuit = None;
            return Plan::escape(me, m.at, 0.19);
        }
        if me.kind == Vindicator
            && let Some(m) = s.visible_kind(w, 8., Creaking)
        {
            self.pursuit = None;
            return Plan::escape(me, m.at, 0.22);
        }
        if me.kind == Ravager
            && let Some(end) = self.wake_at
        {
            if now < end {
                self.pursuit = None;
                return Plan::wait(Goal::Rest, me.at);
            }
            self.wake_at = None;
            if now == end {
                self.release = Some((now, self.plan.destination));
                actions.push(Action::Roar(me.at));
                self.next_attack = now + 20;
            }
        }
        let prior = self
            .pursuit
            .take()
            .filter(|h| h.updated.checked_add(1) == Some(now) && h.style == Style::from(weapon));
        if me.kind == WitherSkeleton || me.archer() {
            if s.sunny
                && me.kind != Parched
                && let Some(plan) = self.refuge(w, s)
                && plan.destination != me.at
            {
                return plan;
            }
            if let Some(wolf) = s.visible_kind(w, 6., Wolf) {
                return Plan::escape(me, wolf.at, 0.15);
            }
        }
        let Some(mark) = self.quarry(w, s, prior.as_deref()) else {
            if me.kind == Drowned
                && !s.night
                && let Some(plan) = self.refuge(w, s)
            {
                return plan;
            }
            if self.stare.is_some() {
                return Plan::wait(Goal::Rest, me.at).until(now + 1);
            }
            if let Some(egg) = s.work
                && matches!(me.kind, Zombie | Husk | Pigman)
            {
                return Plan::go(Goal::Forage, egg, 0.078).within(0.1);
            }
            if matches!(me.kind, Spider | CaveSpider)
                && !me.threat
                && let Some(plan) = self.shelter(w, s)
            {
                return plan;
            }
            if matches!(me.kind, Zombie | Pigman)
                && let Some(plan) = self.group(s, 5.)
            {
                return plan;
            }
            return self.roam(w, s, 0.052, 14.);
        };
        let mut h = prior
            .filter(|h| h.focus == mark.focus)
            .unwrap_or_else(|| Box::new(Pursuit::new(mark, now, weapon)));
        h.age = h.age.saturating_add(1);
        h.updated = now;
        let visible = me.kind == Vex || mark.visible(w, me);
        if visible {
            h.last = mark.feet;
            h.eye = mark.eye;
            h.seen = now;
            h.locked = h.locked.saturating_add(1);
            self.last_seen = Some((h.last, now + 60));
        } else {
            h.locked = 0;
        }
        let d = dist(me.at, h.last).sqrt();
        let pace = if me.kind == Enderman && h.last[1] == me.at[1] {
            h.pace(me).min((d - 0.37).max(0.))
        } else {
            h.pace(me)
        };
        let mut plan = Plan::go(
            if visible {
                Goal::Pursue
            } else {
                Goal::Investigate
            },
            h.last,
            pace,
        )
        .within(if me.kind == Enderman { 0.40 } else { 0.3 });
        h.frozen = me.kind == Enderman
            && visible
            && d <= 16.
            && matches!(h.focus,Focus::Player(id) if s.player(id).is_some_and(|p|staring(me,p)));
        if me.kind == Vex {
            plan.destination = above(h.eye, -0.45);
            if now < self.next_attack {
                plan = Plan::escape(me, h.last, pace);
                plan.destination[1] += 1.5;
            }
        } else if h.frozen {
            h.age = 0;
            plan = Plan::wait(Goal::Pursue, h.last);
            if d < 4. {
                self.evade = true;
            }
        } else if let Some(kind) = h.throw_kind(d) {
            let interval = Pursuit::interval(kind, difficulty, d);
            let mut left = h
                .throw
                .filter(|(old, _)| *old == kind)
                .map_or(interval, |(_, n)| n.saturating_sub(1));
            if kind == ShotKind::Trident && h.locked >= 5 && d <= 10. {
                plan = Plan::wait(Goal::Skirmish, h.last);
            }
            if left == 0 {
                // A missed release must wind up again, even if the obstruction
                // disappears on the following world tick.
                if visible && now >= self.next_attack {
                    let start = above(me.at, me.eye_height() - 0.1);
                    let target = above(h.last, mark.height / 3.);
                    let rise = if kind == ShotKind::Trident { 0.2 } else { 0.12 };
                    let velocity = archery::launch(start, target, difficulty, s.draw(w), rise);
                    actions.push(Action::Shot(start, velocity, kind, me.id));
                    self.release = Some((now, above(h.eye, -1.62)));
                    self.next_attack = now + 10;
                }
                left = interval;
            }
            h.throw = Some((kind, left));
        } else {
            if h.throw.take().is_some() {
                self.next_attack = self.next_attack.max(now + 4);
            }
            if weapon.spear() {
                if h.age == 1 && d < 3. {
                    h.retreat = now + 55;
                }
                if h.retreat > now {
                    plan = Plan::escape(me, h.last, pace).until(h.retreat);
                    plan.goal = Goal::Skirmish;
                }
            }
        }
        if visible {
            plan.focus = Some(h.focus);
        }
        self.pursuit = Some(h);
        plan
    }
    pub(in crate::life) fn contact_range(&self, e: &Entity, feet: Point, now: u64) -> bool {
        if self.kind == Creature::IronGolem {
            return self.plan.goal == Goal::Pursue
                && self.plan.until == now + 1
                && e.collision_body()
                    .is_some_and(|m| m.reaches(feet, 1.8, 0.6));
        }
        if matches!(self.kind, Creature::Wolf | Creature::PolarBear) {
            return self.plan.goal == Goal::Pursue
                && self.plan.until == now + 1
                && e.collision_body()
                    .is_some_and(|m| m.bite_reaches(feet, 1.8, 0.3));
        }
        if matches!(self.kind, Creature::Slime | Creature::MagmaCube) {
            return e.collision_body().is_some_and(|m| m.touches_player(feet));
        }
        if self.kind == Creature::Phantom {
            return self.in_sweep(e, feet, now);
        }
        if self.kind == Creature::Silverfish {
            let [x, y, z] = e.at;
            return self.plan.until == now + 1
                && self.plan.goal == Goal::Follow
                && y < feet[1] + 1.8
                && feet[1] < y + 0.3
                && (x - feet[0]).abs().max((z - feet[2]).abs()) <= 1.26;
        }
        if matches!(self.kind, Creature::Hoglin | Creature::Zoglin) {
            return e
                .collision_body()
                .is_some_and(|m| m.reaches(feet, 1.8, 0.6));
        }
        let Some(h) = &self.pursuit else {
            return dist(feet, e.at) <= 2.3;
        };
        if !h.permits_contact(now) {
            return false;
        }
        let reach = if e.weapon().spear() {
            2.65
        } else if self.kind == Creature::Ravager {
            1.96
        } else if self.kind == Creature::Vex {
            0.52
        } else if self.kind == Creature::Endermite {
            1.2
        } else {
            1.34
        };
        let [x, y, z] = e.at;
        y < feet[1] + 1.8
            && feet[1] < y + e.collision_body().map_or(1., |m| m.height())
            && (x - feet[0]).abs().max((z - feet[2]).abs()) <= reach
    }

    pub(in crate::life::wildlife) fn hit_strength(&self, e: &Entity) -> u8 {
        if self.kind == Creature::Vex && e.weapon() == Weapon::Bare {
            return 0;
        }
        let base = self.kind.species().hit;
        if e.zombie_villager().is_some() {
            return base;
        }
        let bonus = match e.weapon() {
            Weapon::IronSword => 5,
            Weapon::GoldenSword | Weapon::WoodenSword => 3,
            Weapon::StoneSword | Weapon::IronShovel => 4,
            Weapon::DiamondSword => 6,
            Weapon::IronAxe => 8,
            Weapon::GoldenAxe => 6,
            Weapon::GoldenSpear | Weapon::WoodenSpear => 1,
            Weapon::NetheriteSpear | Weapon::DiamondSpear => 3,
            w if w.spear() => 2,
            _ => 0,
        };
        base.saturating_add(bonus)
    }

    pub(in crate::life::wildlife) fn record_contact(&mut self, now: u64) {
        if self.kind == Creature::Ravager {
            self.next_attack = now + 29;
        }
        if let Some(h) = &mut self.pursuit {
            self.release = Some((now, above(h.eye, -1.62)));
            if h.style == Style::Charge {
                if h.second {
                    h.retreat = now + 50;
                } else {
                    self.next_attack = now + 10;
                }
                h.second = !h.second;
            }
        }
    }

    pub(in crate::life::wildlife) fn melee_dose(
        &self,
        weapon: Weapon,
        difficulty: Difficulty,
    ) -> Option<Dose> {
        let (effect, ticks) = match self.kind {
            Creature::Husk if weapon == Weapon::Bare => (
                Effect::Hunger,
                match difficulty {
                    Difficulty::Normal => 140,
                    Difficulty::Hard => 280,
                    _ => return None,
                },
            ),
            Creature::CaveSpider => (
                Effect::Poison,
                match difficulty {
                    Difficulty::Normal => 140,
                    Difficulty::Hard => 300,
                    _ => return None,
                },
            ),
            Creature::Frostbite => (Effect::Freezing, 60),
            _ => return None,
        };
        Some(Dose {
            effect,
            ticks,
            amplifier: 0,
            splash: false,
        })
    }
}
