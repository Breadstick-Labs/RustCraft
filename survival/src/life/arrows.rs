//! The live projectile owns damage. A lodged arrow keeps its impact vector
//! for the renderer, outside the lists of missiles and loose, merging stacks.
use super::*;
use rustcraft_voxel::{player::can_collect, shape};

pub(super) mod flight;
mod trident;
pub(super) use trident::Trident;

const LIFETIME: u32 = 60 * 20;
const SETTLE: u32 = 10;

/// Only a fresh hit supplies the basic shove. Ravagers resist both
/// components, including the extra impulse from a Punch arrow.
pub(super) fn push(kind: Creature, fresh: bool, punch: f32, gear: f32) -> f32 {
    let base = if fresh { 0.4 } else { 0. };
    let base = if kind.nautilus() { base * gear } else { base };
    let force = base + punch * gear;
    if kind == Creature::Ravager {
        force * 0.25
    } else {
        force
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Lodged {
    #[serde(deserialize_with = "Entity::restore_nested")]
    pub(super) arrow: Entity,
    pub(super) support: Cell,
    recoverable: bool,
    settled: u32,
}

impl Lodged {
    pub(super) fn valid(&self) -> bool {
        self.settled < LIFETIME
            && self.arrow.health == 1
            && (!self.recoverable || matches!(self.arrow.body, Body::Thrown { item: 262, .. }))
            && self.view().valid_for_play()
    }

    pub(super) fn view(&self) -> ActorView {
        let mut e = self.arrow.as_view();
        // Only the snapshot uses this byte. Zero means airborne, and
        // 255 keeps an old contact silent without wrapping the clock.
        e.set_arrow_impact(Some(self.settled.min(254) as u8));
        e
    }
}

pub(super) struct Contact {
    pub(super) fraction: f32,
    pub(super) at: Point,
    pub(super) support: Cell,
}

impl ShotKind {
    /// Thrown ice accelerates before moving. A trident uses the shaft order
    /// but loses much less momentum than a wooden shaft underwater.
    pub(super) fn step(self, mut v: Point, in_water: bool) -> (Point, Point) {
        match self {
            Self::WindCharge => (v, v),
            Self::Fangs => ([0.; 3], [0.; 3]),
            Self::SmallFireball
            | Self::Fireball
            | Self::Skull
            | Self::BlueSkull
            | Self::DragonFireball => {
                let speed = dist(v, [0.; 3]).sqrt();
                let drag = if self == Self::BlueSkull {
                    0.73
                } else if in_water {
                    0.8
                } else {
                    0.95
                };
                let next = v.map(|component| component * (1.0 + 0.1 / speed.max(0.001)) * drag);
                (next, next)
            }
            Self::IceBall | Self::Potion => {
                v[1] -= if self == Self::IceBall { 0.03 } else { 0.05 };
                let next = v.map(|x| x * if in_water { 0.8 } else { 0.99 });
                (next, next)
            }
            Self::Trident | Self::Spit => {
                let mut next = v.map(|x| x * 0.99);
                next[1] -= if self == Self::Spit { 0.06 } else { 0.05 };
                (v, next)
            }
        }
    }
}

impl ActorView {
    /// Studio's empty turntable has no blocks or actors in the flight path.
    /// Advance one unobstructed tick with the live integration order.
    #[cfg(feature = "studio")]
    pub fn stage_bow_step(&mut self) {
        let sample = &mut self.actor;
        if let Body::Missile { arrow, velocity } = &mut sample.body {
            let (delta, next) = if *arrow {
                (*velocity, flight::velocity_after_step(*velocity, false))
            } else {
                ShotKind::IceBall.step(*velocity, false)
            };
            sample.at = std::array::from_fn(|axis| sample.at[axis] + delta[axis]);
            *velocity = next;
            self.flight = self.flight.saturating_add(1);
        }
        if let Body::Shot { kind, velocity } = &mut sample.body {
            let (delta, next) = kind.step(*velocity, false);
            sample.at = std::array::from_fn(|axis| sample.at[axis] + delta[axis]);
            *velocity = next;
            self.flight = self.flight.saturating_add(1);
        }
    }

    pub fn projectile_sample(&self) -> Option<(Point, u32)> {
        self.actor.projectile_sample_at(self.flight)
    }

    pub fn arrow_sample(&self) -> Option<(Point, u32)> {
        self.actor.arrow_sample_at(self.flight)
    }

    /// Ticks since a block stopped this shaft, saturated at 254. The
    /// flight age is independent and still describes the final step.
    pub fn arrow_impact_age(&self) -> Option<u8> {
        if self.arrow_sample().is_some()
            || matches!(
                self.body,
                Body::Shot {
                    kind: ShotKind::Trident,
                    ..
                }
            )
        {
            self.lodged_ticks()
        } else {
            None
        }
    }
}

impl Entity {
    pub fn projectile_sample(&self) -> Option<(Point, u32)> {
        self.actor.projectile_sample_at(self.age)
    }

    pub fn arrow_sample(&self) -> Option<(Point, u32)> {
        self.actor.arrow_sample_at(self.age)
    }
}

impl Actor {
    fn projectile_sample_at(&self, elapsed: u32) -> Option<(Point, u32)> {
        match self.body {
            Body::Shot { velocity, .. } | Body::Missile { velocity, .. } => {
                Some((velocity, elapsed))
            }
            _ => self.arrow_sample_at(elapsed),
        }
    }

    /// Velocity and flight age stay fixed at the last sample after a hit.
    /// Clients can interpolate a shot without changing the entity format.
    fn arrow_sample_at(&self, elapsed: u32) -> Option<(Point, u32)> {
        match self.body {
            Body::Thrown {
                item: 262,
                velocity,
            }
            | Body::Missile {
                arrow: true,
                velocity,
            } => Some((velocity, elapsed)),
            _ => None,
        }
    }
}

impl Contact {
    /// Match sub-block edges as well as complete voxel faces.
    fn face(&self, w: &World, velocity: Point) -> Option<(usize, i32)> {
        let mut face = None;
        let mut nearest = f32::INFINITY;
        // Use the same conservative neighbor as a loaded sweep. A fence on
        // a seam can have a visible near face while its far side is unknown.
        if let Some(shape) = collision(self.support, |p| {
            Some(w.loaded_block(p).unwrap_or(Block::Stone))
        }) {
            for part in shape.parts() {
                let d: Point = std::array::from_fn(|i| (self.at[i] - self.support[i] as f32) * 16.);
                if (0..3)
                    .any(|i| d[i] < part.min[i] as f32 - 0.001 || d[i] > part.max[i] as f32 + 0.001)
                {
                    continue;
                }
                for i in 0..3 {
                    if velocity[i] == 0. {
                        continue;
                    }
                    let edge = if velocity[i] > 0. {
                        part.min[i]
                    } else {
                        part.max[i]
                    };
                    let gap = (d[i] - edge as f32).abs();
                    if gap < nearest {
                        nearest = gap;
                        face = Some((i, -velocity[i].signum() as i32));
                    }
                }
            }
        }
        face
    }

    /// Start a block burst a quarter block out from its impacted face.
    pub(super) fn wind_origin(&self, w: &World, velocity: Point) -> Point {
        let mut point = self.at;
        if let Some((axis, step)) = self.face(w, velocity) {
            point[axis] += 0.25 * step as f32;
        }
        point
    }

    /// Fire goes in the adjacent cell, even when the face is inset.
    pub(super) fn adjacent(&self, w: &World, velocity: Point) -> Option<Cell> {
        let (axis, step) = self.face(w, velocity)?;
        let mut p = self.support;
        p[axis] = p[axis].checked_add(step)?;
        Some(p)
    }

    pub(super) fn lodge(self, shot: &Entity, recoverable: bool) -> Lodged {
        Lodged {
            arrow: Entity {
                actor: Actor {
                    at: self.at,
                    ..shot.actor
                },
                // Keep the final flight sample continuous for clients.
                age: shot.age.saturating_add(1),
                ..shot.clone()
            },
            support: self.support,
            recoverable,
            settled: 0,
        }
    }
}

fn collision(p: Cell, mut get: impl FnMut(Cell) -> Option<Block>) -> Option<shape::Shape> {
    let block = get(p)?;
    let [x, y, z] = p;
    if block.launch_id() == 226 {
        // An arm can depend on the far side of a neighboring stair. A
        // dormant arrow must wait if any of those columns are unloaded.
        x.checked_add(2)?;
        x.checked_sub(2)?;
        z.checked_add(2)?;
        z.checked_sub(2)?;
        let mut complete = true;
        let bars = shape::resolve(block, p, true, |q| {
            get(q).unwrap_or_else(|| {
                complete = false;
                Block::Air
            })
        });
        return complete.then_some(bars);
    }
    let mut neighbors = [Block::Air; 4];
    if shape::connected(block) {
        for (neighbor, [dx, dz]) in neighbors.iter_mut().zip([[-1, 0], [1, 0], [0, -1], [0, 1]]) {
            *neighbor = get([x.checked_add(dx)?, y, z.checked_add(dz)?])?;
        }
    }
    Some(shape::at(block, neighbors, true))
}

/// Sweep the exact segment through the nearby collision boxes. The extra
/// row accounts for fences extending above the cell that supports them.
pub(super) fn contact(w: &mut World, start: Point, velocity: Point) -> Option<Contact> {
    sweep_blocks(w, start, velocity, SweepMode::Solid)
}

// Spit dissipates on contact with liquid or vegetation as well as solid
// faces. Sweep the whole segment so a fast drop cannot skip a narrow stream.
pub(super) fn spit_contact(w: &mut World, start: Point, velocity: Point) -> Option<Contact> {
    sweep_blocks(w, start, velocity, SweepMode::Spit)
}

// Do not generate a new column for a projected endpoint beyond a known
// wall. Treat an unknown face as a stop, then retire without a payload
// if that face wins the sweep against loaded blocks and bodies.
pub(super) fn loaded_contact(w: &mut World, start: Point, velocity: Point) -> Option<Contact> {
    sweep_blocks(w, start, velocity, SweepMode::Loaded)
}

enum SweepMode {
    Solid,
    Spit,
    Loaded,
}

fn sweep_blocks(w: &mut World, start: Point, velocity: Point, mode: SweepMode) -> Option<Contact> {
    // Air drag bounds terminal fall at 5 blocks/tick. Avoid unbounded
    // cell searches on invalid vectors from older or edited saves.
    if velocity.iter().any(|v| !v.is_finite() || v.abs() > 8.)
        || start
            .iter()
            .any(|v| !v.is_finite() || v.abs() >= i32::MAX as f32)
    {
        return None;
    }
    let end = std::array::from_fn(|i| start[i] + velocity[i]);
    let a = cell(start);
    let b = cell(end);
    let [xs, ys, zs] = std::array::from_fn(|i| a[i].min(b[i])..=a[i].max(b[i]));
    let mut nearest = None;
    for y in ys.start().saturating_sub(1)..=*ys.end() {
        for x in xs.clone() {
            for z in zs.clone() {
                let p = [x, y, z];
                let origin: Point = std::array::from_fn(|i| start[i] - p[i] as f32);
                if matches!(mode, SweepMode::Spit) && y >= *ys.start() && at(w, p) != Block::Air {
                    let face = shape::Bounds {
                        min: [0; 3],
                        max: [16; 3],
                    };
                    if let Some(t) = face.ray(origin.into(), velocity.into(), 1.)
                        && nearest
                            .as_ref()
                            .is_none_or(|hit: &Contact| t < hit.fraction)
                    {
                        nearest = Some(Contact {
                            fraction: t,
                            at: std::array::from_fn(|i| start[i] + velocity[i] * t),
                            support: p,
                        });
                    }
                    continue;
                }
                let Some(shape) = collision(p, |p| {
                    Some(match mode {
                        SweepMode::Loaded => w.loaded_block(p).unwrap_or(Block::Stone),
                        _ => at(w, p),
                    })
                }) else {
                    continue;
                };
                for bounds in shape.parts() {
                    if y < *ys.start() && bounds.max[1] <= 16 {
                        continue;
                    }
                    if let Some(t) = bounds.ray(origin.into(), velocity.into(), 1.)
                        && (t > 0.
                            || !(0..3).any(|i| {
                                velocity[i] < 0. && origin[i] <= bounds.min[i] as f32 / 16.
                                    || velocity[i] > 0. && origin[i] >= bounds.max[i] as f32 / 16.
                            }))
                        && nearest
                            .as_ref()
                            .is_none_or(|hit: &Contact| t < hit.fraction)
                    {
                        nearest = Some(Contact {
                            fraction: t,
                            at: std::array::from_fn(|i| start[i] + velocity[i] * t),
                            support: p,
                        });
                    }
                }
            }
        }
    }
    nearest
}

impl Life {
    pub(super) fn tick_lodged(&mut self, w: &World) {
        // A player contact belongs to exactly one live world step. If the
        // defender left before its turn, retire that shaft and its payload.
        if !self.arrow_flights.is_empty() {
            let mut live = std::collections::BTreeSet::new();
            for e in &mut self.entities {
                if (e.projectile_sample().is_none()
                    && !matches!(e.body, Body::ShulkerBullet { .. } | Body::Thrown { .. }))
                    || e.health == 0
                {
                    continue;
                }
                if self
                    .arrow_flights
                    .get(&e.id)
                    .is_some_and(|f| f.pending.is_some())
                {
                    if let Some(cast) = self.tridents.get_mut(&e.id) {
                        cast.rebound(e);
                    } else {
                        e.health = 0;
                    }
                    self.throwers.remove(&e.id);
                    self.drawn_arrows.remove(&e.id);
                    self.arrow_starts.remove(&e.id);
                    self.alchemy.payloads.remove(&e.id);
                    self.apiary.shooters.remove(&e.id);
                } else {
                    live.insert(e.id);
                }
            }
            self.arrow_flights.retain(|id, _| live.contains(id));
        }
        let mut released = Vec::new();
        self.lodged_arrows.retain_mut(|shot| {
            let e = &shot.arrow;
            shot.settled = shot.settled.saturating_add(1);
            if shot.settled >= 600
                && self
                    .alchemy
                    .payloads
                    .get(&e.id)
                    .is_some_and(|s| s.id == crate::alchemy::TIPPED)
            {
                self.alchemy.payloads.remove(&e.id);
            }
            if shot.settled >= LIFETIME {
                self.alchemy.payloads.remove(&e.id);
                return false;
            }
            // Don't load terrain just to check a dormant shot. This
            // includes neighboring columns for connected blocks.
            let Some(shape) = collision(shot.support, |p| w.loaded_block(p)) else {
                return true;
            };
            let local: Point = std::array::from_fn(|i| e.at[i] - shot.support[i] as f32);
            let supported = shape.parts().iter().any(|bounds| {
                bounds.overlaps(
                    local.map(|n| n - 0.001).into(),
                    local.map(|n| n + 0.001).into(),
                )
            });
            if !supported {
                if let Some(cast) = self.tridents.get_mut(&e.id) {
                    let mut shaft = e.clone();
                    shaft.health = 1;
                    shaft.age = 0;
                    shaft.body = Body::Thrown {
                        item: 262,
                        velocity: [0., -0.05, 0.],
                    };
                    cast.spent = true;
                    self.entities.push(shaft);
                    return false;
                }
                let ammo = self
                    .alchemy
                    .payloads
                    .remove(&e.id)
                    .unwrap_or_else(|| Stack::one(262));
                if shot.recoverable {
                    released.push((e.at, ammo));
                }
            }
            supported
        });
        for (p, ammo) in released {
            self.drop_stack(p, ammo);
        }
    }

    pub(super) fn collect_arrows(&mut self, a: &mut Explorer, feet: Point) {
        self.lodged_arrows.retain(|shot| {
            let e = &shot.arrow;
            let cast = self.tridents.get(&e.id).copied();
            let delay = if cast.is_some() { 7 } else { SETTLE };
            if shot.settled < delay || !can_collect(feet, e.at) {
                return true;
            }
            if let Some(cast) = cast {
                if cast.owner != a.owner {
                    return true;
                }
                if cast.stack.is_none() {
                    self.tridents.remove(&e.id);
                    return false;
                }
            }
            if !shot.recoverable {
                // Only the Creative player can clear a cost-free shot.
                // A skeleton's arrow never contributes to inventory.
                if matches!(e.body, Body::Thrown { .. })
                    && a.mode == crate::progress::Mode::Creative
                {
                    self.alchemy.payloads.remove(&e.id);
                    return false;
                }
                return true;
            }
            let stack = cast
                .and_then(|c| c.stack)
                .or_else(|| self.alchemy.payloads.get(&e.id).copied())
                .unwrap_or_else(|| Stack::one(262));
            if a.pack.items.insert(stack).is_some() {
                return true;
            }
            self.alchemy.payloads.remove(&e.id);
            self.tridents.remove(&e.id);
            a.journal.picked_up(stack.id);
            self.receipts.record(
                self.time,
                a.owner,
                e.at,
                feet,
                Collected::Item {
                    entity: e.id,
                    stack,
                    complete: true,
                },
            );
            false
        });
    }
}

#[cfg(test)]
mod tests;
