//! Bow control runs once per active tick. Navigation and aim have separate
//! targets, so stepping sideways cannot pull a shot off its intended line.
use super::*;

const DRAW: u8 = crate::life::signals::BOW_DRAW_TICKS;
const MEMORY: u64 = 60;
const REACH: f32 = 16.;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(in crate::life::wildlife) struct Bow {
    focus: Focus,
    last: Point,
    seen: u64,
    updated: u64,
    visible: u16,
    draw: Option<u8>,
    turn: f32,
    gaze: Point,
    release: Option<(u64, Point)>,
    back: bool,
    clockwise: bool,
}

impl Bow {
    pub(in crate::life::wildlife) fn signal(&self, now: u64) -> Option<(MobSignal, Point)> {
        if self.updated != now {
            return None;
        }
        if let Some((tick, feet)) = self.release
            && let Some(age @ 0..=7) = now.checked_sub(tick)
        {
            return Some((MobSignal::Strike(age as u8), feet));
        }
        let action = self.draw.map_or(MobSignal::Rest, MobSignal::Draw);
        Some((action, self.gaze))
    }

    fn approach(&mut self, s: &Senses, roll: u64) -> Plan {
        let me = s.me;
        let distance = dist(me.at, self.last);
        if self.visible < 20 || distance > 225. {
            // Ease into a pursuit, preserving speed on brief loss of sight.
            let pace = if self.visible == 0 {
                0.138
            } else {
                0.138 * (1. - 0.68_f32.powi(i32::from(self.visible.min(16))))
            };
            return Plan::go(Goal::Pursue, self.last, pace).within(0.75);
        }
        if self.visible.is_multiple_of(20) && self.visible > 20 {
            if roll % 10 < 3 {
                self.clockwise = !self.clockwise;
            }
            if (roll >> 16) % 10 < 3 {
                self.back = !self.back;
            }
        }
        if distance < 225. * 0.25 {
            self.back = true;
        }
        if distance > 225. * 0.75 {
            self.back = false;
        }
        let [x, y, z] = me.at;
        let dx = self.last[0] - x;
        let dz = self.last[2] - z;
        let len = dx.hypot(dz).max(0.01);
        let side = if self.clockwise { 1. } else { -1. };
        let forward = if self.back { -1. } else { 1. };
        Plan::go(
            Goal::Skirmish,
            [
                x + 2. * (forward * dx + side * dz) / len,
                y,
                z + 2. * (forward * dz - side * dx) / len,
            ],
            0.106,
        )
    }
}

#[derive(Clone, Copy)]
struct Mark {
    focus: Focus,
    feet: Point,
    eye: Point,
    height: f32,
}

impl Mark {
    fn player(p: Observer) -> Self {
        Self {
            focus: Focus::Player(p.owner),
            feet: p.feet,
            eye: p.eye,
            height: 1.8,
        }
    }
    fn creature(m: Mob) -> Self {
        Self {
            focus: Focus::Creature(m.id),
            feet: m.at,
            eye: above(m.at, m.eye_height()),
            height: m.height(),
        }
    }
    fn find(s: &Senses, focus: Focus) -> Option<Self> {
        match focus {
            Focus::Player(owner) => s.player(owner).filter(|p| p.vulnerable).map(Self::player),
            Focus::Creature(id) => s.neighbors().find(|m| m.id == id).map(Self::creature),
        }
        .filter(|m| dist(s.me.at, m.feet) <= REACH * REACH)
    }
    fn visible(self, w: &mut World, me: Mob) -> bool {
        terrain::archer_sight(w, above(me.at, me.eye_height()), self.eye)
    }
}

impl Brain {
    fn acquire(&self, w: &mut World, s: &Senses) -> Option<Mark> {
        let me = s.me;
        let players = s.players.iter().copied().filter(|p| {
            let disguise = if me.kind.head_item() == Some(p.helmet) {
                0.5
            } else {
                1.
            };
            p.active
                && p.vulnerable
                && dist(me.at, p.feet) <= (REACH * disguise * p.archer_visibility).max(2.).powi(2)
        });
        players
            .map(Mark::player)
            .filter(|m| m.visible(w, me))
            .min_by(|a, b| {
                let id = |m: &Mark| match m.focus {
                    Focus::Player(id) => id,
                    _ => u64::MAX,
                };
                dist(me.at, a.feet)
                    .total_cmp(&dist(me.at, b.feet))
                    .then(id(a).cmp(&id(b)))
            })
            .or_else(|| {
                s.closest(REACH, |m| {
                    m.kind == Creature::Turtle
                        && m.young
                        && !water(at(w, cell(m.at)))
                        && Mark::creature(*m).visible(w, me)
                })
                .map(Mark::creature)
            })
    }

