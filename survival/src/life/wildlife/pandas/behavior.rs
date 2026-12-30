//! Decisions use the expressed coat. Hidden genes never alter a living
//! panda's goals. Advance pending actions only while the animal is active.
use super::*;
use Creature::Panda;
use attention::Mark;
use brain::{Alarm, Focus};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(in crate::life::wildlife) enum Activity {
    OnBack,
    Rested(u8),
    Hiding,
    Rolling { frame: u8, heading: u8 },
    Sneeze(u8),
}
use Activity::*;

fn trial(draw: u64, n: u64) -> bool {
    draw.is_multiple_of(n)
}

fn begin(me: Mob, draw: u64) -> Option<Activity> {
    // A decision every other tick. Playful and weak pandas get an
    // additional chance before the ordinary roll and sneeze checks.
    let extra = mix(draw);
    if me.young && (me.form.coat() == Weak as u8 && trial(extra, 250) || trial(draw, 3000)) {
        return Some(Sneeze(1));
    }
    let playful = me.form.coat() == Playful as u8;
    if (playful || me.young)
        && (playful && trial(draw.rotate_left(32), 30) || trial(extra.rotate_left(32), 250))
    {
        return Some(Rolling {
            frame: 1,
            heading: (extra >> 16) as u8,
        });
    }
    (me.form.coat() == Lazy as u8 && trial(draw.rotate_left(13), 200)).then_some(OnBack)
}

impl Life {
    pub(in crate::life::wildlife) fn warn_pandas(
        &mut self,
        struck: Mob,
        attacker: Focus,
        from: Point,
    ) {
        if !self
            .entities
            .iter()
            .any(|e| e.id == struck.id && e.health > 0)
        {
            return;
        }
        let now = self.time;
        for e in &self.entities {
            if e.health == 0
                || attacker == Focus::Creature(e.id)
                || !matches!(e.body, Body::Creature(Panda) | Body::Young(Panda))
            {
                continue;
            }
            let Some(me) = Mob::snapshot(e, &self.environment, false, now) else {
                continue;
            };
            if e.id != struck.id
                && (me.form.coat() != Aggressive as u8
                    || (e.at[0] - struck.at[0]).abs() >= 16.5 + me.radius()
                    || (e.at[2] - struck.at[2]).abs() >= 16.5 + me.radius()
                    || e.at[1] >= struck.at[1] + 11.
                    || e.at[1] + me.height() <= struck.at[1] - 10.)
            {
                continue;
            }
            let b = self
                .brains
                .entry(e.id)
                .or_insert_with(|| Brain::new(me, now));
            if e.id != struck.id && (b.alarm.is_some() || b.defend.is_some()) {
                continue;
            }
            if b.alarm.is_none() && b.defend.is_none() {
                b.next_attack = b.next_attack.max(now + 21);
            }
            b.soothe_panda();
            let until = now + 100;
            match attacker {
                Focus::Player(owner) => {
                    b.alarm = Some(Alarm {
                        owner,
                        origin: from,
                        until,
                    })
                }
                Focus::Creature(id) => b.defend = Some((id, until)),
            }
        }
    }

    pub(in crate::life::wildlife) fn startled_pandas(&mut self, w: &mut World, at: Point) {
        for e in &self.entities {
            if e.health == 0 || !matches!(e.body, Body::Creature(Panda)) || dist(e.at, at) > 100. {
                continue;
            }
            if let Some(brain) = self.brains.get_mut(&e.id)
                && brain.panda_pose().is_none()
                && brain.plan.goal != Goal::Pursue
                && let Some(me) = e.collision_body()
            {
                brain.navigation.panda_hop(w, me);
            }
        }
    }
}

impl Brain {
    pub(in crate::life) fn soothe_panda(&mut self) {
        self.alarm = None;
        self.defend = None;
        self.plan.focus = None;
        self.panda = None;
    }

    pub(in crate::life::wildlife) fn finish_panda_bite(&mut self, coat: u8) {
        if coat != Aggressive as u8 {
            self.soothe_panda();
        }
    }

    pub(in crate::life) fn panda_pose(&self) -> Option<PandaPose> {
        if self.kind != Panda {
            return None;
        }
        match self.panda? {
            OnBack => Some(PandaPose::OnBack),
            Hiding => Some(PandaPose::Hiding),
            Sneeze(n) => Some(PandaPose::Sneezing(n.min(20) / 4)),
            Rolling { frame, .. } => Some(PandaPose::Rolling(frame.saturating_sub(1).min(31) / 2)),
            Rested(_) => None,
        }
    }

