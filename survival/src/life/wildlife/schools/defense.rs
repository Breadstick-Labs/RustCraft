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
    !m.kind.fish() && !matches!(m.kind, Creature::Squid | Creature::GlowSquid)
}

fn dose(level: u8) -> Dose {
    Dose {
        effect: Effect::Poison,
        ticks: u16::from(level) * 60,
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
            .any(|p| p.vulnerable && near(me, p.feet, 0.3, 1.8, 2.))
            || s.neighbors()
                .any(|m| threat(m) && near(me, m.at, m.radius(), m.height(), 2.));
        // The first sign of danger raises the spines. Full inflation
        // takes two seconds, deflation is gradual after the threat leaves.
        self.tension = if danger {
            if self.tension >= 39 {
                100
            } else {
                self.tension + 1
            }
        } else {
            self.tension.saturating_sub(1)
        };
        e.fleece = self.puff() as u8;
        me.appearance = e.fleece;
        if e.fleece == 0 {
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
    if !actor.item_set.supports_fish()
        || !matches!(e.fleece, 1 | 2)
        || difficulty == Difficulty::Peaceful
        || actor.mode == crate::progress::Mode::Creative
    {
        return;
    }
    let Some(me) = e.collision_body() else { return };
    if !near(me, feet, 0.3, 1.8, 0.25)
        || !clear_line(w, above(e.at, me.eye_height()), above(feet, 0.9))
    {
        return;
    }
    // Damage in the simulation is measured in whole health points.
    let damage = match (e.fleece, difficulty) {
        (1, Difficulty::Hard) => 3,
        (1, _) => 2,
        (_, Difficulty::Hard) => 5,
        _ => 3,
    };
    let before = actor.vitals.health;
    actor.hurt(damage, 0, true);
    if actor.vitals.health < before {
        actor.apply(dose(e.fleece));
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
        let damage = combat::creature_hit(
            &mut self.creature_recovery,
            id,
            self.time,
            1 + source.appearance,
        );
        if damage == 0 {
            return;
        }
        e.health = e
            .health
            .saturating_sub(self.alchemy.damage(e, self.recovery.protect(id, damage)));
        if !matches!(
            target.kind,
            Zombie | Skeleton | Husk | Stray | Bogged | Pigman | Spider | CaveSpider
        ) {
            self.alchemy.sting(id, dose(source.appearance));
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
