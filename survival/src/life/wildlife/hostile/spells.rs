//! A sustained cast has one current target. The visible aim and the
//! reserved impact always follow the same decision.
use super::*;
use Creature::*;
use attention::Mark;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
struct Suspicion {
    feet: Point,
    anger: u8,
    heard: u64,
    touched: u64,
    sniffed: u64,
}

#[derive(Clone, Copy, Debug)]
enum Impact {
    Beam,
    Sonic,
    Blow,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(in crate::life::wildlife) struct Magic {
    updated: u64,
    pub(in crate::life::wildlife) focus: Option<Focus>,
    aim: Point,
    progress: Option<u8>,
    began: u64,
    ready: u64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    suspects: BTreeMap<u64, Suspicion>,
    #[serde(skip)]
    hit: Option<(u64, Impact)>,
}

impl Magic {
    pub(in crate::life::wildlife) fn signal(&self, now: u64) -> Option<(MobSignal, Point)> {
        (self.updated == now && self.focus.is_some()).then(|| {
            (
                self.progress.map_or(MobSignal::Follow, MobSignal::Draw),
                self.aim,
            )
        })
    }
    fn aim(&mut self, mark: Mark, now: u64) {
        if self.focus != Some(mark.focus) {
            self.focus = Some(mark.focus);
            self.began = now;
        }
        self.aim = above(mark.eye, -1.62);
    }
    fn send(&mut self, me: Mob, impact: Impact, actions: &mut Vec<Action>) {
        if let Some(target) = self.focus {
            match target {
                Focus::Player(id) => self.hit = Some((id, impact)),
                Focus::Creature(id) => actions.push(Action::Strike(id, me)),
            }
        }
    }
    fn guardian_target(&mut self, w: &mut World, s: &Senses) -> Option<Mark> {
        let me = s.me;
        let prey_kind = |m: &Mob| matches!(m.kind, Squid | GlowSquid | Axolotl) && !m.feigning();
        let eligible = |m: Mark| dist(me.at, m.feet) > 9.;
        let held = self.focus.and_then(|f| match f {
            Focus::Player(id) => s.player(id).filter(|p| p.vulnerable).map(Mark::player),
            Focus::Creature(id) => s
                .neighbors()
                .find(|m| m.id == id && prey_kind(m))
                .map(Mark::creature),
        });

        // The attack needs a live, visible victim on every tick. Range is
        // checked on alternate selector passes, including the release tick.
        let mut rescan = false;
        if let Some(m) = held {
            let outside = dist(me.at, m.feet) > 16. * 16.;
            let visible = if outside {
                // Never stream a column or exceed the encoded beam length
                // just because a target moved away on the last tick.
                let eye = above(me.at, me.eye_height());
                dist(eye, m.eye) <= (255_f32 / 8.).powi(2) && terrain::loaded_sight(w, eye, m.eye)
            } else {
                m.visible(w, me)
            };
            if visible {
                let check = (s.now ^ me.id).is_multiple_of(2);
                if !check || (!outside && (me.kind == ElderGuardian || eligible(m))) {
                    return Some(m);
                }
                // A successful search in the very same pass can keep the
                // windup. Losing the close-range duel always breaks it.
                rescan = outside && s.draw(w).is_multiple_of(5);
            }
        }
        let player = attention::nearest(s, 16., |p| {
            p.vulnerable && eligible(Mark::player(p)) && Mark::player(p).visible(w, me)
        })
        .map(Mark::player);
        let prey = s
            .closest(16., |m| {
                prey_kind(m) && eligible(Mark::creature(*m)) && Mark::creature(*m).visible(w, me)
            })
            .map(Mark::creature);
        let next = player
            .into_iter()
            .chain(prey)
            .min_by(|a, b| dist(a.feet, me.at).total_cmp(&dist(b.feet, me.at)))?;
        // Only the player/prey handoff preserves charge. One player
        // cannot inherit another player's pending hit.
        if rescan
            && matches!(
                (self.focus, next.focus),
                (Some(Focus::Player(_)), Focus::Creature(_))
                    | (Some(Focus::Creature(_)), Focus::Player(_))
            )
        {
            self.focus = Some(next.focus);
        }
        Some(next)
    }
    // Blind detection is separate from sight. A still player beyond sniff
    // range generates no noise. Keep each player's contribution independent.
    fn listen(&mut self, s: &Senses) -> Option<Mark> {
        let me = s.me;
        self.suspects.retain(|id, _| {
            s.player(*id)
                .is_some_and(|p| p.vulnerable && dist(p.feet, me.at) <= 24. * 24.)
        });
        let mut found = None;
        let mut high = 79;
        for p in s
            .players
            .iter()
            .filter(|p| p.active && p.vulnerable && dist(p.feet, me.at) <= 24. * 24.)
        {
            let m = self.suspects.entry(p.owner).or_insert(Suspicion {
                feet: p.feet,
                sniffed: s.now,
                ..Default::default()
            });
            if s.now.is_multiple_of(20) {
                m.anger = m.anger.saturating_sub(1);
            }
            let d = dist(p.feet, me.at);
            let planar = horizontal(p.feet, me.at);
            let touching =
                planar < 0.75 && p.feet[1] < me.at[1] + 2.9 && p.feet[1] + p.height > me.at[1];
            let walking = !p.quiet && dist(m.feet, p.feet) > 0.0001 && d < 225.;
            m.feet = p.feet;
            if touching && s.now >= m.touched {
                m.anger = m.anger.saturating_add(35);
                m.touched = s.now + 20;
            } else if walking && s.now >= m.heard {
                m.anger = m.anger.saturating_add(35);
                m.heard = s.now + 40;
            } else if planar < 6. && (p.feet[1] - me.at[1]).abs() < 20. && s.now >= m.sniffed + 84 {
                m.anger = m.anger.saturating_add(35);
                m.sniffed = s.now;
            }
            m.anger = m.anger.min(150);
            if m.anger > high || (m.anger == high && found.is_some_and(|id| p.owner < id)) {
                found = Some(p.owner);
                high = m.anger;
            }
        }
        found.and_then(|id| s.player(id)).map(Mark::player)
    }
}

fn horizontal(a: Point, b: Point) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

impl Brain {
    pub(in crate::life) fn spines(&self) -> bool {
        self.plan.speed == 0.
    }

