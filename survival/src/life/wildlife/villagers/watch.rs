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
    pub(in crate::life) fn sleeping_at_pillow(&self, at: Point) -> bool {
        self.kind == Villager && self.sleeping_at.is_some_and(|head| at == pillow(head))
    }

    fn can_call(&self, now: u64) -> bool {
        self.last_sleep
            .is_some_and(|tick| tick <= now && now - tick < NIGHT)
            && self
                .guard_seen
                .is_none_or(|tick| now.saturating_sub(tick) >= RECALL)
    }

    fn wake(&mut self, now: u64) {
        self.sleeping_at = None;
        self.night_bed = None;
        self.last_wake = Some(now);
        self.next_thought = now;
    }

    fn quiet(&self, now: u64) -> bool {
        self.plan.goal != Goal::Flee
            && self.alarm.is_none_or(|a| a.until <= now)
            && self.bell_refuge.is_none_or(|(_, until)| until <= now)
    }

    fn ready_to_talk(&self, now: u64) -> bool {
        self.sleeping_at.is_none()
            && self.quiet(now)
            && now.saturating_sub(self.last_gossip.unwrap_or_default()) >= 1200
    }
}

fn pillow(head: Cell) -> Point {
    above(head.map(|a| a as f32 + 0.5), 0.1875)
}

