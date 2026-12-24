//! Night flights have their own clock. They can start closer than an ordinary
//! monster pack and are not gated by the ground population's remaining quota.
use super::*;
use rustcraft_voxel::ChunkPos;
use std::collections::BTreeMap;

#[cfg(test)]
mod tests;

const THIRD_DAWN: u32 = 72_000;
const MAX_INHABITED: u32 = 3_600_000;
const MAX_COLUMNS: usize = 65_536;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(in crate::life) struct NightWatch {
    remaining: u16,
    #[serde(with = "crate::environment::entries")]
    inhabited: BTreeMap<[i32; 2], u32>,
}

fn level(difficulty: Difficulty) -> u32 {
    match difficulty {
        Difficulty::Peaceful => 0,
        Difficulty::Easy => 1,
        Difficulty::Normal => 2,
        Difficulty::Hard => 3,
    }
}

fn strength(difficulty: Difficulty, time: u64, inhabited: u32) -> f32 {
    let phase = [1., 0.75, 0.5, 0.25, 0., 0.25, 0.5, 0.75][(time / DAY % 8) as usize];
    let age = ((time as f32 - THIRD_DAWN as f32) / 1_440_000.).clamp(0., 1.) * 0.25;
    let residence = (inhabited as f32 / MAX_INHABITED as f32).min(1.)
        * if difficulty == Difficulty::Hard {
            1.
        } else {
            0.75
        };
    let local = residence + age.min(phase * 0.25);
    level(difficulty) as f32
        * (0.75
            + age
            + if difficulty == Difficulty::Easy {
                local * 0.5
            } else {
                local
            })
}

impl NightWatch {
    pub(in crate::life) fn empty(&self) -> bool {
        self.remaining == 0 && self.inhabited.is_empty()
    }

    // Sample once per second, counting a shared column just once even when
    // players stand together. Never generate or pin columns for the clock.
    fn visit(&mut self, w: &World, observers: &[Observer]) {
        let mut columns = Vec::new();
        for o in observers.iter().filter(|o| o.active && !o.position_only) {
            let [x, _, z] = cell(o.feet);
            let center = ChunkPos::at(x, z);
            for z in center.z - 8..=center.z + 8 {
                for x in center.x - 8..=center.x + 8 {
                    let dx = x as f32 * 16. + 8. - o.feet[0];
                    let dz = z as f32 * 16. + 8. - o.feet[2];
                    let q = ChunkPos { x, z };
                    if dx * dx + dz * dz < 128. * 128. && w.loaded(q).is_some() {
                        columns.push([x, z]);
                    }
                }
            }
        }
        // A bounded map must fill in the same order on each host.
        columns.sort_unstable();
        columns.dedup();
        for key in columns {
            if self.inhabited.len() < MAX_COLUMNS || self.inhabited.contains_key(&key) {
                let n = self.inhabited.entry(key).or_default();
                *n = n.saturating_add(20).min(MAX_INHABITED);
            }
        }
    }

    fn due(&mut self, draw: u64) -> bool {
        let first = self.remaining == 0;
        if self.remaining > 1 {
            self.remaining -= 1;
            return false;
        }
        // The initial poll decrements zero before adding the new interval.
        self.remaining = (60 + (draw % 60) as u16) * 20 - u16::from(first);
        true
    }
}

fn restless(awake: u32, roll: u64) -> bool {
    roll % u64::from(awake.clamp(1, i32::MAX as u32)) >= u64::from(THIRD_DAWN)
}

fn clear_sky(w: &mut World, p: Cell) -> bool {
    p[1] >= 63
        && w.loaded_cell(p).is_some()
        && crate::environment::upper_blocks(w, p)
            .all(|(_, b)| rustcraft_voxel::lighting::opacity(b) == 0)
}

fn flight_site([x, y, z]: Cell, roll: u64) -> Cell {
    [
        x.saturating_add((roll / 15 % 21) as i32 - 10),
        y.saturating_add(20 + (roll % 15) as i32),
        z.saturating_add((roll / 315 % 21) as i32 - 10),
    ]
}

// The outdoor threshold is sky light <= 10, not the point at which
// a player can get into bed. Clouds attenuate the daylight above level 4.
// The two ramps cross the threshold between integer ticks.
fn dark(time: u64, weather: crate::environment::Weather) -> bool {
    use crate::environment::Weather::*;
    let hour = time % DAY;
    match weather {
        Clear => (12687..=23313).contains(&hour),
        Rain => (12240..=23760).contains(&hour),
        Thunder => true,
    }
}

fn clear_air(b: Block) -> bool {
    !b.is_solid()
        && !b.is_fluid()
        && !b.is_waterlogged()
        && !b.is_fire()
        && b.sweet_berry_age().is_none()
        && !matches!(
            b.circuit_id(),
            27 | 28 | 55 | 66 | 69 | 70 | 72 | 75..=77 | 93 | 94 | 211 | 247 | 4284
        )
}

impl NightWatch {
    pub(in crate::life) fn strength_at(
        &self,
        [x, _, z]: Cell,
        difficulty: Difficulty,
        time: u64,
    ) -> f32 {
        let q = ChunkPos::at(x, z);
        let local = self.inhabited.get(&[q.x, q.z]).copied().unwrap_or(0);
        strength(difficulty, time, local)
    }
}

impl Life {
    pub(in crate::life) fn local_difficulty(&self, p: Cell) -> f32 {
        self.night_watch
            .strength_at(p, self.rules.difficulty, self.world_time())
    }

    pub(in crate::life) fn sleepless(&mut self, w: &mut World, observers: &[Observer]) {
        if observers.is_empty() {
            return;
        }
        if self.time.is_multiple_of(20) && observers.iter().any(|o| o.active && !o.position_only) {
            self.night_watch.visit(w, observers);
        }
        if !w.generator().is_overworld() || !self.rules.allows_monsters() {
            return;
        }
        let draw = mix(w.seed() ^ self.time.rotate_left(33) ^ 0x4e49_4748_5446_4c59);
        if !self.night_watch.due(draw) || !dark(self.world_time(), self.environment.weather) {
            return;
        }

        let difficulty = self.rules.difficulty;
        for o in observers {
            if !o.active || o.awake_ticks <= THIRD_DAWN {
                continue;
            }
            let p = cell(o.feet);
            let roll = mix(draw ^ o.owner.rotate_left(11));
            let threshold = (roll >> 40) as f32 * (3. / 16_777_216.);
            if self.local_difficulty(p) <= threshold
                || !restless(o.awake_ticks, mix(roll))
                || !clear_sky(w, p)
            {
                continue;
            }
            let site @ [sx, sy, sz] = flight_site(p, mix(roll.wrapping_add(1)));
            if !w.loaded_cell(site).is_some_and(clear_air) {
                continue;
            }
            let feet = [sx as f32 + 0.5, sy as f32, sz as f32 + 0.5];
            // All pack members share this starting position.
            let count = 1 + mix(roll.wrapping_add(2)) % u64::from(level(difficulty) + 1);
            for i in 0..count {
                self.admit_natural(w, feet, Creature::Phantom, mix(roll.wrapping_add(3 + i)));
            }
        }
    }
}
