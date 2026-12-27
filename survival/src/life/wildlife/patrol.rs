//! Off-site patrols have one shared clock and a single leader. The existing
//! species variant carries rank through saves and observer snapshots.
use super::*;
use Creature::Pillager;
use rustcraft_voxel::{ChunkPos, climate::Habitat};
mod travel;
pub(super) use travel::March;

#[cfg(test)]
mod tests;

impl crate::life::Actor {
    pub fn patrol_captain(&self) -> bool {
        matches!(self.body, Body::Creature(Creature::Pillager)) && self.fleece & 15 == 1
    }

    pub(super) fn lead_patrol(&mut self) {
        debug_assert!(matches!(self.body, Body::Creature(Creature::Pillager)));
        self.fleece = (self.fleece & !15) | 1;
    }
}

// Invalid counters must not turn a stale save into an immediate extra draw.
pub(super) fn read_delay<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<u16>, D::Error> {
    let wait = Option::<u16>::deserialize(d)?;
    if matches!(wait, Some(0 | 13_200..)) {
        return Err(serde::de::Error::custom("invalid patrol delay"));
    }
    Ok(wait)
}

// Bright outdoors requires sky level 12, independent of a roof overhead.
fn bright(t: u64, weather: crate::environment::Weather) -> bool {
    use crate::environment::Weather::*;
    let hour = t % DAY;
    match weather {
        Clear => !(12_523..=23_477).contains(&hour),
        Rain => !(12_002..=23_998).contains(&hour),
        Thunder => false,
    }
}

fn offset(roll: u64) -> i32 {
    let n = (roll % 48) as i32;
    if n < 24 { 24 + n } else { -n }
}

// Find the uppermost solid or fluid surface below any leaf canopy.
// The regular full-body check still rejects leaves in the feet or head.
fn foot(w: &World, x: i32, z: i32) -> Option<Cell> {
    if !spawn::ready(w, x, z) {
        return None;
    }
    let col = w.loaded(ChunkPos::at(x, z))?;
    let top = col.min_y() + col.occupied_height() as i32;
    let y = (col.min_y()..top).rev().find(|&y| {
        let b = col
            .get_signed(x.rem_euclid(16) as usize, y, z.rem_euclid(16) as usize)
            .effective();
        !b.is_leaves() && (b.is_solid() || b.is_fluid() || b.is_waterlogged())
    })?;
    (y + 2 < w.max_y()).then_some([x, y + 1, z])
}

impl Life {
    pub(super) fn patrol_step(&mut self, w: &mut World, players: &[Observer]) {
        if !w.generator().is_overworld() || !self.rules.spawn_monsters {
            return;
        }
        if let Some(wait) = self.sentries.patrol.as_mut()
            && *wait > 1
        {
            *wait -= 1;
            return;
        }
        // One clock per world, even with several explorers. The initial
        // check starts at zero and consumes one tick of its first interval.
        let draw = mix(w.seed() ^ self.time.rotate_left(31) ^ 0x7061_7472_6f6c);
        let roll = |i: u64| mix(draw.wrapping_add(i));
        let first = self.sentries.patrol.is_none();
        self.sentries.patrol = Some(12_000 + (draw % 1200) as u16 - u16::from(first));
        let t = self.world_time();
        if t < 5 * DAY
            || !bright(t, self.environment.weather)
            || !roll(1).is_multiple_of(5)
            || players.is_empty()
            || !self.may_spawn(Pillager)
        {
            return;
        }
        // Select before eligibility checks. Do not transfer an inactive or
        // sheltered explorer's draw to another player in the same dimension.
        let mut observers: Vec<_> = players
            .iter()
            .map(|p| (p.owner, cell(w.after_push(p.feet)), p.active))
            .collect();
        observers.sort_unstable();
        let (_, p, active) = observers[(roll(2) % observers.len() as u64) as usize];
        if !active
            || horde::near_village(self, w, p)
            || p[0].unsigned_abs().max(p[2].unsigned_abs()) > i32::MAX as u32 - 128
        {
            return;
        }
        let mut x = p[0] + offset(roll(3));
        let mut z = p[2] + offset(roll(4));
        if w.habitat(x, p[1], z) == Habitat::MushroomFields {
            return;
        }
        let count = self.local_difficulty([x, p[1], z]).ceil() as u64 + 1;
        let feet: Vec<_> = players
            .iter()
            .filter(|p| p.active)
            .map(|p| p.feet)
            .collect();
        for i in 0..count {
            if !self.may_spawn(Pillager) {
                break;
            }
            let candidate = foot(w, x, z)
                .filter(|&site| w.light_at(site, 0) <= 8)
                .and_then(|site| self.spawn_position(w, site, Pillager))
                .filter(|&at| self.clear_of_travelers(w, Mob::unowned(Pillager, at, false), &feet));
            if let Some(at) = candidate {
                // Unlike outpost admission, there is no second captain roll.
                self.spawn_creature(at, Pillager);
                self.wild_since.insert(self.next_id, self.time);
                if i == 0 {
                    self.entities.last_mut().unwrap().lead_patrol();
                }
                self.enlist(at, roll(32), i == 0);
            } else if i == 0 {
                break;
            }
            let step = roll(5 + i);
            let drift = |v: u64| (v % 5) as i32 - (v / 5 % 5) as i32;
            x += drift(step);
            z += drift(step / 25);
        }
    }
}
