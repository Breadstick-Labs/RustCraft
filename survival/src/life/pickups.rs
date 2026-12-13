//! Ordinary drops become available after half a second. A deliberate toss
//! gives the player two seconds to step away or pass an item to a friend.
use super::{Body, Entity, Point, World};
use rustcraft_voxel::player;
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
        v[1] = (v[1] - 0.04).max(-0.9);
        let falling = v[1] < 0.;
        player::move_pickup(w, &mut item.at, v);
        let drag = if falling && v[1] == 0. { 0.55 } else { 0.98 };
        v[1] *= 0.98;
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
