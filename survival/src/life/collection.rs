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
                    player::can_collect(self.feet, self.at) && stack.valid_public_cargo()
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
        mut kind: Collected,
    ) {
        if let Collected::Item { stack, .. } = &mut kind {
            *stack = stack.public_cargo();
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::life::{ActorView, Body};
    use crate::travel::Dimension::Overworld;

    #[test]
    fn loose_items_and_receipts_show_the_same_model_without_publishing_a_ticket() {
        let mut life = Life::default();
        let mut buyer = Explorer {
            owner: 7,
            ..Default::default()
        };
        let feet = [0.5, 100., 0.5];
        let color = Stack::one(782);
        let mut packed = Some(color);
        let mut input = Some(Stack::one(264));
        assert!(
            life.bundles
                .click(Overworld, &mut packed, &mut input, false)
        );
        let full = packed.unwrap();
        assert!(full.has_payload());
        let wool = Stack {
            id: 35,
            meta: 7,
            count: 4,
        };
        life.time = 17;
        for (item, appearance) in [(full, color), (wool, wool)] {
            life.drop_stack(feet, item);
            life.entities.last_mut().unwrap().age = 10;
            let id = life.next_id;
            let model = life.visible(feet).pop().unwrap();
            let mut model: ActorView =
                serde_json::from_slice(&serde_json::to_vec(&model).unwrap()).unwrap();
            assert!(model.valid_for_play());
            assert!(matches!(model.body, Body::Drop(s) if s == appearance));
            if item.has_payload() {
                model.body = Body::Drop(item);
                assert!(!model.valid_for_play());
            }
            life.collect_drops(&mut buyer, feet);
            assert!(buyer.pack.items.belt.contains(&Some(item)));
            assert!(life.entities.is_empty());
            for viewer in [&buyer, &Explorer::default()] {
                let receipt = life.collections(viewer, feet).pop().unwrap();
                let mut receipt: Collection =
                    serde_json::from_slice(&serde_json::to_vec(&receipt).unwrap()).unwrap();
                assert_eq!(receipt.local, viewer.owner == buyer.owner);
                assert_eq!(
                    receipt.kind,
                    Collected::Item {
                        entity: id,
                        stack: appearance,
                        complete: true
                    }
                );
                assert!(receipt.confirmed(16, 17, feet));
                if item.has_payload() {
                    receipt.kind = Collected::Item {
                        entity: id,
                        stack: item,
                        complete: true,
                    };
                    assert!(!receipt.confirmed(16, 17, feet));
                }
            }
        }
        Life::check_custody([(Overworld, &life)].into_iter(), [&buyer].into_iter()).unwrap();
        let mut real = buyer.pack.items.belt[0].unwrap();
        assert_eq!(
            life.bundles.pop(Overworld, &mut real),
            Some(Stack::one(264))
        );
        buyer.pack.items.belt[0] = Some(real);
        Life::check_custody([(Overworld, &life)].into_iter(), [&buyer].into_iter()).unwrap();
    }
}
