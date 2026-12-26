//! Incubation belongs to a cell in the dimension, never to a visiting player.
//! Only loaded ticks count. Keep the saved pose with the clock so a replacement
//! cannot inherit a previous occupant's nearly completed hatch.
use super::*;
use crate::environment::{Environment, mix};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Clock {
    state: u16,
    remaining: u16,
}

fn sniffer_delay(floor: Block, roll: u64) -> u16 {
    let base = if floor == Block::MossBlock {
        4000
    } else {
        8000
    };
    base + (roll % 300) as u16
}

pub(super) fn sand(block: Block) -> bool {
    matches!(block, Block::Sand | Block::RedSand) || block.launch_id() == 4335
}

// Search only loaded cells. Pairs can try again while still in love when
// there is no suitable surface at the end of courtship.
pub(super) fn turtle_nest(w: &World, middle: Point) -> Option<Point> {
    let [x, y, z] = cell(middle);
    let mut best = None;
    let mut nearest = f32::INFINITY;
    for i in x - 4..=x + 4 {
        for j in y - 1..=y + 1 {
            for k in z - 4..=z + 4 {
                let p = [i, j, k];
                let d = dist(center(p), middle);
                if d >= nearest || w.loaded_block(p) != Some(Block::Air) {
                    continue;
                }
                let Some(b) = w.loaded_block([i, j - 1, k]) else {
                    continue;
                };
                if sand(b) {
                    nearest = d;
                    best = Some(center(p));
                }
            }
        }
    }
    best
}

pub(super) fn exposed_turtle_egg(w: &World, [x, y, z]: Cell) -> bool {
    w.loaded_block([x, y, z])
        .and_then(Block::turtle_eggs)
        .is_some()
        && w.loaded_block([x, y + 1, z]) == Some(Block::Air)
        && w.loaded_block([x, y + 2, z]) == Some(Block::Air)
}

impl Environment {
    /// Restrict searches to the known clocks in the 47 x 7 x 47 box.
    /// Eggs with a blocked approach above them are not bait.
    pub(super) fn turtle_bait(&self, w: &World, feet: Point) -> Option<Point> {
        let [x, y, z] = cell(feet);
        let lo = [x.saturating_sub(23), i32::MIN, i32::MIN];
        let hi = [x.saturating_add(23), i32::MAX, i32::MAX];
        self.incubation
            .range(lo..=hi)
            .filter_map(|(&p, _)| {
                let [i, j, k] = p;
                if j.abs_diff(y) > 3 || k.abs_diff(z) > 23 || !exposed_turtle_egg(w, p) {
                    return None;
                }
                Some([i as f32 + 0.5, j as f32 + 7. / 16., k as f32 + 0.5])
            })
            .min_by(|&a, &b| dist(a, feet).total_cmp(&dist(b, feet)))
    }

    pub(crate) fn incubation_change(&mut self, w: &World, time: u64, p: Cell, block: Block) {
        if matches!(block.launch_id(), 4373..=4376)
            && !matches!(block.dried_ghast_state(), Some((_, 0, false)))
        {
            // Each new crack commits its own deadline. Replacing the floor
            // before the next active tick cannot change a scheduled crack.
            let remaining = if block.sniffer_hatch().is_some() {
                let [x, y, z] = p;
                let floor = w.loaded_block([x, y - 1, z]).unwrap_or(Block::Air);
                sniffer_delay(
                    floor,
                    crate::environment::incubation_roll(w.seed(), time, p),
                )
            } else {
                0
            };
            self.incubation.insert(
                p,
                Clock {
                    state: block.state_id(),
                    remaining,
                },
            );
        } else if !self.incubation.is_empty() {
            self.incubation.remove(&p);
        }
    }

    pub(in crate::life) fn trample(
        &mut self,
        w: &mut World,
        time: u64,
        feet: Point,
        fall: bool,
        id: u64,
    ) {
        if self.incubation.is_empty() {
            return;
        }
        let p = cell(feet);
        if (feet[1] - p[1] as f32 - 7. / 16.).abs() > 0.01 {
            return;
        }
        let Some((count, stage)) = w.loaded_block(p).and_then(Block::turtle_eggs) else {
            return;
        };
        let roll = mix(w.seed() ^ time.rotate_left(27) ^ id);
        if roll.is_multiple_of(if fall { 3 } else { 100 }) {
            self.set(
                w,
                time,
                p,
                if count == 1 {
                    Block::Air
                } else {
                    Block::turtle_egg(count - 1, stage)
                },
            );
        }
    }
}

