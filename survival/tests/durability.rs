use rustcraft_survival::{CraftGrid, Stack, contact_wear, item, labels::durability, wear_tool};

#[test]
fn a_pickaxe_has_exactly_its_material_budget() {
    let mut slot = Some(Stack::one(278));
    wear_tool(&mut slot, 1560);
    let last = durability(slot.unwrap()).unwrap();
    assert_eq!((last.total, last.remaining), (1561, 1));
    wear_tool(&mut slot, 1);
    assert_eq!(slot, None);
}

#[test]
fn large_costs_cannot_wrap_the_damage_field_into_enchantments() {
    for cost in [8192, 16384, u16::MAX] {
        let mut worn = Some(Stack::one(257));
        wear_tool(&mut worn, cost);
        assert!(worn.is_none(), "{cost} points must break an iron pick");
    }
}

#[test]
fn a_last_hoe_hit_spends_two_points_without_spilling_into_enchantments() {
    for id in (290..=294).chain([667, 722]) {
        let limit = u64::from(item(id).unwrap().wear);
        for left in [1, 2, 3] {
            let mut hand = Some(Stack {
                meta: limit - left,
                ..Stack::one(id)
            });
            rustcraft_survival::wear_on_hit(&mut hand, 0);
            assert_eq!(hand.map(|s| s.meta), (left > 2).then_some(limit - 1));
        }
    }
}

#[test]
fn repair_combines_the_remaining_points_and_five_percent_rounded_down() {
    let mut grid = CraftGrid::default();
    for (id, bonus) in [
        (270, 2),
        (274, 6),
        (762, 9),
        (257, 12),
        (278, 78),
        (285, 1),
        (588, 13),
    ] {
        let total = item(id).unwrap().wear;
        grid.slots[0] = Some(Stack {
            meta: u64::from(total - 1),
            ..Stack::one(id)
        });
        grid.slots[1] = Some(Stack {
            meta: u64::from(total - 2),
            ..Stack::one(id)
        });
        let result = grid.result(false).unwrap();
        assert_eq!(result.damage(), total - 3 - bonus, "item {id}");
    }
}

#[test]
fn a_legacy_last_point_survives_loading_without_losing_its_enchantments() {
    let spells = (5u64 << 52) | (3u64 << 61);
    let encoded = serde_json::json!({"id":278,"meta":spells | 1561,"count":1});
    let tool: Stack = serde_json::from_value(encoded).unwrap();
    assert_eq!(
        tool.spells().names().collect::<Vec<_>>(),
        [("Efficiency", 5), ("Fortune", 3)]
    );
    let impossible = serde_json::json!({"id":278,"meta":(0x1234u64 << 13) | 1561,"count":1});
    assert!(serde_json::from_value::<Stack>(impossible).is_err());
    assert_eq!(tool.meta, spells | 1560);
    assert_eq!(durability(tool).unwrap().remaining, 1);
    let mut slot = Some(tool);
    wear_tool(&mut slot, 1);
    assert!(slot.is_none());
}

#[test]
fn legacy_loading_adjusts_only_the_exact_boundary_once() {
    let mut entries = 0;
    for line in include_str!("../../docs/v1/reference/content.csv")
        .lines()
        .skip(1)
    {
        let fields: Vec<_> = line.split(',').collect();
        if fields[5] == "0" {
            continue;
        }
        let def = item(fields[0].parse().unwrap()).unwrap();
        assert!(def.wear > 0);
        entries += 1;
        // Unbreaking II applies to every historical tool and piece of armor.
        let spells = (2u64 << 58) | if def.id == 261 { 23u64 << 13 } else { 0 };
        for (damage, restored) in [
            (0, 0),
            (def.wear - 1, def.wear - 1),
            (def.wear, def.wear - 1),
        ] {
            let old = serde_json::json!({
                "id": def.id, "meta": spells | u64::from(damage), "count": 1
            });
            let decoded: Stack = serde_json::from_value(old).unwrap();
            assert_eq!((decoded.id, decoded.count), (def.id, 1));
            assert_eq!(
                decoded.spells().names().collect::<Vec<_>>(),
                [("Unbreaking", 2)],
                "{}",
                def.id
            );
            assert_eq!(decoded.meta, spells | u64::from(restored));
            assert!(decoded.valid());
            let round_trip: Stack =
                serde_json::from_slice(&serde_json::to_vec(&decoded).unwrap()).unwrap();
            assert_eq!(decoded, round_trip);
        }
        for damage in [def.wear, def.wear + 1] {
            assert!(
                !Stack {
                    id: def.id,
                    meta: u64::from(damage),
                    count: 1
                }
                .valid()
            );
        }
    }
    assert_eq!(entries, 49);

    for stack in [
        Stack::one(1),
        Stack {
            id: 35,
            meta: 15,
            count: 64,
        },
        Stack {
            id: 358,
            meta: 1561,
            count: 1,
        },
    ] {
        let decoded: Stack = serde_json::from_slice(&serde_json::to_vec(&stack).unwrap()).unwrap();
        assert_eq!(decoded, stack);
        let mut slot = Some(decoded);
        wear_tool(&mut slot, u16::MAX);
        assert_eq!(slot, Some(stack));
    }
}

