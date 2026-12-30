use super::*;
use crate::alchemy::{Dose, Effect};

fn near(me: Mob, point: Point, radius: f32, height: f32, gap: f32) -> bool {
    let reach = me.radius() + radius + gap;
    (point[0] - me.at[0]).abs() < reach
        && (point[2] - me.at[2]).abs() < reach
        && point[1] < me.at[1] + me.height() + gap
        && me.at[1] < point[1] + height + gap
}

fn threat(m: Mob) -> bool {
    use Creature::*;
    !m.kind.fish()
        && !matches!(
            m.kind,
            Squid
                | GlowSquid
                | Turtle
                | Dolphin
                | Guardian
                | ElderGuardian
                | Nautilus
                | ZombieNautilus
                | SulfurCube
        )
        && !(m.kind == Frog && m.young)
}

fn dose(level: Puff) -> Dose {
    Dose {
        effect: Effect::Poison,
        ticks: u16::from(level as u8) * 60,
        amplifier: 0,
        splash: false,
    }
}

impl Swimmer {
    pub(super) fn inflate(
        &mut self,
        w: &mut World,
        e: &mut Entity,
        s: &Senses,
        actions: &mut Vec<Action>,
    ) {
        let mut me = s.me;
        let danger = s
            .players
            .iter()
            .any(|p| p.vulnerable && near(me, p.feet, 0.3, p.height, 2.))
            || s.neighbors()
                .any(|m| threat(m) && near(me, m.at, m.radius(), m.height(), 2.));
        // Resolve the previous tick's perception before sampling a new
        // threat. Even a brief warning takes five seconds to relax, and
        // interrupted inflation must start its own two seconds over.
        self.tension = match self.alarm {
            41 => 100,
            1.. if self.tension == 0 => 1,
            -102 => 0,
            -62 => 1,
            _ => self.tension,
        };
        self.alarm = if danger {
            (self.alarm.max(0) + 1).min(41)
        } else if self.tension != 0 {
            self.alarm.min(0) - 1
        } else {
            0
        };
        e.form = Form::Puffer(self.puff());
        me.form = e.form;
        if e.form.puff() == Puff::Calm {
            return;
        }
        for target in s.neighbors().filter(|m| threat(*m)) {
            if near(me, target.at, target.radius(), target.height(), 0.1)
                && clear_line(
                    w,
                    above(me.at, me.eye_height()),
                    above(target.at, target.eye_height()),
                )
            {
                actions.push(Action::Sting(target, me));
            }
        }
    }
}

pub(in crate::life) fn touch(
    w: &mut World,
    e: &Entity,
    actor: &mut Explorer,
    feet: Point,
    difficulty: Difficulty,
) {
    if e.form.puff() == Puff::Calm
        || difficulty == Difficulty::Peaceful
        || actor.mode == crate::progress::Mode::Creative
    {
        return;
    }
    let Some(me) = e.collision_body() else { return };
    if !near(me, feet, 0.3, actor.body_height(), 0.25)
        || !clear_line(w, above(e.at, me.eye_height()), above(feet, 0.9))
    {
        return;
    }
    let damage = match (e.form.puff(), difficulty) {
        (Puff::Warning, Difficulty::Hard) => 3,
        (Puff::Warning, _) => 2,
        (_, Difficulty::Hard) => 5,
        _ => 3,
    };
    if actor.apply_hit(damage, 0, true) {
        actor.attacked_by(Combatant::Mob(e.id));
        actor.apply(dose(e.form.puff()));
    }
}

impl Life {
    pub(in crate::life::wildlife) fn sting(&mut self, target: Mob, source: Mob) {
        use Creature::*;
        let id = target.id;
        let Some(e) = self
            .entities
            .iter_mut()
            .find(|e| e.id == id && e.health > 0)
        else {
            return;
        };
        let damage = self.alchemy.creature_hit(
            &mut self.creature_recovery,
            e,
            self.time,
            1 + source.form.puff() as u8,
        );
        if damage == 0 {
            return;
        }
        let (damage, landed) = self.alchemy.physical_hit(e, damage, &mut self.recovery);
        rescue::hands!(self).injure(e, damage, &mut self.alchemy);
        if landed {
            self.recent_hits.mob_hit(id);
        }
        if crate::life::splash::conditions::accepts(target.kind, Effect::Poison) {
            self.alchemy.sting(id, dose(source.form.puff()));
        }
        // Defenders that can strike another creature retaliate, without
        // turning a passing fish into a permanent chase target.
        if matches!(target.kind, Wolf | Skeleton | Blaze)
            && let Some(brain) = self.brains.get_mut(&id)
        {
            brain.plan = herd::chase(source, 0.1).until(self.time + 20);
            brain.next_thought = self.time + 20;
        }
    }
}
