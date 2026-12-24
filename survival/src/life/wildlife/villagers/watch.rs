//! Village defense uses two independent memories. Breaking a bed cannot undo
//! last night's sleep, and removing a guard does not erase a recent sighting.
use super::*;
use Creature::{IronGolem, Villager};

const RECALL: u64 = 600;
const NIGHT: u64 = 24_000;

fn close(a: Point, b: Point, size: f32) -> bool {
    a.into_iter().zip(b).all(|(a, b)| (a - b).abs() <= size)
}

impl Brain {
    fn can_call(&self, now: u64) -> bool {
        self.last_sleep
            .is_some_and(|tick| tick <= now && now - tick < NIGHT)
            && self
                .guard_seen
                .is_none_or(|tick| now.saturating_sub(tick) >= RECALL)
    }
}

// Only trace where all intervening columns are already available. Both the
// bed search and the conversation radius are shorter than one chunk.
fn nearby_sight(w: &mut World, a: Point, b: Point) -> bool {
    let [x, y, z] = cell(a);
    let [u, h, v] = cell(b);
    w.loaded_block([u, h, v]).is_some()
        && w.loaded_block([x, y, v]).is_some()
        && w.loaded_block([u, y, z]).is_some()
        && terrain::clear_line(w, a, b)
}

fn nearest_bed(l: &Life, w: &mut World, me: Mob, taken: &[Cell]) -> Option<Cell> {
    let [x, y, z] = cell(me.at);
    let mut best = 65;
    let mut found = None;
    for dx in -8..=8 {
        for dz in -8..=8 {
            let d = dx * dx + dz * dz;
            if d >= best {
                continue;
            }
            for dy in [0, -1, 1] {
                let head = [x + dx, y + dy, z + dz];
                if homes::bed(w, head)
                    && !taken.contains(&head)
                    && !l.occupied.as_ref().is_some_and(|o| o.contains(&head))
                    && nearby_sight(w, above(me.at, me.eye_height()), above(center(head), 0.75))
                {
                    best = d;
                    found = Some(head);
                    break;
                }
            }
        }
    }
    found
}

impl Life {
    pub(in crate::life::wildlife) fn village_watch(
        &mut self,
        w: &mut World,
        mobs: &[(usize, Mob)],
        players: &[Observer],
    ) {
        let now = self.time;
        if !now.is_multiple_of(100) || !w.generator().is_overworld() {
            return;
        }
        let mut people: Vec<_> = mobs
            .iter()
            .filter_map(|&(_, m)| {
                (m.kind == Villager && !m.infected && w.loaded_block(cell(m.at)).is_some())
                    .then_some(m)
            })
            .collect();
        if people.is_empty() {
            return;
        }
        people.sort_unstable_by_key(|m| m.id);
        let night = self.night();
        let mut taken = Vec::new();
        for &m in &people {
            let resting = night
                && !self
                    .brains
                    .get(&m.id)
                    .is_some_and(|b| b.plan.goal == Goal::Flee || b.alarm.is_some())
                && !mobs.iter().any(|(_, foe)| {
                    foe.threat
                        && dist(m.at, foe.at) <= 100.
                        && nearby_sight(
                            w,
                            above(m.at, m.eye_height()),
                            above(foe.at, foe.eye_height()),
                        )
                });
            let bed = if resting {
                nearest_bed(self, w, m, &taken)
            } else {
                None
            };
            let b = self
                .brains
                .entry(m.id)
                .or_insert_with(|| Brain::new(m, now));
            b.night_bed = bed;
            if let Some(p) = bed {
                taken.push(p);
                if dist(m.at, center(p)) <= 2.25 {
                    b.last_sleep = Some(now);
                }
            }
            if (now.is_multiple_of(200) || b.guard_seen.is_none())
                && mobs
                    .iter()
                    .any(|(_, other)| other.kind == IronGolem && close(m.at, other.at, 16.))
            {
                b.guard_seen = Some(now);
            }
        }
        if people.len() < 3 {
            return;
        }
        let mut travelers = None;
        for m in &people {
            let b = &self.brains[&m.id];
            if !b.can_call(now) {
                continue;
            }
            let panic = b.plan.goal == Goal::Flee;
            if !panic && (night || !now.is_multiple_of(1200)) {
                continue;
            }
            let enough = people
                .iter()
                .filter(|other| close(m.at, other.at, 10.) && self.brains[&other.id].can_call(now))
                .take(5)
                .count()
                >= if panic { 3 } else { 5 };
            if !enough
                || !panic
                    && !people.iter().any(|friend| {
                        friend.id != m.id
                            && dist(m.at, friend.at) <= 4.
                            && nearby_sight(
                                w,
                                above(m.at, m.eye_height()),
                                above(friend.at, friend.eye_height()),
                            )
                    })
            {
                continue;
            }
            let feet =
                travelers.get_or_insert_with(|| players.iter().map(|o| o.feet).collect::<Vec<_>>());
            if let Some(p) = self.call_guard(w, *m, feet) {
                self.spawn_creature(p, IronGolem);
                for other in &people {
                    if close(m.at, other.at, 10.) {
                        self.brains.get_mut(&other.id).unwrap().guard_seen = Some(now);
                    }
                }
            }
        }
    }