    pub(in crate::life::wildlife) fn panda_plan(
        &mut self,
        w: &mut World,
        s: &Senses,
        difficulty: Difficulty,
        actions: &mut Vec<Action>,
    ) -> Plan {
        let me = s.me;
        let now = s.now;
        let worried = me.form.coat() == Worried as u8;
        let wait = Plan::wait(Goal::Rest, me.at).until(now + 1);
        let dry = w
            .loaded_block(cell(me.at))
            .is_some_and(|b| !terrain::water(b));
        if worried && s.sitting && dry {
            self.panda = Some(Hiding);
            return wait;
        }
        let focus = self.alarm.map(|a| Focus::Player(a.owner)).or_else(|| {
            self.defend
                .filter(|&(_, until)| now < until)
                .map(|(id, _)| Focus::Creature(id))
        });
        if let Some(target) = focus
            && !(matches!(target, Focus::Player(_)) && difficulty == Difficulty::Peaceful)
            && let Some(mark) = Mark::within(s, target, 16.)
            && mark.visible(w, me)
        {
            self.panda = None;
            if let Some(a) = &mut self.alarm {
                a.until = now + 100;
            }
            if let Some((_, until)) = &mut self.defend {
                *until = now + 100;
            }
            return Plan::go(Goal::Pursue, mark.feet, 0.15)
                .within(1.05)
                .target(target)
                .until(now + 1);
        }
        self.defend = None;
        self.alarm = None;
        if !dry || s.mate.is_some() {
            self.panda = None;
            return self.farm_animal(w, s);
        }
        if worried {
            if let Some(p) = s.visible_player(w, 8., |_| true) {
                self.panda = None;
                return Plan::escape(me, p.feet, 0.15);
            }
            if let Some(enemy) = s.visible_mob(w, 4., |m| m.kind.monster()) {
                self.panda = None;
                return Plan::escape(me, enemy.at, 0.15);
            }
        }
        if !me.young
            && let Some(food) = s.work
        {
            self.panda = None;
            return if food == me.at {
                Plan::wait(Goal::Sit, me.at).until(now + 1)
            } else {
                Plan::go(Goal::Gather, food, 0.15).within(1.).until(now + 1)
            };
        }
        let draw = s.draw(w);
        let decide = now % 2 == me.id % 2;
        self.panda = match self.panda {
            Some(Sneeze(n)) if me.young && (1..20).contains(&n) => Some(Sneeze(n + 1)),
            Some(Sneeze(20)) if me.young => {
                actions.push(Action::Sneeze(me.at));
                if trial(draw, 700) {
                    actions.push(Action::Drop(me.at, Stack::one(341)));
                }
                None
            }
            Some(Rolling { frame, heading }) if (1..32).contains(&frame) => Some(Rolling {
                frame: frame + 1,
                heading,
            }),
            Some(OnBack) if me.form.coat() == Lazy as u8 => Some(if decide && trial(draw, 1000) {
                Rested(200)
            } else {
                OnBack
            }),
            Some(Rested(n)) if n > 1 => Some(Rested(n - 1)),
            None if decide => begin(me, draw).filter(|_| terrain::floor_contact(w, me).is_some()),
            _ => None,
        };
        match self.panda {
            Some(Rolling { frame, heading }) => {
                if matches!(frame, 1 | 7 | 15 | 23) {
                    self.navigation.panda_hop(w, me);
                }
                let (x, z) = (f32::from(heading) * std::f32::consts::TAU / 256.).sin_cos();
                let dest = [me.at[0] + x * 2., me.at[1], me.at[2] + z * 2.];
                Plan::go(Goal::Roam, dest, if me.young { 0.10 } else { 0.20 }).until(now + 1)
            }
            Some(OnBack | Sneeze(_)) => wait,
            _ => self.farm_animal(w, s),
        }
    }
}

#[test]
fn panda_idle_chances_track_expressed_traits_and_age() {
    let mut l = Life::default();
    for (gene, young, rolls, sneezes, naps) in [
        (Normal, false, 0..=0, 0..=0, 0..=0),
        (Normal, true, 500..=700, 20..=80, 0..=0),
        (Playful, false, 5250..=5900, 0..=0, 0..=0),
        (Weak, true, 500..=700, 520..=780, 0..=0),
        (Lazy, false, 0..=0, 0..=0, 600..=900),
    ] {
        l.entity(
            [0.; 3],
            if young {
                Body::Young(Panda)
            } else {
                Body::Creature(Panda)
            },
            20,
        );
        let e = l.entities.last_mut().unwrap();
        e.paint(gene as u8);
        let me = e.collision_body().unwrap();
        let mut counts = [0, 0, 0];
        for n in 0..150_000 {
            match begin(me, mix(n)) {
                Some(Rolling { .. }) => counts[0] += 1,
                Some(Sneeze(_)) => counts[1] += 1,
                Some(OnBack) => counts[2] += 1,
                _ => {}
            }
        }
        for (chance, observed) in [rolls, sneezes, naps].into_iter().zip(counts) {
            assert!(
                chance.contains(&observed),
                "{gene:?} young={young} count={observed} expected={chance:?}"
            );
        }
    }
}
