//! Magazines store raw voxel tuples. Save guarded identities separately
//! so even a single unfamiliar variant in mixed cargo stops an older reader.
use crate::Stack;
use rustcraft_voxel::{machines::Machines, vehicles::Fleet};
use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error, MapAccess, SeqAccess, Visitor, value::MapAccessDeserializer},
};
use std::fmt;

const TAG: &str = "guarded_cargo";
const EQUIPMENT: &str = "equipment_cargo";

// A material can occur in several magazines, carts or pending spills.
// Check the same manifest on write and read, before repairing historic wear.
struct Manifest {
    identities: Vec<(u16, u64)>,
    tools: bool,
}

impl Manifest {
    fn collect(stacks: impl Iterator<Item = (u16, u64, u8)>, guarded: fn(Stack) -> bool) -> Self {
        let mut identities = Vec::new();
        let mut tools = false;
        for (id, meta, count) in stacks {
            tools |= crate::item(id).is_some_and(|def| def.wear != 0);
            if guarded(Stack { id, meta, count }) {
                identities.push((id, meta));
            }
        }
        identities.sort_unstable();
        identities.dedup();
        Self { identities, tools }
    }

    fn machines(m: &Machines) -> Self {
        Self::collect(m.stored_stacks(), Stack::guarded_item)
    }

    fn vehicles(fleet: &Fleet) -> Self {
        Self::collect(fleet.stored_stacks(), Stack::guarded_cart_item)
    }

    // Older guarded containers could still have inclusive tool wear.
    fn tag(&self, current_wear: bool) -> Option<&'static str> {
        if current_wear && self.tools {
            Some(EQUIPMENT)
        } else {
            (!self.identities.is_empty()).then_some(TAG)
        }
    }
}

fn write_cargo<T: Serialize, S: Serializer>(
    store: &T,
    serializer: S,
    manifest: fn(&T) -> Manifest,
) -> Result<S::Ok, S::Error> {
    if serializer.is_human_readable() {
        let cargo = manifest(store);
        if let Some(tag) = cargo.tag(true) {
            return (tag, store, cargo.identities).serialize(serializer);
        }
    }
    store.serialize(serializer)
}

pub(super) fn serialize<S: Serializer>(m: &Machines, serializer: S) -> Result<S::Ok, S::Error> {
    write_cargo(m, serializer, Manifest::machines)
}

pub(super) fn serialize_fleet<S: Serializer>(
    fleet: &Fleet,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    write_cargo(fleet, serializer, Manifest::vehicles)
}

fn restore_cargo(legacy_wear: bool) -> impl Fn(u16, u64, u8) -> Result<u64, &'static str> {
    move |id, meta, count| {
        let meta = if legacy_wear {
            Stack::restore_wear(id, meta, count)
        } else {
            meta
        };
        let stack = Stack { id, meta, count };
        if !stack.valid() && !stack.opaque_legacy_bottle() {
            return Err("invalid cargo stack");
        }
        Ok(meta)
    }
}

pub(super) fn deserialize_fleet<'de, D: Deserializer<'de>>(de: D) -> Result<Fleet, D::Error> {
    let (mut fleet, legacy_wear) = read_cargo(de, Manifest::vehicles)?;
    fleet
        .try_migrate_item_metadata(restore_cargo(legacy_wear))
        .map_err(D::Error::custom)?;
    if fleet.views().any(|v| !super::cages::valid_vehicle(v.kind)) {
        return Err(D::Error::custom("invalid spawner cart occupant"));
    }
    // Legacy carts may contain opaque metadata. Hopper carts have no
    // historical payloads, so every occupied slot must be fully valid.
    if !fleet.valid_hopper_cargo(|id, meta, count| Stack { id, meta, count }.valid()) {
        return Err(D::Error::custom("invalid hopper cart stack"));
    }
    Ok(fleet)
}

