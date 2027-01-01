//! Spell choice and channel time share one target. A spell cannot finish
//! on another player, but losing sight does not refund a completed cast.
use super::*;
use Creature::*;
use attention::Mark;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
enum Rite {
    Call,
    Teeth,
    Dye,
    Mirror,
    Blind,
    Loose,
}
impl Rite {
    fn windup(self) -> u64 {
        match self {
            Self::Dye => 39,
            Self::Loose => 20,
            _ => 18,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub(in crate::life::wildlife) struct Ritual {
    updated: u64,
    pub(in crate::life::wildlife) focus: Option<Focus>,
    gaze: Point,
    cast: Option<(Rite, u64)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_rite: Option<Rite>,
    ready: u64,
    summon: u64,
    color: u64,
    mirror: u64,
    blind: Option<(u64, u64)>,
}
impl Ritual {
    pub(in crate::life::wildlife) fn order(&self, now: u64) -> Option<Focus> {
        self.focus
            .filter(|_| self.updated.checked_add(1) == Some(now))
    }

    pub(in crate::life::wildlife) fn prey(m: Mob) -> bool {
        !m.young && matches!(m.kind, IronGolem | Villager | WanderingTrader)
    }

    pub(in crate::life::wildlife) fn signal(&self, now: u64) -> Option<(MobSignal, Point)> {
        if self.updated != now || self.focus.is_none() {
            return None;
        }
        let pose = self.cast.map_or(MobSignal::Follow, |(rite, start)| {
            MobSignal::Draw(((now.saturating_sub(start) * 20 / rite.windup()).min(20)) as u8)
        });
        Some((pose, self.gaze))
    }

    fn target(&self, w: &mut World, s: &Senses) -> Option<Mark> {
        let range = if s.me.kind == Evoker { 12. } else { 16. };
        let visible = |w: &mut World, m: Mark| m.visible(w, s.me);
        if let Some(f) = self.focus
            && let Some(m) = Mark::within(s, f, range)
            && (matches!(f, Focus::Player(_))
                || s.neighbors()
                    .any(|n| f == Focus::Creature(n.id) && Self::prey(n)))
            && visible(w, m)
        {
            return Some(m);
        }
        attention::nearest(s, range, |p| p.vulnerable && visible(w, Mark::player(p)))
            .map(Mark::player)
            .or_else(|| {
                s.closest(range, |m| Self::prey(*m) && visible(w, Mark::creature(*m)))
                    .map(Mark::creature)
            })
    }
    fn choose(
        &self,
        w: &World,
        s: &Senses,
        target: Mark,
        difficulty: Difficulty,
        weapon: Weapon,
    ) -> Option<Rite> {
        if s.now < self.ready {
            return None;
        }
        if s.me.kind == Evoker {
            // Each nearby helper rules out one of the eight possible draws.
            // Decide from the shared snapshot, regardless of cover.
            if s.now >= self.summon
                && s.neighbors()
                    .filter(|m| m.kind == Vex && dist(m.at, s.me.at) <= 16. * 16.)
                    .take(8)
                    .count()
                    <= (s.draw(w) % 8) as usize
            {
                return Some(Rite::Call);
            }
            return Some(Rite::Teeth);
        }
        if s.now >= self.mirror {
            return Some(Rite::Mirror);
        }
        if difficulty == Difficulty::Hard
            && let Focus::Player(id) = target.focus
            && self
                .blind
                .is_none_or(|(last, until)| last != id && s.now >= until)
        {
            return Some(Rite::Blind);
        }
        (weapon == Weapon::Bow).then_some(Rite::Loose)
    }
}
impl Brain {
    pub(in crate::life) fn spell(&self, now: u64, signal: MobSignal) -> Option<Spell> {
        let r = self.ritual.as_ref()?;
        let rite = match signal {
            MobSignal::Draw(_) if r.updated == now => r.cast?.0,
            MobSignal::Strike(n) if now.checked_sub(u64::from(n)) == Some(self.release?.0) => {
                r.last_rite?
            }
            _ => return None,
        };
        Some(match rite {
            Rite::Call => Spell::Summon,
            Rite::Teeth => Spell::Fangs,
            Rite::Dye => Spell::Dye,
            Rite::Mirror => Spell::Mirror,
            Rite::Blind => Spell::Blind,
            Rite::Loose => return None,
        })
    }

    pub(in crate::life::wildlife) fn ritual(
        &mut self,
        w: &mut World,
        s: &Senses,
        weapon: Weapon,
        rules: crate::rules::ServerRules,
        actions: &mut Vec<Action>,
    ) -> Plan {
        let difficulty = rules.difficulty;
        let mut r = self.ritual.take().unwrap_or_default();
        let now = s.now;
        let me = s.me;
        let owner = r.focus;
        if r.updated.checked_add(1) != Some(now) {
            r.cast = None;
            r.focus = None;
        }
        r.updated = now;
        let threat = r.target(w, s);
        let blue = || {
            // Protection blocks new casts. An admitted spell can finish on
            // its original sheep, even if the rule changed during the windup.
            let continuing = matches!(r.cast, Some((Rite::Dye, _)));
            if !rules.mob_griefing && !continuing {
                return None;
            }
            s.closest(16., |m| {
                m.kind == Sheep
                    && m.form.coat() == 11
                    && (rules.mob_griefing || r.focus == Some(Focus::Creature(m.id)))
            })
            .map(Mark::creature)
        };
        let Some(m) = threat.or_else(|| {
            (me.kind == Evoker && now >= r.color && now >= r.ready)
                .then(blue)
                .flatten()
        }) else {
            r.focus = None;
            r.cast = None;
            self.ritual = Some(r);
            return self.roam(w, s, 0.066, 9.);
        };
        if owner != Some(m.focus)
            || matches!(r.cast, Some((Rite::Loose, _))) && weapon != Weapon::Bow
        {
            r.cast = None;
        }
        r.focus = Some(m.focus);
        r.gaze = above(m.eye, -1.62);
        if r.cast.is_none() {
            let choice = if threat.is_none() {
                Some(Rite::Dye)
            } else {
                r.choose(w, s, m, difficulty, weapon)
            };
            r.cast = choice.map(|rite| (rite, now));
        }
        let waiting = Plan::wait(Goal::Skirmish, me.at).target(m.focus);
        let mut plan = waiting;
        if let Some((rite, start)) = r.cast
            && now >= start + rite.windup()
        {
            r.cast = None;
            r.ready = start
                + match rite {
                    Rite::Call | Rite::Teeth => 100,
                    Rite::Dye => 60,
                    Rite::Mirror | Rite::Blind => 20,
                    Rite::Loose => 40,
                };
            match rite {
                Rite::Call => {
                    r.summon = start + 340;
                    actions.push(Action::Summon(me));
                }
                Rite::Teeth => {
                    if r.summon > now {
                        r.ready = r.ready.min(r.summon);
                    }
                    actions.push(Action::Fangs(me, m.feet));
                }
                Rite::Dye => {
                    r.color = start + 140;
                    if let Focus::Creature(id) = m.focus {
                        actions.push(Action::Dye(id));
                    }
                }
                Rite::Mirror => {
                    r.mirror = now + 1200;
                    actions.push(Action::Mirror(me.id));
                }
                Rite::Blind => {
                    if let Focus::Player(id) = m.focus {
                        r.blind = Some((id, start + 180));
                        actions.push(Action::Blind(id));
                    }
                }
                Rite::Loose => {
                    let start = above(me.at, me.eye_height() - 0.1);
                    let arrow = archery::launch(
                        start,
                        above(m.feet, m.height / 3.),
                        difficulty,
                        s.draw(w),
                        0.2,
                    );
                    actions.push(Action::Missile(start, arrow, true, me.id));
                }
            }
            r.last_rite = Some(rite);
            self.release = Some((now, r.gaze));
        } else if r.cast.is_none() || matches!(r.cast, Some((Rite::Loose, _))) {
            if me.kind == Evoker {
                if let Some(other) = s.visible_kind(w, 8., Creaking) {
                    plan = Plan::escape(me, other.at, 0.22);
                } else if now >= r.ready.saturating_sub(40) && dist(m.feet, me.at) < 100. {
                    plan = Plan::escape(me, m.feet, 0.19);
                }
            } else {
                let x = m.feet[0] - me.at[0];
                let z = m.feet[2] - me.at[2];
                let side = if ((me.id + now) / 60).is_multiple_of(2) {
                    1.
                } else {
                    -1.
                };
                let radial = ((x.hypot(z) - 8.) / 6.).clamp(-1., 1.);
                plan = Plan::go(
                    Goal::Skirmish,
                    [
                        me.at[0] + x * radial + z * side,
                        me.at[1],
                        me.at[2] + z * radial - x * side,
                    ],
                    0.1,
                )
                .target(m.focus);
            }
        }
        self.ritual = Some(r);
        plan
    }
}
