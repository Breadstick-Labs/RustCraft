//! Target-local wind-up and aimed release, independent of the projectile's
//! subsequent flight. Losing sight cannot reveal a moving target's position.
use super::*;
use crate::alchemy::{Delivery, Effect, Formula, Grade, Kind};
use attention::Mark;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(in crate::life::wildlife) struct Barrage {
    pub(in crate::life::wildlife) focus: Focus,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    helping: bool,
    updated: u64,
    seen: u64,
    feet: Point,
    eye: Point,
    visible: u8,
    draw: Option<u8>,
    phase: Phase,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
enum Phase {
    Load(u8),
    Hold(u8),
    Ignite(u8),
    Burst(u8),
    Heat(i8),
    Cast(u8),
    Recover(u8),
}

impl Barrage {
    fn new(kind: Creature, m: Mark, now: u64) -> Self {
        let phase = match kind {
            Creature::Blaze => Phase::Ignite(60),
            Creature::Ghast => Phase::Heat(0),
            Creature::Witch => Phase::Cast(60),
            Creature::Breeze => Phase::Cast(30),
            _ => Phase::Load(0),
        };
        Self {
            focus: m.focus,
            helping: false,
            updated: now,
            seen: now,
            feet: m.feet,
            eye: m.eye,
            visible: 0,
            phase,
            draw: None,
        }
    }
    pub(in crate::life::wildlife) fn aim(&self) -> Point {
        above(self.eye, -1.62)
    }
    pub(in crate::life::wildlife) fn signal(&self, now: u64) -> Option<(MobSignal, Point)> {
        (self.updated == now).then(|| {
            (
                self.draw.map_or(MobSignal::Follow, MobSignal::Draw),
                self.aim(),
            )
        })
    }

    // The crossbow remains loaded when a pillager loses sight. A piglin
    // backs away and has to acquire a new lock. Both require a clear release.
    fn tick(&mut self, kind: Creature, d: f32, drinking: bool, roll: u64) -> bool {
        use Creature::*;
        use Phase::*;
        self.draw = None;
        let clear = self.visible > 0;
        let mut fire = false;
        self.phase = match self.phase {
            Load(_) | Hold(_) if kind == Piglin && (!clear || d > 8.) => Load(0),
            Load(0) if d > 8. || self.visible < if kind == Piglin { 2 } else { 5 } => Load(0),
            Load(n) if n < 25 => {
                self.draw = Some(n * 4 / 5);
                Load(n + 1)
            }
            Load(_) => {
                self.draw = Some(20);
                // A pillager becomes ready after 20..39 ticks, then checks
                // for a clear shot on the following tick.
                let delay = if kind == Pillager { 20 } else { 19 };
                Hold(delay + (roll % 20) as u8)
            }
            Hold(0) if clear => {
                fire = true;
                Load(0)
            }
            Hold(n) => {
                self.draw = Some(20);
                Hold(n.saturating_sub(1))
            }
            Heat(n) => {
                let next = if clear {
                    n.saturating_add(1)
                } else if n > 0 {
                    n - 1
                } else {
                    n
                };
                if next >= 20 {
                    fire = true;
                    Heat(-40)
                } else {
                    if next > 10 {
                        self.draw = Some((next as u8 - 11) * 20 / 9)
                    }
                    Heat(next)
                }
            }
            Ignite(_) | Burst(_) | Recover(_) if d < 2. => Ignite(60),
            // A Blaze charges through cover once lit, but needs sight
            // to light up again or to commit any shot in the salvo.
            Ignite(60) if !clear => self.phase,
            Ignite(0) | Burst(1 | 7) if !clear => {
                self.draw = Some(20);
                self.phase
            }
            Ignite(0) => {
                fire = true;
                Burst(12)
            }
            Ignite(n) => {
                if n <= 60 {
                    self.draw = Some((60 - n) / 3);
                }
                Ignite(n - 1)
            }
            Burst(1) => {
                fire = true;
                Recover(6)
            }
            Burst(n) => {
                self.draw = Some(20);
                fire = n == 7;
                Burst(n.saturating_sub(1))
            }
            // The last shot leaves the Blaze lit for one more shot
            // interval. The 100-tick cooldown starts on a clear check.
            Recover(1) if clear => Ignite(159),
            Recover(n) => {
                self.draw = Some(20);
                Recover(n.saturating_sub(1).max(1))
            }
            Cast(n) if kind == Breeze && (!clear || d >= 16.) => Cast(n.max(15)),
            Cast(0) if clear => {
                fire = !drinking;
                Cast(if kind == Witch { 59 } else { 35 })
            }
            Cast(n) => {
                if clear && (1..=15).contains(&n) {
                    self.draw = Some(((15 - n) as u16 * 20 / 15) as u8);
                }
                Cast(n.saturating_sub(1))
            }
        };
        fire
    }
}

impl Mob {
    pub(in crate::life::wildlife) fn accepts_aid(self) -> bool {
        use Creature::*;
        !self.young
            && matches!(
                self.kind,
                Pillager | Vindicator | Evoker | Illusioner | Ravager
            )
    }

    pub(in crate::life::wildlife) fn salvo(self) -> bool {
        use Creature::*;
        matches!(
            self.kind,
            Blaze | Ghast | Piglin | Pillager | Breeze | Witch
        )
    }
}

impl Brain {
    pub(in crate::life) fn crossbow_loaded(&self) -> bool {
        self.barrage
            .as_ref()
            .is_some_and(|b| matches!(b.phase, Phase::Hold(_)))
    }

    /// Only a potion being drunk occupies the hand. A witch also carries
    /// a generic potion in the display kit while aiming a splash attack.
    pub(in crate::life) fn witch_hand(&self) -> Option<Stack> {
        let (age, index) = self.drink?;
        let formula = Formula::from_index(index.into())?;
        (self.kind == Creature::Witch
            && age <= 32
            && formula.grade() == Grade::Base
            && matches!(
                formula.kind(),
                Kind::WaterBreathing | Kind::FireResistance | Kind::Healing | Kind::Swiftness
            ))
        .then(|| formula.stack(Delivery::Drink))
    }

    pub(in crate::life::wildlife) fn quaff(
        &mut self,
        w: &mut World,
        e: &mut Entity,
        s: &Senses,
        alchemy: &mut splash::Alchemy,
        burning: bool,
    ) {
        if let Some((age, index)) = self.drink.take() {
            if age < 32 {
                self.drink = Some((age + 1, index));
            } else if let Some(f) = Formula::from_index(index.into()) {
                match f.kind() {
                    Kind::Healing => alchemy.potion_heal(e, 4, self.kind.max_hp()),
                    Kind::WaterBreathing | Kind::FireResistance | Kind::Swiftness => {
                        for dose in f.doses(Delivery::Drink) {
                            alchemy.apply_coating(e.id, self.kind, dose);
                        }
                    }
                    _ => {}
                }
            }
            return;
        }
        let lacking = |effect| alchemy.active(e.id, effect).is_none();
        let roll = s.draw(w);
        let kind = if roll % 100 < 15
            && lacking(Effect::WaterBreathing)
            && water(at(w, cell(above(e.at, s.me.eye_height()))))
        {
            Kind::WaterBreathing
        } else if (roll >> 8) % 100 < 15
            && (burning || alchemy.recent_fire(e.id, s.now))
            && lacking(Effect::FireResistance)
        {
            Kind::FireResistance
        } else if (roll >> 16).is_multiple_of(20) && alchemy.potion_wounded(e, self.kind.max_hp()) {
            Kind::Healing
        } else if roll >> 63 == 0
            && lacking(Effect::Speed)
            && self.barrage.as_ref().is_some_and(|b| {
                b.updated.checked_add(1) == Some(s.now) && dist(e.at, b.feet) > 121.
            })
        {
            Kind::Swiftness
        } else {
            return;
        };
        self.drink = Some((0, base(kind).index()));
    }

    fn mark(
        &self,
        w: &mut World,
        s: &Senses,
        prior: Option<&Barrage>,
        difficulty: Difficulty,
    ) -> Option<(Mark, Option<u16>)> {
        use Creature::*;
        let me = s.me;
        let range = f32::from(me.kind.species().follow_range).min(ACTIVE_RADIUS);
        let eligible = |p: Observer| {
            difficulty != Difficulty::Peaceful
                && p.vulnerable
                && (me.kind != Piglin || !p.gold || self.alarm.is_some_and(|a| a.owner == p.owner))
                && (me.kind != Ghast
                    || prior.is_some_and(|b| b.focus == Focus::Player(p.owner))
                    || (p.feet[1] - me.at[1]).abs() <= 4.)
        };
        let find = |focus| {
            Mark::within(s, focus, range).filter(
                |m| !matches!(m.focus,Focus::Player(id) if !s.player(id).is_some_and(eligible)),
            )
        };
        if let Some(m) = self
            .alarm
            .and_then(|a| find(Focus::Player(a.owner)))
            .or_else(|| {
                self.defend
                    .filter(|(_, until)| *until > s.now)
                    .and_then(|(id, _)| find(Focus::Creature(id)))
            })
            && m.visible(w, me)
        {
            return Some((m, None));
        }
        if me.kind == Witch {
            // A witch needs active orders. The raider receiving aid can
            // already be nearby when the next enrollment check is due.
            if let Some(lock) = prior.filter(|b| b.helping) {
                me.raid?;
                if s.now.saturating_sub(lock.seen) > 60 {
                    return None;
                }
                let ally = s
                    .neighbors()
                    .find(|m| lock.focus == Focus::Creature(m.id))?;
                let health = ally.aid_health?;
                let mark = find(lock.focus)?;
                return Some((mark, Some(health)));
            }
            if me.raid.is_some() {
                if self.next_attack > s.now {
                    return None;
                }
                if s.draw(w) & 1 == 0
                    && let Some(ally) = s.closest(range, |m| {
                        m.aid_health.is_some() && Mark::creature(*m).visible(w, me)
                    })
                {
                    return Some((Mark::creature(ally), ally.aid_health));
                }
            }
        }
        if me.kind == Piglin
            && let Some(mark) = s.piglin_nemesis(w, range)
        {
            return Some((mark, None));
        }
        if let Some(b) = prior
            && s.now.saturating_sub(b.seen) <= 60
            && let Some(m) = find(b.focus)
        {
            return Some((m, None));
        }
        if let Some(p) =
            attention::nearest(s, range, |p| eligible(p) && Mark::player(p).visible(w, me))
        {
            return Some((Mark::player(p), None));
        }
        s.closest(range, |m| {
            let hostile = match me.kind {
                Pillager => {
                    m.kind == IronGolem
                        || (matches!(m.kind, Villager | WanderingTrader) && !m.young)
                }
                Breeze => m.kind == IronGolem,
                _ => false,
            };
            hostile && Mark::creature(*m).visible(w, me)
        })
        .map(|m| (Mark::creature(m), None))
    }

    pub(in crate::life::wildlife) fn barrage(
        &mut self,
        w: &mut World,
        s: &Senses,
        weapon: Weapon,
        difficulty: Difficulty,
        actions: &mut Vec<Action>,
    ) -> Plan {
        use Creature::*;
        let me = s.me;
        self.pursuit = None;
        if self.kind == Pillager && weapon != Weapon::Crossbow {
            self.crossbow_wear = None;
        }
        // Only a completed load can survive a stopped goal. Pause the
        // delay without extending target memory or carrying the sight lock.
        let consecutive = |b: &Barrage| b.updated.checked_add(1) == Some(s.now);
        let loaded = |b: &Barrage| {
            self.kind == Pillager && weapon == Weapon::Crossbow && matches!(b.phase, Phase::Hold(_))
        };
        let prior = self.barrage.take().filter(|b| consecutive(b) || loaded(b));
        if self.kind == Pillager
            && let Some(m) = s.visible_kind(w, 8., Creaking)
        {
            self.barrage = prior.filter(|b| loaded(b));
            return Plan::escape(me, m.at, 0.22);
        }
        if self.kind == Piglin && me.young
            || matches!(self.kind, Pillager | Piglin) && weapon != Weapon::Crossbow
        {
            if me.patrolling
                && let Some(plan) = self.march(w, s, actions)
            {
                return plan;
            }
            return self.roam(w, s, 0.07, 10.);
        }
        let Some((mark, aid)) = self.mark(
            w,
            s,
            prior.as_deref().filter(|b| consecutive(b)),
            difficulty,
        ) else {
            self.barrage = prior.filter(|b| loaded(b));
            if me.patrolling
                && let Some(plan) = self.march(w, s, actions)
            {
                return plan;
            }
            return self.roam(w, s, 0.055, 15.);
        };
        let mut b = match prior {
            Some(b) if b.focus == mark.focus && b.helping == aid.is_some() => b,
            // Retaliation redirects an ongoing rescue. Keep the cast
            // clock, but require a fresh sight line to the attacker.
            Some(mut b) if me.kind == Witch && b.helping && aid.is_none() => {
                let phase = b.phase;
                *b = Barrage::new(Witch, mark, s.now);
                b.phase = phase;
                b
            }
            _ => Box::new(Barrage::new(me.kind, mark, s.now)),
        };
        if aid.is_some() && !b.helping {
            b.helping = true;
            self.next_attack = s.now.saturating_add(100);
        }
        if !consecutive(&b) {
            b.visible = 0;
        }
        b.updated = s.now;
        if mark.visible(w, me) {
            b.seen = s.now;
            b.feet = mark.feet;
            b.eye = mark.eye;
            b.visible = b.visible.saturating_add(1);
        } else {
            b.visible = 0;
        }
        let d = dist(me.at, b.feet).sqrt();
        if me.patrolling && self.hold_ground(s, d, b.focus, actions) {
            b.visible = 0;
            b.draw = None;
            let watch = Plan::wait(Goal::Pursue, b.feet).target(b.focus);
            self.barrage = Some(b);
            return watch;
        }
        let roll = s.draw(w);
        let airborne = me.kind == Breeze && terrain::floor_here(w, me) != Some(me.at[1]);
        if me.kind == Breeze && b.visible > 0 && matches!(b.phase, Phase::Cast(19)) {
            self.navigation
                .leap_toward(w, me, b.feet, if roll & 1 == 0 { 1. } else { -1. });
        }
        // Decide movement before advancing the weapon. Hold still during
        // the post-load delay even if the target runs out of range.
        let approach = (d > 8. || b.visible < 5) && !matches!(b.phase, Phase::Hold(1..));
        let speed = if matches!(b.phase, Phase::Load(0)) {
            0.25
        } else {
            0.0675
        };
        if !airborne && b.tick(self.kind, d, self.drink.is_some(), roll) {
            let action = aimed(s, mark, difficulty, mix(roll), aid);
            // A large muzzle offset must not jump through a wall at close range.
            if let Action::Shot(origin, _, ShotKind::Fireball, _) = action
                && !terrain::archer_sight(w, above(me.at, 2.5), origin)
            {
                b.phase = Phase::Heat(0);
                self.barrage = Some(b);
                return skirmish(s, mark.feet, 14., 24., 0.105, 5.);
            }
            actions.push(action);
            self.release = Some((s.now, b.aim()));
            if b.helping {
                return Plan::wait(Goal::Rest, me.at).until(s.now.saturating_add(1));
            }
        }
        let follow = |speed| Plan::go(Goal::Pursue, b.feet, speed);
        let plan = match me.kind {
            Blaze => skirmish(s, b.feet, 5., 10., 0.091, 2.6),
            Ghast => skirmish(s, b.feet, 14., 24., 0.105, 5.),
            Breeze if b.visible > 0 && d <= 15. && b.draw.is_none() => {
                skirmish(s, b.feet, 4., 13., 0.16, 0.)
            }
            Breeze => follow(0.18).within(13.),
            Piglin if d < 5. && b.visible > 0 => Plan::escape(me, b.feet, 0.115),
            Pillager if approach => follow(speed),
            Piglin if d > 8. || b.visible == 0 => follow(if b.draw.is_some() { 0.09 } else { 0.2 }),
            Witch if d > 10. || b.visible == 0 => {
                follow(if self.drink.is_some() { 0.025 } else { 0.18 })
            }
            _ => Plan::wait(Goal::Pursue, me.at),
        }
        .target(b.focus);
        self.barrage = Some(b);
        plan
    }
}

fn base(kind: Kind) -> Formula {
    Formula::find(kind, Grade::Base).expect("standard potion")
}
fn brew(player: Option<Observer>, distance: f32, roll: u64) -> Stack {
    let kind = if distance >= 8. && !player.is_some_and(|p| p.slow) {
        Kind::Slowness
    } else if player.is_none_or(|p| p.health >= 8 && !p.poisoned) {
        Kind::Poison
    } else if distance <= 3. && roll.is_multiple_of(4) && !player.is_some_and(|p| p.weak) {
        Kind::Weakness
    } else {
        Kind::Harming
    };
    base(kind).stack(Delivery::Splash)
}

fn aimed(s: &Senses, m: Mark, difficulty: Difficulty, roll: u64, aid: Option<u16>) -> Action {
    use Creature::*;
    let me = s.me;
    let start = above(me.at, me.eye_height() - 0.1);
    if matches!(me.kind, Pillager | Piglin) {
        return Action::Missile(
            start,
            archery::launch(start, above(m.feet, m.height / 3.), difficulty, roll, 0.2),
            true,
            me.id,
        );
    }
    let noise = |axis: usize| {
        let bits = mix(roll ^ axis as u64);
        ((bits as u32) as f32 - (bits >> 32) as f32) / u32::MAX as f32
    };
    let mid = above(m.feet, m.height * 0.5);
    let unit = |v: Point| {
        let length = dist(v, [0.; 3]).sqrt().max(0.001);
        v.map(|n| n / length)
    };
    let relative = |a: Point, b: Point| std::array::from_fn(|i| b[i] - a[i]);
    match me.kind {
        Witch => {
            // Lead the player by one step. Potion choice, arc and release
            // speed use the same horizontal distance, even on slopes.
            let player = match m.focus {
                Focus::Player(id) => s.player(id),
                _ => None,
            };
            let mut path = relative(me.at, above(m.eye, -1.1));
            if let Some(p) = player {
                path[0] += p.motion[0];
                path[2] += p.motion[2];
            }
            let distance = path[0].hypot(path[2]);
            path[1] += 0.2 * distance;
            let line = unit(path);
            let speed = if distance <= 2. { 0.45 } else { 0.75 };
            let v = std::array::from_fn(|i| speed * (line[i] + 0.138 * noise(i)));
            let bottle = if let Some(health) = aid {
                base(if health <= 4 {
                    Kind::Healing
                } else {
                    Kind::Regeneration
                })
                .stack(Delivery::Splash)
            } else {
                brew(player, distance, roll)
            };
            Action::Potion(start, v, bottle, me.id)
        }
        Ghast => {
            let eye = above(me.at, 2.5);
            let mut aim = relative(eye, m.eye);
            aim[1] = 0.;
            let look = unit(aim);
            let origin = [eye[0] + 4. * look[0], eye[1], eye[2] + 4. * look[2]];
            Action::Shot(
                origin,
                unit(relative(origin, mid)).map(|v| v * 0.1),
                ShotKind::Fireball,
                me.id,
            )
        }
        Breeze => {
            let start = above(me.at, 1.185);
            let line = unit(relative(start, above(m.feet, m.height / 3.)));
            let v = std::array::from_fn(|i| 0.7 * (line[i] + 0.043 * noise(i)));
            Action::Shot(start, v, ShotKind::WindCharge, me.id)
        }
        _ => {
            let start = above(me.at, 1.4);
            let mut delta = relative(above(me.at, 0.9), mid);
            let width = delta[0].hypot(delta[2]).sqrt() * 0.95;
            for i in [0, 2] {
                delta[i] += noise(i) * width;
            }
            Action::Shot(
                start,
                unit(delta).map(|n| 0.1 * n),
                ShotKind::SmallFireball,
                me.id,
            )
        }
    }
}