    pub(in crate::life::wildlife) fn archery(
        &mut self,
        w: &mut World,
        s: &Senses,
        difficulty: Difficulty,
        actions: &mut Vec<Action>,
    ) -> Plan {
        let me = s.me;
        let now = s.now;
        let roll = s.draw(w);
        let refuge = if s.sunny { self.refuge(w, s) } else { None };
        if let Some(plan) = refuge
            && plan.destination != me.at
        {
            self.bow = None;
            return plan;
        }
        if let Some(wolf) = s.visible_kind(w, 6., Creature::Wolf) {
            self.bow = None;
            return Plan::escape(me, wolf.at, 0.15);
        }
        // Ignore inactive time. A saved draw continues one tick at a time,
        // and a disconnected or defeated target cannot transfer its charge.
        let previous = self
            .bow
            .take()
            .filter(|b| b.updated.checked_add(1) == Some(now));
        let revenge = self
            .alarm
            .map(|a| Focus::Player(a.owner))
            .or_else(|| {
                self.defend
                    .filter(|&(_, end)| end >= now)
                    .map(|(id, _)| Focus::Creature(id))
            })
            .and_then(|f| Mark::find(s, f))
            .filter(|m| m.visible(w, me));
        let current = previous
            .as_ref()
            .filter(|b| now.saturating_sub(b.seen) <= MEMORY)
            .and_then(|b| Mark::find(s, b.focus));
        let Some(mark) = revenge.or(current).or_else(|| self.acquire(w, s)) else {
            return refuge.unwrap_or_else(|| self.roam(w, s, 0.048, 15.));
        };
        // Carry the old bearing across a target switch. At rest the last
        // path heading gives a stable initial direction.
        let heading = previous.as_ref().map_or_else(
            || {
                let [x, _, z] = self.plan.destination;
                (x - me.at[0]).atan2(z - me.at[2])
            },
            |b| b.turn,
        );
        let mut bow = previous
            .filter(|b| b.focus == mark.focus)
            .unwrap_or_else(|| {
                Box::new(Bow {
                    focus: mark.focus,
                    last: mark.feet,
                    seen: now,
                    updated: now,
                    visible: 0,
                    release: None,
                    gaze: mark.feet,
                    draw: None,
                    turn: heading,
                    back: false,
                    clockwise: false,
                })
            });
        bow.updated = now;
        let visible = mark.visible(w, me);
        if visible {
            bow.seen = now;
            bow.visible = bow.visible.saturating_add(1);
            bow.last = mark.feet;
        } else {
            bow.visible = 0;
        }
        let start = above(me.at, me.eye_height() - 0.1);
        let dx = bow.last[0] - start[0];
        let dz = bow.last[2] - start[2];
        let desired = dx.atan2(dz);
        let delta = (desired - bow.turn).sin().atan2((desired - bow.turn).cos());
        let limit = 30_f32.to_radians();
        bow.turn += delta.clamp(-limit, limit);
        let aligned = delta.abs() <= limit;
        bow.gaze = if aligned {
            bow.last
        } else {
            let radius = dx.hypot(dz);
            [
                start[0] + radius * bow.turn.sin(),
                bow.last[1],
                start[2] + radius * bow.turn.cos(),
            ]
        };
        if let Some(ticks) = &mut bow.draw {
            *ticks = ticks.saturating_add(1).min(DRAW);
            if *ticks == DRAW && visible && aligned {
                let target = above(mark.feet, mark.height / 3.);
                let velocity = launch(start, target, difficulty, roll);
                actions.push(Action::Missile(start, velocity, true, me.id));
                bow.release = Some((now, mark.feet));
                self.next_attack = now + if me.kind == Creature::Bogged { 70 } else { 40 }
                    - if difficulty == Difficulty::Hard {
                        20
                    } else {
                        0
                    };
                bow.draw = None;
            }
        } else if visible && now >= self.next_attack {
            bow.draw = Some(0);
        }
        let plan = refuge
            .unwrap_or_else(|| bow.approach(s, roll))
            .target(mark.focus);
        self.bow = Some(bow);
        plan
    }
}

fn launch(start: Point, target: Point, difficulty: Difficulty, roll: u64) -> Point {
    let mut line: Point = std::array::from_fn(|i| target[i] - start[i]);
    line[1] += 0.2 * line[0].hypot(line[2]);
    let len = dist(line, [0.; 3]).sqrt().max(0.001);
    let spread = 0.0172275
        * match difficulty {
            Difficulty::Hard => 2.,
            Difficulty::Normal => 6.,
            _ => 10.,
        };
    std::array::from_fn(|i| {
        // Each axis gets an independent symmetric triangular error.
        let bits = mix(roll ^ 0xb077_0000 ^ i as u64);
        let error = ((bits as u32) as f32 - (bits >> 32) as f32) / u32::MAX as f32;
        1.6 * (line[i] / len + spread * error)
    })
}
