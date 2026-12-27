use super::*;
use std::collections::BTreeMap;

const RADIUS: i32 = 8;

pub(super) fn bed(w: &World, head: Cell) -> bool {
    w.loaded_block(head)
        .is_some_and(|block| bed_site(w, head, block, None).is_some())
}

// A pending raid may see only the foot of a bed. Recover the matching
// head coordinate for distance and competition, never for normal housing.
pub(in crate::life::wildlife) fn bed_site(
    w: &World,
    p: Cell,
    block: Block,
    pending: Option<&BTreeMap<Cell, Block>>,
) -> Option<Cell> {
    let read = |p| {
        w.loaded_block(p).or_else(|| {
            let sites = pending?;
            w.edited_block(p)
                .map(Block::effective)
                .or_else(|| sites.get(&p).copied())
        })
    };
    let clear = |[x, y, z]: Cell| {
        y > w.min_y()
            && y + 2 < w.max_y()
            && read([x, y - 1, z]).map_or(pending.is_some(), |b| b.is_solid())
            && (1..=2).all(|dy| read([x, y + dy, z]).map_or(pending.is_some(), |b| b == Block::Air))
    };
    if block == Block::Bed {
        return clear(p).then_some(p);
    }
    if block.is_straw_bed()
        || !block.is_bed()
        || (!block.is_bed_head() && pending.is_none())
        || [p[0], p[2]]
            .into_iter()
            .any(|v| matches!(v, i32::MAX | i32::MIN))
    {
        return None;
    }
    let (other, expected) = block.bed_partner(p)?;
    let head = if block.is_bed_head() {
        if !read(other).map_or(pending.is_some(), |b| b == expected) {
            return None;
        }
        p
    } else {
        // Known heads are checked directly. A missing or mismatched one
        // is also conclusive when its block is loaded or explicitly edited.
        if read(other).is_some() {
            return None;
        }
        other
    };
    (clear(p) && clear(other)).then_some(head)
}

