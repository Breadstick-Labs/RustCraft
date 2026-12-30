//! A goat chooses a runway before lowering its head. The last step commits
//! to a direction, so dodging can expose a wall or a different victim.
use super::*;
use attention::Mark;
use brain::Focus;
mod leap;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(super) enum Run {
    Jump(leap::Arc),
    Prepare {
        focus: Focus,
        stage: Point,
        aim: Point,
        since: Option<u64>,
        expires: u64,
    },
    Charge {
        aim: Point,
        line: Point,
        start: u64,
        speed: f32,
    },
    Impact {
        owner: u64,
        when: u64,
        line: Point,
    },
}

impl Run {
    pub(super) fn signal(&self, now: u64) -> Option<(MobSignal, Point)> {
        let (tick, aim) = match *self {
            Self::Jump(arc) => return Some((MobSignal::Rest, above(arc.to, -0.9))),
            Self::Prepare {
                aim,
                since: Some(t),
                ..
            } => (now.checked_sub(t)?.min(19) as u8, aim),
            Self::Charge { aim, .. } => (20, aim),
            _ => return None,
        };
        Some((MobSignal::Draw(tick), above(aim, -0.9)))
    }
}

fn direction(origin: Point, goal: Point) -> Point {
    let dx = goal[0] - origin[0];
    let dz = goal[2] - origin[2];
    let d = dx.hypot(dz).max(0.001);
    [dx / d, 0., dz / d]
}

fn advance(p: Point, line: Point, amount: f32) -> Point {
    [p[0] + line[0] * amount, p[1], p[2] + line[2] * amount]
}

fn runway(w: &mut World, me: Mob, p: Point) -> bool {
    terrain::loaded_space(w, p, me.radius(), me.height())
        && terrain::floor_here(w, Mob { at: p, ..me }) == Some(p[1])
        && w.loaded_block(cell(p))
            .is_some_and(|b| !terrain::water(b) && b != Block::Lava)
        && terrain::fits(w, me, p)
}

fn start(w: &mut World, me: Mob, target: Mark, expires: u64) -> Option<Run> {
    let [x, y, z] = target.feet;
    let aim = [x.floor() + 0.5, y, z.floor() + 0.5];
    if !runway(w, me, aim) {
        return None;
    }
    let stage = [[1., 0., 0.], [-1., 0., 0.], [0., 0., 1.], [0., 0., -1.]]
        .into_iter()
        .filter_map(|line| {
            let mut last = None;
            for step in 1..=7 {
                let p = advance(aim, line, step as f32);
                if !runway(w, me, p) {
                    break;
                }
                if step >= 4 {
                    last = Some(p);
                }
            }
            last
        })
        .min_by(|a, b| dist(me.at, *a).total_cmp(&dist(me.at, *b)))?;
    Some(Run::Prepare {
        focus: target.focus,
        stage,
        aim,
        since: None,
        expires,
    })
}

fn targetable(m: &Mob) -> bool {
    !matches!(m.kind, Creature::Goat | Creature::Ghast) && !m.feigning()
}

impl Life {
    // Stands can be rammed but must stay out of the ordinary prey, panic
    // and social lists. Use one snapshot for every goat this tick.
    pub(super) fn ram_stands(
        &self,
        w: &World,
        players: &[Observer],
        mobs: &[(usize, Mob)],
    ) -> Vec<Mob> {
        if !self.rules.mob_griefing || !mobs.iter().any(|(_, m)| m.kind == Creature::Goat) {
            return Vec::new();
        }
        self.entities
            .iter()
            .filter(|e| {
                e.health > 0
                    && matches!(e.body, Body::Creature(Creature::ArmorStand))
                    && w.loaded_block(cell(e.at)).is_some()
            })
            .filter_map(|e| Mob::snapshot(e, &self.environment, false, self.time))
            .filter(|m| m.in_simulation_range(w, players))
            .collect()
    }
}

fn sees_stand(w: &mut World, me: Mob, mark: Mark) -> bool {
    terrain::loaded_sight(w, above(me.at, me.eye_height()), mark.eye)
}

fn acquire(w: &mut World, s: &Senses, difficulty: Difficulty, stands: &[Mob]) -> Option<Mark> {
    let range = 16f32.next_up();
    let player = if difficulty == Difficulty::Peaceful {
        None
    } else {
        s.visible_player(w, range, |p| p.vulnerable)
            .map(Mark::player)
    };
    player
        .into_iter()
        .chain(s.visible_mob(w, range, targetable).map(Mark::creature))
        .chain(
            stands
                .iter()
                .copied()
                .map(Mark::creature)
                .filter(|&m| dist(s.me.at, m.feet) <= 16. * 16. && sees_stand(w, s.me, m)),
        )
        .min_by(|a, b| dist(s.me.at, a.feet).total_cmp(&dist(s.me.at, b.feet)))
}