    fn call_guard(&self, w: &World, me: Mob, players: &[Point]) -> Option<Point> {
        let [x, y, z] = cell(me.at);
        let key = w.seed() ^ self.time.rotate_left(19) ^ me.id.rotate_left(43);
        (0..10).find_map(|attempt| {
            let draw = mix(key ^ attempt);
            let x = x + (draw % 17) as i32 - 8;
            let z = z + ((draw >> 32) % 17) as i32 - 8;
            let p = guard_column(w, [x, y, z])?;
            let m = Mob::unowned(IronGolem, p, false);
            (self.room_for(m) && self.clear_of_travelers(w, m, players)).then_some(p)
        })
    }
}

// Search downward to the first supporting surface. A rejected site must not
// tunnel through the roof. A golem's shoulders extend into the neighboring
// columns, so keep the full body in loaded space and out of solid blocks.
fn guard_column(w: &World, [x, y, z]: Cell) -> Option<Point> {
    let lo = (y - 6).max(w.min_y() + 1);
    let hi = (y + 6).min(w.max_y() - 3);
    for h in (lo..=hi).rev() {
        let b = w.loaded_block([x, h - 1, z])?;
        if !b.is_solid() {
            continue;
        }
        if !rustcraft_voxel::shape::full_face(b, [0, -1, 0]) || b == Block::Cactus {
            return None;
        }
        for a in x - 1..=x + 1 {
            for c in z - 1..=z + 1 {
                if w.loaded_block([a, h - 1, c])?.tall_barrier() {
                    return None;
                }
                for j in 0..=2 {
                    let block = w.loaded_block([a, h + j, c])?;
                    if block != Block::Air && !(j == 0 && terrain::water(block)) {
                        return None;
                    }
                }
            }
        }
        return Some([x as f32 + 0.5, h as f32, z as f32 + 0.5]);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shelter_recall_expires_at_one_day_and_guard_recall_at_thirty_seconds() {
        let me = Mob::unowned(Villager, [0., 100., 0.], false);
        let mut b = Brain::new(me, 0);
        let encoded = serde_json::to_string(&b).unwrap();
        assert!(!encoded.contains("last_sleep") && !encoded.contains("guard_seen"));
        b = serde_json::from_str(&encoded).unwrap();
        assert!(!b.can_call(1));
        b.last_sleep = Some(1);
        b.guard_seen = Some(10);
        assert!(!b.can_call(609));
        assert!(b.can_call(610));
        assert!(b.can_call(24000));
        assert!(!b.can_call(24001));
    }

    #[test]
    fn placement_walks_loaded_columns_only_and_allows_one_water_layer() {
        let mut w = World::new(9);
        let p = [15, 180, 8];
        assert!(guard_column(&w, p).is_none());
        assert_eq!(w.loaded_count(), 0);
        w.set(15, 179, 8, Block::Stone);
        assert!(guard_column(&w, p).is_none());
        assert_eq!(w.loaded_count(), 1);
        w.set(16, 179, 8, Block::Stone);
        let expected = Some([15.5, 180., 8.5]);
        assert_eq!(guard_column(&w, p), expected);
        w.set(15, 180, 8, Block::Water);
        assert_eq!(guard_column(&w, p), expected);
        w.set(15, 181, 8, Block::Water);
        assert!(guard_column(&w, p).is_none());
        w.set(15, 181, 8, Block::Air);
        w.set(16, 182, 8, Block::Stone);
        assert!(guard_column(&w, p).is_none());
        w.set(16, 182, 8, Block::Air);
        w.set(15, 179, 8, Block::Fence);
        assert!(guard_column(&w, p).is_none());
        w.set(15, 179, 8, Block::Stone);
        assert!(guard_column(&w, [15, 187, 8]).is_none());
        assert_eq!(guard_column(&w, [15, 186, 8]), expected);
        assert!(guard_column(&w, [15, 173, 8]).is_none());
        assert_eq!(guard_column(&w, [15, 174, 8]), expected);
    }
}
