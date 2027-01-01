//! Ordinary drops become available after half a second. A deliberate toss
//! gives the player two seconds to step away or pass an item to a friend.
use super::{Body, Entity, Point, World, cell};
use rustcraft_voxel::{Block, player};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

const DROP_DELAY: u32 = 10;
const TOSS_DELAY: u32 = 40;

impl super::Explorer {
    /// First top up matching hands, then try the rest of the inventory.
    /// A chest hides offhand changes until its inventory listener closes.
    pub(super) fn pick_up_drop(&mut self, stack: crate::Stack) -> Option<crate::Stack> {
        let mut rest = Some(stack);
        let mut merge = |slot: &mut Option<crate::Stack>| {
            rest.is_some()
                && slot.is_some_and(|held| held.matches(stack))
                && crate::Pack::transfer(&mut rest, slot, false)
        };
        let selected = self
            .pack
            .items
            .belt
            .get_mut(self.selected)
            .is_some_and(&mut merge);
        let offhand = merge(&mut self.gear.offhand);
        let left = rest.and_then(|s| self.pack.items.reclaim(s));
        if selected || rest != left || offhand && !self.external_menu() {
            self.received_item(stack);
        }
        left
    }
}
// Still-water flotation: a drop floats with its bottom center a draft
// below the waterline; LIFT nudges it back inside the rest band.
const BUOY_LIFT: f32 = 0.02;
const BUOY_DRAFT: f32 = 0.15;
const BUOY_BAND: f32 = 0.1;

/// Nether stars stay on the ground twice as long as other drops.
pub(super) fn lifetime(item: u16) -> u32 {
    if item == 689 { 12_000 } else { 6_000 }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
struct Motion {
    velocity: Point,
    tossed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    thrower: Option<u64>,
    // Creature and player IDs are separate namespaces. Only a player
    // thrower can be reassigned when a solo world moves to a server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    allay: Option<u64>,
    // Dolphin play delays retrieval without extending the drop's lifetime.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    play_until: Option<u32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Motions(BTreeMap<u64, Motion>);

// A quarter-block item box, expanded half a block on each horizontal
// side, must overlap the other box. Touching faces alone don't overlap.
const REACH: Point = [0.75, 0.25, 0.75];
// Preserve the original priority across cells. A miss among the first
// 32 capacity-compatible piles no longer rules out the remaining ones.
const FIRST_CHOICES: usize = 32;
// Budget one float significand per axis for the auxiliary tree. Even a
// pathological insertion order falls back to an exact search at the leaf.
const SPLIT_DEPTH: u32 = 3 * f32::MANTISSA_DIGITS;
type Rank = (u8, usize);

fn overlaps(a: Point, b: Point) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() < REACH[k])
}

#[derive(Default)]
struct Piles {
    by_size: BTreeSet<Rank>,
    bounds: Option<Box<Extent>>,
}

struct Extent {
    low: Point,
    high: Point,
    split: Option<Split>,
}

impl Extent {
    fn include(&mut self, at: Point) {
        for (k, p) in at.into_iter().enumerate() {
            self.low[k] = self.low[k].min(p);
            self.high[k] = self.high[k].max(p);
        }
    }
}

struct Split {
    axis: usize,
    cut: f32,
    sides: [Piles; 2],
}

impl Split {
    fn side(&mut self, at: Point) -> &mut Piles {
        &mut self.sides[usize::from(at[self.axis] >= self.cut)]
    }
}

impl Piles {
    fn insert(&mut self, rank: Rank, at: Point) {
        self.by_size.insert(rank);
        if let Some(bounds) = &mut self.bounds {
            bounds.include(at);
            if let Some(split) = &mut bounds.split {
                split.side(at).insert(rank, at);
            }
        }
    }

    fn remove(&mut self, rank: Rank, at: Point) {
        self.by_size.remove(&rank);
        // A removed extreme can only make the bounds conservative. The
        // whole index lives for just one grouping pass.
        if let Some(bounds) = &mut self.bounds
            && let Some(split) = &mut bounds.split
        {
            split.side(at).remove(rank, at);
        }
    }

