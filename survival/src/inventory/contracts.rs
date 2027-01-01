use crate::{CraftGrid, Inventory, Pack, RECIPES, Stack, placement};

#[test]
fn impossible_components_cannot_move_past_either_side_of_a_click() {
    for (id, meta) in [
        (35, 16),
        (383, 0),
        (35, u64::MAX),
        (383, u64::MAX),
        (278, 7 << 58),               // Unbreaking VII.
        (276, (1 << 34) | (1 << 37)), // Sharpness plus Smite.
        (257, (1 << 55) | (1 << 61)), // Silk Touch plus Fortune.
        (310, 1 << 52),               // Efficiency on a helmet.
        (346, 1 << 13),               // Protection on a rod.
    ] {
        let bad = Stack { id, meta, count: 1 };
        let mut bag = Inventory::default();
        assert_eq!(bag.insert(bad), Some(bad), "{bad:?}");
        assert_eq!(bag, Inventory::default());
        for other in [None, Some(Stack::one(264)), Some(bad)] {
            for (mut cursor, mut slot) in [(Some(bad), other), (other, Some(bad))] {
                let before = (cursor, slot);
                for right in [true, false] {
                    assert!(!Pack::transfer(&mut cursor, &mut slot, right));
                    assert_eq!((cursor, slot), before);
                }
            }
        }
        assert!(!bad.valid());
        assert!(!bad.valid_for_transfer());
        assert_eq!(bad.fuel_ticks(), 0);
        assert_eq!(placement::block(bad), None);
    }
}

#[test]
fn soul_campfire_guide_and_grid_consume_the_same_fuels() {
    let recipe = crate::recipe_by_key("CAMP002").unwrap();
    let ingredient = recipe.example(4);
    assert_eq!(ingredient.group().unwrap().key, "soul_fuel");
    assert_eq!(ingredient.label(), "Soul Sand or Soul Soil");
    for id in [88, 4231, 263, 12] {
        let fuel = Stack::one(id);
        let accepted = matches!(id, 88 | 4231);
        assert_eq!(ingredient.accepts(fuel), accepted);
        assert_eq!(
            ingredient.available(1, [fuel].into_iter()),
            usize::from(accepted)
        );
        let mut grid = CraftGrid::default();
        for (i, &(input, _)) in recipe.inputs.iter().enumerate() {
            if input != 0 {
                grid.slots[i] = Some(recipe.example(i).stack);
            }
        }
        grid.slots[4] = Some(fuel);
        let before = grid.slots;
        let mut bag = Inventory::default();
        let result = match id {
            88 | 4231 => Some(Stack::one(4247)),
            // Coal is a different valid recipe. The soul guide must exclude it.
            263 => Some(Stack::one(4246)),
            _ => None,
        };
        assert_eq!(grid.collect(true, &mut bag), result);
        assert_eq!(bag.belt[0], result);
        assert_eq!(
            grid.slots,
            if result.is_some() { [None; 9] } else { before }
        );
    }
}

#[test]
fn stable_keys_round_trip_even_when_the_old_alias_collides() {
    for def in crate::ITEMS {
        let resolved = crate::item_by_key(def.key.as_str()).unwrap();
        assert_eq!(def.id, resolved.id);
        let full = Stack {
            count: def.limit,
            ..Stack::one(def.id)
        };
        assert!(full.components().is_some(), "{}", def.key.as_str());
        assert_eq!(full.stack_limit(), Some(def.limit));
    }
    assert_eq!(crate::item_by_key("diamond").unwrap().id, 264);
    assert_eq!(crate::item_by_key("emerald").unwrap().id, 388);
    assert!(crate::item_by_key("item.emerald").is_none());
    for (slot, key) in crate::creative::PALETTE.iter().enumerate() {
        let Some(s) = crate::creative::stack(slot) else {
            assert!(
                rustcraft_voxel::Block::is_legacy_item(key.0)
                    || rustcraft_voxel::Block::is_operator_item(key.0)
            );
            continue;
        };
        assert_eq!(
            s.variant_key().unwrap().as_str(),
            crate::creative::key(slot).unwrap()
        );
        assert!(s.valid_for_transfer());
        if crate::item(s.id).unwrap().wear == 0 {
            assert_eq!(s.damage(), 0, "{}", crate::creative::key(slot).unwrap());
        }
        let (one, rest) = s.split(1).unwrap();
        assert!(one.count == 1 && one.matches(s));
        assert_eq!(rest.map_or(0, |r| r.count), s.count - 1);
        if let Some(rest) = rest {
            assert!(rest.can_merge(one));
        }
    }
}

