//! Receipts for completed transfers, independent of world items and inventory
//! snapshots. The host keeps a short overlap for clients that miss a tick.
use super::{Explorer, Life, Point, Stack, dist};
use rustcraft_voxel::{SOUND_WINDOW, player};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Collected {
    Item {
        entity: u64,
        /// Only the quantity that actually entered the inventory.
        stack: Stack,
        complete: bool,
    },
    Experience(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Collection {
    pub tick: u64,
    pub at: Point,
    pub feet: Point,
    pub local: bool,
    pub kind: Collected,
}

impl Collection {
    pub const LIMIT: usize = 256;

    /// Also check network data before using it to place a model or play a cue.
    pub fn confirmed(&self, previous: u64, now: u64, listener: Point) -> bool {
        previous < self.tick
            && self.tick <= now
            && now - self.tick < SOUND_WINDOW
            && dist(self.at, listener) < 16. * 16.
            && match self.kind {
                Collected::Item { stack, .. } => {
                    player::can_collect(self.feet, self.at)
                        && crate::item(stack.id)
                            .is_some_and(|def| (1..=def.limit).contains(&stack.count))
                }
                Collected::Experience(points) => points > 0 && dist(self.at, self.feet) < 9.,
            }
    }
}

#[derive(Clone, Default, Debug)]
pub(crate) struct Receipts(VecDeque<(u64, Collection)>);

impl Receipts {
    pub(crate) fn record(
        &mut self,
        tick: u64,
        owner: u64,
        at: Point,
        feet: Point,
        kind: Collected,
    ) {
        if self.0.len() == Collection::LIMIT {
            self.0.pop_front();
        }
        self.0.push_back((
            owner,
            Collection {
                tick,
                at,
                feet,
                local: false,
                kind,
            },
        ));
    }

    pub(super) fn expire(&mut self, now: u64) {
        while self
            .0
            .front()
            .is_some_and(|(_, e)| now.wrapping_sub(e.tick) >= SOUND_WINDOW)
        {
            self.0.pop_front();
        }
    }
}

impl Life {
    /// Don't send account identifiers, even for a nearby transfer.
    pub fn collections(&self, viewer: &Explorer, feet: Point) -> Vec<Collection> {
        self.receipts
            .0
            .iter()
            .filter(|(_, event)| dist(event.at, feet) < 16. * 16.)
            .map(|&(owner, event)| Collection {
                local: owner == viewer.owner,
                ..event
            })
            .collect()
    }
}
