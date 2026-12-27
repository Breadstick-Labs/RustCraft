//! Iron guardians remember the individual who attacked them. A player-built
//! guardian can defend itself from creatures but cannot be turned against a player.
use super::*;
use Creature::*;
use attention::Mark;
use brain::{Alarm, Focus};

impl Mob {
    pub(super) fn built_guardian(self) -> bool {
        self.kind == IronGolem && self.form == Form::Constructed
    }

    fn guarded_threat(self) -> bool {
        (self.kind.monster() || self.infected)
            && !matches!(
                self.kind,
                Creeper | Ghast | SulfurCube | ZombieNautilus | ZombieHorse | CamelHusk
            )
    }

    /// The attack rolls in half hearts starting at 7.5 health points.
    /// Round once, after applying player difficulty. Mob hits stay unscaled.
    pub(super) fn guard_power(id: u64, now: u64, difficulty: Difficulty) -> u8 {
        let twice = 15 + 2 * (mix(id.rotate_left(19) ^ now) % 15) as u8;
        match difficulty {
            Difficulty::Peaceful => 0,
            Difficulty::Easy => (twice + 6) / 4,
            Difficulty::Normal => twice.div_ceil(2),
            Difficulty::Hard => (3 * twice + 2) / 4,
        }
    }
}

impl Life {
    pub(in crate::life) fn offering_flower(&self, id: u64) -> bool {
        self.families.offers.contains_key(&id)
    }

    pub(super) fn provoke_guardian(&mut self, me: Mob, focus: Focus) {
        if me.kind != IronGolem
            || me.young
            || matches!(focus, Focus::Player(_))
                && (me.built_guardian() || self.rules.difficulty == Difficulty::Peaceful)
        {
            return;
        }
        self.families.offers.remove(&me.id);
        let now = self.time;
        let brain = self
            .brains
            .entry(me.id)
            .or_insert_with(|| Brain::new(me, now));
        if brain.kind != IronGolem {
            return;
        }
        let duration = 400 + mix(me.id ^ now) % 381;
        match focus {
            Focus::Player(owner) => {
                brain.alarm = Some(Alarm {
                    owner,
                    origin: me.at,
                    until: now + duration,
                });
            }
            Focus::Creature(id) => brain.defend = Some((id, now + 100)),
        }
    }
}

impl Brain {
    pub(super) fn patrol(&mut self, w: &mut World, s: &Senses, difficulty: Difficulty) -> Plan {
        let me = s.me;
        if me.built_guardian() || difficulty == Difficulty::Peaceful {
            self.alarm = None;
        }
        let provoker = self.alarm.map(|a| Focus::Player(a.owner));
        let assailant = self
            .defend
            .filter(|&(_, until)| s.now < until)
            .map(|(id, _)| Focus::Creature(id));
        // Do not switch between two nearby hostiles at each step. Revalidate
        // both retaliation and natural targets before committing to a hit.
        let retained = self.plan.focus.filter(|_| self.plan.goal == Goal::Pursue);
        let remembered = [retained, provoker, assailant]
            .into_iter()
            .flatten()
            .find_map(|focus| {
                if let Focus::Creature(id) = focus {
                    let other = s.neighbors().find(|m| m.id == id)?;
                    if matches!(other.kind, Creeper | Ghast)
                        || !other.guarded_threat() && Some(focus) != assailant
                    {
                        return None;
                    }
                } else if Some(focus) != provoker {
                    return None;
                }
                let mark = Mark::find(s, focus)?;
                mark.visible(w, me).then_some(mark)
            });
        let target = remembered.or_else(|| {
            s.closest(16f32.next_up(), |m| {
                m.guarded_threat() && dist(me.at, m.at) <= 256. && Mark::creature(*m).visible(w, me)
            })
            .map(Mark::creature)
        });
        if let Some(mark) = target {
            self.last_seen = Some((above(mark.eye, -1.62), s.now));
            return Plan::go(Goal::Pursue, mark.feet, 0.1375)
                .target(mark.focus)
                .within(1.2)
                .until(s.now + 1);
        }
        if let Some(recipient) = s.work {
            return Plan::wait(Goal::Investigate, recipient).until(s.now + 1);
        }
        self.roam(w, s, 0.055, 12.)
    }

    pub(super) fn receive_swing(&mut self, e: &Entity) {
        if e.creaking_frozen() || matches!(self.kind, Shulker | Warden | IronGolem) {
            return;
        }
        let resistance = match self.kind {
            Ravager => 0.75,
            Hoglin | Zoglin => 0.6,
            _ => 0.,
        };
        self.navigation.recoil = Some([0., 0.8 * (1. - resistance), 0.]);
    }
}
