//! Handles identify entries in the current layer. An actor keeps its
//! birth key when handed to a different layer. Local births need no
//! extra record and a migration never allocates a replacement handle.
use super::{Body, Creature, Entity, Life};
use crate::travel::Dimension;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};

#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActorKey {
    pub dimension: Dimension,
    pub serial: u64,
}

/// A vehicle ticket, a profile and an animal may all have the same number.
/// Only use handles in the index for this layer's actors.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Handle(u64);

impl Entity {
    pub fn identity(&self, here: Dimension) -> ActorKey {
        self.birth.unwrap_or(ActorKey {
            dimension: here,
            serial: self.id,
        })
    }

    pub(super) fn relocate(&mut self, from: Dimension, handle: u64) {
        self.birth = Some(self.identity(from));
        self.id = handle;
    }
}

fn damaged(dimension: Dimension, handle: u64, why: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("{dimension:?} actor {handle}: {why}. Restore all dimensions from one checkpoint."),
    )
}

impl Life {
    // Moving blocks take transient handles from the top of the space.
    // Keep a full 32-bit candidate index separate from resident births.
    // Neither profile IDs nor cargo payloads use this namespace.
    const FRAME_HANDLES: u64 = 1 << 32;

    pub(super) fn next_handle(&self) -> Option<u64> {
        self.next_id.checked_add(1)
    }

    /// A living resident, perched bird and embedded projectile share the
    /// same handle namespace even when only one is in the active list.
    pub(super) fn saved_actors(&self) -> impl Iterator<Item = &Entity> {
        self.entities
            .iter()
            .chain(self.perched_birds())
            .chain(self.lodged_arrows.iter().map(|shot| &shot.arrow))
    }

    /// Validate the original namespaces before either publishing or
    /// admitting a world. Do not issue IDs, tick a mount or prune a target.
    pub(super) fn check_actors<'a>(
        layers: impl Iterator<Item = (Dimension, &'a Self)> + Clone,
    ) -> io::Result<()> {
        let limits: BTreeMap<_, _> = layers
            .clone()
            .map(|(dim, life)| (dim, life.next_id))
            .collect();
        let mut keys = BTreeSet::new();
        for (dim, life) in layers {
            if life.next_id > u64::MAX - Self::FRAME_HANDLES {
                return Err(damaged(
                    dim,
                    life.next_id,
                    "actor counter enters the moving block range",
                ));
            }
            life.check_charges()?;
            let mut actors = BTreeMap::new();
            for e in life.saved_actors() {
                let error = |message| damaged(dim, e.id, message);
                if e.id == 0 || e.id > life.next_id || actors.insert(Handle(e.id), e).is_some() {
                    return Err(error("duplicate or unissued local handle"));
                }
                if !e.valid_form()
                    || !e.at.iter().all(|v| v.is_finite())
                    || matches!(
                        e.body,
                        Body::Vehicle(..) | Body::PrimedTnt(_) | Body::FallingBlock { .. }
                    )
                {
                    return Err(error("invalid simulation body or position"));
                }
                let key = e.identity(dim);
                if key.serial == 0
                    || limits
                        .get(&key.dimension)
                        .is_none_or(|limit| key.serial > *limit)
                    || !keys.insert(key)
                {
                    return Err(error("duplicate or missing birth record"));
                }
            }
            let mut riders = BTreeSet::new();
            for (&id, seat) in &life.saddles {
                let Some(e) = actors.get(&Handle(id)) else {
                    return Err(damaged(dim, id, "saddle without a mount"));
                };
                // A lightning conversion can still owe a saddle. The first
                // ordinary step drops it once through reconcile_saddles.
                if !matches!(e.body, Body::Creature(Creature::Pig | Creature::Pigman)) {
                    return Err(damaged(dim, id, "saddle on a non-pig"));
                }
                if let Some((owner, last)) = *seat
                    && life.time.saturating_sub(last) <= 5
                    && !riders.insert(owner)
                {
                    return Err(damaged(dim, id, "duplicate pig rider"));
                }
            }
            for (&id, &ticket) in &life.passengers {
                // A destroyed vehicle leaves a release pending. Only a
                // live seat is a claim on an actual passenger.
                if let Some(kind) = life.fleet.rider_kind(ticket)
                    && !actors
                        .get(&Handle(id))
                        .is_some_and(|e| e.body.can_ride_in(kind))
                {
                    return Err(damaged(dim, id, "passenger does not match a live seat"));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Dimension::{Nether, Overworld};

    fn two_layers(a: &Life, b: &Life) -> io::Result<()> {
        Life::check_actors([(Overworld, a), (Nether, b)].into_iter())
    }

    #[test]
    fn collisions_within_one_layer_or_one_birth_are_never_renumbered() {
        let mut a = Life::default();
        let mut b = Life::default();
        for l in [&mut a, &mut b] {
            l.entity([1.; 3], Body::Creature(Creature::Pig), 9);
        }
        two_layers(&a, &b).unwrap();
        let original = a.entities[0].identity(Overworld);
        assert_ne!(original, b.entities[0].identity(Nether));
        b.entities[0].birth = Some(original);
        assert!(two_layers(&a, &b).is_err());
        b.entities[0].birth = None;
        let next = b.next_id;
        b.entities.push(b.entities[0].clone());
        assert!(two_layers(&a, &b).is_err());
        assert_eq!(b.next_id, next);
        b.entities.pop();
        b.next_id = 0;
        assert!(two_layers(&a, &b).is_err());
        b.next_id = next;
        b.entities[0].birth = Some(ActorKey {
            dimension: Overworld,
            serial: 2,
        });
        assert!(two_layers(&a, &b).is_err());
        b.entities[0].birth = Some(ActorKey {
            dimension: Dimension::End,
            serial: 1,
        });
        assert!(two_layers(&a, &b).is_err());
    }

    #[test]
    fn large_birth_handles_round_trip_without_reusing_the_frame_namespace() {
        let mut life = Life {
            next_id: (1 << 53) + 8,
            ..Life::default()
        };
        life.entity([0.; 3], Body::Creature(Creature::Pig), 10);
        let saved = serde_json::to_vec(&life).unwrap();
        let mut read: Life = serde_json::from_slice(&saved).unwrap();
        assert_eq!(read.entities[0].identity(Overworld).serial, (1 << 53) + 9);
        let other = Life::default();
        two_layers(&read, &other).unwrap();
        for bad in [u64::MAX - 16, u64::MAX] {
            read.next_id = bad;
            assert!(two_layers(&read, &other).is_err());
        }
        assert!(read.next_handle().is_none());
    }

    #[test]
    fn names_and_ownership_cannot_attach_an_unrelated_saddle() {
        let mut a = Life::default();
        let b = Life::default();
        a.entity([2.; 3], Body::Creature(Creature::Sheep), 7);
        a.names.insert(1, "Flax".into());
        a.saddles.insert(1, None);
        assert!(two_layers(&a, &b).is_err());
        a.saddles.clear();
        for id in 2..=3 {
            a.entity([2.; 3], Body::Creature(Creature::Pig), 9);
            a.saddles.insert(id, Some((33, 0)));
        }
        assert!(two_layers(&a, &b).is_err());
        a.saddles.insert(3, None);
        two_layers(&a, &b).unwrap();
    }
}
