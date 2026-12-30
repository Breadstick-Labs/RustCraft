//! A fox picks its quarry by coat, then commits to a direction at takeoff.
//! The prey can move out from under it during the leap.
use super::*;
use brain::Focus;
use terrain::TerrainRead::Loaded;

mod den;
pub(super) use den::{Defense, stranger};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) enum Hunt {
    Stalk,
    Crouch(u8),
    Pounce { velocity: Point, age: u8, hit: bool },
    Buried(u8),
}

impl Hunt {
    // Reuse the 21 draw positions. Both ages share the same body rotation.
    pub(super) fn pose(&self) -> Option<u8> {
        match *self {
            Self::Stalk => None,
            Self::Crouch(t) => Some(t.min(24) / 4),
            Self::Pounce { age, .. } => Some(7 + age.min(20) * 12 / 20),
            Self::Buried(_) => Some(20),
        }
    }
}

fn fish(m: Mob) -> bool {
    matches!(
        m.kind,
        Creature::Cod | Creature::Salmon | Creature::TropicalFish
    )
}

fn land(w: &World, m: Mob) -> bool {
    matches!(m.kind, Creature::Chicken | Creature::Rabbit)
        || m.kind == Creature::Turtle
            && m.young
            && w.loaded_block(cell(m.at)).is_some_and(|b| !b.is_water())
}

pub(super) fn sees(w: &mut World, me: Mob, other: Mob) -> bool {
    terrain::loaded_sight(
        w,
        above(me.at, me.eye_height()),
        above(other.at, other.eye_height()),
    )
}

pub(super) fn prey(w: &mut World, s: &Senses) -> Option<Mob> {
    let snow = s.me.form.coat() == 1;
    [snow, !snow].into_iter().find_map(|water| {
        s.closest(f32::from(s.me.kind.species().follow_range), |&m| {
            let edible = if water { fish(m) } else { land(w, m) };
            edible && sees(w, s.me, m)
        })
    })
}

fn grounded(w: &mut World, me: Mob) -> bool {
    let y = me.at[1];
    terrain::surface_contact_read(w, me.at, me.radius(), y - 0.001, y + 0.001, Loaded).is_some()
}

// Check both the overhead corridor and the actual arc. Sampling the width
// of a kit at every eighth of a block also catches fences and low ceilings.
fn launch(w: &mut World, mut me: Mob, prey: Point) -> Option<Point> {
    let dx = prey[0] - me.at[0];
    let dz = prey[2] - me.at[2];
    let d = dx.hypot(dz);
    if d < 2. || !grounded(w, me) {
        return None;
    }
    for level in 1..=3 {
        let from = above(me.at, level as f32);
        let to = [prey[0], from[1], prey[2]];
        if !terrain::loaded_sight(w, from, to) {
            return None;
        }
    }
    let velocity = [0.8 * dx / d, 0.9 - 0.08 * 0.98, 0.8 * dz / d];
    let mut motion = velocity;
    for age in 0..30 {
        if fly(w, &mut me, &mut motion, age)? {
            return Some(velocity);
        }
    }
    None
}

// None means the trajectory is blocked. The ordinary controller takes
// over, including gravity on a changed or unloaded landing.
fn fly(w: &mut World, me: &mut Mob, velocity: &mut Point, age: u8) -> Option<bool> {
    let from = me.at;
    for n in 1..=8 {
        let mut next: Point = std::array::from_fn(|i| from[i] + velocity[i] * (n as f32 / 8.));
        let mut landed = false;
        if velocity[1] < 0.
            && let Some((top, _)) =
                terrain::surface_contact_read(w, next, me.radius(), next[1], me.at[1], Loaded)
        {
            next[1] = top;
            landed = true;
        }
        if !terrain::fits_read(w, *me, next, Loaded) || w.loaded_block(cell(next))?.is_fluid() {
            return None;
        }
        me.at = next;
        if landed {
            return Some(true);
        }
    }
    let drag = if age == 0 { 0.546 } else { 0.91 };
    velocity[0] *= drag;
    velocity[1] = (velocity[1] - 0.08) * 0.98;
    velocity[2] *= drag;
    Some(false)
}

