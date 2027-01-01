//! The central head steers. Each flank has its own remembered target,
//! search interval and idle pressure, even across a chunk reload.
use super::*;
use Creature::*;
use attention::Mark;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Head {
    focus: Option<Focus>,
    due: u64,
    pressure: u8,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(in crate::life::wildlife) struct Crown {
    main: Head,
    sides: [Head; 2],
    updated: u64,
    gaze: Option<Point>,
    health: u16,
    break_at: Option<u64>,
}
impl Crown {
    pub(in crate::life::wildlife) fn targets(&self) -> impl Iterator<Item = Focus> + '_ {
        std::iter::once(&self.main)
            .chain(&self.sides)
            .filter_map(|head| head.focus)
    }

    pub(in crate::life::wildlife) fn signal(&self, now: u64) -> Option<(MobSignal, Point)> {
        if self.updated != now {
            return None;
        }
        let remaining = self.main.due.saturating_sub(now);
        Some((
            if remaining <= 20 {
                MobSignal::Draw(20 - remaining as u8)
            } else {
                MobSignal::Follow
            },
            self.gaze?,
        ))
    }
}

fn acquire(
    w: &mut World,
    s: &Senses,
    focus: Option<Focus>,
    range: f32,
    skip: &[Focus],
) -> Option<Mark> {
    let living = |m: Mob| m.kind != Ghast && !splash::conditions::undead(m.kind);
    if let Some(f) = focus
        && let Some(m) = Mark::within(s, f, range)
        && (matches!(f, Focus::Player(_))
            || s.neighbors()
                .any(|n| f == Focus::Creature(n.id) && living(n)))
        && m.visible(w, s.me)
    {
        return Some(m);
    }
    let mut nearest = |skip: &[Focus]| {
        let player = attention::nearest(s, range, |p| {
            p.vulnerable
                && !skip.contains(&Focus::Player(p.owner))
                && Mark::player(p).visible(w, s.me)
        })
        .map(Mark::player);
        let mob = s
            .closest(range, |m| {
                living(*m)
                    && !skip.contains(&Focus::Creature(m.id))
                    && Mark::creature(*m).visible(w, s.me)
            })
            .map(Mark::creature);
        player
            .into_iter()
            .chain(mob)
            .min_by(|a, b| dist(s.me.at, a.feet).total_cmp(&dist(s.me.at, b.feet)))
    };
    nearest(skip).or_else(|| (!skip.is_empty()).then(|| nearest(&[])).flatten())
}

fn fire(actions: &mut Vec<Action>, id: u64, from: Point, target: Point, blue: bool) {
    let scale = 0.1 / dist(from, target).sqrt().max(0.001);
    let v = std::array::from_fn(|i| (target[i] - from[i]) * scale);
    actions.push(Action::Shot(
        from,
        v,
        if blue {
            ShotKind::BlueSkull
        } else {
            ShotKind::Skull
        },
        id,
    ));
}
fn aim(m: Mark) -> Point {
    above(m.feet, (m.eye[1] - m.feet[1]) * 0.5)
}
impl Brain {
    pub(in crate::life::wildlife) fn bombard(
        &mut self,
        w: &mut World,
        s: &Senses,
        e: &mut Entity,
        difficulty: Difficulty,
        actions: &mut Vec<Action>,
    ) -> Plan {
        let me = s.me;
        let now = s.now;
        let rest = Plan::wait(Goal::Rest, me.at);
        let ticks = e.form.spawn_ticks();
        if ticks != 0 {
            if ticks == 1 {
                // Keep immunity through the blast. Resolution drops the shield.
                actions.push(Action::Awaken(e.id, cell(above(me.at, me.eye_height()))));
            } else {
                let spawn_ticks = ticks - 1;
                e.form = Form::Wither { spawn_ticks };
                if spawn_ticks.is_multiple_of(10) {
                    e.health = e.health.saturating_add(10).min(Wither.max_hp());
                }
            }
            return rest;
        }
        let c = self.crown.get_or_insert_with(Default::default);
        let roll = s.draw(w);
        if c.updated == 0 || c.updated.checked_add(1) != Some(now) {
            c.main = Head::default();
            c.sides = Default::default();
            c.break_at = None;
        }
        if e.health < c.health {
            c.break_at.get_or_insert(now + 19);
            for side in &mut c.sides {
                side.pressure = side.pressure.saturating_add(3);
            }
        }
        if c.break_at.is_some_and(|t| t <= now) {
            actions.push(Action::Sunder(cell(me.at), false));
            c.break_at = None;
        }
        if e.age.is_multiple_of(20) {
            e.health = e.health.saturating_add(1).min(Wither.max_hp());
        }
        c.health = e.health;
        c.updated = now;
        let main = acquire(w, s, c.main.focus, 40., &[]);
        let mut occupied = Vec::with_capacity(3);
        let mut plan = rest;
        let mut right = [1., 0.];
        if let Some(mark) = main {
            if c.main.focus != Some(mark.focus) {
                c.main.focus = Some(mark.focus);
                c.main.due = now + 40;
            }
            occupied.push(mark.focus);
            let gaze = above(mark.eye, -1.62);
            c.gaze = Some(gaze);
            let origin = above(me.at, 3.);
            if now >= c.main.due && terrain::archer_sight(w, origin, aim(mark)) {
                fire(actions, me.id, origin, aim(mark), roll.is_multiple_of(1000));
                self.release = Some((now, gaze));
                c.main.due = now + 40;
            }
            let dx = mark.feet[0] - me.at[0];
            let dz = mark.feet[2] - me.at[2];
            let length = dx.hypot(dz).max(0.001);
            right = [dz / length, -dx / length];
            let offset = (length - 2.5).max(0.) / length;
            let level = if e.health > 150 { 5. } else { 0. };
            plan = Plan::go(
                Goal::Skirmish,
                [
                    me.at[0] + dx * offset,
                    mark.feet[1] + level,
                    me.at[2] + dz * offset,
                ],
                0.25,
            )
            .target(mark.focus);
        } else {
            c.main = Head::default();
            c.gaze = None;
        }
        for (i, h) in c.sides.iter_mut().enumerate() {
            let seed = mix(roll ^ ((i as u64 + 1) << 60));
            let side = if i == 0 { 1.3 } else { -1.3 };
            let from = [
                me.at[0] + right[0] * side,
                me.at[1] + 2.2,
                me.at[2] + right[1] * side,
            ];
            if h.due > now {
                if let Some(f) = h.focus {
                    occupied.push(f);
                }
                continue;
            }
            h.due = now + 10 + seed % 10;
            h.pressure = h.pressure.saturating_add(1);
            if h.pressure > 15 && matches!(difficulty, Difficulty::Normal | Difficulty::Hard) {
                let mut target = from;
                for (j, v) in target.iter_mut().enumerate() {
                    *v += ((seed >> (j * 8)) & 255) as f32 / 12.8 - 10.;
                }
                fire(actions, me.id, from, target, true);
                h.pressure = 0;
            }
            if let Some(mark) = acquire(w, s, h.focus, 30., &occupied) {
                if h.focus == Some(mark.focus) && terrain::archer_sight(w, from, aim(mark)) {
                    fire(actions, me.id, from, aim(mark), false);
                    h.due = now + 40 + seed % 20;
                    h.pressure = 0;
                }
                h.focus = Some(mark.focus);
                occupied.push(mark.focus);
            } else {
                h.focus = None;
            }
        }
        plan
    }
}