// Dispatch on the source shape without an untagged intermediate. Buffering
// here hides unknown nested fields from the checkpoint reader and changes
// integer map keys into strings (including the circuit due queue).
fn read_cargo<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
    de: D,
    manifest: fn(&T) -> Manifest,
) -> Result<(T, bool), D::Error> {
    struct Read<T>(fn(&T) -> Manifest);
    impl<'de, T: Deserialize<'de>> Visitor<'de> for Read<T> {
        type Value = (T, bool);
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("a plain store or tagged cargo with material identities")
        }
        fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
            Ok((T::deserialize(MapAccessDeserializer::new(map))?, true))
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let tag = seq
                .next_element::<String>()?
                .ok_or_else(|| A::Error::custom("missing cargo tag"))?;
            let store = seq
                .next_element()?
                .ok_or_else(|| A::Error::custom("missing cargo store"))?;
            let ids = seq
                .next_element::<Vec<(u16, u64)>>()?
                .ok_or_else(|| A::Error::custom("missing cargo identities"))?;
            let manifest = (self.0)(&store);
            if seq.next_element::<serde::de::IgnoredAny>()?.is_some()
                || manifest.tag(tag == EQUIPMENT) != Some(tag.as_str())
                || ids != manifest.identities
            {
                return Err(A::Error::custom("invalid tagged cargo identities"));
            }
            Ok((store, tag == TAG))
        }
    }
    if de.is_human_readable() {
        de.deserialize_any(Read(manifest))
    } else {
        Ok((T::deserialize(de)?, false))
    }
}

