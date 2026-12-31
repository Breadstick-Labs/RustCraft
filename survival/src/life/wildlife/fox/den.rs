//! Breeding confers trust, never ownership. Keep the identity of the
//! injured feeder separate from the ID space of the attacker.
use super::*;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(in crate::life::wildlife) struct Defense {
    feeder: u64,
    pub(in crate::life::wildlife) attacker: Focus,
    until: u64,
}

impl Life {
    /// Called after a player attack has passed friendly-fire and damage checks.
    pub fn defend_player(&mut self, feeder: u64, attacker: u64, at: Point) {
        if self.rules.pvp && feeder != attacker {
            self.warn_foxes(feeder, Focus::Player(attacker), at);
        }
    }

    pub(in crate::life::wildlife) fn warn_foxes(
        &mut self,
        feeder: u64,
        attacker: Focus,
        at: Point,
    ) {
        if self.families.trust.is_empty() || self.rules.difficulty == Difficulty::Peaceful {
            return;
        }
        let now = self.time;
        let night = self.night();
        let range = f32::from(Creature::Fox.species().follow_range);
        for e in &self.entities {
            if e.health == 0
                || !matches!(
                    e.body,
                    Body::Creature(Creature::Fox) | Body::Young(Creature::Fox)
                )
                || dist(e.at, at) > range * range
                || !self.families.trust.get(&e.id).is_some_and(|ids| {
                    ids.contains(&feeder)
                        && !matches!(attacker, Focus::Player(p) if ids.contains(&p))
                })
            {
                continue;
            }
            let Some(me) = Mob::snapshot(e, &self.environment, night, now) else {
                continue;
            };
            let b = self
                .brains
                .entry(e.id)
                .or_insert_with(|| Brain::new(me, now));
            b.fox_guard = Some(Box::new(Defense {
                feeder,
                attacker,
                until: now.saturating_add(100),
            }));
            b.next_thought = now;
        }
    }
}

fn opponent(m: Mob) -> bool {
    use Creature::*;
    !matches!(
        m.kind,
        Dolphin | Goat | IronGolem | Bee | Rabbit | Slime | MagmaCube | Hoglin | Zoglin
    )
}

impl Brain {
    pub(in crate::life::wildlife) fn defending(&self, id: u64) -> bool {
        self.fox_guard
            .as_ref()
            .is_some_and(|d| d.attacker == Focus::Creature(id))
    }

    pub(in crate::life::wildlife) fn fox_plan(
        &mut self,
        w: &mut World,
        s: &Senses,
        difficulty: Difficulty,
    ) -> Plan {
        if difficulty == Difficulty::Peaceful {
            // Neither flight nor a den alert targets a player on Peaceful.
            // Keep predators, food, leads and damage alarms in effect.
            self.fox_guard = None;
            return self.farm_animal(w, &Senses { players: &[], ..*s });
        }
        if let Some(d) = self.fox_guard.take() {
            let range = f32::from(s.me.kind.species().follow_range);
            if (1..=100).contains(&d.until.saturating_sub(s.now))
                && let Some(trusted) = s.trusted
                && trusted.contains(&d.feeder)
                && s.player(d.feeder).is_some_and(|p| {
                    !p.position_only && p.vulnerable && dist(p.feet, s.me.at) <= range * range
                })
            {
                let target = match d.attacker {
                    Focus::Creature(id) => s
                        .closest(range, |&m| m.id == id && opponent(m) && sees(w, s.me, m))
                        .map(|other| herd::chase(other, 0.21)),
                    Focus::Player(id) => s
                        .closest_player(range, |p| {
                            p.owner == id
                                && p.vulnerable
                                && !p.position_only
                                && !trusted.contains(&id)
                        })
                        .filter(|p| {
                            terrain::loaded_sight(w, above(s.me.at, s.me.eye_height()), p.eye)
                        })
                        .map(|p| {
                            Plan::go(Goal::Pursue, p.feet, 0.21)
                                .within(0.9)
                                .target(d.attacker)
                        }),
                };
                if let Some(plan) = target {
                    self.fox_guard = Some(d);
                    return plan.until(s.now + 1);
                }
            }
        }
        self.farm_animal(w, s)
    }

