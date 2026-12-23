//! Mob arrows share the authority's collision snapshot. The world picks the
//! first contact. Only that defender can consume it on their actor step.
use super::*;
use crate::alchemy::{Dose, Effect};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub(in crate::life) struct Flight {
    pub source: Option<(u64, Creature)>,
    // The token is valid only in the originating live actor pass.
    // Save the consumed segment but never arm it again on load.
    #[serde(skip)]
    pub ready: bool,
    pub pending: Option<(u64, u64)>,
    pub deflected: Option<u64>,
}

impl Flight {
    pub fn coating(self) -> Option<Dose> {
        let (effect, ticks) = match self.source?.1 {
            Creature::Stray => (Effect::Slowness, 600),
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
        if t < self.end || (t == self.end && self.hit.map_or(!self.solid, |old| who < old)) {
            self.hit = Some(who);
            self.end = t;
        }
    }
    pub fn point(&self) -> Point {
        std::array::from_fn(|i| self.start[i] + self.velocity[i] * self.end)
    }
}

pub(in crate::life) fn damage(v: Point, difficulty: Difficulty) -> u8 {
    let normal = combat::arrow_damage(v, false, 0);
    match difficulty {
        Difficulty::Easy => normal.min(normal / 2 + 1),
        Difficulty::Hard => normal.saturating_add(normal / 2),
        Difficulty::Peaceful => 0,
        Difficulty::Normal => normal,
    }
}

pub(in crate::life) fn advance(w: &mut World, p: Point, v: Point) -> Point {
    let drag = if at(w, cell(p)).is_water() { 0.6 } else { 0.99 };
    let mut next = v.map(|n| n * drag);
    next[1] -= 0.05;
    next
}