impl Brain {
    fn set_hunt(&mut self, hunt: Hunt) {
        **self.fox.get_or_insert_with(|| Box::new(hunt)) = hunt;
    }

    pub(super) fn stalk_prey(&mut self, w: &mut World, s: &Senses, plan: &mut Plan) {
        let Some(Focus::Creature(id)) = plan.focus else {
            self.fox = None;
            return;
        };
        if plan.goal != Goal::Pursue
            || s.lead.is_some()
            || self.navigation.recoil.is_some()
            || !s
                .neighbors()
                .any(|m| m.id == id && matches!(m.kind, Creature::Chicken | Creature::Rabbit))
        {
            self.fox = None;
            return;
        }
        let range = dist(s.me.at, plan.destination);
        if range > 36. {
            self.set_hunt(Hunt::Stalk);
            return;
        }
        // Only a stalk begun outside six blocks ends in a pounce.
        if self.plan.focus != plan.focus || range < 4. {
            self.fox = None;
            return;
        }
        let Some(hunt) = self.fox.as_deref_mut() else {
            return;
        };
        *hunt = match *hunt {
            Hunt::Stalk => Hunt::Crouch(1),
            Hunt::Crouch(n) if n < 26 => Hunt::Crouch(n + 1),
            _ => {
                let Some(velocity) = launch(w, s.me, plan.destination) else {
                    self.fox = None;
                    return;
                };
                // Aim past the landing, even if the animal ducks underneath.
                plan.destination = [
                    s.me.at[0] + 10. * velocity[0],
                    s.me.at[1],
                    s.me.at[2] + 10. * velocity[2],
                ];
                Hunt::Pounce {
                    velocity,
                    age: 0,
                    hit: false,
                }
            }
        };
        plan.speed = 0.;
    }

    pub(super) fn fox_motion(
        &mut self,
        w: &mut World,
        e: &mut Entity,
        s: &Senses,
        actions: &mut Vec<Action>,
    ) -> bool {
        let Some(hunt) = self.fox.as_deref().copied() else {
            return false;
        };
        if self.navigation.recoil.is_some() || s.lead.is_some() || self.alarm.is_some() {
            self.fox = None;
            return false;
        }
        match hunt {
            Hunt::Stalk | Hunt::Crouch(_) => return false,
            Hunt::Buried(n) => {
                if n <= 1 || !grounded(w, s.me) {
                    self.fox = None;
                    return false;
                }
                self.set_hunt(Hunt::Buried(n.min(42) - 1));
            }
            Hunt::Pounce {
                mut velocity,
                age,
                hit,
            } => {
                if age >= 30 || velocity.iter().any(|v| !v.is_finite() || v.abs() > 1.5) {
                    self.fox = None;
                    return false;
                }
                let mut body = s.me;
                let Some(landed) = fly(w, &mut body, &mut velocity, age) else {
                    self.fox = None;
                    return false;
                };
                self.attack(w, s, actions, false);
                let hit = hit || self.release.is_some_and(|(t, _)| t == s.now);
                e.at = body.at;
                if !landed {
                    self.set_hunt(Hunt::Pounce {
                        velocity,
                        age: age + 1,
                        hit,
                    });
                } else if !hit
                    && w.loaded_block(cell(e.at))
                        .and_then(Block::snow_layers)
                        .is_some()
                {
                    self.plan.focus = None;
                    self.set_hunt(Hunt::Buried(42));
                } else {
                    self.fox = None;
                }
            }
        }
        true
    }

    pub(super) fn fox_bite(
        &mut self,
        w: &mut World,
        s: &Senses,
        other: Mob,
        actions: &mut Vec<Action>,
    ) {
        let jumping = matches!(self.fox.as_deref(), Some(Hunt::Pounce { .. }));
        let reaches = if jumping {
            dist(s.me.at, other.at) <= 4.
        } else {
            s.me.bite_reaches(other.at, other.height(), other.radius())
        };
        if self.plan.goal == Goal::Pursue
            && reaches
            && (fish(other) || land(w, other) || self.defending(other.id))
            && sees(w, s.me, other)
        {
            actions.push(Action::Strike(other.id, s.me));
            self.release = Some((s.now, above(other.at, other.eye_height() - 1.62)));
            self.next_attack = s.now + if jumping { 10 } else { 20 };
        }
    }
}
