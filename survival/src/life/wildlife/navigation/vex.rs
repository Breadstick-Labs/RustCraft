//! Vex steer through solids and coast between bursts. Player attacks
//! resolve after movement, creature attacks on the original snapshot.
use super::*;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Flight {
    #[serde(deserialize_with = "velocity")]
    velocity: Point,
    wanted: bool,
    #[serde(skip)]
    origin: Option<(u64, Point)>,
}

fn velocity<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Point, D::Error> {
    let v = Point::deserialize(de)?;
    // Even sustained vertical acceleration tops out below 2.5 per tick.
    if !v.iter().all(|speed| speed.abs() <= 3.) {
        return Err(serde::de::Error::custom("invalid Vex flight"));
    }
    Ok(v)
}

impl Navigation {
    pub(in crate::life::wildlife) fn vex_moving(&self) -> bool {
        self.vex.as_ref().is_some_and(|flight| flight.wanted)
    }

    pub(in crate::life::wildlife) fn vex_origin(&self, now: u64) -> Option<Point> {
        self.vex
            .as_ref()?
            .origin
            .filter(|(t, _)| *t == now)
            .map(|(_, at)| at)
    }

    pub(super) fn fly_vex(&mut self, s: &Senses, e: &mut Entity, plan: Plan, current: Block) {
        let first = self.vex.is_none();
        let flight = self.vex.get_or_insert_with(Default::default);
        flight.origin = (plan.goal == Goal::Pursue).then_some((s.now, e.at));
        let velocity = &mut flight.velocity;
        flight.wanted = matches!(plan.goal, Goal::Pursue | Goal::Roam);
        if flight.wanted {
            let distance = dist(e.at, plan.destination).sqrt();
            let size = (4. * s.me.radius() + s.me.height()) / 3.;
            if distance < size {
                flight.wanted = false;
                *velocity = velocity.map(|v| v * 0.5);
            } else {
                let acceleration = plan.speed.min(0.05) / distance;
                for (i, v) in velocity.iter_mut().enumerate() {
                    *v += (plan.destination[i] - e.at[i]) * acceleration;
                }
            }
        }
        for (i, v) in velocity.iter().enumerate() {
            e.at[i] += v;
        }
        // Gravity acts once, on the first active step before hovering.
        let (horizontal, vertical, fall) = if water(current) {
            (0.8, 0.8, 0.005)
        } else if matches!(current, Block::Lava | Block::FlowingLava) {
            (0.5, 0.5, 0.02)
        } else {
            (0.91, 0.98, 0.08 * 0.98)
        };
        velocity[0] *= horizontal;
        velocity[2] *= horizontal;
        velocity[1] *= vertical;
        if first {
            velocity[1] -= fall;
        }
    }
}