impl Life {
    /// Small settlements share a census. Count beds, not blocks. Require
    /// a clear approach, and count newborns immediately so two families
    /// cannot both take the last space during one tick.
    pub(in crate::life::wildlife) fn spare_bed(&self, w: &mut World, where_: Point) -> bool {
        if self.entities.len() >= 256 {
            return false;
        }
        let [x, y, z] = cell(where_);
        let residents = self
            .entities
            .iter()
            .filter(|e| {
                e.health > 0
                    && e.villager().is_some()
                    && dist(e.at, where_) <= (RADIUS * RADIUS) as f32
            })
            .count();
        let mut beds = 0;
        for dz in -RADIUS..=RADIUS {
            for dx in -RADIUS..=RADIUS {
                if dx * dx + dz * dz > RADIUS * RADIUS {
                    continue;
                }
                for dy in -1..=1 {
                    let head = [x + dx, y + dy, z + dz];
                    if bed(w, head)
                        && !self
                            .occupied
                            .as_ref()
                            .is_some_and(|occupied| occupied.contains(&head))
                        && clear_line(w, above(where_, 1.4), above(center(head), 1.))
                    {
                        beds += 1;
                        if beds > residents {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }
}

pub(in crate::life::wildlife) fn child(
    w: &World,
    at: Point,
    a: &Entity,
    b: &Entity,
    now: u64,
) -> u8 {
    let origin = match mix(w.seed() ^ a.id.rotate_left(27) ^ b.id ^ now.rotate_left(7)) % 4 {
        0 => a.villager().unwrap().origin,
        1 => b.villager().unwrap().origin,
        _ => Origin::at(w, at),
    };
    Outfit::newcomer(origin).code()
}

#[test]
fn a_straw_bed_is_not_villager_housing() {
    let mut w = World::new(79);
    let head = [0, 116, 0];
    for z in 0..2 {
        w.set(0, 115, z, Block::Stone);
    }
    for foot in [Block::YellowBedFootNorth, Block::StrawBedFootNorth] {
        w.set(0, 116, 1, foot);
        w.set(0, 116, 0, foot.bed_partner([0, 116, 1]).unwrap().1);
        assert_eq!(bed(&w, head), foot == Block::YellowBedFootNorth);
    }
}

impl Life {
    /// Sample the previous tick once, after both machine and hand strikes.
    /// Share the bed search between listeners. Never load a distant column.
    pub(in crate::life::wildlife) fn hear_bells(&mut self, w: &World, mobs: &[(usize, Mob)]) {
        use rustcraft_voxel::{ChunkPos, machines::Instrument};
        if self.notes.is_empty() {
            return;
        }
        let mut sections = std::collections::BTreeMap::new();
        for &(_, me) in mobs {
            if me.kind != Creature::Villager
                || self
                    .brains
                    .get(&me.id)
                    .and_then(|b| b.bell_refuge)
                    .is_some_and(|(_, until)| until > self.time)
            {
                continue;
            }
            if !self.notes.iter().any(|n| {
                n.tick.checked_add(1) == Some(self.time)
                    && n.instrument == Instrument::Chime
                    && dist(me.at, center(n.at)) <= 32. * 32.
                    && w.loaded_block(n.at).is_some_and(|b| b.launch_id() == 4288)
            }) {
                continue;
            }
            let [x, y, z] = cell(me.at);
            let mut best = None;
            let mut distance = 32. * 32.;
            for cx in (x - 32).div_euclid(16)..=(x + 32).div_euclid(16) {
                for cz in (z - 32).div_euclid(16)..=(z + 32).div_euclid(16) {
                    let pos = ChunkPos { x: cx, z: cz };
                    let Some(column) = w.loaded(pos) else {
                        continue;
                    };
                    for section in ((y - 32).max(w.min_y()) - w.min_y()) / 16
                        ..=((y + 32).min(w.max_y() - 1) - w.min_y()) / 16
                    {
                        if column.uniform_section(section as usize).is_some() {
                            continue;
                        }
                        let beds = sections.entry((pos, section)).or_insert_with(|| {
                            let mut beds = Vec::new();
                            let start = w.min_y() + section * 16;
                            for h in start..start + 16 {
                                for dz in 0..16 {
                                    for dx in 0..16 {
                                        if column.get_signed(dx, h, dz).launch_id() == 26 {
                                            let head =
                                                [cx * 16 + dx as i32, h, cz * 16 + dz as i32];
                                            if bed(w, head) {
                                                beds.push(head);
                                            }
                                        }
                                    }
                                }
                            }
                            beds
                        });
                        for &head in beds.iter() {
                            let d = dist(me.at, center(head));
                            if d <= distance {
                                distance = d;
                                best = Some(head);
                            }
                        }
                    }
                }
            }
            if let Some(head) = best {
                let brain = self
                    .brains
                    .entry(me.id)
                    .or_insert_with(|| Brain::new(me, self.time));
                brain.bell_refuge = Some((head, self.time + 200));
                brain.next_thought = self.time;
            }
        }
    }
}

#[test]
fn village_bell_sends_nearby_residents_to_the_closest_complete_bed() {
    let mut w = World::new(7);
    let mut l = Life::default();
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    for x in 0..=36 {
        w.set(x, 115, 0, Block::Stone);
    }
    w.set(0, 116, 0, Block::Bell);
    w.set(1, 116, 0, Block::Bed);
    w.set(8, 116, 0, Block::Bed);
    for x in [6.5, 34.5] {
        l.entity([x, 116., 0.5], Body::Creature(Creature::Villager), 20);
    }
    let ids = [l.entities[0].id, l.entities[1].id];
    crate::life::village::ring(&mut l.notes, l.time, [0, 116, 0]);
    l.tick(&mut w, &[[14., 116., 1.]]);
    assert_eq!(l.brains[&ids[0]].bell_refuge.unwrap().0, [8, 116, 0]);
    assert_eq!(l.brains[&ids[0]].plan.goal, Goal::Shelter);
    assert!(l.brains[&ids[1]].bell_refuge.is_none());
}

// The settlement model has a census rather than permanent bed claims.
// Match each living resident to one distinct home as for a birth. This runs
// only at a custom cat attempt, and never pulls distant columns into memory.
impl Life {
    pub(in crate::life::wildlife) fn five_homes(&self, w: &World, site: Cell) -> bool {
        let mut claimed = Vec::with_capacity(5);
        let mut close = false;
        for resident in self
            .entities
            .iter()
            .filter(|e| {
                e.health > 0 && e.villager().is_some() && dist(e.at, center(site)) <= 57. * 57.
            })
            .take(64)
        {
            let [x, y, z] = cell(resident.at);
            let mut nearest = None;
            let mut best = i32::MAX;
            for dx in -RADIUS..=RADIUS {
                for dz in -RADIUS..=RADIUS {
                    let d = dx * dx + dz * dz;
                    if d > RADIUS * RADIUS || d >= best {
                        continue;
                    }
                    for dy in [0, -1, 1] {
                        let p = [x + dx, y + dy, z + dz];
                        if dist(center(site), center(p)) <= 48. * 48.
                            && !claimed.contains(&p)
                            && bed(w, p)
                        {
                            nearest = Some(p);
                            best = d;
                            break;
                        }
                    }
                }
            }
            if let Some(p) = nearest {
                close |= site
                    .into_iter()
                    .zip(p)
                    .all(|(a, b)| a.div_euclid(16).abs_diff(b.div_euclid(16)) <= 2);
                claimed.push(p);
                if close && claimed.len() >= 5 {
                    return true;
                }
            }
        }
        false
    }
}
