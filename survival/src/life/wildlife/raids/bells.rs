//! A village bell and a note block can play the same chime. Only an actual
//! strike starts the server's short-lived search for nearby raiders.
use super::{Body, Cell, Life, World, dist, wave};
use crate::alchemy::{Dose, Effect};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub(in crate::life) struct Bells(BTreeMap<Cell, Ring>);

#[derive(Clone, Debug)]
struct Ring {
    struck: u64,
    previous: bool,
    sampled: u64,
    nearby: Option<Vec<u64>>,
    phase: Phase,
}

#[derive(Clone, Copy, Debug)]
enum Phase {
    Listening,
    Charging(u64),
    Spent,
}

impl Bells {
    pub(in crate::life) fn remove(&mut self, p: Cell) {
        self.0.remove(&p);
    }

    pub(in crate::life) fn strike(&mut self, p: Cell, now: u64) {
        let ring = self.0.entry(p).or_insert(Ring {
            struck: now,
            previous: false,
            sampled: now,
            nearby: None,
            phase: Phase::Listening,
        });
        if now != ring.struck {
            ring.previous = now.wrapping_sub(ring.struck) == 1;
            ring.struck = now;
        }
        if now.wrapping_sub(ring.sampled) > 60 {
            ring.nearby = None;
            ring.sampled = now;
        }
        ring.phase = match ring.phase {
            Phase::Charging(_) => Phase::Charging(now),
            _ => Phase::Listening,
        };
    }

    // A new strike earlier in this turn cannot hide the previous turn's
    // strike from villagers that have not yet sampled their surroundings.
    pub(in crate::life) fn heard(&self, now: u64) -> impl Iterator<Item = Cell> {
        self.0.iter().filter_map(move |(&p, ring)| {
            let age = now.wrapping_sub(ring.struck);
            (age == 1 || age == 0 && ring.previous).then_some(p)
        })
    }
}

impl Life {
    /// Sample the living raiders once for all ringing bells that need them.
    /// Keep the identities from the initial search while checking distance
    /// against current positions at the start and end of resonance.
    pub(in crate::life) fn tick_bells(&mut self, w: &World) {
        if self.bells.0.is_empty() {
            return;
        }
        let now = self.time;
        let mut live = None;
        self.bells.0.retain(|&p, ring| {
            let age = now.wrapping_sub(ring.struck);
            if age > 60 && !matches!(ring.phase, Phase::Charging(_))
                || w.loaded_block(p).is_none_or(|b| b.launch_id() != 4288)
            {
                return false;
            }
            let check = match ring.phase {
                Phase::Listening => {
                    (5..50).contains(&age) && ring.nearby.as_ref().is_none_or(|ids| !ids.is_empty())
                }
                Phase::Charging(start) => now.wrapping_sub(start) >= 40,
                Phase::Spent => false,
            };
            if !check && ring.nearby.is_some() {
                return true;
            }
            let raiders = live.get_or_insert_with(|| {
                self.entities
                    .iter()
                    .filter_map(|e| {
                        let Body::Creature(kind) = e.body else {
                            return None;
                        };
                        wave::eligible(e).then_some((e.id, (kind, e.at)))
                    })
                    .collect::<BTreeMap<_, _>>()
            });
            let origin = p.map(|v| v as f32 + 0.5);
            let targets = ring.nearby.get_or_insert_with(|| {
                raiders
                    .iter()
                    .filter_map(|(&id, &(_, at))| {
                        (0..3)
                            .all(|i| (at[i] - origin[i]).abs() <= 48.5)
                            .then_some(id)
                    })
                    .collect()
            });
            if check {
                let mut nearby = targets.iter().filter_map(|&id| {
                    let &(kind, at) = raiders.get(&id)?;
                    Some((id, kind, dist(origin, at)))
                });
                if matches!(ring.phase, Phase::Listening) {
                    if nearby.any(|(_, _, d)| d < 32. * 32.) {
                        ring.phase = Phase::Charging(now);
                    }
                } else {
                    for (id, kind, d) in nearby {
                        if d < 48. * 48. {
                            self.alchemy.apply_coating(
                                id,
                                kind,
                                Dose {
                                    effect: Effect::Glowing,
                                    ticks: 60,
                                    amplifier: 0,
                                    splash: false,
                                },
                            );
                        }
                    }
                    ring.phase = Phase::Spent;
                }
            }
            true
        });
    }
}