    // Only a crowded miss builds a spatial index. Split along a failed
    // overlap axis so a whole pile of distant, individually eligible
    // stacks can be skipped instead of rescanned for every new arrival.
    fn nearby(&mut self, entities: &[Entity], at: Point, limit: Rank, depth: u32) -> Option<Rank> {
        let mut ordered = self.by_size.range(..=limit).rev().copied();
        if depth == 0 || self.by_size.len() <= FIRST_CHOICES {
            return ordered.find(|&(_, i)| overlaps(at, entities[i].at));
        }
        let first = ordered.next()?;
        let p = entities[first.1].at;
        let Some(axis) = (0..3).find(|&k| (at[k] - p[k]).abs() >= REACH[k]) else {
            return Some(first);
        };
        let Some(bounds) = &mut self.bounds else {
            // Answer the first miss while collecting bounds. Avoid building
            // child sets for a pile that will never be searched again.
            let mut b = Extent {
                low: p,
                high: p,
                split: None,
            };
            let mut best = None;
            for &rank in &self.by_size {
                let point = entities[rank.1].at;
                b.include(point);
                if rank <= limit && overlaps(at, point) {
                    best = Some(rank);
                }
            }
            self.bounds = Some(Box::new(b));
            return best;
        };
        if (0..3).any(|k| at[k] - bounds.high[k] >= REACH[k] || bounds.low[k] - at[k] >= REACH[k]) {
            return None;
        }
        let split = bounds.split.get_or_insert_with(|| {
            let lo = bounds.low[axis];
            let hi = bounds.high[axis];
            debug_assert!(lo < hi);
            let mid = lo.midpoint(hi);
            // Adjacent representable positions still go to separate sides.
            let cut = if mid > lo { mid } else { hi };
            let mut split = Split {
                axis,
                cut,
                sides: Default::default(),
            };
            for &rank in &self.by_size {
                split.side(entities[rank.1].at).by_size.insert(rank);
            }
            split
        });
        // Keep the fullest fitting stack, then the original index tie-break.
        split
            .sides
            .iter_mut()
            .filter_map(|s| s.nearby(entities, at, limit, depth - 1))
            .max()
    }
}

impl Motions {
    pub(super) fn check_records(&self, ids: crate::life::identity::Issued) -> std::io::Result<()> {
        ids.map(&self.0)?;
        Ok(())
    }