    pub(in crate::life::wildlife) fn channel(
        &mut self,
        w: &mut World,
        s: &Senses,
        actions: &mut Vec<Action>,
    ) -> Plan {
        let mut cast = self
            .magic
            .take()
            .filter(|m| m.updated.checked_add(1) == Some(s.now))
            .unwrap_or_default();
        cast.updated = s.now;
        cast.progress = None;
        cast.hit = None;
        let plan = match self.kind {
            Warden => self.listen_for_target(w, s, &mut cast, actions),
            _ => self.beam(w, s, &mut cast, actions),
        };
        self.magic = Some(cast);
        plan
    }

    fn beam(
        &mut self,
        w: &mut World,
        s: &Senses,
        cast: &mut Magic,
        actions: &mut Vec<Action>,
    ) -> Plan {
        let me = s.me;
        let Some(m) = (s.now >= cast.ready)
            .then(|| cast.guardian_target(w, s))
            .flatten()
        else {
            cast.focus = None;
            return if !water(at(w, cell(me.at))) {
                Plan::wait(Goal::Rest, me.at)
            } else if me.kind == ElderGuardian && dist(me.at, self.home) >= 16. * 16. {
                // Keep the saved patrol center even after being displaced.
                // Reconsider it every tick without reading distant terrain.
                Plan::go(Goal::Swim, self.home, 0.08).until(s.now + 1)
            } else {
                self.squid(w, s)
            };
        };
        cast.aim(m, s.now);
        let warm = if me.kind == Guardian { 80 } else { 60 };
        let age = s.now - cast.began;
        if age >= warm + 9 {
            cast.send(me, Impact::Beam, actions);
            self.release = Some((s.now, cast.aim));
            cast.ready = s.now + 1 + (s.draw(w) % 16);
            cast.focus = None;
        } else if age >= 9 {
            cast.progress = Some(((age - 9) * 20 / warm) as u8);
        }
        Plan::wait(Goal::Skirmish, me.at).target(m.focus)
    }