type Transition = (Block, Option<(Creature, u8)>);

impl Clock {
    fn advance(&mut self, block: Block, floor: Block, hour: u64, roll: u64) -> Option<Transition> {
        use Block::*;
        let random_tick = roll % 4096 < 3;
        if let Some((count, stage)) = block.turtle_eggs() {
            if !sand(floor)
                || !random_tick
                || (!(21062..=21904).contains(&hour) && !(roll >> 12).is_multiple_of(500))
            {
                return None;
            }
            return Some(if stage == 2 {
                (Air, Some((Creature::Turtle, count)))
            } else {
                (Block::turtle_egg(count, stage + 1), None)
            });
        }
        if block == Frogspawn && !floor.water_material().is_water_source() {
            return Some((Air, None));
        }
        if self.remaining == 0 {
            self.remaining = match block {
                Frogspawn => 3600 + (roll % 8400) as u16,
                // Legacy eggs saved before their first active tick.
                b if b.sniffer_hatch().is_some() => sniffer_delay(floor, roll),
                _ => {
                    // Hydration and drying both wait for a random tick before
                    // the 250 second countdown starts.
                    if random_tick {
                        self.remaining = 5000;
                    }
                    return None;
                }
            };
        }
        self.remaining -= 1;
        if self.remaining != 0 {
            return None;
        }
        if let Some((turn, stage, wet)) = block.dried_ghast_state() {
            return Some(match (wet, stage) {
                (true, 3) => (Water, Some((Creature::HappyGhast, 1))),
                (true, _) => (Block::dried_ghast(turn, stage + 1, true), None),
                (false, _) => (
                    Block::dried_ghast(turn, stage.saturating_sub(1), false),
                    None,
                ),
            });
        }
        if let Some(stage) = block.sniffer_hatch() {
            return Some(if stage == 2 {
                (Air, Some((Creature::Sniffer, 1)))
            } else {
                (Block::sniffer_egg(stage + 1), None)
            });
        }
        Some((Air, Some((Creature::Frog, 2 + (roll % 4) as u8))))
    }
}

impl Life {
    pub(super) fn advance_incubation(&mut self, w: &mut World) {
        if self.growth_players.is_empty() || self.environment.incubation.is_empty() {
            return;
        }
        let hour = self.world_time() % DAY;
        let mut edits = Vec::new();
        self.environment.incubation.retain(|&p @ [x, y, z], clock| {
            if !self.growth_players.iter().any(|feet| {
                (feet[0] - x as f32 - 0.5).powi(2) + (feet[2] - z as f32 - 0.5).powi(2)
                    <= 128. * 128.
            }) {
                return true;
            }
            let Some(block) = w.loaded_block(p) else {
                return true;
            };
            if clock.state != block.state_id() || !matches!(block.launch_id(), 4373..=4376) {
                return false;
            }
            let floor = w.loaded_block([x, y - 1, z]).unwrap_or(Block::Air);
            let roll = crate::environment::incubation_roll(w.seed(), self.time, p);
            if let Some((next, young)) = clock.advance(block, floor, hour, roll) {
                edits.push((p, block, next, young));
            }
            true
        });
        for (p, block, next, young) in edits {
            if at(w, p) != block || !self.change(w, p, next) {
                continue;
            }
            if let Some((kind, count)) = young {
                for i in 0..count {
                    let [mut x, _, mut z] = center(p);
                    if count > 1 && i < 4 {
                        x += if i & 1 == 0 { -0.24 } else { 0.24 };
                        z += if i & 2 == 0 { -0.24 } else { 0.24 };
                    }
                    let mut y = p[1] as f32;
                    if kind == Creature::Frog {
                        y -= 0.5;
                    }
                    let hp = if kind == Creature::Frog {
                        6
                    } else {
                        kind.max_hp()
                    };
                    self.entity([x, y, z], Body::Young(kind), hp);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