fn sees(w: &mut World, me: Mob, other: Mob) -> bool {
    terrain::loaded_sight(
        w,
        above(me.at, me.eye_height()),
        above(other.at, other.eye_height()),
    )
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
                    && terrain::loaded_sight(
                        w,
                        above(me.at, me.eye_height()),
                        above(center(head), 0.75),
                    )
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
    // The first use wakes the occupant. Another use can claim the bed.
    pub(in crate::life) fn wake_resident(&mut self, head: Cell) -> bool {
        for e in &self.entities {
            if e.health > 0
                && e.at == pillow(head)
                && let Some(b) = self.brains.get_mut(&e.id)
                && b.kind == Villager
                && b.sleeping_at == Some(head)
            {
                b.wake(self.time);
                return true;
            }
        }
        false
    }

    fn riding_resident(&self, id: u64) -> bool {
        self.passengers.contains_key(&id) || self.jockeys.iter().any(|j| j.rider == id)
    }

    // A resident must be able to step up and across the bed, even if
    // the pillow is visible over a waist-high block.
    fn enter_bed(&self, w: &mut World, me: Mob, head: Cell, players: &[Point]) -> bool {
        let at = pillow(head);
        let sleeper = Mob { at, ..me };
        let mut raised = me;
        raised.at[1] = at[1];
        dist(me.at, head.map(|a| a as f32 + 0.5)) < 4.
            && terrain::loaded_space(
                w,
                [me.at[0], me.at[1].min(at[1]), me.at[2]],
                me.radius(),
                me.height() + (me.at[1] - at[1]).abs(),
            )
            && raised.slide_with(w, at, true, terrain::TerrainRead::Loaded)
            && self.clear_of_travelers(w, sleeper, players)
            && !self.entities.iter().any(|e| {
                e.id != me.id
                    && e.health > 0
                    && e.collision_body()
                        .is_some_and(|other| sleeper.overlaps(other))
            })
    }

    // Spend both conversation cooldowns even when the caller cannot
    // summon a guard or a suitable spawn site cannot be found.
    fn exchange_news(
        &mut self,
        w: &mut World,
        me: Mob,
        residents: &[usize],
        mobs: &[(usize, Mob)],
    ) -> bool {
        let available = |m: Mob| {
            self.brains[&m.id].ready_to_talk(self.time)
                && !self.riding_resident(m.id)
                && self.workplace(m).is_none()
        };
        if !available(me) {
            return false;
        }
        let Some(friend) = residents.iter().map(|&i| mobs[i].1).find(|other| {
            other.id != me.id
                && dist(me.at, other.at) <= 5.
                && available(*other)
                && sees(w, me, *other)
        }) else {
            return false;
        };
        // One listener per conversation. Vary the speaker so that visiting
        // residents in ID order doesn't always favor the older neighbor.
        let key = w.seed() ^ me.id.rotate_left(37) ^ friend.id.rotate_left(13) ^ self.time;
        let (speaker, listener) = if mix(key) & 1 == 0 {
            (me.id, friend.id)
        } else {
            (friend.id, me.id)
        };
        self.recovery.share_news(speaker, listener, self.time, key);
        for id in [me.id, friend.id] {
            self.brains.get_mut(&id).unwrap().last_gossip = Some(self.time);
        }
        true
    }

    pub(in crate::life::wildlife) fn village_watch(
        &mut self,
        w: &mut World,
        mobs: &mut [(usize, Mob)],
        players: &[Observer],
    ) {
        if !w.generator().is_overworld() {
            return;
        }
        let now = self.time;
        let night = self.night();
        let search = night && now.is_multiple_of(100);
        let mut residents = Vec::new();
        let mut taken = Vec::new();
        for (i, &(_, m)) in mobs.iter().enumerate() {
            if m.kind != Villager || m.infected || w.loaded_block(cell(m.at)).is_none() {
                continue;
            }
            residents.push(i);
            let b = self
                .brains
                .entry(m.id)
                .or_insert_with(|| Brain::new(m, now));
            if let Some(head) = b.sleeping_at {
                taken.push(head);
            }
            if now.is_multiple_of(200)
                && mobs
                    .iter()
                    .any(|(_, other)| other.kind == IronGolem && close(m.at, other.at, 16.))
            {
                b.guard_seen = Some(now);
            }
        }
        if residents.is_empty() {
            return;
        }
        residents.sort_unstable_by_key(|&i| mobs[i].1.id);
        let travelers = std::cell::OnceCell::new();
        let feet = || travelers.get_or_init(|| players.iter().map(|o| o.feet).collect::<Vec<_>>());
        for &i in &residents {
            let (index, me) = mobs[i];
            let b = &self.brains[&me.id];
            if b.sleeping_at.is_none() && !search {
                continue;
            }
            let quiet = night
                && b.quiet(now)
                && !self.riding_resident(me.id)
                && !mobs
                    .iter()
                    .any(|(_, foe)| foe.threat && dist(me.at, foe.at) <= 100. && sees(w, me, *foe));
            if let Some(head) = b.sleeping_at {
                if !quiet
                    || me.at != pillow(head)
                    || !homes::bed(w, head)
                    || self.occupied.as_ref().is_some_and(|o| o.contains(&head))
                {
                    self.brains.get_mut(&me.id).unwrap().wake(now);
                }
                continue;
            }
            let bed = if quiet && b.last_wake.is_none_or(|t| now.saturating_sub(t) >= 100) {
                nearest_bed(self, w, me, &taken)
            } else {
                None
            };
            self.brains.get_mut(&me.id).unwrap().night_bed = bed;
            if let Some(head) = bed {
                taken.push(head);
                if self.enter_bed(w, me, head, feet()) {
                    let b = self.brains.get_mut(&me.id).unwrap();
                    b.sleeping_at = Some(head);
                    b.last_sleep = Some(now);
                    self.entities[index].at = pillow(head);
                    mobs[i].1.at = pillow(head);
                }
            }
        }

        for &i in &residents {
            let me = mobs[i].1;
            let brain = &self.brains[&me.id];
            let panic = brain.plan.goal == Goal::Flee;
            if panic {
                if !now.is_multiple_of(100) {
                    continue;
                }
            } else if night || !self.exchange_news(w, me, &residents, mobs) {
                continue;
            }
            let neighbors = || {
                residents
                    .iter()
                    .map(|&j| mobs[j].1)
                    .filter(|m| close(me.at, m.at, 10.))
            };
            let quorum = if panic { 3 } else { 5 };
            if self.brains[&me.id].can_call(now)
                && neighbors()
                    .filter(|m| self.brains[&m.id].can_call(now))
                    .take(quorum)
                    .count()
                    == quorum
                && let Some(p) = self.call_guard(w, me, feet())
            {
                self.spawn_creature(p, IronGolem);
                for other in neighbors() {
                    self.brains.get_mut(&other.id).unwrap().guard_seen = Some(now);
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
        for key in [
            "last_sleep",
            "guard_seen",
            "sleeping_at",
            "last_wake",
            "last_gossip",
        ] {
            assert!(!encoded.contains(key));
        }
        b = serde_json::from_str(&encoded).unwrap();
        assert!(!b.can_call(1));
        b.last_sleep = Some(1);
        b.guard_seen = Some(10);
        b = serde_json::from_slice(&serde_json::to_vec(&b).unwrap()).unwrap();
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