    /// A side obstruction snaps off a new cactus tip. Give the cutting a
    /// short kick into open space so a channel beside the sand can catch it.
    pub(super) fn deflect_cactus(&mut self, w: &mut World, id: u64, [x, y, z]: [i32; 3]) {
        if w.get(x, y - 1, z) != Block::Cactus {
            return;
        }
        for [dx, dz] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
            if w.get(x - dx, y, z - dz).is_solid() && !w.get(x + dx, y, z + dz).is_solid() {
                self.0.insert(
                    id,
                    Motion {
                        velocity: [dx as f32 * 0.11, 0.14, dz as f32 * 0.11],
                        ..Default::default()
                    },
                );
                break;
            }
        }
    }

    pub(super) fn toss(&mut self, id: u64, direction: Point, owner: u64) {
        let mut velocity = direction.map(|d| d * 0.25);
        velocity[1] += 0.1;
        self.0.insert(
            id,
            Motion {
                velocity,
                tossed: true,
                thrower: Some(owner),
                ..Motion::default()
            },
        );
    }

    pub(super) fn can_collect(&self, item: &Entity, feet: Point) -> bool {
        self.available(item) && player::can_collect(feet, item.at)
    }

    pub(super) fn thrower(&self, id: u64) -> Option<u64> {
        self.0.get(&id)?.thrower
    }

    pub(super) fn assign_solo_owner(&mut self, owner: u64) {
        for motion in self.0.values_mut() {
            if motion.thrower == Some(0) {
                motion.thrower = Some(owner);
            }
        }
    }

    pub(super) fn delivering_allay(&self, id: u64) -> Option<u64> {
        self.0.get(&id)?.allay
    }

    pub(super) fn allay_delivery(&mut self, id: u64, courier: u64, velocity: Point) {
        self.0.insert(
            id,
            Motion {
                velocity,
                allay: Some(courier),
                ..Default::default()
            },
        );
    }

    pub(super) fn deliver(&mut self, id: u64, velocity: Point) {
        self.0.insert(
            id,
            Motion {
                velocity,
                ..Motion::default()
            },
        );
    }

    /// Reeling changes momentum, never the pickup delay or the original thrower.
    pub(super) fn reel(&mut self, id: u64, impulse: Point) {
        let motion = self.0.entry(id).or_default();
        for (speed, add) in motion.velocity.iter_mut().zip(impulse) {
            *speed += add;
        }
    }

    pub(super) fn available(&self, item: &Entity) -> bool {
        item.age >= DROP_DELAY
            && self.0.get(&item.id).is_none_or(|m| {
                (!m.tossed || item.age >= TOSS_DELAY)
                    && m.play_until.is_none_or(|end| item.age >= end)
            })
    }

    pub(super) fn play(&mut self, item: &Entity, velocity: Point) -> bool {
        if !matches!(item.body, Body::Drop(_)) || !self.available(item) {
            return false;
        }
        let m = self.0.entry(item.id).or_default();
        m.velocity = velocity;
        m.play_until = Some(item.age.saturating_add(TOSS_DELAY));
        true
    }

    // A toss can land beside an older pile without crossing a cell boundary.
    // Return true once on contact, not on every subsequent gravity check.
    pub(super) fn advance(&mut self, w: &mut World, item: &mut Entity) -> bool {
        let mut motion = self.0.get(&item.id).copied().unwrap_or_default();
        let descending = motion.velocity[1] < 0.;
        let v = &mut motion.velocity;
        // Loose stacks float up through still water; a running stream
        // accelerates them even along the floor, including the last
        // shallow cell.
        let contact = w.water_contact(item.at, 0.25);
        if let Some(water) = contact {
            let flow = water.flow;
            for axis in 0..3 {
                v[axis] += flow[axis] * 0.014;
            }
            if water.bubbles {
                v[1] = if flow[1] > 0. {
                    (v[1] + 0.12).min(0.55)
                } else {
                    (v[1] - 0.05).max(-0.245)
                };
            } else if flow == [0.; 3] {
                let at = item.at;
                let [x, y, z] = at.map(|c| c.floor() as i32);
                let above = w.get(x, y + 1, z);
                if above.is_water_source() {
                    // A full source overhead keeps the waterline well above
                    // the rest band, so deep still water always lifts.
                    v[1] += BUOY_LIFT;
                } else {
                    // Sample the waterline from the cell above when it holds
                    // water, otherwise from the drop's own cell.
                    let surface = if above.water_level().is_some() {
                        w.water_surface([at[0], (y + 1) as f32, at[2]])
                    } else {
                        water
                            .surface
                            .unwrap_or_else(|| w.water_surface([at[0], y as f32, at[2]]))
                    };
                    let dy = surface - BUOY_DRAFT - at[1];
                    if dy > BUOY_BAND {
                        v[1] += BUOY_LIFT;
                    } else if dy < -BUOY_BAND {
                        v[1] = (v[1] - 0.02).max(-0.9);
                    } else {
                        v[1] = 0.;
                    }
                }
            } else {
                v[1] = (v[1] - 0.02).max(-0.9);
            }
        } else if matches!(item.body, Body::Drop(stack) if stack.resists_fire())
            && w.medium(item.at).is_lava()
        {
            // Keep the same draft on a sloping sheet as on a pool.
            // A submerged cell boundary is never a resting surface.
            let [x, y, z] = cell(item.at);
            if w.get(x, y + 1, z).is_lava() || w.water_surface(item.at) - item.at[1] > BUOY_DRAFT {
                v[1] = (v[1].max(0.) + BUOY_LIFT).min(0.08);
            } else {
                v[1] = 0.;
            }
        } else {
            v[1] = (v[1] - 0.04).max(-0.9);
        }
        if let Some(top) = w.geyser_top(item.at, 0.125, 0.25) {
            v[1] = (top as f32 - item.at[1]).min(0.6);
        }
        let falling = v[1] < 0.;
        let before = item.at;
        let requested = *v;
        player::move_pickup(w, &mut item.at, v);
        let grounded = falling && v[1] == 0.;
        // A flowing sheet can lift a grounded stack over the 1/16-block
        // lip between tilled soil and the collection channel. Retry only
        // the clipped distance, respecting both headroom and solid walls.
        if grounded && contact.is_some() && item.at[1].fract() == 15. / 16. {
            let mut step = [0., 1. / 16., 0.];
            for axis in [0, 2] {
                if requested[axis] != 0. && v[axis] == 0. {
                    step[axis] = requested[axis] - (item.at[axis] - before[axis]);
                }
            }
            if step[0] != 0. || step[2] != 0. {
                let mut trial = item.at;
                player::move_pickup(w, &mut trial, &mut step);
                if step[1] != 0. && (step[0] != 0. || step[2] != 0.) {
                    item.at = trial;
                    for axis in [0, 2] {
                        if step[axis] != 0. {
                            v[axis] = requested[axis];
                        }
                    }
                }
            }
        }
        let [x, y, z] = item.at;
        // A low-friction bed keeps momentum across a dry block between
        // two independently fed streams. Flying past ice has no effect.
        let drag = if grounded
            && (v[0] != 0. || v[2] != 0.)
            && let Some(friction) = w
                .get(x.floor() as i32, y.floor() as i32 - 1, z.floor() as i32)
                .ice_friction()
        {
            friction - if contact.is_some() { 0.07 } else { 0.02 }
        } else if contact.is_some() {
            0.8
        } else if grounded {
            0.55
        } else {
            0.98
        };
        v[1] *= if contact.is_some() { 0.8 } else { 0.98 };
        for i in [0, 2] {
            v[i] *= drag;
            if v[i].abs() < 0.005 {
                v[i] = 0.;
            }
        }
        // Resting items need no velocity record. Check support each tick
        // so removing a shelf lets all the stacks on it fall again.
        if item.age >= TOSS_DELAY {
            motion.tossed = false;
            // The recipient may be a piglin or sulfur cube. Their turn is
            // after the pickup delay, so keep the thrower through landing.
            if !matches!(item.body, Body::Drop(crate::Stack { id: 266 | 46, .. })) {
                motion.thrower = None;
            }
        }
        motion.play_until = motion.play_until.filter(|&until| item.age < until);
        if *v == [0.; 3]
            && !motion.tossed
            && motion.play_until.is_none()
            && motion.allay.is_none()
            && motion.thrower.is_none()
        {
            self.remove(item.id);
        } else {
            self.0.insert(item.id, motion);
        }
        grounded && (descending || before[1] != item.at[1])
    }

    /// Only the host coalesces drops. Store indices, since the wildlife step
    /// still needs its original entity order until it sweeps dead bodies.
    pub(super) fn group(&mut self, entities: &mut [Entity], drops: &[usize]) {
        let mut bins = HashMap::<_, Piles>::new();
        let mut crowded = Vec::new();
        for &i in drops {
            let Body::Drop(stack) = entities[i].body else {
                continue;
            };
            let Some(def) = crate::item(stack.id) else {
                continue;
            };
            if stack.count == 0
                || stack.count >= def.limit
                || stack.hive_bees().is_some_and(|n| n > 0)
            {
                continue;
            }
            // A toss is private to its delay group until it becomes public.
            // Old saves lack the thrower ID, so leave these tosses alone.
            let owner = match self.0.get(&entities[i].id) {
                Some(m) if m.play_until.is_some_and(|end| entities[i].age < end) => continue,
                // Never merge a delivery into an unrelated pile. A player
                // picking up a single item must know which one it was.
                Some(m) if m.allay.is_some() || m.tossed && m.thrower.is_none() => continue,
                Some(m) => m.thrower,
                None => None,
            };
            // A steady stream of fresh drops must never keep postponing
            // collection of a stack that is ready to pick up this tick.
            // Gold and TNT retain their thrower for animal interactions
            // even after the thrower's pickup delay ends.
            let ready = self.available(&entities[i]);
            let key = |pos| (pos, stack.id, stack.meta, owner, ready);
            let at = entities[i].at;
            // Only finite positions can overlap or define a spatial split.
            if !at.into_iter().all(f32::is_finite) {
                continue;
            }
            let lo = cell(std::array::from_fn(|k| at[k] - REACH[k]));
            let hi = cell(std::array::from_fn(|k| at[k] + REACH[k]));
            let limit = (def.limit - stack.count, usize::MAX);
            let mut target = None;
            crowded.clear();
            'search: for x in lo[0]..=hi[0] {
                for y in lo[1]..=hi[1] {
                    for z in lo[2]..=hi[2] {
                        let pos = [x, y, z];
                        let Some(bucket) = bins.get_mut(&key(pos)) else {
                            continue;
                        };
                        let mut ordered = bucket.by_size.range(..=limit).rev().copied();
                        if let Some(rank) = ordered
                            .by_ref()
                            .take(FIRST_CHOICES)
                            .find(|&(_, j)| overlaps(at, entities[j].at))
                        {
                            bucket.remove(rank, entities[rank.1].at);
                            target = Some(rank);
                            break 'search;
                        }
                        if ordered.next().is_some() {
                            crowded.push(pos);
                        }
                    }
                }
            }
            // Only search deeper after every cell misses. A reachable
            // neighbor in a later cell still wins over a newly found pile.
            if target.is_none() {
                target = crowded.iter().find_map(|&pos| {
                    let bucket = bins.get_mut(&key(pos))?;
                    let rank = bucket.nearby(entities, at, limit, SPLIT_DEPTH)?;
                    bucket.remove(rank, entities[rank.1].at);
                    Some(rank)
                });
            }
            let mut survivor = i;
            if let Some((count, j)) = target {
                let (keep, gone) = if count > stack.count { (j, i) } else { (i, j) };
                entities[keep].body = Body::Drop(crate::Stack {
                    count: stack.count + count,
                    ..stack
                });
                // Same delay class: the younger age preserves both
                // the longer pickup delay and the longer lifetime.
                entities[keep].age = entities[i].age.min(entities[j].age);
                entities[gone].health = 0;
                self.remove(entities[gone].id);
                survivor = keep;
            }
            if let Body::Drop(s) = entities[survivor].body
                && s.count < def.limit
            {
                bins.entry(key(cell(entities[survivor].at)))
                    .or_default()
                    .insert((s.count, survivor), entities[survivor].at);
            }
        }
    }

    pub(super) fn remove(&mut self, id: u64) {
        self.0.remove(&id);
    }

    pub(super) fn prune(&mut self, entities: &[Entity]) {
        if !self.0.is_empty() {
            let live: BTreeSet<_> = entities
                .iter()
                .filter(|e| matches!(e.body, Body::Drop(_)))
                .map(|e| e.id)
                .collect();
            self.0.retain(|id, _| live.contains(id));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Stack, life::Life};

    fn pair(delta: Point, a: Stack, b: Stack) -> Life {
        let mut life = Life::default();
        life.drop_stack([0.; 3], a);
        life.drop_stack(delta, b);
        life
    }

    fn merge(life: &mut Life) -> usize {
        let indices = (0..life.entities.len()).collect::<Vec<_>>();
        life.pickups.group(&mut life.entities, &indices);
        life.entities.retain(|e| e.health > 0);
        life.entities.len()
    }

    #[test]
    fn overlap_respects_vertical_faces_metadata_limits_and_ties() {
        let s = Stack::one(35);
        for axis in 0..3 {
            for sign in [-1., 1.] {
                let mut delta = [0.; 3];
                delta[axis] = sign * if axis == 1 { 0.25 } else { 0.75 };
                assert_eq!(merge(&mut pair(delta, s, s)), 2);
                delta[axis] *= 0.999;
                let mut life = pair(delta, s, s);
                assert_eq!(merge(&mut life), 1);
                assert_eq!(life.entities[0].id, 2);
            }
        }
        for (a, b) in [
            (s, Stack { meta: 1, ..s }),
            (s, Stack::one(45)),
            (Stack::one(257), Stack::one(257)),
            (Stack { count: 33, ..s }, Stack { count: 32, ..s }),
        ] {
            assert_eq!(merge(&mut pair([0.; 3], a, b)), 2);
        }
        let mut life = pair([0.; 3], Stack { count: 63, ..s }, s);
        life.entities[0].age = 5998;
        life.entities[1].age = 11;
        assert_eq!(merge(&mut life), 1);
        assert_eq!((life.entities[0].id, life.entities[0].age), (1, 11));
        assert!(matches!(life.entities[0].body, Body::Drop(stack) if stack.count == 64));
    }

    #[test]
    fn delayed_tosses_only_join_the_same_thrower_and_keep_the_longest_delay() {
        let s = Stack::one(45);
        let mut life = pair([0.; 3], s, s);
        life.entities[0].age = 39;
        life.entities[1].age = 2;
        life.pickups.toss(1, [0.; 3], 1);
        assert_eq!(merge(&mut life), 2);
        life.pickups.toss(2, [0.; 3], 2);
        assert_eq!(merge(&mut life), 2);
        life.pickups.toss(2, [0.; 3], 1);
        let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        assert_eq!(merge(&mut life), 1);
        assert_eq!(life.pickups.0.len(), 1);
        let pile = &mut life.entities[0];
        assert_eq!(pile.age, 2);
        pile.age = 39;
        assert!(!life.pickups.can_collect(pile, pile.at));
        pile.age = 40;
        assert!(life.pickups.can_collect(pile, pile.at));
    }

    #[test]
    fn a_fresh_toss_cannot_reset_or_skip_the_delay_of_an_attributed_drop() {
        let mut w = World::new(71);
        w.set(0, 115, 0, Block::Stone);
        for id in [46, 266] {
            for first in [1, 2] {
                let mut life = Life::default();
                for count in [first, 3 - first] {
                    life.drop_stack(
                        [0.5, 116., 0.5],
                        Stack {
                            count,
                            ..Stack::one(id)
                        },
                    );
                    life.pickups.toss(life.next_id, [0.; 3], 7);
                }
                advance_ticks(&mut life, &mut w, 0, 40);
                assert_eq!(life.pickups.thrower(1), Some(7));
                assert_eq!(merge(&mut life), 2);
                advance_ticks(&mut life, &mut w, 1, 39);
                assert_eq!(merge(&mut life), 2);
                assert!(life.pickups.available(&life.entities[0]));
                assert!(!life.pickups.available(&life.entities[1]));
                advance_ticks(&mut life, &mut w, 1, 1);
                assert_eq!(merge(&mut life), 1);
                let pile = &life.entities[0];
                assert_eq!(life.pickups.thrower(pile.id), Some(7));
                assert!(life.pickups.available(pile));
            }
        }
    }

    #[test]
    fn oversized_neighbors_do_not_hide_a_compatible_stack() {
        let mut life = Life::default();
        for count in std::iter::once(32).chain([33; 128]).chain([32]) {
            life.drop_stack(
                [0.; 3],
                Stack {
                    count,
                    ..Stack::one(4)
                },
            );
        }
        assert_eq!(merge(&mut life), 129);
        assert!(matches!(life.entities.last().unwrap().body, Body::Drop(s) if s.count == 64));
    }

    fn pile(life: &mut Life, at: Point, count: u8) {
        life.drop_stack(
            at,
            Stack {
                count,
                ..Stack::one(4)
            },
        );
    }

    #[test]
    fn distant_stacks_do_not_mask_a_neighbor_or_relax_touching_faces() {
        for (axis, reach) in REACH.into_iter().enumerate() {
            for n in [31, 32, 33, 127] {
                let mut life = Life::default();
                let at = [-0.9375, 0.0625, 0.0625];
                pile(&mut life, at, 33);
                let mut edge = at;
                edge[axis] += reach;
                for _ in 0..n {
                    pile(&mut life, edge, 33);
                }
                pile(&mut life, at, 1);
                assert_eq!(merge(&mut life), n + 1);
                assert!(matches!(life.entities[0].body, Body::Drop(s) if s.count == 34));
                assert!(
                    life.entities[1..]
                        .iter()
                        .all(|e| matches!(e.body, Body::Drop(s) if s.count == 33))
                );
            }
        }
    }

    #[test]
    fn crowded_search_keeps_visible_neighbors_then_ranks_hidden_piles() {
        for visible in [false, true] {
            let mut life = Life::default();
            for (x, count) in [(0.125, 34), (0.75, 34), (0.25, 33)] {
                pile(&mut life, [x, 0.875, 0.], count);
            }
            for _ in 0..40 {
                pile(&mut life, [0.96875, 0.875, 0.], 63);
            }
            if visible {
                // The next y cell already offered a reachable candidate.
                pile(&mut life, [0.1875, 1., 0.], 33);
            }
            for _ in 0..2 {
                pile(&mut life, [0.1875, 0.875, 0.], 1);
            }
            assert_eq!(merge(&mut life), 43 + usize::from(visible));
            assert!(matches!(life.entities[0].body, Body::Drop(s) if s.count == 34));
            let expected = if visible { 34 } else { 36 };
            assert!(matches!(life.entities[1].body, Body::Drop(s) if s.count == expected));
            if visible {
                assert!(matches!(life.entities[43].body, Body::Drop(s) if s.count == 35));
            }
        }
    }

    #[test]
    fn invalid_positions_cannot_win_a_crowded_merge() {
        let mut life = Life::default();
        pile(&mut life, [0.; 3], 33);
        for _ in 0..40 {
            pile(&mut life, [f32::NAN, 0., 0.], 33);
        }
        pile(&mut life, [0.; 3], 1);
        assert_eq!(merge(&mut life), 41);
        assert!(matches!(life.entities[0].body, Body::Drop(s) if s.count == 34));
    }

    #[test]
    fn split_distant_faces_leave_room_for_repeated_local_merges() {
        let mut life = Life::default();
        for i in 0..2048 {
            let mut at = [0.0625, 0., 0.0625];
            at[2 * (i % 2)] = 0.875 + i as f32 / 65536.;
            pile(&mut life, at, 33);
        }
        for _ in 0..2048 {
            pile(&mut life, [0.0625, 0., 0.0625], 1);
        }
        assert_eq!(merge(&mut life), 2048 + 32);
        assert!(
            life.entities[..2048]
                .iter()
                .all(|e| matches!(e.body, Body::Drop(s) if s.count == 33))
        );
        assert!(
            life.entities[2048..]
                .iter()
                .all(|e| matches!(e.body, Body::Drop(s) if s.count == 64))
        );
    }

    #[test]
    fn dense_farms_conserve_even_when_no_two_stacks_fit() {
        for count in [1, 33] {
            let mut life = Life::default();
            for _ in 0..4096 {
                life.drop_stack(
                    [0.; 3],
                    Stack {
                        count,
                        ..Stack::one(4)
                    },
                );
            }
            let start = std::time::Instant::now();
            let left = merge(&mut life);
            eprintln!("4096 x {count} -> {left} in {:?}", start.elapsed());
            assert_eq!(left, if count == 1 { 64 } else { 4096 });
            assert!(
                life.entities.iter().all(
                    |e| matches!(e.body, Body::Drop(s) if s.count==if count==1 {64} else {33})
                )
            );
        }
    }

    #[test]
    fn frost_drop_keeps_more_speed_on_blue_ice_but_none_of_the_bonus_on_bricks() {
        let mut w = World::new(71);
        let mut speed = |floor| {
            w.set(0, 115, 0, floor);
            let mut life = Life::default();
            life.drop_stack([0.5, 116., 0.5], Stack::one(4));
            let item = &mut life.entities[0];
            life.pickups.toss(item.id, [1., -0.4, 0.], 0);
            life.pickups.advance(&mut w, item);
            life.pickups.0[&item.id].velocity[0]
        };
        assert_eq!(speed(Block::PackedIceBricks), speed(Block::Stone));
        assert_eq!(speed(Block::PackedIce), speed(Block::Ice));
        assert!(speed(Block::PackedIce) > speed(Block::ChiseledPackedIce));
        assert!(speed(Block::BlueIce) > speed(Block::PackedIce));
    }

    fn pool() -> (World, Life) {
        let mut w = World::new(64);
        // The same clean box the irrigation channel carves, filled with a
        // two-deep still pool under the 112 bank.
        for x in 10..=21 {
            for z in -1..=1 {
                for y in 109..=113 {
                    let wall = y == 109 || (y == 110 && (z != 0 || x == 11 || x == 20));
                    w.set(x, y, z, if wall { Block::Stone } else { Block::Air });
                }
            }
        }
        for x in 12..=19 {
            w.set(x, 110, 0, Block::Water);
            w.set(x, 111, 0, Block::Water);
        }
        (w, Life::default())
    }

    fn advance_ticks(life: &mut Life, w: &mut World, index: usize, ticks: usize) {
        let drop = &mut life.entities[index];
        for _ in 0..ticks {
            drop.age += 1;
            life.pickups.advance(w, drop);
        }
    }

    #[test]
    fn currents_move_dropped_items_in_the_direction_of_the_column() {
        for (column, sign) in [(Block::BubbleColumn, 1.), (Block::BubbleColumnDown, -1.)] {
            let (mut w, mut life) = pool();
            for y in 110..=114 {
                w.set(15, y, 0, column);
            }
            life.drop_stack([15.5, 112., 0.5], Stack::one(4));
            advance_ticks(&mut life, &mut w, 0, 5);
            assert!((life.entities[0].at[1] - 112.) * sign > 0.25);
        }
    }

    #[test]
    fn debris_and_refined_netherite_float_in_lava() {
        let (mut w, mut life) = pool();
        for y in 110..=111 {
            w.set(15, y, 0, Block::Lava);
        }
        for (index, id) in [4103, 647, 644, 4100, 514, 530, 529, 645]
            .into_iter()
            .enumerate()
        {
            life.drop_stack([15.5, 110., 0.5], Stack::one(id));
            advance_ticks(&mut life, &mut w, index, 100);
            let drop = &life.entities[index];
            let y = drop.at[1];
            if matches!(id, 645 | 529) {
                assert_eq!(y, 110.);
            } else {
                assert!((111.73..111.83).contains(&y), "{id} {y}");
                assert!(drop.health > 0);
            }
        }
    }

    #[test]
    fn still_water_lifts_a_drop_gradually_and_rests_it_at_the_draft() {
        let (mut w, mut life) = pool();
        life.drop_stack([15.5, 110., 0.5], Stack::one(4));
        let start = life.entities[0].at[1];
        advance_ticks(&mut life, &mut w, 0, 1);
        // One tick of lift from rest is a gradual nudge, never a teleport.
        let rise = life.entities[0].at[1] - start;
        assert!(rise > 0. && rise < 0.1);
        advance_ticks(&mut life, &mut w, 0, 199);
        // The waterline of the two-deep pool sits at 111 + 228/256 and the
        // resting bottom center drafts below it, inside the acceptance band.
        let at = life.entities[0].at[1];
        assert!(at > start);
        assert!((111.6..=112.1).contains(&at));
        // A resting stack keeps no motion record at all.
        assert!(life.pickups.0.is_empty());
        // At rest the coordinates stay bit-identical and no motion lingers.
        let rest = life.entities[0].at;
        advance_ticks(&mut life, &mut w, 0, 100);
        assert_eq!(life.entities[0].at, rest);
        assert!(life.pickups.0.is_empty());
    }

    #[test]
    fn flotation_uses_the_overhead_cell_or_samples_a_missing_waterline() {
        for (lower, upper, y) in [
            // Contact near the floor skips the immersion surface test.
            (Block::Water, Block::Air, 110. + 1. / 128.),
            // The lower surface alone would leave this drop at rest.
            (Block::Water, Block::FlowingWater, 110.875),
            // Feet below the stream, with the box reaching into it.
            (Block::Farmland, Block::FlowingWater, 110. + 15. / 16.),
        ] {
            let (mut w, mut life) = pool();
            for x in 14..=16 {
                w.set(x, 110, 0, lower);
                w.set(x, 111, 0, upper);
            }
            life.drop_stack([15.75, y, 0.375], Stack::one(4));
            advance_ticks(&mut life, &mut w, 0, 1);
            assert_eq!(life.entities[0].at, [15.75, y + BUOY_LIFT, 0.375]);
        }
    }

    #[test]
    fn a_drop_entering_from_air_rises_back_to_the_surface() {
        let (mut w, mut life) = pool();
        for y in 114..=120 {
            w.set(15, y, 0, Block::Air);
        }
        life.drop_stack([15.5, 118., 0.5], Stack::one(4));
        // Track the lowest point over the same 200 ticks: the drop sinks
        // past its resting draft before buoyancy lifts it back.
        let mut lowest = f32::INFINITY;
        for _ in 0..200 {
            advance_ticks(&mut life, &mut w, 0, 1);
            lowest = lowest.min(life.entities[0].at[1]);
        }
        let at = life.entities[0].at[1];
        // It sank below the draft and rose back into the acceptance band.
        assert!(lowest < at);
        assert!((111.6..=112.1).contains(&at));
        assert!(life.pickups.0.is_empty());
        let rest = life.entities[0].at;
        advance_ticks(&mut life, &mut w, 0, 100);
        assert_eq!(life.entities[0].at, rest);
        assert!(life.pickups.0.is_empty());
    }

    #[test]
    fn a_submerged_obstruction_holds_the_box_against_its_underside() {
        let (mut w, mut life) = pool();
        // A submerged waterlogged upper slab: its solid underside at 110.5
        // stops the lifting box.
        w.set(15, 110, 0, Block::WetUpperSlab);
        life.drop_stack([15.5, 110., 0.5], Stack::one(4));
        for _ in 0..200 {
            advance_ticks(&mut life, &mut w, 0, 1);
            // The quarter-block box never enters the submerged slab.
            assert!(life.entities[0].at[1] + 0.25 <= 110.5 + 1e-3);
        }
        let at = life.entities[0].at[1];
        // The stack rose off the floor and still touches the underside.
        assert!(at > 110.1);
        assert!(at + 0.25 >= 110.5 - 1e-3);
        // It stays wet below the slab, so buoyancy keeps holding it up.
        assert!(w.medium([15.5, at, 0.5]).is_water());
    }
}