fn touches(me: Mob, feet: Point) -> bool {
    feet[1] < me.at[1] + me.height()
        && feet[1] + 1.8 > me.at[1]
        && [0, 2]
            .into_iter()
            .all(|i| (feet[i] - me.at[i]).abs() < me.radius() + 0.3)
}

fn collision(s: &Senses, me: Mob, difficulty: Difficulty, stands: &[Mob]) -> Option<Mark> {
    let players = s
        .players
        .iter()
        .copied()
        .filter(|p| {
            difficulty != Difficulty::Peaceful && p.active && p.vulnerable && touches(me, p.feet)
        })
        .map(Mark::player);
    let creatures = s
        .neighbors()
        .chain(stands.iter().copied())
        .filter(|m| targetable(m) && me.overlaps(*m))
        .map(Mark::creature);
    players
        .chain(creatures)
        .min_by(|a, b| dist(me.at, a.feet).total_cmp(&dist(me.at, b.feet)))
}

fn hard_surface(b: Block) -> bool {
    matches!(
        b,
        Block::Stone
            | Block::PackedIce
            | Block::CoalOre
            | Block::IronOre
            | Block::CopperOre
            | Block::EmeraldOre
    ) || b.launch_id() == 17 && !b.nether_wood()
}

fn snap(w: &World, e: &mut Entity, me: Mob, line: Point, actions: &mut Vec<Action>) {
    if me.young || e.form.horns() == form::Horns::None {
        return;
    }
    let front = advance(e.at, line, me.radius() + 0.2);
    if ![front, above(front, 1.)]
        .into_iter()
        .any(|p| w.loaded_block(cell(p)).is_some_and(hard_surface))
    {
        return;
    }
    // Both horns from the same adult have the same voice.
    let call = usize::from(e.form.voice() != 0) * 4 + (mix(e.id) & 3) as usize;
    let horns = match e.form.horns() {
        form::Horns::Both if mix(e.id) & 256 == 0 => form::Horns::Left,
        form::Horns::Both => form::Horns::Right,
        _ => form::Horns::None,
    };
    e.set_horns(horns);
    actions.push(Action::Drop(e.at, GoatHorn::ALL[call].stack()));
}

pub(super) fn ram_impulse(source: Mob, victim: Point) -> Point {
    let line = direction(source.at, victim);
    let force = if source.young { 0.65 } else { 1.5 };
    [line[0] * force, 0.4, line[2] * force]
}

impl Brain {
    fn finish_run(&mut self, e: &Entity, now: u64, completed: bool) {
        let (min, span) = if e.form.voice() != 0 {
            (100, 201)
        } else {
            (600, 5401)
        };
        self.next_attack = now
            + min
            + if completed {
                mix(e.id ^ now.rotate_left(31)) % span
            } else {
                0
            };
        self.next_thought = now;
        self.plan = Plan::wait(Goal::Rest, e.at).until(now + 1);
        self.navigation.clear_route();
    }