#[test]
fn group_members_are_exact_variants_and_the_guide_uses_the_group() {
    for group in crate::INGREDIENT_GROUPS {
        let mut used = false;
        for r in RECIPES {
            for (i, _) in r.inputs.iter().enumerate() {
                let ingredient = r.example(i);
                if ingredient.group() != Some(group) {
                    continue;
                }
                used = true;
                assert!(ingredient.accepts(ingredient.stack), "{}", group.key);
                for s in group.variants() {
                    assert!(s.valid());
                    assert!(ingredient.accepts(s));
                    assert!(!ingredient.accepts(Stack {
                        meta: s.meta ^ (1 << 16),
                        ..s
                    }));
                    assert!(!ingredient.accepts(Stack { count: 0, ..s }));
                }
            }
        }
        assert!(used, "{}", group.key);
    }
}

#[test]
fn the_dense_lookup_has_no_accidental_aliases_in_reserved_slots() {
    let mut defined = crate::ITEMS.iter().peekable();
    for code in 0..=u16::MAX {
        let expected = defined.next_if(|d| d.id == code).map(|d| d.key);
        assert_eq!(crate::item(code).map(|d| d.key), expected);
    }
    assert_eq!(defined.count(), 0);
}

#[test]
fn repainting_preserves_armor_history_and_never_colors_a_saddle() {
    let scutes = Stack::checked(703, 4 | (31 << 38), 1).unwrap();
    for color in [[0; 3], [255; 3], [0, 70, 130]] {
        let dyed = scutes.with_armor_tint(color).unwrap();
        assert_eq!(dyed.wolf_tint(), Some(color));
        assert_eq!(dyed.without_wolf_tint(), scutes);
        let tack = Stack::one(512).with_armor_tint(color).unwrap();
        assert!(
            matches!(tack.components(), Some(crate::Components::Tack { dye: Some(rgb), .. }) if rgb == color)
        );
        assert!(Stack::one(329).with_armor_tint(color).is_none());
    }
}

#[test]
fn zero_book_code_is_frost_walker_and_agrees_with_the_component() {
    for (meta, rank) in [(0, 1), (1, 2)] {
        let book = Stack::checked(403, meta, 1).unwrap();
        let Some(crate::Components::EnchantedBook { spells, .. }) = book.components() else {
            panic!("missing book component");
        };
        assert_eq!(spells, book.spells());
        assert_eq!(spells.level(crate::enchant::FROST_WALKER), rank);
    }
}

#[test]
fn fresh_grants_split_at_each_catalog_limit_without_relaxing_transfers() {
    for def in crate::ITEMS {
        let one = def.fresh();
        let request = Stack {
            count: (def.limit + 1).min(64),
            ..one
        };
        assert!(request.grantable(), "{}", def.key.as_str());
        let mut bag = Inventory::default();
        if request.count > def.limit {
            assert!(!request.valid_for_transfer());
            assert_eq!(bag.insert(request), Some(request));
            assert_eq!(bag, Inventory::default());
        }
        assert_eq!(bag.insert_bulk(request), None, "{request:?}");
        let mut slots = bag.belt.iter().chain(&bag.bag).flatten();
        assert_eq!(
            slots.next().copied(),
            Some(Stack {
                count: def.limit,
                ..one
            })
        );
        assert_eq!(
            slots.next().copied(),
            (def.limit < request.count).then_some(one)
        );
        assert_eq!(slots.next(), None);
    }
}

