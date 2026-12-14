//! Ordinary drops become available after half a second. A deliberate toss
//! gives the player two seconds to step away or pass an item to a friend.
use super::{Body, Entity, Point, World};
use rustcraft_voxel::{Block, player};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const DROP_DELAY: u32 = 10;
const TOSS_DELAY: u32 = 40;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
struct Motion {
    velocity: Point,
    tossed: bool,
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
                        tossed: false,
                    },
                );
                break;
            }
        }
    }

    pub(super) fn toss(&mut self, id: u64, direction: Point) {
        let mut velocity = direction.map(|d| d * 0.25);
        velocity[1] += 0.1;
        self.0.insert(
            id,
            Motion {
                velocity,
                tossed: true,
            },
        );
    }

    pub(super) fn can_collect(&self, item: &Entity, feet: Point) -> bool {
        item.age >= DROP_DELAY
            && player::can_collect(feet, item.at)
            && (item.age >= TOSS_DELAY || !self.0.get(&item.id).is_some_and(|m| m.tossed))
    }

    pub(super) fn advance(&mut self, w: &mut World, item: &mut Entity) {
        let mut motion = self.0.get(&item.id).copied().unwrap_or_default();
        let v = &mut motion.velocity;
        // Loose stacks sink in still water. A running stream accelerates
        // them even along the floor, including the last shallow cell.
        let current = w.water_current(item.at, 0.25);
        if let Some(flow) = current {
            for axis in 0..3 {
                v[axis] += flow[axis] * 0.014;
            }
            v[1] = (v[1] - 0.02).max(-0.9);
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
        if grounded && current.is_some() && item.at[1].fract() == 15. / 16. {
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
            if current.is_some() { 0.91 } else { 0.96 }
        } else if current.is_some() {
            0.8
        } else if grounded {
            0.55
        } else {
            0.98
        };
        v[1] *= if current.is_some() { 0.8 } else { 0.98 };
        for i in [0, 2] {
            v[i] *= drag;
            if v[i].abs() < 0.005 {
                v[i] = 0.;
            }
        }
        // Resting items need no velocity record. Check support each tick
        // so removing a shelf lets all the stacks on it fall again.
        if *v == [0.; 3] && (!motion.tossed || item.age >= TOSS_DELAY) {
            self.remove(item.id);
        } else {
            self.0.insert(item.id, motion);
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
