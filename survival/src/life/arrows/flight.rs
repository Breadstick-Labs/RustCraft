//! Arrows share the authority's collision snapshot. The world picks the
//! first contact. Only that defender can consume it on their actor step.
use super::*;
use crate::alchemy::{Dose, Effect};
use rustcraft_voxel::vehicles::{Fleet, VehicleView};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub(in crate::life) struct Flight {
    pub source: Option<(u64, Creature)>,
    // The token is valid only in the originating live actor pass.
    // Save the consumed segment but never arm it again on load.
    #[serde(skip)]
    pub ready: bool,
    // Position-only worlds may present a defender for the first time via
    // tick_actor. Keep this unclaimed segment exclusively for that API.
    #[serde(skip)]
    pub anonymous: Option<(u64, Point)>,
    pub pending: Option<(u64, u64)>,
    pub deflected: Option<u64>,
    // Preserve the shooter (and any coating) through a Breeze reversal.
    // The return path ignores the reflector instead of the shooter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounced: Option<u64>,
}

impl Flight {
    pub fn claim(
        &mut self,
        now: u64,
        owner: u64,
        anonymous_feet: Option<Point>,
        at: Point,
        velocity: Point,
    ) -> Option<Point> {
        if self.deflected == Some(owner) {
            return None;
        }
        let incoming = if self.pending.is_some() {
            if !self.ready || self.pending != Some((now, owner)) {
                return None;
            }
            velocity
        } else {
            let feet = anonymous_feet?;
            let (tick, incoming) = self.anonymous?;
            let start = std::array::from_fn(|i| at[i] - incoming[i]);
            if tick != now || combat::contact(start, incoming, feet, 0.3, 1.8)? > 1. {
                return None;
            }
            incoming
        };
        self.anonymous = None;
        self.ready = false;
        self.pending = None;
        Some(incoming)
    }
    pub fn coating(self) -> Option<Dose> {
        let (effect, ticks) = match self.source?.1 {
            Creature::Stray => (Effect::Slowness, 600),
            Creature::Parched => (Effect::Weakness, 600),
            Creature::Bogged => (Effect::Poison, 100),
            _ => return None,
        };
        Some(Dose {
            effect,
            ticks,
            amplifier: 0,
            splash: false,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::life) enum BodyHit {
    Player(u64),
    Creature(u64),
}

pub(in crate::life) struct Sweep {
    start: Point,
    velocity: Point,
    padding: f32,
    end: f32,
    solid: bool,
    pub hit: Option<BodyHit>,
}

impl Sweep {
    pub fn new(start: Point, velocity: Point, age: u32, wall: Option<&Contact>) -> Self {
        // Give a new shaft time to leave the bow before expanding contact
        // tolerance. The solid face wins an exact tie with a body.
        Self {
            start,
            velocity,
            padding: age.saturating_sub(1).min(6) as f32 * 0.05,
            solid: wall.is_some(),
            end: wall.map_or(1.0, |h| h.fraction),
            hit: None,
        }
    }
    pub fn thrown(&mut self) {
        self.padding = 0.3;
    }

    pub fn test(&mut self, who: BodyHit, mut feet: Point, radius: f32, height: f32) {
        feet[1] -= self.padding;
        let Some(t) = combat::contact(
            self.start,
            self.velocity,
            feet,
            radius + self.padding,
            height + self.padding * 2.,
        ) else {
            return;
        };
        self.consider(who, t);
    }

    /// Intersect a spherical target without replacing it by a larger box.
    pub fn sphere(&mut self, who: BodyHit, center: Point, radius: f32) {
        let rel: Point = std::array::from_fn(|i| self.start[i] - center[i]);
        let dot = |x: Point, y: Point| x[0] * y[0] + x[1] * y[1] + x[2] * y[2];
        let c = dot(rel, rel) - (radius + self.padding).powi(2);
        if c <= 0. {
            self.consider(who, 0.);
            return;
        }
        let a = dot(self.velocity, self.velocity);
        let b = dot(rel, self.velocity);
        let d = b * b - a * c;
        if a > 0. && b < 0. && d >= 0. {
            self.consider(who, c / (-b + d.sqrt()));
        }
    }

    fn consider(&mut self, who: BodyHit, t: f32) {
        if t < self.end || (t == self.end && self.hit.map_or(!self.solid, |old| who < old)) {
            self.hit = Some(who);
            self.end = t;
        }
    }
    /// Clip the completed sweep against the actual cart hull. On exact
    /// ties a wall beats a cart and a cart shields its passenger.
    pub fn cart(&mut self, fleet: &Fleet) -> Option<VehicleView> {
        let (cart, t) = fleet.cart_intercept(self.start, self.velocity)?;
        if t > self.end || (t == self.end && self.solid && self.hit.is_none()) {
            return None;
        }
        self.hit = None;
        self.solid = true;
        self.end = t;
        Some(cart)
    }

    pub fn fraction(&self) -> f32 {
        self.end
    }
    pub fn point(&self) -> Point {
        std::array::from_fn(|i| self.start[i] + self.velocity[i] * self.end)
    }
}

pub(in crate::life) fn damage(v: Point, difficulty: Difficulty) -> u8 {
    scaled(combat::arrow_damage(v, false, 0), difficulty)
}

impl ShotKind {
    pub(in crate::life) fn damage(self, v: Point) -> u8 {
        match self {
            Self::IceBall => (dist(v, [0.; 3]).sqrt() * 1.3).ceil() as u8,
            Self::Trident => 8,
            Self::Fireball => 6,
            Self::SmallFireball => 5,
            Self::Spit | Self::WindCharge => 1,
            Self::Skull | Self::BlueSkull => 8,
            Self::Fangs => 6,
            Self::Potion | Self::DragonFireball => 0,
        }
    }
}

pub(in crate::life) fn scaled(normal: u8, difficulty: Difficulty) -> u8 {
    match difficulty {
        Difficulty::Easy => normal.min(normal / 2 + 1),
        Difficulty::Hard => normal.saturating_add(normal / 2),
        Difficulty::Peaceful => 0,
        Difficulty::Normal => normal,
    }
}

pub(in crate::life) fn advance(w: &mut World, p: Point, v: Point) -> Point {
    velocity_after_step(v, at(w, cell(p)).is_water())
}

pub(super) fn velocity_after_step(v: Point, in_water: bool) -> Point {
    let drag = if in_water { 0.6 } else { 0.99 };
    let mut next = v.map(|n| n * drag);
    next[1] -= 0.05;
    next
}