#[test]
fn grants_may_split_but_cursors_and_references_cannot_overfill() {
    let bulk = Stack {
        id: 35,
        meta: 14,
        count: 130,
    };
    let mut bag = Inventory::default();
    assert!(!bulk.valid_for_transfer());
    assert!(!bulk.grantable());
    for id in [257, 325, 417, 512] {
        let grant = Stack {
            count: 64,
            ..Stack::one(id)
        };
        assert!(grant.grantable() && !grant.valid_for_transfer());
        assert!(!Stack { count: 65, ..grant }.grantable());
        assert!(!Stack { count: 0, ..grant }.grantable());
        assert!(!Stack { meta: 1, ..grant }.grantable());
    }
    assert_eq!(bag.insert(bulk), Some(bulk));
    assert_eq!(bag, Inventory::default());
    assert_eq!(bag.insert_bulk(bulk), None);
    assert_eq!(
        bag.belt[..3],
        [64, 64, 2].map(|count| Some(Stack { count, ..bulk }))
    );
    for (id, meta) in [(386, 4), (421, 8), (4337, 4)] {
        let rich = Stack { id, count: 1, meta };
        assert!(rich.valid() && rich.has_payload() && !rich.creative_copyable());
        assert!(!rich.grantable());
        assert_eq!(bag.insert_bulk(rich), Some(rich));
        assert_eq!(rich.stack_limit(), Some(1));
        assert!(!rich.can_merge(rich));
        assert_eq!(bag.insert(rich), None);
        let before = bag.clone();
        for duplicate in [rich, Stack { count: 2, ..rich }] {
            assert_eq!(bag.insert(duplicate), Some(duplicate));
            assert_eq!(bag, before);
        }
    }
}

#[test]
fn an_issuers_reference_cannot_be_duplicated_by_changing_its_display() {
    let book = Stack::checked(386, 4, 1).unwrap();
    let tag = Stack::checked(421, 4, 1).unwrap();
    let fish = crate::fish::Fish::Cod
        .bucket(2)
        .unwrap()
        .with_pond_ticket(4);
    let hive = Stack::checked(237, (4 << 5) | 8, 1).unwrap();
    let nest = Stack::checked(236, (4 << 5) | 8 | 5, 1).unwrap();
    let box_item = Stack::checked(4337, 4, 1).unwrap();
    let different_color = Stack::checked(4338, 4, 1).unwrap();
    let mut bag = Inventory::default();
    for s in [book, hive, box_item] {
        assert_eq!(bag.insert(s), None);
    }
    for (saved, duplicate) in [
        (book, tag),
        (book, fish),
        (hive, nest),
        (box_item, different_color),
    ] {
        assert!(saved.has_payload());
        assert_eq!(saved.payload(), duplicate.payload());
        let before = bag.clone();
        assert_eq!(bag.insert(duplicate), Some(duplicate));
        assert_eq!(bag, before);
        let (mut hand, mut cell) = (Some(saved), Some(duplicate));
        for secondary in [false, true] {
            assert!(!Pack::transfer(&mut hand, &mut cell, secondary));
            assert_eq!((hand, cell), (Some(saved), Some(duplicate)));
        }
    }
    // Serial four is independently valid in all three namespaces.
    let (mut hand, mut cell) = (Some(book), Some(box_item));
    assert!(Pack::transfer(&mut hand, &mut cell, false));
    assert_eq!((hand, cell), (Some(box_item), Some(book)));
}

#[test]
fn issued_serials_do_not_depend_on_enum_order_and_exhaustion_is_atomic() {
    use crate::{PayloadId, travel::Dimension::*};
    for (dimension, code) in [(Overworld, 0), (Nether, 1), (End, 2)] {
        let mut issued = 0;
        let first = PayloadId::issue(&mut issued, dimension).unwrap();
        assert_eq!(first.raw(), 4 + code);
        assert_eq!(first.origin(), dimension);
        assert_eq!(first.serial(), 1);
        let mut last = PayloadId::MAX_SERIAL - 1;
        let ticket = PayloadId::issue(&mut last, dimension).unwrap();
        assert_eq!(PayloadId::read(ticket.raw()), Some(ticket));
        assert_eq!(ticket.serial(), PayloadId::MAX_SERIAL);
        assert_eq!(ticket.origin(), dimension);
        assert_eq!(PayloadId::issue(&mut last, dimension), None);
        assert_eq!(last, PayloadId::MAX_SERIAL);
    }
    for raw in [0, 1, 2, 3, 7, 1 << 53, u64::MAX] {
        assert_eq!(PayloadId::read(raw), None);
    }
}

