//! A golem's visible stage and poppy already travel with its appearance.
//! The host alone schedules weathering and accounts for the wax.
use super::*;

const MIN_TICKS: u64 = 504_000;
const MAX_TICKS: u64 = 552_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::life) enum Patina {
    Waxed,
    Due(u64),
}

impl Patina {
    pub(super) fn valid(self, now: u64) -> bool {
        match self {
            Self::Waxed => true,
            Self::Due(tick) => tick <= now.saturating_add(MAX_TICKS),
        }
    }
}

fn roll(seed: u64, id: u64, tick: u64) -> u64 {
    mix(seed ^ id.wrapping_mul(0xd6e8_feb8_6659_fd93) ^ tick.rotate_left(31))
}

fn next(seed: u64, id: u64, start: u64) -> Patina {
    let span = MIN_TICKS + roll(seed, id, start) % (MAX_TICKS - MIN_TICKS + 1);
    Patina::Due(start.saturating_add(span))
}

impl Life {
    pub(in crate::life) fn treat_copper(
        &mut self,
        a: &mut Explorer,
        slot: usize,
        index: usize,
    ) -> Option<Outcome> {
        let e = &mut self.entities[index];
        if !matches!(e.body, Body::Creature(Creature::CopperGolem)) || e.health == 0 {
            return None;
        }
        let hand = a.pack.items.belt.get_mut(slot)?;
        let held = hand.filter(|s| s.valid())?;
        let waxed = self.copper_weather.get(&e.id) == Some(&Patina::Waxed);
        let action = if held.id == 603 {
            if waxed {
                return Some(Outcome::default());
            }
            self.copper_weather.insert(e.id, Patina::Waxed);
            if a.mode != crate::progress::Mode::Creative {
                consume(hand);
            }
            FieldAction::Wax
        } else if crate::equipment(held.id).kind == crate::EquipmentKind::Axe {
            let action = if waxed {
                FieldAction::RemoveWax
            } else if e.form.coat() != 0 {
                let stage = e.form.coat();
                e.set_patina(stage - 1);
                FieldAction::Scrape
            } else {
                return Some(Outcome::default());
            };
            self.copper_weather.remove(&e.id);
            if a.mode != crate::progress::Mode::Creative {
                crate::use_tool(hand, self.time);
            }
            action
        } else {
            return None;
        };
        a.journal.use_item(held.id);
        Some(Outcome {
            field_action: Some(action),
            ..Outcome::default()
        })
    }

    // Run before the shared creature snapshot. A statue neither gets a final
    // chest turn nor enters the ordinary death, loot or rescue paths.
    pub(in crate::life::wildlife) fn weather_golems(&mut self, w: &mut World) {
        // Blasts and pistons can remove statues outside Life::change.
        self.statue_names.retain(|&p, _| {
            w.loaded_block(p)
                .is_none_or(|b| b.copper_statue().is_some())
        });
        for i in (0..self.entities.len()).rev() {
            let e = &mut self.entities[i];
            if !matches!(e.body, Body::Creature(Creature::CopperGolem))
                || e.health == 0
                || !active(w, Mob::unowned(Creature::CopperGolem, e.at, false))
            {
                continue;
            }
            let id = e.id;
            let state = self.copper_weather.get(&id).copied();
            if state == Some(Patina::Waxed) {
                continue;
            }
            if e.form.coat() < 3 {
                // Re-entry can find a missed deadline. Advance at most once
                // per active tick, preserving elapsed time past that deadline.
                match state {
                    None => {
                        self.copper_weather
                            .insert(id, next(w.seed(), id, self.time));
                    }
                    Some(Patina::Due(t)) if self.time >= t => {
                        let stage = e.form.coat();
                        e.set_patina(stage + 1);
                        if e.form.coat() == 3 {
                            self.copper_weather.remove(&id);
                        } else {
                            self.copper_weather.insert(id, next(w.seed(), id, t));
                        }
                    }
                    _ => {}
                }
                continue;
            }
            let p = cell(e.at);
            let draw = roll(w.seed(), id, self.time);
            if draw % 10_000 >= 58 || !w.contains_y(p[1]) || w.loaded_block(p) != Some(Block::Air) {
                continue;
            }
            let statue = rustcraft_voxel::CopperStatue {
                finish: 3,
                // Residents have no saved yaw. Use the default south-facing pose.
                turn: 2,
                pose: ((draw >> 32) & 3) as u8,
                wet: false,
            };
            if !self.change(w, p, statue.block().unwrap()) {
                continue;
            }
            self.entities.remove(i);
            self.copper_weather.remove(&id);
            if let Some(text) = self.names.remove(&id).and_then(|s| TagName::new(&s)) {
                self.statue_names.insert(p, text);
            }
            let at = above(center(p), 0.5);
            self.spill_copper_cargo(id, at);
            if let Some(flower) = self
                .families
                .eject(id)
                .filter(|item| *item == farming::POPPY)
            {
                self.drop_stack(at, flower);
            }
            self.release_passenger_mob(id);
            self.families.forget(id);
            self.burning.remove(&id);
            self.alchemy.clear_creature(id);
            self.creature_recovery.remove(&id);
            self.brains.remove(&id);
            self.wild_since.remove(&id);
            self.recent_hits.forget(id);
        }
    }
}
