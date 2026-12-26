//! A portable charge uses the same public shot and collision as a Breeze
//! bolt. Its source, smaller gust and ownership stay with the authority.
use super::*;
use arrows::flight::Flight;

pub(super) const CHARGE: u16 = 723;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) enum Origin {
    Hand { owner: u64, at: Point },
    Dispenser,
}

impl Flight {
    pub(super) fn wind_owner(self) -> Option<u64> {
        self.deflected.or(match self.wind {
            Some(Origin::Hand { owner, .. }) => Some(owner),
            _ => None,
        })
    }

    /// A redirected charge belongs to the deflector. An untouched
    /// dispenser shot has no living attacker, unlike a Breeze's bolt.
    pub(super) fn unclaimed_charge(self) -> bool {
        matches!(self.wind, Some(Origin::Dispenser))
            && self.source.is_none()
            && self.wind_owner().is_none()
    }

    pub(super) fn wind_start(self, fallback: Point) -> Point {
        if self.deflected.is_none()
            && let Some(Origin::Hand { at, .. }) = self.wind
        {
            at
        } else {
            fallback
        }
    }
}

impl Life {
    pub(super) fn cast_wind(&mut self, at: Point, direction: Point, owner: Option<u64>) -> u64 {
        let (origin, power, spread) = match owner {
            Some(owner) => (Origin::Hand { owner, at }, 1.5, 1.),
            None => (Origin::Dispenser, 1., 0.11485 / 0.0172275),
        };
        let velocity = self.projectile_velocity(direction, power, spread, [0.; 3]);
        self.entity(
            at,
            Body::Shot {
                velocity,
                kind: ShotKind::WindCharge,
            },
            1,
        );
        let id = self.next_id;
        self.arrow_flights.insert(
            id,
            Flight {
                wind: Some(origin),
                ..Flight::default()
            },
        );
        id
    }
}

#[cfg(test)]
mod tests;

mod crossing;
pub use crossing::WindPassage;
pub(super) use crossing::{Departure, ReturnDelay};
mod devices;
mod impulse;
pub(super) use impulse::Gust;

#[derive(Clone, Copy)]
pub(super) struct Burst {
    at: Point,
    portable: bool,
    seed: u64,
}

impl Burst {
    pub(super) fn new(at: Point, flight: Flight, id: u64, time: u64) -> Self {
        Self {
            at,
            portable: flight.wind.is_some(),
            seed: crate::environment::mix(id ^ time.rotate_left(32)),
        }
    }

    fn radius(self) -> f32 {
        if self.portable { 2.4 } else { 6. }
    }
}

impl Life {
    pub(super) fn wind_impact(
        &mut self,
        w: &mut World,
        burst: Burst,
        players: &[wildlife::Observer],
    ) {
        self.gust(w, burst, players);
        self.wind_devices(w, burst);
    }
}
