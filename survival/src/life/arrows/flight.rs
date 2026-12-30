//! Arrows share the authority's collision snapshot. The world picks the
//! first contact. Only that defender can consume it on their actor step.
use super::*;
use crate::alchemy::{Dose, Effect};
use rustcraft_voxel::vehicles::{Fleet, VehicleView};

/// The shot keeps the weapon's bonuses even after a swap, death or reload.
/// Pickups are plain shafts. No weapon stack or owner lookup is needed.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub(in crate::life) struct BowShot(u8);

impl TryFrom<u8> for BowShot {
    type Error = &'static str;
    fn try_from(bits: u8) -> Result<Self, Self::Error> {
        if bits & 7 > 5 || bits >> 3 > 2 {
            return Err("Invalid bow bonuses");
        }
        Ok(Self(bits))
    }
}

impl From<BowShot> for u8 {
    fn from(shot: BowShot) -> Self {
        shot.0
    }
}

impl BowShot {
    fn plain(&self) -> bool {
        self.0 == 0
    }

    pub(in crate::life) fn capture(weapon: Stack, arrow: &mut Entity) -> Self {
        use crate::enchant::{FLAME, POWER, PUNCH};
        if weapon.id != 261 {
            return Self::default();
        }
        let spells = weapon.spells();
        if spells.level(FLAME) > 0 {
            // Flame outlasts even the longest possible flight. The shared
            // heat trace still extinguishes the shaft when it enters water.
            arrow.form = Form::Arrow {
                fire_ticks: u8::MAX,
            };
        }
        Self::try_from(spells.level(POWER) | (spells.level(PUNCH) << 3)).unwrap_or_default()
    }

    pub(in crate::life) fn punch(self) -> f32 {
        0.6 * f32::from(self.0 >> 3)
    }

    pub(in crate::life) fn damage(self, velocity: Point, critical: bool, roll: u64) -> u8 {
        let power = self.0 & 7;
        let base = if power == 0 {
            2.
        } else {
            2.5 + 0.5 * f32::from(power)
        };
        let speed = velocity.iter().map(|v| v * v).sum::<f32>().sqrt();
        let damage = (speed * base).ceil() as u8;
        if critical {
            damage.saturating_add((crate::environment::mix(roll) % u64::from(damage / 2 + 2)) as u8)
        } else {
            damage
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub(in crate::life) struct Flight {
    #[serde(default, skip_serializing_if = "BowShot::plain")]
    pub bow: BowShot,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub crossbow: bool,
    pub source: Option<(u64, Creature)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wind: Option<wind::Origin>,
    /// Neither trial chambers nor dispensers have a shooter to credit.
    #[serde(
        rename = "trial_fire",
        default,
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub mechanical_fire: bool,
    // Creative shots can break a stand but cannot recover its frame.
    // An Infinity arrow has no physical shaft either, so its pickup flag
    // alone cannot distinguish the two.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub creative_shot: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crossed: Option<wind::ReturnDelay>,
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
    // A Shulker stops a shot without turning it against the shooter.
    // A return to this shell must cross a face before reflecting again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shell: Option<u64>,
    /// Fresh snowballs, eggs and pearls use swept flight. Saved endpoint
    /// throws, including a Breeze return, retain the old trajectory.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub thrown_ball: bool,
}

impl Flight {
    /// The reflector never becomes the shooter. Keep the same flight
    /// record so that the weapon, coating and owner survive the turn.
    pub(in crate::life) fn reflect(&mut self, reflector: u64, velocity: Point) -> Point {
        self.bounced = Some(reflector);
        self.shell = None;
        velocity.map(|v| -0.5 * v)
    }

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

    fn entry(&self, mut feet: Point, radius: f32, height: f32) -> Option<f32> {
        feet[1] -= self.padding;
        combat::contact(
            self.start,
            self.velocity,
            feet,
            radius + self.padding,
            height + self.padding * 2.,
        )
    }

    pub fn test(&mut self, who: BodyHit, feet: Point, radius: f32, height: f32) {
        if let Some(t) = self.entry(feet, radius, height) {
            self.consider(who, t);
        }
    }

    pub fn reenter_shell(&mut self, who: BodyHit, feet: Point) {
        // A growing margin can contain the start of a departing segment.
        // Count a new crossing of the padded face, or the solid shell if
        // gravity turns the shaft around while still within the margin.
        if let Some(t) = self.entry(feet, 0.5, 1.).filter(|&t| t > 0.).or_else(|| {
            combat::contact(self.start, self.velocity, feet, 0.5, 1.).filter(|&t| t > 0.)
        }) {
            self.consider(who, t);
        }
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

pub(in crate::life) fn velocity_after_step(v: Point, in_water: bool) -> Point {
    let drag = if in_water { 0.6 } else { 0.99 };
    let mut next = v.map(|n| n * drag);
    next[1] -= 0.05;
    next
}
