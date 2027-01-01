//! A pursuit owns one target. Cover preserves the last observed position,
//! never the live position of a player behind a wall. Release and contact
//! are separate events, so replacing a target cannot transfer a wind-up.
use super::*;
use crate::alchemy::{Dose, Effect};
use attention::Mark;
#[cfg(test)]
mod history_tests;
mod spear;
mod zombie;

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
    #[serde(
        default,
        deserialize_with = "crate::migration::present",
        skip_serializing_if = "Option::is_none"
    )]
    spear: Option<spear::Charge>,
    // Paired until 1.5.3. Only the checkpoint reader can supply these.
    #[serde(
        default,
        rename = "retreat",
        deserialize_with = "crate::migration::present",
        skip_serializing_if = "Option::is_none"
    )]
    legacy_retreat: Option<u64>,
    #[serde(
        default,
        rename = "second",
        deserialize_with = "crate::migration::present",
        skip_serializing_if = "Option::is_none"
    )]
    legacy_second: Option<bool>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    zombie_arrived: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    zombie_endpoint: Option<Cell>,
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
            spear: None,
            legacy_retreat: None,
            legacy_second: None,
            zombie_arrived: false,
            zombie_endpoint: None,
            frozen: false,
        }
    }

    pub(in crate::life::wildlife) fn signal(&self, now: u64) -> Option<(MobSignal, Point)> {
        if self.updated != now {
            return None;
        }
        let pose = if let Some((_, left @ 1..=20)) = self.throw {
            MobSignal::Draw(20 - left as u8)
        } else if let Some(held) = self.spear.as_ref().and_then(|c| c.held(now)) {
            MobSignal::Draw(held.min(20) as u8)
        } else {
            MobSignal::Follow
        };
        Some((pose, above(self.eye, -1.62)))
    }

    fn throw_kind(&self, kind: Creature, d: f32) -> Option<ShotKind> {
        // An inherited weapon does not grant its old owner's attack.
        match (kind, self.style) {
            (Creature::Drowned, Style::Cast(ShotKind::Trident)) => Some(ShotKind::Trident),
            (Creature::Frostbite, Style::Cast(ShotKind::IceBall))
                if d <= 16. && d >= if self.throw.is_some() { 3. } else { 5. } =>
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
            Difficulty::Easy => 60,
            Difficulty::Hard => 15 + (d * 15. / 16.) as u16,
            Difficulty::Normal | Difficulty::Peaceful => 20 + (d * 1.25) as u16,
        }
    }
    const WALK_SPEED: f32 = 0.11652;
    const YOUNG_SCALE: f32 = 2.25;

    fn pace(&self, me: Mob) -> f32 {
        use Creature::*;
        let speed = match me.kind {
            Spider | CaveSpider | WitherSkeleton => 0.199,
            Enderman => 0.446,
            Endermite => 0.138,
            Piglin | PiglinBrute => 0.173,
            Vindicator => 0.26,
            Ravager => 0.232,
            Pigman if !me.young => 0.173,
            Frostbite => 0.0971,
            _ => Self::WALK_SPEED,
        };
        let scale = if me.young { Self::YOUNG_SCALE } else { 1. };
        speed * scale * (1. - 0.65f32.powi(i32::from(self.age.min(20))))
    }
    pub(super) fn blink(&self, now: u64, at: Point) -> bool {
        !self.frozen && dist(at, self.last) > 16. * 16. && self.age > 30 && self.seen == now
    }
    pub(in crate::life::wildlife) fn permits_contact(&self, now: u64) -> bool {
        self.updated == now
            && self.seen == now
            && self.throw.is_none()
            && !self.frozen
            && self.style != Style::Charge
    }
}

impl Mob {
    // Johnny widens the search without overriding the protections
    // used by an ordinary Vindicator, including on a remembered target.
    fn vindicator_target(self) -> bool {
        use Creature::*;
        !self.feigning()
            && !matches!(
                self.kind,
                Ghast | Vindicator | Pillager | Evoker | Illusioner
            )
            && !(self.young && matches!(self.kind, Villager | WanderingTrader))
    }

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
            .filter(|&(id, first, updated)| {
                first <= updated && id == p.owner && updated.checked_add(1) == Some(s.now)
            })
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

