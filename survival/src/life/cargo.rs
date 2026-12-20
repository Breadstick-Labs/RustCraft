//! Magazines store raw voxel tuples. Save guarded identities separately
//! so even a single unfamiliar variant in mixed cargo stops an older reader.
use crate::Stack;
use rustcraft_voxel::{machines::Machines, vehicles::Fleet};
use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error, MapAccess, SeqAccess, Visitor, value::MapAccessDeserializer},
};
use std::fmt;

fn guarded(m: &Machines) -> impl Iterator<Item = Stack> + '_ {
    m.stored_stacks()
        .map(|(id, meta, count)| Stack { id, meta, count })
        .filter(|s| s.guarded_item())
}

fn identities(m: &Machines) -> Vec<(u16, u64)> {
    // A material can be in several magazines and also awaiting a spill.
    let mut ids: Vec<_> = guarded(m).map(|s| (s.id, s.meta)).collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

const TAG: &str = "guarded_cargo";

pub(super) fn serialize<S: Serializer>(m: &Machines, serializer: S) -> Result<S::Ok, S::Error> {
    if serializer.is_human_readable() {
        let ids = identities(m);
        if !ids.is_empty() {
            return (TAG, m, ids).serialize(serializer);
        }
    }
    m.serialize(serializer)
}

pub(super) fn deserialize_fleet<'de, D: Deserializer<'de>>(de: D) -> Result<Fleet, D::Error> {
    let mut fleet = Fleet::deserialize(de)?;
    fleet.migrate_item_metadata(Stack::restore_wear);
    Ok(fleet)
}

pub(super) fn deserialize<'de, D: Deserializer<'de>>(de: D) -> Result<Machines, D::Error> {
    struct Read;
    impl<'de> Visitor<'de> for Read {
        type Value = (Machines, bool);
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("machines or tagged cargo with material identities")
        }
        // Forward maps without buffering the entire circuit or converting
        // JSON object keys to strings (the due queue has numeric keys).
        fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
            Ok((
                Machines::deserialize(MapAccessDeserializer::new(map))?,
                false,
            ))
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            if seq.next_element::<String>()?.as_deref() != Some(TAG) {
                return Err(A::Error::custom("unknown cargo tag"));
            }
            let m = seq
                .next_element()?
                .ok_or_else(|| A::Error::custom("missing machines"))?;
            let ids = seq
                .next_element::<Vec<(u16, u64)>>()?
                .ok_or_else(|| A::Error::custom("missing cargo identities"))?;
            if seq.next_element::<serde::de::IgnoredAny>()?.is_some()
                || ids.is_empty()
                || ids != identities(&m)
            {
                return Err(A::Error::custom("invalid tagged machines"));
            }
            Ok((m, true))
        }
    }
    let (mut m, tagged) = if de.is_human_readable() {
        de.deserialize_any(Read)?
    } else {
        (Machines::deserialize(de)?, false)
    };
    // Verify tag identities against the original cargo, but check wear
    // against the migrated values in both magazines and pending spills.
    m.migrate_item_metadata(Stack::restore_wear);
    if m.stored_stacks().any(|(id, meta, count)| {
        let stack = Stack { id, meta, count };
        (tagged || stack.guarded_item()) && !stack.valid()
    }) {
        return Err(D::Error::custom("invalid dispenser cargo"));
    }
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::life::Life;
    use rustcraft_voxel::{Block, World};
    use serde_json::{from_value, to_value};

    const AT: [i32; 3] = [3, 114, -2];

    fn loaded(id: u16, meta: u64) -> Life {
        let mut w = World::new(222);
        let mut l = Life::default();
        w.set(AT[0], AT[1], AT[2], Block::Dispenser);
        assert!(l.machines.load_dispenser(&mut w, AT, id, meta, 1));
        l
    }

    #[test]
    fn legacy_last_point_survives_plain_and_tagged_dispenser_storage_and_spills() {
        let spells = 1_u64 << 52;
        for tagged in [true, false] {
            let mut w = World::new(222);
            w.set(AT[0], AT[1], AT[2], Block::Dispenser);
            let mut life = loaded(257, spells | 250);
            if tagged {
                assert!(life.machines.load_dispenser(&mut w, AT, 149, 0, 64));
            }
            for spilling in [false, true] {
                if spilling {
                    life.machines.reconcile_storage(AT, Block::Air);
                }
                let saved = to_value(&life).unwrap();
                assert_eq!(saved["machines"].is_array(), tagged);
                let mut loaded = from_value::<Life>(saved).unwrap();
                let expected = (257, spells | 249, 1);
                assert_eq!(loaded.machines.stored_stacks().next(), Some(expected));
                loaded = from_value(to_value(&loaded).unwrap()).unwrap();
                loaded.machines.reconcile_storage(AT, Block::Air);
                let spills = loaded.machines.take_spills();
                assert_eq!(spills.len(), if tagged { 2 } else { 1 });
                assert_eq!(spills[0], (AT, 257, spells | 249, 1));
                if tagged {
                    assert_eq!(spills[1], (AT, 149, 0, 1));
                }
                assert!(loaded.machines.take_spills().is_empty());
            }
        }
    }

    #[test]
    fn legacy_last_point_survives_unloading_or_breaking_a_chest_cart() {
        use rustcraft_voxel::vehicles::VehicleKind;
        let mut w = World::new(222);
        let mut life = Life::default();
        w.set(8, 115, 8, Block::Stone);
        w.set(8, 116, 8, Block::Rail);
        let cart = life
            .fleet
            .launch(&mut w, VehicleKind::ChestCart, [8, 116, 8], [1., 0., 0.])
            .unwrap();
        let spells = 1_u64 << 52;
        for damage in [248, 249, 250] {
            assert!(life.fleet.store(cart, 257, spells | damage, 1));
        }
        let mut loaded = from_value::<Life>(to_value(&life).unwrap()).unwrap();
        assert_eq!(loaded.fleet.unload(cart), Some((257, spells | 249, 1)));
        let cargo = loaded.fleet.break_vehicle(cart);
        assert_eq!(cargo.len(), 3);
        assert_eq!(cargo[0], (257, spells | 248, 1));
        assert_eq!(cargo[1], (257, spells | 249, 1));
    }

    #[test]
    fn ordinary_circuits_keep_their_save_shape() {
        let l = loaded(35, 8);
        let data = to_value(&l).unwrap();
        assert_eq!(data["machines"], to_value(&l.machines).unwrap());
        let saved: Machines = from_value(data["machines"].clone()).unwrap();
        assert_eq!(saved.stored_stacks().collect::<Vec<_>>(), [(35, 8, 1)]);
        assert_eq!(
            to_value(from_value::<Life>(data.clone()).unwrap()).unwrap(),
            data
        );
    }

    #[test]
    fn old_cargo_migrates_on_save_including_a_pending_spill() {
        for (id, meta) in [
            (149, 0),
            (383, 100),
            (417, 0),
            (418, 0),
            (419, 0),
            (512, 0),
            (513, 0),
            (514, 0),
        ] {
            let mut l = loaded(id, meta);
            for spilling in [false, true] {
                if spilling {
                    l.machines.reconcile_storage(AT, Block::Air);
                }
                let mut data = to_value(&l).unwrap();
                assert_eq!(data["machines"][0], TAG);
                // The former schema was just Machines. It must reject
                // this stream before it can replace any of the cargo.
                assert!(from_value::<Machines>(data["machines"].clone()).is_err());
                let mut again = from_value::<Life>(data.clone()).unwrap();
                assert_eq!(
                    again.machines.stored_stacks().collect::<Vec<_>>(),
                    [(id, meta, 1)]
                );
                if spilling {
                    assert_eq!(again.machines.take_spills(), [(AT, id, meta, 1)]);
                    assert!(again.machines.take_spills().is_empty());
                    assert!(to_value(&again).unwrap()["machines"].is_object());
                }
                let expected = data.clone();
                data["machines"] = to_value(&l.machines).unwrap();
                let old = from_value::<Life>(data).unwrap();
                assert_eq!(to_value(old).unwrap(), expected);
            }
        }
    }

    #[test]
    fn every_guarded_identity_is_checked_across_magazines_and_pending_spills() {
        let mut w = World::new(222);
        let mut life = loaded(419, 0);
        let second = [4, 114, -2];
        for p in [AT, second] {
            w.set(p[0], p[1], p[2], Block::Dispenser);
            assert!(life.machines.load_dispenser(&mut w, p, 149, 0, 64));
            assert!(life.machines.load_dispenser(&mut w, p, 35, 4, 64));
        }
        life.machines.reconcile_storage(AT, Block::Air);
        let data = to_value(&life).unwrap();
        assert_eq!(data["machines"][2], serde_json::json!([[149, 0], [419, 0]]));
        assert_eq!(
            to_value(from_value::<Life>(data.clone()).unwrap()).unwrap(),
            data
        );
        let mut pair = data.clone();
        pair["machines"].as_array_mut().unwrap().pop();
        assert!(from_value::<Life>(pair).is_err());
        for ids in [
            vec![],
            vec![(149, 0)],
            vec![(149, 0), (149, 0), (419, 0)],
            vec![(149, 1), (419, 0)],
            vec![(419, 0), (149, 0)],
        ] {
            let mut bad = data.clone();
            bad["machines"][2] = to_value(ids).unwrap();
            assert!(from_value::<Life>(bad).is_err());
        }
    }

    #[test]
    fn a_known_guard_cannot_hide_an_unfamiliar_item_or_variant() {
        let mut w = World::new(222);
        w.set(AT[0], AT[1], AT[2], Block::Dispenser);
        for (id, meta) in [(5, u64::MAX), (u16::MAX, 0)] {
            let mut life = loaded(149, 0);
            assert!(life.machines.load_dispenser(&mut w, AT, id, meta, 64));
            for removed in [false, true] {
                if removed {
                    life.machines.reconcile_storage(AT, Block::Air);
                }
                // Model a newer writer protecting both a known cutter and a
                // second identity that this reader does not understand.
                let mut saved = to_value(&life).unwrap();
                let mut ids = [(149, 0), (id, meta)];
                ids.sort_unstable();
                saved["machines"][2] = to_value(ids).unwrap();
                assert!(from_value::<Life>(saved).is_err());
            }
        }
    }

    #[test]
    fn unknown_tags_extra_fields_and_invalid_armor_fail_closed() {
        let mut data = to_value(loaded(419, 0)).unwrap();
        data["machines"][0] = "bad".into();
        assert!(from_value::<Life>(data.clone()).is_err());
        data["machines"][0] = TAG.into();
        data["machines"].as_array_mut().unwrap().push(false.into());
        assert!(from_value::<Life>(data).is_err());
        let cutter = to_value(loaded(149, 1)).unwrap();
        assert!(from_value::<Life>(cutter).is_err());
        let mut broken = to_value(loaded(419, 1)).unwrap();
        assert!(from_value::<Life>(broken.clone()).is_err());
        broken["machines"] = broken["machines"][1].take();
        assert!(from_value::<Life>(broken).is_err());
    }
}