pub(super) fn deserialize<'de, D: Deserializer<'de>>(de: D) -> Result<Machines, D::Error> {
    let (mut m, legacy_wear) = read_cargo(de, Manifest::machines)?;
    // Verify tag identities against the original cargo, but check wear
    // against the migrated values in both magazines and pending spills.
    m.try_migrate_item_metadata(restore_cargo(legacy_wear))
        .map_err(D::Error::custom)?;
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
    fn repeated_dispenser_cells_and_unread_cart_fields_block_the_whole_checkpoint() {
        use crate::migration::read_json;
        use rustcraft_voxel::vehicles::VehicleKind;
        use serde_json::{json, to_vec};

        for (item, tagged) in [(264, false), (601, true)] {
            let mut life = loaded(item, 0);
            let mut world = World::new(222);
            world.set(8, 115, 8, Block::Stone);
            world.set(8, 116, 8, Block::Rail);
            let cart = life
                .fleet
                .launch(
                    &mut world,
                    VehicleKind::ChestCart,
                    [8, 116, 8],
                    [1., 0., 0.],
                )
                .unwrap();
            assert!(life.fleet.store(cart, item, 0, 1));
            let base = to_value(&life).unwrap();
            let check = |doc: &serde_json::Value| read_json::<Life>(&to_vec(doc).unwrap());
            assert_eq!(to_value(check(&base).unwrap()).unwrap(), base);
            assert_eq!(base["fleet"].is_array(), tagged);
            assert_eq!(base["machines"].is_array(), tagged);
            let guard = if tagged { "/1" } else { "" };
            for part in ["", "/crafts/0", "/crafts/0/view"] {
                let mut doc = base.clone();
                doc.pointer_mut(&format!("/fleet{guard}{part}")).unwrap()["extra_occupants"] =
                    json!([[264, 0, 3]]);
                assert!(check(&doc).is_err(), "{tagged} {part}");
            }
            let path = format!("/machines{guard}/nodes");
            let row = &base.pointer(&path).unwrap()[0];
            let mut full = row.clone();
            full[1]["magazine"] = to_value([(item, 0, 1); 3]).unwrap();
            for (first, second) in [(row, &full), (&full, row)] {
                let mut doc = base.clone();
                *doc.pointer_mut(&path).unwrap() = json!([first, second]);
                assert!(check(&doc).is_err());
                doc.pointer_mut(&path).unwrap()[1][0] = json!([4, 114, -2]);
                assert_eq!(check(&doc).unwrap().machines.stored_stacks().count(), 4);
            }
        }
    }

    #[test]
    fn a_saved_stroke_moves_only_its_boat_and_only_once() {
        use rustcraft_voxel::vehicles::VehicleKind;
        use serde_json::json;

        let mut w = World::new(222);
        let mut life = Life::default();
        let at = [8, 115, 8];
        let look = [1., 0., 0.];
        w.set(8, 115, 8, Block::PackedIce);
        w.set(8, 115, 10, Block::Rail);
        let boat = life
            .fleet
            .launch(&mut w, VehicleKind::ChestBoat(621), at, look)
            .unwrap();
        assert!(life.fleet.store(boat, 601, 0, 1));
        let seat = life.fleet.board(boat, 0).unwrap();
        let cart = life
            .fleet
            .launch(&mut w, VehicleKind::Cart, [8, 115, 10], look)
            .unwrap();
        let driver = life.fleet.board(cart, 0).unwrap();
        life.fleet.steer(driver, look, true, 0).unwrap();
        let idle = to_value(&life).unwrap();
        assert_eq!(idle["fleet"][0], TAG);
        assert!(idle["fleet"][1].get("rowing").is_none());
        life.fleet.steer(seat, look, true, 0).unwrap();
        let saved = to_value(&life).unwrap();
        let mut resumed = from_value::<Life>(saved.clone()).unwrap();
        resumed = from_value(to_value(resumed).unwrap()).unwrap();
        for t in 1..=2 {
            for l in [&mut life, &mut resumed] {
                l.fleet.tick(&mut w, &mut l.machines, &[[8., 116., 8.]], t);
            }
            let pos = |l: &Life| l.fleet.views().next().unwrap().at;
            assert!(pos(&life)[0] > 8.5);
            assert_eq!(pos(&resumed), pos(&life));
            assert!(
                to_value(&resumed).unwrap()["fleet"][1]
                    .get("rowing")
                    .is_none()
            );
        }
        assert_eq!(saved["fleet"][1]["rowing"], json!([seat]));
        for bad in [
            json!([seat, seat]),
            json!([driver]),
            json!([boat]),
            json!([99]),
        ] {
            let mut corrupt = saved.clone();
            corrupt["fleet"][1]["rowing"] = bad;
            assert!(from_value::<Life>(corrupt).is_err());
        }
        for direction in [json!([0., 0.]), json!([2., 0.])] {
            let mut corrupt = saved.clone();
            corrupt["fleet"][1]["crafts"][0]["dir"] = direction;
            assert!(from_value::<Life>(corrupt).is_err());
        }
        let mut stopped = from_value::<Life>(saved).unwrap();
        stopped.fleet.steer(seat, look, false, 0).unwrap();
        assert_eq!(to_value(&stopped).unwrap(), idle);
        stopped.fleet.steer(seat, look, true, 0).unwrap();
        stopped.fleet.dismount(seat);
        assert!(
            to_value(&stopped).unwrap()["fleet"][1]
                .get("rowing")
                .is_none()
        );
    }

    #[test]
    fn dispenser_reloads_nine_slots_but_rejects_a_tenth() {
        let rejected = [(358, 65535, false), (601, 0, true)].map(|(id, meta, tagged)| {
            let mut w = World::new(222);
            w.set(AT[0], AT[1], AT[2], Block::Dispenser);
            let mut life = Life::default();
            for _ in 0..9 {
                assert!(life.machines.load_dispenser(&mut w, AT, id, meta, 1));
            }
            let mut full = from_value::<Life>(to_value(life).unwrap()).unwrap();
            assert_eq!(
                full.machines.stored_stacks().collect::<Vec<_>>(),
                vec![(id, meta, 1); 9]
            );
            assert!(!full.machines.load_dispenser(&mut w, AT, 4, 0, 64));
            let mut bad = to_value(full).unwrap();
            let machines = &mut bad["machines"];
            assert_eq!(machines.is_array(), tagged);
            let raw = if tagged { &mut machines[1] } else { machines };
            raw["nodes"][0][1]["magazine"] = to_value(vec![(id, meta, 1); 10]).unwrap();
            from_value::<Life>(bad).is_err()
        });
        assert_eq!(rejected, [true, true], "plain and tagged magazines");
    }

    #[test]
    fn bucket_cargo_keeps_legacy_bottles_through_tagging_and_spilling() {
        use serde_json::json;

        let mut w = World::new(222);
        w.set(AT[0], AT[1], AT[2], Block::Dispenser);
        let old = to_value(loaded(373, 65535)).unwrap();
        assert!(old["machines"].is_object());
        let mut life = from_value::<Life>(old).unwrap();
        for _ in 0..2 {
            assert!(life.machines.load_dispenser(&mut w, AT, 325, 0, 16));
        }
        let saved = to_value(&life).unwrap();
        assert_eq!(saved["machines"][2], json!([[325, 0]]));
        for (bottle, ids) in [
            (json!([373, 65535, 2]), json!([[325, 0]])),
            (json!([373, 8191, 1]), json!([[325, 0], [373, 8191]])),
        ] {
            let mut bad = saved.clone();
            bad["machines"][1]["nodes"][0][1]["magazine"][0] = bottle;
            bad["machines"][2] = ids;
            assert!(from_value::<Life>(bad).is_err());
        }
        life = from_value(saved).unwrap();
        life.machines.reconcile_storage(AT, Block::Air);
        life = from_value(to_value(life).unwrap()).unwrap();
        assert_eq!(
            life.machines.take_spills(),
            [(AT, 373, 65535, 1), (AT, 325, 0, 2)]
        );
        assert!(life.machines.take_spills().is_empty());
    }

    #[test]
    fn shield_design_and_last_use_survive_stored_and_spilled_cargo() {
        use rustcraft_voxel::vehicles::VehicleKind;

        let mut world = World::new(222);
        world.set(8, 115, 8, Block::Stone);
        world.set(8, 116, 8, Block::Rail);
        let mut shield = Stack::one(crate::life::combat::SHIELD)
            .decorate_shield(Stack::ominous_banner())
            .unwrap();
        shield.record_work(4);
        shield.set_damage(335);
        let mut life = loaded(shield.id, shield.meta);
        let cart = life
            .fleet
            .launch(
                &mut world,
                VehicleKind::ChestCart,
                [8, 116, 8],
                [1., 0., 0.],
            )
            .unwrap();
        assert!(life.fleet.store(cart, shield.id, shield.meta, 1));
        let bytes = serde_json::to_vec(&life).unwrap();
        let mut restored: Life = serde_json::from_slice(&bytes).unwrap();
        let expected = (shield.id, shield.meta, 1);
        assert_eq!(
            restored.machines.stored_stacks().collect::<Vec<_>>(),
            [expected]
        );
        assert_eq!(
            restored.fleet.stored_stacks().collect::<Vec<_>>(),
            [expected]
        );
        restored.machines.reconcile_storage(AT, Block::Air);
        let mut spilled: Life = from_value(to_value(&restored).unwrap()).unwrap();
        assert_eq!(
            spilled.machines.take_spills(),
            [(AT, shield.id, shield.meta, 1)]
        );
        assert!(spilled.machines.take_spills().is_empty());
        assert_eq!(spilled.fleet.break_vehicle(cart)[0], expected);
    }

    #[test]
    fn bucket_cargo_preserves_singleton_identities_and_guards_larger_stacks() {
        use rustcraft_voxel::vehicles::VehicleKind;
        use serde_json::json;

        let mut w = World::new(222);
        w.set(AT[0], AT[1], AT[2], Block::Dispenser);
        w.set(8, 115, 8, Block::Stone);
        w.set(8, 116, 8, Block::Rail);
        let mut life = Life::default();
        let cart = life
            .fleet
            .launch(&mut w, VehicleKind::ChestCart, [8, 116, 8], [1., 0., 0.])
            .unwrap();
        for (id, ids) in [
            (325, None),
            (601, Some(json!([[601, 0]]))),
            (325, Some(json!([[325, 0], [601, 0]]))),
        ] {
            let limit = crate::item(id).unwrap().limit;
            assert!(life.fleet.store(cart, id, 0, limit));
            assert!(life.machines.load_dispenser(&mut w, AT, id, 0, limit));
            let data = to_value(&life).unwrap();
            for key in ["fleet", "machines"] {
                if let Some(ids) = &ids {
                    assert_eq!(data[key][0], TAG);
                    assert_eq!(&data[key][2], ids);
                } else {
                    assert!(data[key].is_object());
                    // Malformed untagged cargo must not bypass stack validation.
                    for bad in [json!([325, 1, 1]), json!([325, 0, 0]), json!([325, 0, 17])] {
                        let mut corrupt = data.clone();
                        if key == "fleet" {
                            corrupt[key]["crafts"][0]["cargo"][0] = bad;
                        } else {
                            corrupt[key]["nodes"][0][1]["magazine"][0] = bad;
                        }
                        assert!(from_value::<Life>(corrupt).is_err());
                    }
                }
            }
            life = from_value(data.clone()).unwrap();
            assert_eq!(to_value(&life).unwrap(), data);
        }
        life.machines.reconcile_storage(AT, Block::Air);
        life = from_value(to_value(&life).unwrap()).unwrap();
        assert_eq!(
            life.machines.take_spills(),
            [(AT, 325, 0, 2), (AT, 601, 0, 1)]
        );
        assert!(life.machines.take_spills().is_empty());
        assert_eq!(
            life.fleet.stored_stacks().collect::<Vec<_>>(),
            [(325, 0, 2), (601, 0, 1)]
        );
    }

    #[test]
    fn chest_cart_reloads_twenty_seven_slots_but_rejects_an_extra_slot() {
        use rustcraft_voxel::vehicles::VehicleKind;

        let rejected = [(358, 65535, false), (601, 0, true)].map(|(id, meta, tagged)| {
            let mut w = World::new(222);
            w.set(8, 115, 8, Block::Stone);
            w.set(8, 116, 8, Block::Rail);
            let mut life = Life::default();
            let cart = life
                .fleet
                .launch(&mut w, VehicleKind::ChestCart, [8, 116, 8], [1., 0., 0.])
                .unwrap();
            for _ in 0..27 {
                assert!(life.fleet.store(cart, id, meta, 1));
            }
            let mut full = from_value::<Life>(to_value(life).unwrap()).unwrap();
            assert_eq!(
                full.fleet.stored_stacks().collect::<Vec<_>>(),
                vec![(id, meta, 1); 27]
            );
            assert!(!full.fleet.store(cart, 4, 0, 64));
            let mut bad = to_value(full).unwrap();
            let fleet = &mut bad["fleet"];
            assert_eq!(fleet.is_array(), tagged);
            let raw = if tagged { &mut fleet[1] } else { fleet };
            raw["crafts"][0]["cargo"] = to_value(vec![(id, meta, 1); 28]).unwrap();
            from_value::<Life>(bad).is_err()
        });
        assert_eq!(rejected, [true, true], "plain and tagged carts");
    }

    #[test]
    fn legacy_oak_keeps_plain_storage_while_each_new_switch_guards_both_containers() {
        use rustcraft_voxel::vehicles::VehicleKind;
        let mut w = World::new(222);
        w.set(8, 115, 8, Block::Stone);
        w.set(8, 116, 8, Block::Rail);
        for id in [72, 206, 207, 208] {
            for meta in 0..if id <= 206 { 13 } else { 1 } {
                let mut l = loaded(id, meta);
                let cart = l
                    .fleet
                    .launch(&mut w, VehicleKind::ChestCart, [8, 116, 8], [1., 0., 0.])
                    .unwrap();
                assert!(l.fleet.store(cart, id, meta, 1));
                let data = to_value(&l).unwrap();
                assert_eq!(
                    to_value(from_value::<Life>(data.clone()).unwrap()).unwrap(),
                    data
                );
                for field in ["fleet", "machines"] {
                    if (id, meta) == (72, 0) {
                        assert!(data[field].is_object());
                        continue;
                    }
                    assert_eq!(data[field][0], TAG);
                    assert_eq!(data[field][2], serde_json::json!([[id, meta]]));
                    let mut corrupt = data.clone();
                    corrupt[field][2][0][1] = serde_json::json!(meta + 1);
                    assert!(from_value::<Life>(corrupt).is_err());
                }
            }
        }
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
                let mut saved = to_value(&life).unwrap();
                assert_eq!(saved["machines"][0], EQUIPMENT);
                assert!(from_value::<Life>(saved.clone()).is_err());
                // Reconstruct the two earlier shapes without modern wear.
                if tagged {
                    saved["machines"][0] = TAG.into();
                } else {
                    saved["machines"] = saved["machines"][1].take();
                }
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
        let mut saved = to_value(&life).unwrap();
        assert_eq!(saved["fleet"][0], EQUIPMENT);
        assert!(from_value::<Life>(saved.clone()).is_err());
        saved["fleet"] = saved["fleet"][1].take();
        let mut loaded = from_value::<Life>(saved).unwrap();
        assert_eq!(loaded.fleet.unload(cart), Some((257, spells | 249, 1)));
        let cargo = loaded.fleet.break_vehicle(cart);
        assert_eq!(cargo.len(), 3);
        assert_eq!(cargo[0], (257, spells | 248, 1));
        assert_eq!(cargo[1], (257, spells | 249, 1));
    }

    #[test]
    fn dormant_bottles_spilled_from_a_dispenser_and_full_cart_stay_individual() {
        use crate::life::{Explorer, mechanisms::cart_ignition::Hit};
        use rustcraft_voxel::vehicles::VehicleKind;

        let mut w = World::new(222);
        let mut life = loaded(373, u64::MAX);
        life.machines.reconcile_storage(AT, Block::Air);
        let [x, y, z] = AT;
        w.set(x, y - 1, z, Block::Stone);
        w.set(x, y, z, Block::Rail);
        let cart = life
            .fleet
            .launch(&mut w, VehicleKind::ChestCart, AT, [1., 0., 0.])
            .unwrap();
        for _ in 0..27 {
            assert!(life.fleet.store(cart, 373, 65535, 1));
        }
        let mut life: Life = from_value(to_value(life).unwrap()).unwrap();
        life.drop_machine_contents();
        Hit::Damage(cart, 5).apply(&mut life, &mut w);
        let mut life: Life = from_value(to_value(life).unwrap()).unwrap();
        for e in &mut life.entities {
            e.age = 40;
        }
        let mut player = Explorer::default();
        for _ in 0..2 {
            life.collect_drops(&mut player, AT.map(|v| v as f32 + 0.5));
        }
        let items = &player.pack.items;
        let mut bottles: Vec<_> = items
            .belt
            .iter()
            .chain(&items.bag)
            .flatten()
            .filter(|s| s.id == 373)
            .map(|s| (s.meta, s.count))
            .collect();
        bottles.sort_unstable();
        let mut expected = vec![(65535, 1); 27];
        expected.push((u64::MAX, 1));
        assert_eq!(bottles, expected);
        assert!(life.entities.is_empty());
    }

    #[test]
    fn raw_stores_reject_exhausted_and_unknown_tagged_variants_even_after_a_spill() {
        use rustcraft_voxel::vehicles::VehicleKind;
        let efficiency = 1_u64 << 52;
        let respiration = 1_u64 << 28;
        for (id, meta, expected) in [
            (35, 8, Some(8)),
            (358, 65535, Some(65535)),
            (373, 8205, Some(8205)),
            (373, 4101, Some(4101)),
            (373, 65535, Some(65535)),
            (257, efficiency | 249, Some(efficiency | 249)),
            (257, efficiency | 250, None),
            (257, 251, None),
            (257, efficiency | 251, None),
            (257, respiration | 249, None),
            (588, respiration | 274, Some(respiration | 274)),
            (588, efficiency | 274, None),
            (588, 275, None),
            (588, respiration | 276, None),
            (150, 255, None),
            (580, 49, None),
            (581, 65535, None),
            (4096, 0, Some(0)),
            (4096, 1, None),
            (8191, 0, None),
        ] {
            let check = |life: &Life| {
                let doc = to_value(life).unwrap();
                let restored = from_value::<Life>(doc);
                assert_eq!(restored.is_ok(), expected.is_some(), "{id}:{meta}");
                restored.ok()
            };
            let mut machine = loaded(id, meta);
            for spilling in [false, true] {
                if spilling {
                    machine.machines.reconcile_storage(AT, Block::Air);
                }
                if let Some(restored) = check(&machine) {
                    assert_eq!(
                        restored.machines.stored_stacks().collect::<Vec<_>>(),
                        [(id, expected.unwrap(), 1)]
                    );
                }
            }
            let mut life = Life::default();
            let mut w = World::new(222);
            w.set(8, 115, 8, Block::Stone);
            w.set(8, 116, 8, Block::Rail);
            let cart = life
                .fleet
                .launch(&mut w, VehicleKind::ChestCart, [8, 116, 8], [1., 0., 0.])
                .unwrap();
            assert!(life.fleet.store(cart, 35, 2, 64));
            assert!(life.fleet.store(cart, id, meta, 1));
            if let Some(mut restored) = check(&life) {
                assert_eq!(
                    restored.fleet.unload(cart),
                    Some((id, expected.unwrap(), 1))
                );
                assert_eq!(restored.fleet.unload(cart), Some((35, 2, 1)));
            }
        }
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
        Stack,
        life::{Aim, Explorer, Life},
    };
    use rustcraft_voxel::{Block, World, machines::Machines};

    const AT: [i32; 3] = [3, 114, -2];

    #[test]
    fn invalid_cutters_stay_in_the_hand() {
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
        let held = Some(Stack {
            id: 149,
            meta: 1,
            count: 4,
        });
        actor.pack.items.belt[0] = held;
        assert!(life.load_device(&mut w, &mut actor, aim));
        assert_eq!(actor.pack.items.belt[0], held);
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

    #[test]
    fn joinery_cargo_guards_apply_to_single_variants_and_combined_oak_doors() {
        use super::{Fleet, TAG};
        use rustcraft_voxel::vehicles::VehicleKind;
        use serde_json::{from_value, to_value};
        let mut w = World::new(222);
        let mut l = Life::default();
        w.set(8, 115, 8, Block::Stone);
        w.set(8, 116, 8, Block::Rail);
        w.set(AT[0], AT[1], AT[2], Block::Dispenser);
        let cart = l
            .fleet
            .launch(&mut w, VehicleKind::ChestCart, [8, 116, 8], [1., 0., 0.])
            .unwrap();
        for (index, (id, meta)) in [(324, 0), (324, 0), (85, 7), (204, 1), (5, 12)]
            .into_iter()
            .enumerate()
        {
            assert!(l.fleet.store(cart, id, meta, 64));
            assert!(l.machines.load_dispenser(&mut w, AT, id, meta, 64));
            let data = to_value(&l).unwrap();
            assert_eq!(
                to_value(from_value::<Life>(data.clone()).unwrap()).unwrap(),
                data
            );
            for field in ["fleet", "machines"] {
                if index == 0 {
                    assert!(data[field].is_object());
                    continue;
                }
                assert_eq!(data[field][0], TAG);
                let mut corrupt = data.clone();
                corrupt[field][2].as_array_mut().unwrap().pop();
                assert!(from_value::<Life>(corrupt).is_err());
            }
        }
        let mut data = to_value(&l).unwrap();
        assert!(from_value::<Fleet>(data["fleet"].clone()).is_err());
        data["fleet"][1]["crafts"][0]["cargo"][0][2] = serde_json::json!(65);
        assert!(from_value::<Life>(data).is_err());
    }

    #[test]
    fn garden_and_newer_block_cargo_keep_their_identity_without_a_newer_wood_item() {
        use super::{Fleet, TAG};
        use rustcraft_voxel::vehicles::VehicleKind;
        use serde_json::{from_value, json, to_value};
        let mut w = World::new(222);
        w.set(8, 115, 8, Block::Stone);
        w.set(8, 116, 8, Block::Rail);
        w.set(AT[0], AT[1], AT[2], Block::Dispenser);
        for id in (182..=201)
            .chain(242..=246)
            .chain([249, 250])
            .chain(644..=661)
            .chain(4234..=4252)
            .chain(4096..=4177)
            .chain(4179..=4228)
            .chain(4230..=4232)
            .chain([4278, 4279, 4281, 4282])
        {
            let mut life = Life::default();
            let cart = life
                .fleet
                .launch(&mut w, VehicleKind::ChestCart, [8, 116, 8], [1., 0., 0.])
                .unwrap();
            assert!(life.fleet.store(cart, id, 0, 64));
            assert!(life.machines.load_dispenser(&mut w, AT, id, 0, 64));
            let data = to_value(&life).unwrap();
            for field in ["fleet", "machines"] {
                assert_eq!(data[field][0], TAG, "{field} {id}");
                assert_eq!(data[field][2], json!([[id, 0]]));
                let mut wrong = data.clone();
                wrong[field][2][0][0] = json!(id + 1);
                assert!(from_value::<Life>(wrong).is_err());
            }
            assert!(from_value::<Fleet>(data["fleet"].clone()).is_err());
            assert_eq!(
                to_value(from_value::<Life>(data.clone()).unwrap()).unwrap(),
                data
            );
        }
    }
}