    fn listen_for_target(
        &mut self,
        w: &mut World,
        s: &Senses,
        cast: &mut Magic,
        actions: &mut Vec<Action>,
    ) -> Plan {
        let me = s.me;
        // A Creative player cannot bank a hit for a later switch to Survival.
        if let Some(alarm) = self.alarm
            && s.player(alarm.owner).is_some_and(|p| !p.vulnerable)
        {
            self.alarm = None;
        }
        let provoked = self
            .alarm
            .and_then(|a| Mark::within(s, Focus::Player(a.owner), 24.));
        // Alternating hits must not restart the sonic windup. Keep the
        // other attacker in memory in case the current target leaves.
        let retained = cast.focus.and_then(|f| Mark::within(s, f, 24.));
        let Some(m) = retained.or(provoked).or_else(|| cast.listen(s)) else {
            cast.focus = None;
            return self.roam(w, s, 0.04, 8.);
        };
        if cast.focus != Some(m.focus) {
            let roar = if provoked.is_some() { 0 } else { 84 };
            cast.ready = s.now + roar + 200;
            self.next_attack = s.now + roar + 1;
        }
        cast.aim(m, s.now);
        let wait = Plan::wait(Goal::Pursue, me.at).target(m.focus);
        if s.now < self.next_attack {
            return wait;
        }
        let h = horizontal(me.at, m.feet);
        let dy = m.feet[1] - me.at[1];
        if s.now >= cast.ready && h < 15. && dy.abs() < 20. {
            let t = s.now - cast.ready;
            if t >= 35 {
                cast.send(me, Impact::Sonic, actions);
                self.release = Some((s.now, cast.aim));
                cast.ready += 102;
                self.next_attack = s.now + 26;
            } else {
                cast.progress = Some((t * 20 / 35) as u8);
            }
            return wait;
        }
        if s.now >= cast.ready {
            cast.ready = s.now + 1;
        }
        if h <= 1.5 && (-1.8..2.9).contains(&dy) && m.visible(w, me) {
            cast.send(me, Impact::Blow, actions);
            self.strike = Some((s.now, cast.aim));
            self.next_attack = s.now + 19;
            cast.ready = cast.ready.max(s.now + 100);
            return wait;
        }
        Plan::go(Goal::Pursue, m.feet, 0.245)
            .target(m.focus)
            .within(0.7)
    }

    pub(in crate::life) fn magic_impact(
        &mut self,
        a: &mut Explorer,
        e: &Entity,
        feet: Point,
        now: u64,
        difficulty: Difficulty,
        afflictions: &mut afflictions::Afflictions,
    ) -> bool {
        let Some(m) = self.magic.as_mut() else {
            return false;
        };
        if m.updated != now || !m.hit.is_some_and(|(id, _)| id == a.owner) {
            return false;
        }
        let (_, impact) = m.hit.take().unwrap();
        if a.mode == crate::progress::Mode::Creative
            || e.health == 0
            || difficulty == Difficulty::Peaceful
        {
            return false;
        }
        let incoming = std::array::from_fn(|i| feet[i] - e.at[i]);
        let damage = arrows::flight::scaled(self.kind.species().hit, difficulty);
        match impact {
            Impact::Sonic => {
                if a.sonic_hit(arrows::flight::scaled(10, difficulty)) {
                    a.attacked_by(Combatant::Mob(e.id));
                }
            }
            Impact::Blow => {
                if a.guard_against(now, incoming, damage, Combatant::Mob(e.id)) {
                    a.weapon = None;
                    afflictions.disable(a.owner, now);
                } else if a.apply_hit(damage, 0, true) {
                    a.attacked_by(Combatant::Mob(e.id));
                }
            }
            Impact::Beam => {
                let magic = 1
                    + u8::from(self.kind == ElderGuardian) * 2
                    + u8::from(difficulty == Difficulty::Hard) * 2;
                let residual = if difficulty == Difficulty::Hard {
                    (magic * 3).div_ceil(2)
                } else {
                    magic
                };
                if a.apply_hit(residual, 0, false) {
                    a.attacked_by(Combatant::Mob(e.id));
                }
                if !a.guard_against(now, incoming, damage, Combatant::Mob(e.id))
                    && a.apply_hit(damage, 0, true)
                {
                    a.attacked_by(Combatant::Mob(e.id));
                }
            }
        }
        true
    }
}
