//! The distance clock belongs to the listener. A powered or manually struck
//! note can draw a courier away from its keeper. Playback is independent.
use super::*;
use crate::life::apiary::in_bounds;

const SHARD: u16 = 655;
const MEMORY: u16 = 600;
const REST: u16 = 6000;

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub(super) struct Rhythm {
    /// Position, emission tick and remaining travel time.
    pending: Option<(Cell, u64, u8)>,
    note: Option<(Cell, u16)>,
    record: Option<Cell>,
    cooldown: u16,
}

fn midpoint(p: Cell) -> Point {
    p.map(|x| x as f32 + 0.5)
}

fn hears(w: &World, from: Cell, to: Point) -> bool {
    // Visit every cell the ray crosses. Stone does not damp the vibration,
    // but a wool wall does. Never load a neighbouring chunk to listen.
    let start = midpoint(from);
    let mut here = from;
    let end = cell(to);
    while here != end {
        let next = (0..3).filter(|&i| here[i] != end[i]).min_by_key(|&i| {
            let boundary = here[i] as f32 + f32::from(to[i] > start[i]);
            ((boundary - start[i]) / (to[i] - start[i])).to_bits()
        });
        let Some(i) = next else { return false };
        here[i] += if end[i] > here[i] { 1 } else { -1 };
        if w.loaded_block(here).is_none_or(|b| b.launch_id() == 35) {
            return false;
        }
    }
    true
}

impl Rhythm {
    pub(super) fn valid(&self) -> bool {
        self.cooldown <= REST
            && self.record.is_none_or(in_bounds)
            && self.note.is_none_or(|(p, t)| in_bounds(p) && t <= MEMORY)
            && self.pending.is_none_or(|(p, _, t)| {
                in_bounds(p)
                    && (1..=16).contains(&t)
                    && self.note.is_none_or(|(active, _)| active == p)
            })
    }

    pub(super) fn dancing(&self) -> bool {
        self.record.is_some()
    }
    pub(super) fn ready(&self) -> bool {
        self.cooldown == 0
    }

    pub(super) fn depot(&self) -> Option<Point> {
        self.note.map(|(p, _)| above(midpoint(p), 1.))
    }

    fn playing(l: &Life, w: &World, at: Point, p: Cell) -> bool {
        dist(at, midpoint(p)) <= 100.
            && l.furnishings
                .records
                .get(&p)
                .is_some_and(|r| r.started <= l.time && r.playing(l.time))
            && w.loaded_block(p) == Some(Block::Jukebox)
    }

    pub(super) fn tick(&mut self, l: &Life, w: &World, at: Point, panic: bool) {
        self.cooldown = self.cooldown.saturating_sub(1);
        if panic || l.furnishings.records.is_empty() {
            self.record = None;
        } else if !self.record.is_some_and(|p| Self::playing(l, w, at, p)) {
            self.record = crate::furnishings::within(&l.furnishings.records, at, 10)
                .map(|(&p, _)| p)
                .find(|&p| Self::playing(l, w, at, p));
        }

        if let Some((p, queued, ticks)) = self.pending.take() {
            if ticks == 1 {
                self.note = Some((p, MEMORY));
            } else {
                self.pending = Some((p, queued, ticks - 1));
            }
        }
        self.note = self.note.and_then(|(p, ticks)| {
            // The destination may stream in after the courier on reload.
            // Only a resident column can show that the block was broken.
            if w.loaded_block(p).is_some_and(|b| b != Block::NoteBlock)
                || dist(midpoint(p), midpoint(cell(at))) >= 1024. * 1024.
            {
                return None;
            }
            ticks.checked_sub(1).map(|ticks| (p, ticks))
        });
    }
}

impl Life {
    pub(in crate::life) fn hear_note(&mut self, w: &World, p: Cell) {
        let origin = midpoint(p);
        for e in &self.entities {
            if e.health == 0 || !matches!(e.body, Body::Creature(Creature::Allay)) {
                continue;
            }
            let ear = above(e.at, 0.36);
            let distance = dist(origin, ear);
            if distance > 16. * 16. {
                continue;
            }
            let r = &mut self.families.allays.entry(e.id).or_default().rhythm;
            if r.note.is_some_and(|(active, _)| active != p)
                || r.pending.is_some_and(|(q, when, _)| {
                    when != self.time || dist(midpoint(q), ear) <= distance
                })
                || !hears(w, p, ear)
            {
                continue;
            }
            r.pending = Some((p, self.time, (distance.sqrt() as u8).max(1)));
        }
    }

    pub(in crate::life) fn duplicate_allay(
        &mut self,
        w: &World,
        a: &mut Explorer,
        slot: usize,
        index: usize,
    ) -> bool {
        let e = &self.entities[index];
        if e.health == 0
            || !matches!(e.body, Body::Creature(Creature::Allay))
            || !a.pack.items.belt[slot].is_some_and(|s| s.id == SHARD && s.valid())
        {
            return false;
        }
        let (id, at) = (e.id, e.at);
        let Some(c) = self.families.allays.get(&id) else {
            return false;
        };
        if c.rhythm.cooldown != 0
            || c.panic != 0
            || e.health < c.last_health
            || !c
                .rhythm
                .record
                .is_some_and(|p| Rhythm::playing(self, w, at, p))
        {
            return false;
        }
        // A fresh individual has neither the original's name nor its cargo.
        self.spawn_creature(at, Creature::Allay);
        for target in [id, self.next_id] {
            self.families
                .allays
                .entry(target)
                .or_default()
                .rhythm
                .cooldown = REST;
        }
        self.affection.insert(id, self.time + 24);
        if a.mode != Mode::Creative {
            consume(&mut a.pack.items.belt[slot]);
        }
        a.journal.use_item(SHARD);
        true
    }
}