    pub(super) fn goat_step(
        &mut self,
        w: &mut World,
        e: &mut Entity,
        s: &Senses,
        (pace, difficulty, stands): (f32, Difficulty, &[Mob]),
        actions: &mut Vec<Action>,
        searches: &mut u8,
    ) -> bool {
        if matches!(self.goat.as_deref(), Some(Run::Impact { .. })) {
            self.goat = None;
        }
        if matches!(self.goat.as_deref(), Some(Run::Jump(_))) {
            return self.vault(w, e, s);
        }
        if self.goat.is_none() && s.now < self.next_attack {
            if s.now >= self.next_blink {
                return self.vault(w, e, s);
            }
            return false;
        }
        if self.alarm.is_some()
            || s.lead.is_some()
            || s.mate.is_some()
            || self.navigation.recoil.is_some()
            || s.visible_player(w, 10., |p| p.holds(296)).is_some()
        {
            if self.goat.take().is_some() {
                self.finish_run(e, s.now, false);
            }
            return false;
        }
        let Some(run) = self.goat.take().map(|g| *g).or_else(|| {
            let Some(m) = acquire(w, s, difficulty, stands) else {
                self.next_attack = s.now + 10;
                return None;
            };
            start(w, s.me, m, s.now + 160).or_else(|| {
                self.finish_run(e, s.now, false);
                None
            })
        }) else {
            return false;
        };
        self.next_thought = s.now;
        match run {
            Run::Prepare {
                focus,
                stage,
                aim,
                since,
                expires,
            } => {
                let mark = Mark::within(s, focus, 24.)
                    .filter(|m| {
                        !(difficulty == Difficulty::Peaceful && matches!(m.focus, Focus::Player(_)))
                            && m.visible(w, s.me)
                    })
                    .or_else(|| {
                        let m = stands.iter().find(|m| Focus::Creature(m.id) == focus)?;
                        let mark = Mark::creature(*m);
                        (dist(s.me.at, m.at) <= 24. * 24. && sees_stand(w, s.me, mark))
                            .then_some(mark)
                    });
                let Some(mark) = mark.filter(|_| s.now < expires) else {
                    self.finish_run(e, s.now, false);
                    return false;
                };
                if cell(mark.feet) != cell(aim) {
                    self.goat = start(w, s.me, mark, expires).map(Box::new);
                    if self.goat.is_none() {
                        self.finish_run(e, s.now, false);
                    }
                    return true;
                }
                if dist(e.at, stage) > 0.25 * 0.25 {
                    self.plan = Plan::go(Goal::Investigate, stage, 0.2)
                        .within(0.16)
                        .until(s.now + 1);
                    self.navigation.advance(w, e, s, self.plan, pace, searches);
                    self.goat = Some(Box::new(Run::Prepare {
                        focus,
                        stage,
                        aim,
                        since: None,
                        expires,
                    }));
                } else if !runway(w, s.me, e.at) {
                    self.finish_run(e, s.now, false);
                    return false;
                } else {
                    self.plan = Plan::wait(Goal::Rest, e.at).until(s.now + 1);
                    self.navigation.clear_route();
                    let t = since.unwrap_or(s.now);
                    self.goat = Some(Box::new(if s.now.saturating_sub(t) >= 20 {
                        Run::Charge {
                            aim,
                            line: direction(e.at, aim),
                            start: s.now,
                            speed: 0.,
                        }
                    } else {
                        Run::Prepare {
                            focus,
                            stage,
                            aim,
                            since: Some(t),
                            expires,
                        }
                    }));
                }
            }
            Run::Charge {
                aim,
                line,
                start,
                speed,
            } => {
                if s.now.saturating_sub(start) > 30 || !line.into_iter().all(|x| x.abs() <= 1.) {
                    self.finish_run(e, s.now, true);
                    return false;
                }
                if s.now <= start + 1 {
                    self.goat = Some(Box::new(run));
                    return true;
                }
                let speed = (0.36 + speed * 0.546).clamp(0., 0.8);
                for _ in 0..5 {
                    let p = advance(e.at, line, speed / 5.);
                    if !runway(w, s.me, p) {
                        snap(w, e, s.me, line, actions);
                        self.finish_run(e, s.now, true);
                        return true;
                    }
                    e.at = p;
                    let me = Mob { at: p, ..s.me };
                    if let Some(hit) = collision(s, me, difficulty, stands) {
                        self.release = Some((s.now, above(hit.eye, -1.62)));
                        self.finish_run(e, s.now, true);
                        match hit.focus {
                            Focus::Player(owner) => {
                                self.goat = Some(Box::new(Run::Impact {
                                    owner,
                                    when: s.now,
                                    line,
                                }))
                            }
                            Focus::Creature(id) => actions.push(Action::Strike(id, me)),
                        }
                        return true;
                    }
                    if (p[0] - aim[0]) * line[0] + (p[2] - aim[2]) * line[2] > 1.25 {
                        self.finish_run(e, s.now, true);
                        return true;
                    }
                }
                self.goat = Some(Box::new(Run::Charge {
                    aim,
                    line,
                    start,
                    speed,
                }));
            }
            Run::Impact { .. } | Run::Jump(_) => unreachable!(),
        }
        true
    }

    pub(super) fn receive_ram(&mut self, e: &Entity, source: Mob) {
        if matches!(self.kind, Creature::Shulker | Creature::IronGolem) || e.creaking_frozen() {
            return;
        }
        self.navigation.recoil = Some(ram_impulse(source, e.at));
    }

    pub(in crate::life) fn ram_contact(
        &mut self,
        e: &Entity,
        a: &mut Explorer,
        feet: Point,
        now: u64,
        difficulty: Difficulty,
    ) -> Option<Point> {
        let Run::Impact { owner, when, line } = **self.goat.as_ref()? else {
            return None;
        };
        if owner != a.owner
            || when != now
            || difficulty == Difficulty::Peaceful
            || !touches(e.collision_body()?, feet)
        {
            return None;
        }
        self.goat = None;
        let young = matches!(e.body, Body::Young(_));
        let raw = arrows::flight::scaled(if young { 1 } else { 2 }, difficulty);
        let blocked = a.guard_against(now, line, raw, Combatant::Mob(e.id));
        if !blocked && !a.apply_hit(raw, 0, true) {
            return None;
        }
        if !blocked {
            a.attacked_by(Combatant::Mob(e.id));
        }
        let scale = a.gear.knockback_scale() * if blocked { 0.5 } else { 1. };
        let force = if young { 9. } else { 20. };
        Some([
            line[0] * force * scale,
            12. * scale,
            line[2] * force * scale,
        ])
    }
}