    pub(in crate::life::wildlife) fn stop_fox_pvp(&mut self) {
        if self
            .fox_guard
            .as_ref()
            .is_some_and(|d| matches!(d.attacker, Focus::Player(_)))
        {
            self.fox_guard = None;
            self.next_thought = 0;
        }
    }

    pub(in crate::life::wildlife) fn fox_den(&self, w: &mut World, s: &Senses) -> Option<Plan> {
        let me = s.me;
        if self.navigation.recoil.is_some()
            || !grounded(w, me)
            || !w
                .loaded_cell(cell(me.at))
                .is_some_and(|b| !b.is_fluid() && b != Block::PowderSnow)
        {
            return None;
        }
        // A wall blocks a chase, but does not hush the visitor behind it.
        if s.players.iter().any(|p| {
            p.feet[1] < me.at[1] + me.height() + 6.
                && p.feet[1] + p.height > me.at[1] - 6.
                && wary_of(s, p, 12.)
        }) || s
            .closest(12., |m| {
                (me.at[1] - m.at[1]).abs() <= 6. && m.kind != Creature::Fox && m.owner.is_none()
            })
            .is_some()
        {
            return None;
        }
        if s.sunny {
            if shade(w, me.at) {
                // Roll once on reaching cover. A finite deadline keeps the
                // initial 0..69 half-rate checks across saves. After that
                // sleep has no fixed end, but we recheck safety every tick.
                let rest = Plan::wait(Goal::Shelter, me.at);
                let settled = if self.plan.goal == Goal::Shelter && self.plan.speed == 0. {
                    self.plan.until
                } else {
                    s.now.saturating_add((s.draw(w) % 70) * 2)
                };
                return Some(if (1..=138).contains(&settled.saturating_sub(s.now)) {
                    rest.until(settled)
                } else {
                    rest
                });
            }
            if self.plan.goal == Goal::Shelter
                && self.plan.speed > 0.
                && self.plan.until > s.now
                && shade(w, self.plan.destination)
            {
                return Some(self.plan);
            }
            // Probe a few nearby, already loaded, level sites periodically.
            // Navigation still decides whether a fox can enter one.
            if self.plan.goal == Goal::Rest || s.now.wrapping_add(me.id) % 50 < 4 {
                let [x, y, z] = cell(me.at);
                let draw = s.draw(w);
                for n in 0..10 {
                    let offset = mix(draw ^ n);
                    let mut site = center([
                        x + (offset % 11) as i32 - 5,
                        y,
                        z + ((offset / 11) % 11) as i32 - 5,
                    ]);
                    site[1] = me.at[1];
                    if shade(w, site)
                        && terrain::fits_read(w, me, site, Loaded)
                        && grounded(w, Mob { at: site, ..me })
                        && terrain::loaded_sight(
                            w,
                            above(me.at, me.eye_height()),
                            above(site, me.eye_height()),
                        )
                    {
                        return Some(
                            Plan::go(Goal::Shelter, site, 0.12)
                                .within(0.3)
                                .until(s.now + 80),
                        );
                    }
                }
            }
        }
        if self.plan.goal == Goal::Sit && self.plan.until > s.now {
            return Some(self.plan);
        }
        let roll = s.draw(w);
        roll.is_multiple_of(50).then(|| {
            Plan::wait(Goal::Sit, me.at).until(s.now + (2 + roll / 50 % 3) * (80 + roll / 150 % 20))
        })
    }
}

pub(in crate::life::wildlife) fn stranger(s: &Senses, p: &Observer) -> bool {
    wary_of(s, p, 16.)
}

fn wary_of(s: &Senses, p: &Observer, range: f32) -> bool {
    p.active
        && p.vulnerable
        && !p.quiet
        && p.sleep.is_none()
        && !p.position_only
        && !s.trusted.is_some_and(|owners| owners.contains(&p.owner))
        && dist(s.me.at, p.feet) <= attention::detection_range(s.me, p, range).powi(2)
}

// Sky level 15 requires an unobstructed shaft. Local torches must not
// wake a fox or illuminate a site beyond the stream boundary.
fn shade(w: &mut World, at: Point) -> bool {
    let p = cell(at);
    w.loaded_cell(p).is_some() && !crate::environment::receives_direct_sky(w, p, false)
}
