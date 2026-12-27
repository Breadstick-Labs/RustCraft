//! Village visitors and the ownerless black cat in a swamp hut have their
//! own arrival rules. A resident slot lasts across visits and does not
//! depend on the roaming population cap.
use super::*;
use Creature::{Cat, Witch};
use rustcraft_voxel::structures::{Kind, Site, sites_in};

pub(super) fn coat(draw: u64, hut: bool, full: bool) -> Form {
    let color = if hut {
        1
    } else if full {
        (draw % 11) as u8
    } else {
        let k = (draw % 10) as u8;
        k + u8::from(k >= 1)
    };
    Form::breed(Cat, color, (mix(draw ^ 0x8ff2_4d6b) & 1) as u8)
}

fn candidate(players: &[Point], draw: u64) -> Cell {
    let [x, y, z] = cell(players[(draw % players.len() as u64) as usize]);
    let step = |r: u64| (8 + (r % 24) as i32) * if r & 256 == 0 { 1 } else { -1 };
    [x + step(mix(draw)), y, z + step(mix(draw ^ 1))]
}

fn hut(w: &World, q: ChunkPos) -> Option<Site> {
    if !w.generator().has_furnished_landmarks() || w.loaded(q).is_none() {
        return None;
    }
    let x = q.x * 16 + 8;
    let z = q.z * 16 + 8;
    // A potential center must still contain a raised workroom floor.
    // Query the more expensive site planner only for an intact floor.
    let y = w.surface(x, z).height.max(62);
    if w.loaded_block([x, y + 3, z]) != Some(Block::SprucePlanks) {
        return None;
    }
    sites_in(w.generator(), w.seed(), q)
        .into_iter()
        .find(|s| s.kind == Kind::SwampHut && s.origin == [x, y, z])
}

pub(super) fn workroom(w: &World, p @ [x, _, z]: Cell) -> Option<Cell> {
    let site = hut(w, ChunkPos::at(x, z))?;
    let [a, b, c] = site.origin;
    site.in_swamp_hut_room(p).then_some([a, b + 4, c])
}

impl Life {
    fn cats_here(&self, site: Cell, radius: f32) -> usize {
        let [x, _, z] = center(site);
        self.entities
            .iter()
            .filter(|e| {
                if e.health == 0 || !matches!(e.body, Body::Creature(Cat) | Body::Young(Cat)) {
                    return false;
                }
                let m = Mob::unowned(Cat, e.at, matches!(e.body, Body::Young(_)));
                let reach = radius + 0.5 + m.radius();
                (e.at[0] - x).abs() < reach
                    && (e.at[2] - z).abs() < reach
                    && e.at[1] < site[1] as f32 + 9.
                    && e.at[1] + m.height() > site[1] as f32 - 8.
            })
            .take(5)
            .count()
    }

    pub(super) fn stray_cat(&mut self, w: &mut World, players: &[Point]) {
        let draw = mix(w.seed() ^ 0xc471 ^ (self.time / 1200));
        let p @ [x, _, z] = candidate(players, draw);
        // A ten block square around the candidate must already be loaded.
        if ![-10, 0, 10].into_iter().all(|a| {
            [-10, 0, 10]
                .into_iter()
                .all(|b| w.loaded(ChunkPos::at(x + a, z + b)).is_some())
        }) {
            return;
        }
        let Some(pos) = self.spawn_position(w, p, Cat) else {
            return;
        };
        if !self.clear_of_travelers(w, Mob::unowned(Cat, pos, false), players) {
            return;
        }
        let persistent = if let Some([a, b, c]) = workroom(w, p) {
            // A first visit belongs to the marker, not the periodic attempt.
            if !self.sentries.occupied.contains(&[a + 1, b, c]) || self.cats_here(p, 16.) != 0 {
                return;
            }
            true
        } else {
            if self.cats_here(p, 48.) >= 5 || !self.five_homes(w, p) {
                return;
            }
            false
        };
        let full = (self.world_time() / DAY).is_multiple_of(8);
        self.spawn_creature(pos, Cat);
        let e = self.entities.last_mut().unwrap();
        e.form = coat(mix(draw ^ 2), persistent, full);
        if !persistent {
            self.wild_since.insert(e.id, self.time);
        }
    }

    pub(super) fn hut_residents(&mut self, w: &mut World, feet: Point, players: &[Point]) {
        if !w.generator().has_furnished_landmarks() {
            return;
        }
        let [x, _, z] = cell(feet);
        let p = ChunkPos::at(x, z);
        for dx in -1..=1 {
            for dz in -1..=1 {
                let q = ChunkPos {
                    x: p.x + dx,
                    z: p.z + dz,
                };
                let Some(site) = hut(w, q) else {
                    continue;
                };
                let [a, floor, c] = site.origin;
                let b = floor + 4;
                if dist(center([a, b, c]), feet) > ACTIVE_RADIUS * ACTIVE_RADIUS {
                    continue;
                }
                for (kind, offset, allowed) in [
                    (Cat, 1, self.rules.spawn_animals),
                    (Witch, -1, self.rules.allows_monsters()),
                ] {
                    let slot = [a + offset, b, c];
                    if !allowed
                        || self.sentries.occupied.contains(&slot)
                        || w.loaded_block([slot[0], b - 1, c]) != Some(Block::SprucePlanks)
                        || w.loaded_block(slot) != Some(Block::Air)
                        || w.loaded_block([slot[0], b + 1, c]) != Some(Block::Air)
                    {
                        continue;
                    }
                    let Some(pos) = self.spawn_position(w, slot, kind) else {
                        continue;
                    };
                    if !self.clear_of_travelers(w, Mob::unowned(kind, pos, false), players) {
                        continue;
                    }
                    self.sentries.occupied.insert(slot);
                    self.spawn_creature(pos, kind);
                    if kind == Cat {
                        self.entities.last_mut().unwrap().form = coat(
                            mix(w.seed() ^ a as u64 ^ (c as u64).rotate_left(32)),
                            true,
                            false,
                        );
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