#[test]
fn modern_bow_ranks_cannot_reclaim_the_legacy_last_point() {
    let limit = u64::from(item(261).unwrap().wear);
    for rank in [1 << 19, 1 << 22, 1 << 24, 1 << 25] {
        let bow = Stack {
            id: 261,
            meta: rank | (limit - 1),
            count: 1,
        };
        let mut tagged = serde_json::to_value(bow).unwrap();
        assert_eq!(tagged["meta"]["material"], bow.meta);
        assert_eq!(
            serde_json::from_value::<Stack>(tagged.clone()).unwrap(),
            bow
        );
        tagged["meta"]["material"] = (rank | limit).into();
        assert!(serde_json::from_value::<Stack>(tagged).is_err());
        let numeric = serde_json::json!({"id":261, "meta":rank | limit, "count":1});
        assert!(serde_json::from_value::<Stack>(numeric).is_err());
    }
    let impossible = serde_json::json!({"id":261, "meta":0x321u64 << 13, "count":1});
    assert!(serde_json::from_value::<Stack>(impossible).is_err());
}

#[test]
fn later_armor_never_reclaims_legacy_wear_on_load() {
    for damage in [274, 275, 276] {
        let meta = (2_u64 << 58) | damage;
        let stack = Stack {
            id: 588,
            meta,
            count: 1,
        };
        let stored = serde_json::json!({"id":588, "meta":meta, "count":1});
        let tagged = serde_json::to_value(stack).unwrap();
        assert_eq!(tagged["meta"]["elixir_item"], meta);
        for input in [stored, tagged] {
            let decoded = serde_json::from_value::<Stack>(input);
            if damage < 275 {
                assert_eq!(decoded.unwrap(), stack);
            } else {
                assert!(decoded.is_err());
            }
        }
    }
}

#[test]
fn successful_actions_spend_their_declared_cost_and_preserve_enchantments() {
    for def in rustcraft_survival::ITEMS {
        let profile = def.equipment;
        let mut tool = Stack::one(def.id);
        if def.wear == 0 {
            assert_eq!(profile, rustcraft_survival::Equipment::NONE);
            continue;
        }
        assert_ne!(profile, rustcraft_survival::Equipment::NONE);
        tool.meta = 0x51_u64 << 13;
        let mut slot = Some(tool);
        wear_tool(&mut slot, 0);
        assert_eq!(slot, Some(tool));
        wear_tool(&mut slot, def.wear - 1);
        assert_eq!(slot.unwrap().spells(), tool.spells());
        assert_eq!(slot.unwrap().durability().unwrap().remaining, 1);
        wear_tool(&mut slot, 1);
        assert!(slot.is_none());
    }
}

#[test]
fn tool_families_have_distinct_costs() {
    for (ids, block, hit, action) in [
        (&[267, 268, 272, 276, 283, 761][..], 2, 1, 0),
        (&[257, 270, 274, 278, 285, 762], 1, 2, 0),
        (
            &[256, 258, 269, 271, 273, 275, 277, 279, 284, 286, 763, 764],
            1,
            2,
            1,
        ),
        (&[290, 291, 292, 293, 294, 667, 722], 1, 2, 1),
        (&[533, 534, 535, 536, 537, 538, 539], 0, 1, 0),
        (&[678], 2, 1, 0),
        (&[531], 2, 1, 1),
        (&[359], 1, 0, 1),
        (&[259, 261, 346], 0, 0, 1),
        (&[0, 1, 310, 588, u16::MAX], 0, 0, 0),
    ] {
        for &id in ids {
            assert_eq!(contact_wear(id, true), block, "mining with {id}");
            assert_eq!(contact_wear(id, false), hit, "melee with {id}");
            assert_eq!(
                rustcraft_survival::equipment(id).use_cost,
                action,
                "using {id}"
            );
        }
    }
}