#[test]
fn every_pose_picks_a_valid_portable_form_without_recreating_transient_state() {
    use rustcraft_voxel::Block;
    for &state in Block::ALL {
        let Some(portable) = placement::pick(state) else {
            continue;
        };
        assert!(
            portable.valid() && portable.count == 1,
            "{state:?} {portable:?}"
        );
        assert!(!Block::is_operator_item(portable.id));
        if state.cake_slices().is_some() {
            assert_eq!(portable, Stack::one(354));
            assert_eq!(placement::block(portable), Some(Block::Cake));
        }
        if state.cauldron_fill().is_some() {
            assert_eq!(portable, Stack::one(380));
            assert_eq!(placement::block(portable), Some(Block::Cauldron));
        }
    }
}

#[test]
fn the_legacy_last_point_is_recovered_once_at_the_storage_boundary() {
    let id = 257;
    let total = u64::from(crate::item(id).unwrap().wear);
    let old = serde_json::json!({"id": id, "meta":total,"count":1});
    let restored: Stack = serde_json::from_value(old).unwrap();
    assert_eq!(restored.meta, total - 1);
    let mut encoded = serde_json::to_value(restored).unwrap();
    assert_eq!(encoded["meta"]["equipment"], total - 1);
    assert_eq!(
        serde_json::from_value::<Stack>(encoded.clone()).unwrap(),
        restored
    );
    encoded["meta"]["equipment"] = total.into();
    assert!(serde_json::from_value::<Stack>(encoded).is_err());
    for bad in [
        serde_json::json!({"id":35,"meta":16,"count":1}),
        serde_json::json!({"id":383,"meta":0,"count":1}),
        serde_json::json!({"id":35,"meta":0,"count":1,"contents":[1]}),
    ] {
        assert!(serde_json::from_value::<Stack>(bad).is_err());
    }
}

#[test]
fn a_dormant_historical_potion_is_opaque_and_cannot_copy_itself() {
    for numeric in [65535, 65536 + 8194, u64::MAX] {
        let old = serde_json::json!({"id":373, "meta":numeric, "count":1});
        let s: Stack = serde_json::from_value(old.clone()).unwrap();
        assert_eq!(serde_json::to_value(s).unwrap(), old);
        assert!(!s.valid_for_transfer());
        assert_eq!(s.fuel_ticks(), 0);
        assert!(s.split(1).is_none());
        assert!(!s.grantable());
        let mut items = Inventory::default();
        assert_eq!(items.insert(s), Some(s));
        assert_eq!(items.insert_bulk(s), Some(s));
        assert_eq!(items, Inventory::default());
        let mut pack = Pack {
            cursor: Some(s),
            ..Pack::default()
        };
        assert!(!pack.click(crate::Slot::Grid(0), false, false, None));
        let mut station = None;
        assert!(!Pack::deposit(
            crate::Slot::Brew(0),
            &mut pack.cursor,
            &mut station,
            false
        ));
        assert!(pack.click(crate::Slot::Bag(3), false, false, None));
        assert_eq!(
            (pack.cursor, station, pack.items.bag[3]),
            (None, None, Some(s))
        );
        let click = pack.guarded_click(crate::Slot::Bag(3), true).unwrap();
        assert!(pack.apply_guarded_click(click));
        assert!(!pack.apply_guarded_click(click));
        assert_eq!(pack.cursor, Some(s));
        assert!(pack.close().is_empty());
        assert_eq!(pack.cursor, None);
        assert_eq!(pack.items.belt[0], Some(s));
        assert_eq!(
            pack.items
                .belt
                .iter()
                .chain(&pack.items.bag)
                .flatten()
                .count(),
            1
        );
        assert!(pack.close().is_empty());
    }
}

#[test]
fn no_equipment_accepts_a_rank_above_its_cap() {
    for def in crate::ITEMS
        .iter()
        .filter(|d| d.components == crate::ComponentKind::Equipment)
    {
        let stack = Stack {
            meta: 7 << 58,
            ..Stack::one(def.id)
        };
        assert!(!stack.valid(), "{stack:?}");
        assert!(!stack.grantable(), "{stack:?}");
        let bytes = serde_json::to_vec(&stack).unwrap();
        assert!(
            serde_json::from_slice::<Stack>(&bytes).is_err(),
            "{stack:?}"
        );
    }
}
