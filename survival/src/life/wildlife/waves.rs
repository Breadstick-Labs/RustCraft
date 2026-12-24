//! Casts settle after movement. A delayed eruption keeps its chosen floor
//! even if the caster dies, and can never follow a defender around a corner.
use super::*;
use Creature::*;
use std::collections::BTreeMap;
use std::f32::consts::TAU;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Tooth {
    at: Point,
    yaw: u8,
    due: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(in crate::life) struct Waves {
    queued: Vec<Tooth>,
    #[serde(skip)]
    contacts: BTreeMap<u64, (u64, Creature, Point)>,
    #[serde(skip)]
    roars: Vec<Point>,
}

fn catches(origin: Point, feet: Point, radius: f32, height: f32) -> bool {
    feet[1] < origin[1] + 0.8
        && origin[1] < feet[1] + height
        && (origin[0] - feet[0]).abs().max((origin[2] - feet[2]).abs()) < radius + 0.45
}

impl Waves {
    pub(in crate::life) fn empty(&self) -> bool {
        self.queued.is_empty()
    }
    pub(super) fn roar(&mut self, at: Point) {
        self.roars.push(at);
    }
    pub(super) fn fangs(&mut self, w: &mut World, now: u64, origin: Point, target: Point) {
        let dir = (target[0] - origin[0]).atan2(origin[2] - target[2]);
        let floor = origin[1].min(target[1]);
        let high = origin[1].max(target[1]) + 1.;
        let mut place = |radius: f32, angle: f32, delay: u64| {
            let mut p = [
                origin[0] + radius * angle.sin(),
                high,
                origin[2] - radius * angle.cos(),
            ];
            if let Some(y) = terrain::surface(w, p, 0.001, floor, high) {
                p[1] = y;
                self.queued.push(Tooth {
                    at: p,
                    yaw: (angle.rem_euclid(TAU) * (256. / TAU)).round() as u16 as u8,
                    due: now + delay,
                });
            }
        };
        if dist(origin, target) < 9. {
            for i in 0..5 {
                place(1.5, dir + TAU * i as f32 / 5., 0);
            }
            for i in 0..8 {
                place(2.5, dir + TAU * (i as f32 + 0.6) / 8., 3);
            }
        } else {
            for i in 0..16 {
                place((i + 1) as f32 * 1.25, dir, i);
            }
        }
    }
    pub(in crate::life) fn touch(
        &mut self,
        a: &mut Explorer,
        now: u64,
        difficulty: Difficulty,
    ) -> Option<Point> {
        let (time, source, origin) = self.contacts.remove(&a.owner)?;
        if time != now || a.mode == crate::progress::Mode::Creative {
            return None;
        }
        let before = a.vitals.health;
        a.hurt(arrows::flight::scaled(6, difficulty), 0, source == Ravager);
        a.vitals.fatal(crate::vitals::FatalHit::Mob(source));
        (source == Ravager && before > a.vitals.health).then_some(origin)
    }
}
impl Life {
    pub(super) fn waves(&mut self, players: &[Observer]) {
        self.waves.contacts.clear();
        let mut impacts = Vec::new();
        let peaceful = self.rules.difficulty == Difficulty::Peaceful;
        if peaceful {
            self.waves = Default::default();
        }
        for e in &mut self.entities {
            if matches!(
                e.body,
                Body::Shot {
                    kind: ShotKind::Fangs,
                    ..
                }
            ) {
                if peaceful || e.age >= 22 {
                    e.health = 0;
                } else if e.age == 8 && e.health > 0 {
                    impacts.push((e.at, Evoker));
                }
            }
        }
        let mut due = Vec::new();
        self.waves.queued.retain(|f| {
            if f.due == self.time {
                due.push((f.at, f.yaw));
            }
            f.due > self.time
        });
        for (at, yaw) in due {
            self.entity(
                at,
                Body::Shot {
                    kind: ShotKind::Fangs,
                    velocity: [0.; 3],
                },
                1,
            );
            self.entities.last_mut().unwrap().fleece = yaw;
        }
        impacts.extend(self.waves.roars.drain(..).map(|p| (p, Ravager)));
        for (at, source) in impacts {
            let hit = |feet: Point, radius, height| {
                if source == Ravager {
                    dist(at, feet) < 16.
                } else {
                    catches(at, feet, radius, height)
                }
            };
            for p in players
                .iter()
                .filter(|p| p.active && p.vulnerable && hit(p.feet, 0.3, 1.8))
            {
                self.waves.contacts.insert(p.owner, (self.time, source, at));
            }
            for e in &mut self.entities {
                let Some(m) = e.collision_body() else {
                    continue;
                };
                if e.health == 0
                    || matches!(
                        m.kind,
                        Ravager | Evoker | Illusioner | Vex | Vindicator | Pillager | Witch
                    )
                    || !hit(e.at, m.radius(), m.height())
                {
                    continue;
                }
                let base = combat::creature_hit(&mut self.creature_recovery, e.id, self.time, 6);
                let damage = if source == Ravager {
                    self.alchemy.damage(e, e.physical_damage(base))
                } else {
                    self.alchemy.unarmored_damage(e, base)
                };
                e.health = e.health.saturating_sub(damage);
            }
        }
    }
    pub(super) fn summon(&mut self, w: &mut World, source: Mob, focus: brain::Focus) {
        let nearby = self
            .entities
            .iter()
            .filter(|e| {
                matches!(e.body, Body::Creature(Vex))
                    && e.health > 0
                    && dist(source.at, e.at) <= 16. * 16.
            })
            .count();
        let mut need = 3.min(8usize.saturating_sub(nearby));
        let seed = mix(self.next_id ^ source.id.rotate_left(19) ^ self.time);
        for offset in 0..25 {
            if need == 0 {
                break;
            }
            // Walk a permutation of the twenty-five candidate cells, skipping
            // blocked ones without aborting or overlapping other arrivals.
            let cell = (seed % 25 + offset * 7) % 25;
            let seed = mix(seed ^ offset);
            let [x, y, z] = source.at;
            let at = [
                x + (cell % 5) as f32 - 2.,
                y + 1.,
                z + (cell / 5) as f32 - 2.,
            ];
            if !terrain::fits(w, Mob::unowned(Vex, at, false), at)
                || self.entities.iter().any(|e| {
                    e.health > 0 && matches!(e.body, Body::Creature(Vex)) && dist(e.at, at) < 0.25
                })
            {
                continue;
            }
            need -= 1;
            self.entity(at, Body::Creature(Vex), Vex.max_hp());
            let id = self.next_id;
            let me = Mob {
                id,
                ..Mob::unowned(Vex, at, false)
            };
            let mut brain = Brain::new(me, self.time);
            brain.home = source.at;
            brain.wake_at = Some(self.time + 20 * (30 + (seed >> 16) % 90));
            match focus {
                brain::Focus::Player(owner) => {
                    brain.alarm = Some(brain::Alarm {
                        owner,
                        origin: at,
                        until: self.time + 300,
                    })
                }
                brain::Focus::Creature(target) => brain.defend = Some((target, self.time + 300)),
            }
            self.brains.insert(id, brain);
        }
    }
}
