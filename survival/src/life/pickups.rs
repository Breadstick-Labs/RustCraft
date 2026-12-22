//! Ordinary drops become available after half a second. A deliberate toss
//! gives the player two seconds to step away or pass an item to a friend.
use super::{Body, Entity, Point, World, cell};
use rustcraft_voxel::{Block, player};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

const DROP_DELAY: u32 = 10;
const TOSS_DELAY: u32 = 40;
// Still-water flotation: a drop floats with its bottom center a draft
// below the waterline; LIFT nudges it back inside the rest band.
const BUOY_LIFT: f32 = 0.02;
const BUOY_DRAFT: f32 = 0.15;
const BUOY_BAND: f32 = 0.1;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
struct Motion {
    velocity: Point,
    tossed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    thrower: Option<u64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Motions(BTreeMap<u64, Motion>);

impl Motions {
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
            },
        );
    }

    pub(super) fn can_collect(&self, item: &Entity, feet: Point) -> bool {
        item.age >= DROP_DELAY
            && player::can_collect(feet, item.at)
            && (item.age >= TOSS_DELAY || !self.0.get(&item.id).is_some_and(|m| m.tossed))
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
            if flow == [0.; 3] {
                let at = item.at;
                let [x, y, z] = at.map(|c| c.floor() as i32);
                let above = w.get(x, y + 1, z);
                if above == Block::Water {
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
        } else {
            v[1] = (v[1] - 0.04).max(-0.9);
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
            && w.get(
                x.floor() as i32,
                (y - 0.02).floor() as i32,
                z.floor() as i32,
            ) == Block::Ice
        {
            if contact.is_some() { 0.91 } else { 0.96 }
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
            motion.thrower = None;
        }
        if *v == [0.; 3] && !motion.tossed {
            self.remove(item.id);
        } else {
            self.0.insert(item.id, motion);
        }
        grounded && (descending || before[1] != item.at[1])
    }

    /// Only the host coalesces drops. Store indices, since the wildlife step
    /// still needs its original entity order until it sweeps dead bodies.
    pub(super) fn group(&mut self, entities: &mut [Entity], drops: &[usize]) {
        // A quarter-block item box, expanded half a block on each horizontal
        // side, must overlap the other box. Touching faces alone don't overlap.
        const REACH: Point = [0.75, 0.25, 0.75];
        let mut bins = HashMap::<_, BTreeSet<_>>::new();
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
                Some(m) if m.tossed && m.thrower.is_none() => continue,
                Some(m) => m.thrower,
                None => None,
            };
            // A steady stream of fresh drops must never keep postponing
            // collection of a stack that is ready to pick up this tick.
            let ready = owner.is_none() && entities[i].age >= DROP_DELAY;
            let key = |pos| (pos, stack.id, stack.meta, owner, ready);
            let at = entities[i].at;
            let lo = cell(std::array::from_fn(|k| at[k] - REACH[k]));
            let hi = cell(std::array::from_fn(|k| at[k] + REACH[k]));
            let mut survivor = i;
            'search: for x in lo[0]..=hi[0] {
                for y in lo[1]..=hi[1] {
                    for z in lo[2]..=hi[2] {
                        let Some(bucket) = bins.get_mut(&key([x, y, z])) else {
                            continue;
                        };
                        // Seek directly to stacks that fit, even if thousands of
                        // larger ones landed here first. Bound position probes.
                        let fits = bucket
                            .range(..=(def.limit - stack.count, usize::MAX))
                            .rev()
                            .take(32)
                            .copied()
                            .find(|&(_, j)| {
                                (0..3).all(|k| (at[k] - entities[j].at[k]).abs() < REACH[k])
                            });
                        if let Some((count, j)) = fits {
                            bucket.remove(&(count, j));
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
                            break 'search;
                        }
                    }
                }
            }
            if let Body::Drop(s) = entities[survivor].body
                && s.count < def.limit
            {
                bins.entry(key(cell(entities[survivor].at)))
                    .or_default()
                    .insert((s.count, survivor));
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
