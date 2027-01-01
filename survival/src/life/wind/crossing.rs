//! A charge belongs to one world at a time. End the local sweep at an
//! intact field, then install it only after all active layers have moved.
use super::*;
use crate::travel::Dimension;
use rustcraft_voxel::portals;

const WIDTH: f32 = 0.3125;

/// After a transfer the shooter may be in a different world. Keep the
/// projectile's type, without interpreting a foreign creature ID locally.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(in crate::life) enum ReturnDelay {
    Two,
    One,
    Ready,
}

#[derive(Clone, Debug)]
pub(in crate::life) struct Departure {
    birth: ActorKey,
    field: [Cell; 6],
    from: Cell,
    dest: Dimension,
    seed: u64,
    end: Point,
    velocity: Point,
    age: u32,
    origin: Option<Origin>,
    deflected: Option<u64>,
}

/// A single pending charge, consumed at the receiving layer.
pub struct WindPassage(Departure);

fn along(field: &[Cell; 6]) -> usize {
    if field[0][0] == field[1][0] { 2 } else { 0 }
}

impl Flight {
    // Called only for an active, finite wind shot bounded by the usual
    // projectile speed check. A grazing contact includes the charge body.
    pub(in crate::life) fn wind_gate(
        &mut self,
        w: &World,
        e: &Entity,
        velocity: Point,
    ) -> Option<(Departure, Point)> {
        let dest = match Dimension::of(w) {
            Dimension::End => return None,
            Dimension::Overworld => Dimension::Nether,
            Dimension::Nether => Dimension::Overworld,
        };
        if e.at
            .iter()
            .any(|v| !v.is_finite() || v.abs() >= i32::MAX as f32)
        {
            return None;
        }
        let end: Point = std::array::from_fn(|i| e.at[i] + velocity[i]);
        let [xs, ys, zs] = std::array::from_fn(|i| {
            let (lo, hi) = if i == 1 {
                (0., WIDTH)
            } else {
                (WIDTH * 0.5, WIDTH * 0.5)
            };
            (e.at[i].min(end[i]) - lo).floor() as i32..=(e.at[i].max(end[i]) + hi).floor() as i32
        });
        let mut first = 1.;
        let mut gate = None;
        for x in xs {
            for z in zs.clone() {
                for y in ys.clone() {
                    let p = [x, y, z];
                    if w.loaded_block(p) != Some(Block::NetherPortal) {
                        continue;
                    }
                    let min = [x as f32 + 0.5, y as f32 - WIDTH, z as f32 + 0.5];
                    if let Some(t) =
                        combat::contact(e.at, velocity, min, 0.5 + WIDTH * 0.5, 1. + WIDTH)
                        && t <= first
                        && let Some(field) = portals::loaded_field_at(w, p)
                    {
                        first = t;
                        gate = Some((field, p));
                    }
                }
            }
        }
        use ReturnDelay::*;
        if let Some(Two | One) = self.crossed {
            self.crossed = Some(if gate.is_some() || matches!(self.crossed, Some(Two)) {
                One
            } else {
                Ready
            });
            return None;
        }
        let (field, from) = gate?;
        let passage = Departure {
            birth: e.identity(Dimension::of(w)),
            field,
            from,
            dest,
            seed: w.seed(),
            end,
            velocity,
            // Retiring the local shot skips the ordinary age step.
            age: e.age.saturating_add(1),
            origin: self.wind,
            deflected: self.deflected,
        };
        Some((passage, velocity.map(|v| v * first)))
    }
}

impl Life {
    /// Drain after player edits and streaming. A removed or unloaded source
    /// can no longer hand the projectile to another dimension.
    pub fn wind_passages(&mut self, w: &World) -> Vec<WindPassage> {
        self.wind_departures
            .drain(..)
            .filter(|d| {
                w.seed() == d.seed
                    && Dimension::of(w) != d.dest
                    && Dimension::of(w) != Dimension::End
                    && portals::loaded_field_at(w, d.from) == Some(d.field)
            })
            .map(WindPassage)
            .collect()
    }
}

impl WindPassage {
    pub fn destination(&self) -> Dimension {
        self.0.dest
    }

    /// Never create terrain, wake a gate, or apply an impact in the old
    /// world if the partner has gone away.
    pub fn arrive_loaded(self, life: &mut Life, w: &World) {
        let d = self.0;
        if Dimension::of(w) != d.dest || w.seed() != d.seed {
            return;
        }
        let Some(field) = life.loaded_partner(w, d.from) else {
            return;
        };
        let mut delta: Point = std::array::from_fn(|i| d.end[i] - d.field[0][i] as f32);
        let mut velocity = d.velocity;
        let axis = along(&field);
        if axis != along(&d.field) {
            delta.swap(0, 2);
            velocity = [-velocity[2], velocity[1], velocity[0]];
        }
        delta[1] = delta[1].clamp(0., 3. - WIDTH);
        delta[axis] = delta[axis].clamp(WIDTH * 0.5, 2. - WIDTH * 0.5);
        let mut at = std::array::from_fn(|i| field[0][i] as f32 + delta[i]);
        let normal = 2 - axis;
        // Fast shots may cross the whole plane. Never skip an adjacent
        // obstacle. Leave that contact to next tick's ordinary sweep.
        if !(0.0..1.).contains(&delta[normal])
            && (!(-1.0..2.).contains(&delta[normal])
                || w.loaded_block(cell(at)) != Some(Block::Air))
        {
            at[normal] = field[0][normal] as f32 + 0.5;
        }
        let Some(next) = life.next_handle() else {
            return;
        };
        if life.entities.iter().any(|e| e.id == next) {
            return;
        }
        life.entity(
            at,
            Body::Shot {
                kind: ShotKind::WindCharge,
                velocity,
            },
            1,
        );
        let e = life.entities.last_mut().expect("new charge");
        e.birth = Some(d.birth);
        e.age = d.age;
        let wind = d.origin.map(|origin| match origin {
            Origin::Hand { owner, .. } => Origin::Hand { owner, at },
            Origin::Dispenser => Origin::Dispenser,
        });
        life.arrow_flights.insert(
            e.id,
            Flight {
                wind,
                deflected: d.deflected,
                crossed: Some(ReturnDelay::Two),
                ..Flight::default()
            },
        );
    }
}