#[cfg(test)]
mod acceptance {
    use crate::{
        ItemSet, Stack,
        life::{Aim, Explorer, Life},
    };
    use rustcraft_voxel::{Block, World, machines::Machines};

    const AT: [i32; 3] = [3, 114, -2];

    #[test]
    fn unsupported_or_invalid_cutters_stay_in_the_hand() {
        let mut w = World::new(222);
        w.set(AT[0], AT[1], AT[2], Block::Dispenser);
        let mut life = Life::default();
        let mut actor = Explorer::default();
        let aim = Aim {
            feet: [3.5, 114., -0.5],
            direction: [0., 0., -1.],
            hit: Some((AT, [0, 0, 1])),
            slot: 0,
            can_place: false,
        };
        for (items, meta) in [(ItemSet::Horses, 0), (ItemSet::Current, 1)] {
            let held = Some(Stack {
                id: 149,
                meta,
                count: 4,
            });
            actor.item_set = items;
            actor.pack.items.belt[0] = held;
            assert!(life.load_device(&mut w, &mut actor, aim));
            assert_eq!(actor.pack.items.belt[0], held);
        }
        life.machines.reconcile_storage(AT, Block::Air);
        assert!(life.machines.take_spills().is_empty());
    }

    #[test]
    fn a_mixed_magazine_and_pending_drops_round_trip_without_old_reader_loss() {
        let mut w = World::new(222);
        w.set(AT[0], AT[1], AT[2], Block::Dispenser);
        let mut life = Life::default();
        for (id, meta, count) in [(35, 4, 2), (149, 0, 64)] {
            for _ in 0..count {
                assert!(life.machines.load_dispenser(&mut w, AT, id, meta, 64));
            }
        }
        for removed in [false, true] {
            if removed {
                life.machines.reconcile_storage(AT, Block::Air);
            }
            let bytes = serde_json::to_vec(&life).unwrap();
            let saved: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            assert!(serde_json::from_value::<Machines>(saved["machines"].clone()).is_err());
            let mut reloaded: Life = serde_json::from_slice(&bytes).unwrap();
            reloaded.machines.reconcile_storage(AT, Block::Air);
            assert_eq!(
                reloaded.machines.take_spills(),
                [(AT, 35, 4, 2), (AT, 149, 0, 64)]
            );
            assert!(reloaded.machines.take_spills().is_empty());
            assert!(serde_json::to_value(reloaded).unwrap()["machines"].is_object());
        }
    }
}