    fn quarry(
        &mut self,
        w: &mut World,
        s: &Senses,
        previous: Option<&Pursuit>,
        first_tick: bool,
        difficulty: Difficulty,
    ) -> Option<Mark> {
        use Creature::*;
        let me = s.me;
        let range = f32::from(me.kind.species().follow_range);
        let eligible = |w: &World, m: Mark| {
            // Piglins stay in Peaceful. Ignore even a player remembered
            // across a difficulty change or reported by an ally.
            (difficulty != Difficulty::Peaceful || !matches!(m.focus, Focus::Player(_)))
                && (me.kind != Drowned
                    || s.night
                    || w.loaded_block(cell(m.feet)).is_some_and(water))
        };
        let find = |f| match (me.kind, f) {
            (Vindicator, Focus::Creature(id)) => s
                .neighbors()
                .find(|m| m.id == id)
                .filter(|m| m.vindicator_target() && dist(me.at, m.at) <= range * range)
                .map(Mark::creature),
            _ => Mark::within(s, f, range),
        };
        if me.kind.zombie_family() {
            self.alarm = self
                .alarm
                .filter(|a| find(Focus::Player(a.owner)).is_some());
        }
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
        if me.kind == Vex
            && let Some(m) = self.vex_target(s, previous.map(|h| h.focus), range)
        {
            return Some(m);
        }
        if me.kind == Enderman && self.alarm.is_none() && self.defend.is_none() {
            if self.stare.is_some() {
                return None;
            }
            let mut visible =
                |m: &Mob| dist(me.at, m.at) <= range * range && Mark::creature(*m).visible(w, me);
            if let Some(Focus::Creature(id)) = previous.map(|p| p.focus)
                && let Some(m) = s.neighbors().find(|m| m.id == id && m.kind == Endermite)
                && visible(&m)
            {
                return Some(Mark::creature(m));
            }
            // The nearest search normally excludes the outer edge. Include
            // exactly 64 blocks without relaxing the squared distance test.
            return s
                .closest_matching(range.next_up(), Some(Endermite), visible)
                .map(Mark::creature);
        }
        if me.kind == Pigman && self.alarm.is_none() && self.defend.is_none()
            || matches!(me.kind, Spider | CaveSpider) && !me.threat && self.alarm.is_none()
            || self.stare.is_some()
        {
            return None;
        }
        let retained = previous.and_then(|h| {
            if me.kind.zombie_family() {
                return self.zombie_memory(w, s, h, range);
            }
            let direct = me.kind == Pigman
                && self.pigman_call.is_some_and(|c| c.direct)
                && self
                    .alarm
                    .is_some_and(|a| h.focus == Focus::Player(a.owner));
            if s.now.saturating_sub(h.seen) <= if direct { 300 } else { 60 } {
                find(h.focus)
            } else {
                None
            }
        });
        if me.kind == Zombie {
            return Self::zombie_quarry(w, s, retained, range, first_tick);
        }
        if me.kind == Piglin
            && let Some(mark) = s.piglin_nemesis(w, range)
        {
            return Some(mark);
        }
        let willing = |m: Mark| {
            me.kind != Piglin
                || !matches!(m.focus,Focus::Player(owner) if s.player(owner).is_some_and(|p|p.gold))
        };
        if let Some(mark) = retained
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
        if matches!(me.kind, Endermite | Vex) {
            return None;
        }
        if matches!(me.kind, Vindicator | Ravager)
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
                || me.kind == PiglinBrute && matches!(m.kind, WitherSkeleton | Wither)
                || me.kind == WitherSkeleton && matches!(m.kind, Piglin | PiglinBrute)
                || me.kind.zombie_family() && m.zombie_prey(w)
                || me.kind == WitherSkeleton
                    && m.kind == Turtle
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
                m.vindicator_target() && Mark::creature(*m).visible(w, me)
            })
        })
        .map(Mark::creature)
    }

    pub(in crate::life::wildlife) fn hunt(
        &mut self,
        w: &mut World,
        s: &Senses,
        (age, weapon, ride): (u32, Weapon, Option<Mob>),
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
            && let Some(m) = s.visible_mob(w, 6., |m| {
                m.kind == Armadillo && m.form.armor().roll == form::Roll::Open
            })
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
        let prior = self.pursuit.take().and_then(|mut h| {
            if h.style != Style::from(weapon) {
                return None;
            }
            if h.updated.checked_add(1) != Some(now) {
                // Projectiles can report a hit before AI runs this tick.
                // Count this frame against memory without granting sight.
                if !h.fresh_report(me.kind, self.alarm, now) {
                    return None;
                }
                h.seen = now.saturating_sub(1);
            }
            Some(h)
        });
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
        let Some(mark) = self.quarry(w, s, prior.as_deref(), age == 1, difficulty) else {
            if me.kind == Vex {
                return self.vex_plan(w, s, age, None);
            }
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
                && me.seeks_turtle_eggs()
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
            // Only a new idle walk rolls its 120-tick start interval.
            // Keep existing routes, rests and higher-priority plans intact.
            if me.kind == Zombie
                && !(matches!(self.plan.goal, Goal::Roam | Goal::Rest | Goal::Forage)
                    && self.plan.until > now)
                && !mix(s.draw(w)).is_multiple_of(120)
            {
                return Plan::wait(Goal::Rest, me.at).until(now + 1);
            }
            return self.roam(w, s, 0.052, 14.);
        };
        let pending = me.kind == Zombie
            && !weapon.spear()
            && prior.as_ref().is_none_or(|h| h.age == 0)
            && !self.zombie_melee_ready(s, age);
        let mut h = prior
            .filter(|h| h.focus == mark.focus)
            .unwrap_or_else(|| Box::new(Pursuit::new(mark, now, weapon)));
        let visible = me.kind == Vex || mark.visible(w, me);
        let walking = me.kind == Zombie && visible && ride.is_none() && h.walking_to_player(s);
        if me.kind == Zombie {
            h.restart_zombie_melee(s, mark.feet, walking, &mut self.next_attack);
        }
        if !pending {
            h.age = h.age.saturating_add(1);
        }
        h.updated = now;
        let previous_target = h.last;
        if visible {
            h.last = mark.feet;
            h.eye = mark.eye;
            h.seen = now;
            h.locked = h.locked.saturating_add(1);
            self.last_seen = Some((h.last, now + 60));
        } else {
            h.locked = 0;
        }
        if me.kind == Vex {
            self.pursuit = Some(h);
            return self.vex_plan(w, s, age, Some(mark)).target(mark.focus);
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
        h.frozen = pending
            || me.kind == Enderman
                && visible
                && d <= 16.
                && matches!(h.focus,Focus::Player(id) if s.player(id).is_some_and(|p|staring(me,p)));
        if pending {
            plan.speed = 0.;
        } else if h.frozen {
            h.age = 0;
            plan = Plan::wait(Goal::Pursue, h.last);
            if d < 4. {
                self.evade = true;
            }
        } else if let Some(kind) = h.throw_kind(me.kind, d) {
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
                // Ice balls have their own windup. A retreating target can
                // draw a throw before the Frostbite can swing again.
                if visible && (kind == ShotKind::IceBall || now >= self.next_attack) {
                    let start = above(me.at, me.eye_height() - 0.1);
                    let target = above(h.last, mark.height / 3.);
                    let rise = if kind == ShotKind::Trident { 0.2 } else { 0.12 };
                    let velocity = archery::launch(start, target, difficulty, s.draw(w), rise);
                    actions.push(Action::Shot(start, velocity, kind, me.id));
                    self.release = Some((now, above(h.eye, -1.62)));
                    self.next_attack = self.next_attack.max(now + 10);
                }
                left = interval;
            }
            h.throw = Some((kind, left));
        } else {
            if h.throw.take().is_some() {
                self.next_attack = self.next_attack.max(now + 4);
            }
            if weapon.spear() {
                plan = h.charge(w, s, weapon, ride);
            } else if walking && me.at[1] == h.last[1] {
                h.close_on_player(w, me, previous_target, self.plan, &mut plan);
            }
        }
        if visible {
            plan.focus = Some(h.focus);
        }
        self.pursuit = Some(h);
        plan
    }
    pub(in crate::life) fn contact_range(&self, e: &Entity, feet: Point, now: u64) -> bool {
        if self.kind.nautilus() {
            return self.shell_impact(e, feet, now);
        }
        if self.kind == Creature::IronGolem {
            return self.plan.goal == Goal::Pursue
                && self.plan.until == now + 1
                && e.collision_body()
                    .is_some_and(|m| m.reaches(feet, 1.8, 0.6));
        }
        if matches!(
            self.kind,
            Creature::Fox
                | Creature::Wolf
                | Creature::PolarBear
                | Creature::Panda
                | Creature::Rabbit
        ) {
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
        if self.kind == Creature::Vex {
            return self.plan.goal == Goal::Pursue
                && self
                    .pursuit
                    .as_ref()
                    .is_some_and(|h| h.permits_contact(now) && h.last == feet)
                && self.navigation.vex_origin(now).is_some_and(|at| {
                    e.collision_body()
                        .is_some_and(|m| Mob { at, ..m }.vex_reaches(feet, 0.3, 1.8))
                });
        }
        let Some(h) = &self.pursuit else {
            return dist(feet, e.at) <= 2.3;
        };
        if !h.permits_contact(now) {
            return false;
        }
        let reach = if self.kind == Creature::Zombie {
            e.collision_body().map_or(0., Mob::zombie_reach)
        } else if self.kind == Creature::Ravager {
            1.96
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

    pub(in crate::life::wildlife) fn hit_strength(
        &self,
        e: &Entity,
        gear: &recovery::Recovery,
    ) -> u8 {
        if self.kind == Creature::Vex && e.weapon() == Weapon::Bare {
            return 0;
        }
        let base = self.kind.species().hit;
        if e.zombie_villager().is_some() {
            return base;
        }
        // Only the full stack distinguishes all hand tools. Apply its
        // modifier once before scaling the hit by the player's difficulty.
        if let Some(item) = gear.worn_hand(e.id) {
            return combat::armed_hit(base, item);
        }
        let bonus = match e.weapon() {
            Weapon::IronSword => 5,
            Weapon::GoldenSword | Weapon::WoodenSword => 3,
            Weapon::StoneSword | Weapon::IronShovel => 4,
            Weapon::DiamondSword => 6,
            Weapon::IronAxe => 8,
            Weapon::GoldenAxe => 6,
            _ => 0,
        };
        base.saturating_add(bonus)
    }

    pub(in crate::life::wildlife) fn record_contact(&mut self, now: u64) {
        if self.kind == Creature::Vex {
            self.plan.until = now;
            self.next_attack = now + 1;
        }
        if self.kind == Creature::Frostbite {
            self.next_attack = now + 30;
        }
        if self.kind == Creature::Ravager {
            self.ravager_bite = self.ravager_recovery.is_none().then_some(29);
            self.next_attack = now + 29;
        }
        if let Some(h) = &mut self.pursuit {
            self.release = Some((now, above(h.eye, -1.62)));
            if h.style == Style::Charge {
                self.next_attack = now + 10;
            }
        }
    }

    pub(in crate::life::wildlife) fn melee_dose(
        &self,
        e: &Entity,
        gear: &recovery::Recovery,
        difficulty: Difficulty,
    ) -> Option<Dose> {
        let (effect, ticks) = match self.kind {
            Creature::Husk if e.weapon() == Weapon::Bare && gear.worn_hand(e.id).is_none() => (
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

#[test]
fn ice_balls_start_at_five_blocks_and_stay_ready_down_to_three() {
    let target = Mark::player(Observer::at([0.; 3]));
    let mut hunt = Pursuit::new(target, 1, Weapon::IceBall);
    let shot = Some(ShotKind::IceBall);
    assert_eq!(hunt.throw_kind(Creature::Frostbite, 4.99), None);
    assert_eq!(hunt.throw_kind(Creature::Frostbite, 5.), shot);
    assert_eq!(hunt.throw_kind(Creature::Frostbite, 16.), shot);
    assert_eq!(hunt.throw_kind(Creature::Frostbite, 16.01), None);
    hunt.throw = Some((ShotKind::IceBall, 8));
    assert_eq!(hunt.throw_kind(Creature::Frostbite, 3.), shot);
    assert_eq!(hunt.throw_kind(Creature::Frostbite, 2.99), None);
    assert_eq!(hunt.throw_kind(Creature::Zombie, 10.), None);
}
