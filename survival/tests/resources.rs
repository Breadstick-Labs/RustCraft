use rustcraft_survival::{
    CraftGrid, Furnace, Inventory, Stack, creative, harvest, item, placement,
};
use rustcraft_voxel::{Block, World, lighting, machines::Instrument, maps::Atlas};

const RESOURCES: [(u16, &str, u16, u64); 6] = [
    (4097, "bone_block", 351, 15),
    (4098, "dried_kelp_block", 656, 0),
    (4099, "hay_block", 296, 0),
    (4100, "netherite_block", 644, 0),
    (4101, "raw_gold_block", 645, 0),
    (4102, "raw_iron_block", 646, 0),
];

#[test]
fn resource_packing_preserves_nine_matching_units() {
    for (block, key, id, meta) in RESOURCES {
        let unit = Stack { id, meta, count: 1 };
        let mut grid = CraftGrid::default();
        let mut pack = Inventory::default();
        grid.slots.fill(Some(unit));
        assert_eq!(grid.result(false), None);
        for slot in 0..9 {
            grid.slots[slot] = Some(Stack {
                meta: meta ^ 1,
                ..unit
            });
            assert_eq!(grid.collect(true, &mut pack), None, "{key}");
            grid.slots[slot] = Some(unit);
        }
        assert_eq!(
            grid.collect(true, &mut pack),
            Some(Stack::one(block)),
            "{key}"
        );
        assert_eq!(grid.slots, [None; 9]);
        grid.slots[4] = pack.belt[0].take();
        let unpacked = Some(Stack { count: 9, ..unit });
        assert_eq!(grid.collect(false, &mut pack), unpacked, "{key}");
        assert_eq!(grid.slots, [None; 9]);
        assert_eq!(pack.belt[0], unpacked);
    }
}

#[test]
fn saved_bone_meal_and_white_dye_keep_distinct_identities() {
    let old = serde_json::json!({"id":351,"meta":15,"count":3});
    let meal: Stack = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(serde_json::to_value(meal).unwrap(), old);
    assert_eq!(meal.dye_color(), None);
    let white = Stack::dye(15).unwrap();
    assert_eq!(white, Stack::one(721));
    let saved = serde_json::to_value(white).unwrap();
    assert_eq!(saved["meta"], serde_json::json!({"material":0}));
    assert_eq!(serde_json::from_value::<Stack>(saved).unwrap(), white);
    let mut pack = Inventory::default();
    assert_eq!(pack.insert(meal), None);
    assert_eq!(pack.insert(white), None);
    assert_eq!(pack.belt[..2], [Some(meal), Some(white)]);
    for bad in [
        Stack { meta: 1, ..white },
        Stack { count: 65, ..white },
        Stack { count: 0, ..white },
    ] {
        assert_eq!(bad.dye_color(), None);
        assert_eq!(pack.insert(bad), Some(bad));
        assert!(serde_json::from_value::<Stack>(serde_json::to_value(bad).unwrap()).is_err());
    }
}

#[test]
fn white_dye_conversion_cannot_supply_fertilizer_or_bone_blocks() {
    let white = Stack::dye(15).unwrap();
    let meal = Stack {
        meta: 15,
        ..Stack::one(351)
    };
    let lily = Stack {
        meta: 5,
        ..Stack::one(250)
    };
    for table in [false, true] {
        let mut grid = CraftGrid::default();
        grid.slots[0] = Some(Stack::one(352));
        assert_eq!(grid.result(table), Some(Stack { count: 3, ..meal }));
        for ingredient in [meal, lily] {
            grid.slots[0] = Some(ingredient);
            assert_eq!(
                rustcraft_survival::life::crafter_result(&grid.slots),
                Some(white)
            );
            assert_eq!(grid.collect(table, &mut Inventory::default()), Some(white));
            assert_eq!(grid.slots, [None; 9]);
        }
        grid.slots[0] = Some(white);
        assert_eq!(grid.result(table), None);
        for source in [
            Stack {
                meta: 1,
                ..Stack::one(35)
            },
            Stack::one(351),
            Stack::one(512),
            Stack::one(703),
            Stack::one(4337),
        ] {
            grid.slots[1] = Some(source);
            grid.slots[0] = Some(meal);
            assert_eq!(grid.result(table), None);
            grid.slots[0] = Some(white);
            assert!(grid.result(table).is_some(), "{source:?}");
        }
        for invalid in [white, lily] {
            grid.slots.fill(Some(invalid));
            assert_eq!(grid.result(table), None);
            grid.slots.fill(Some(meal));
            grid.slots[4] = Some(invalid);
            assert_eq!(grid.result(table), None);
        }
    }
}

#[test]
fn cooking_fuels_and_retrieval_of_legacy_mushroom_stacks() {
    use rustcraft_survival::{Pack, Slot};
    for (id, ticks) in [
        (32, 100),
        (261, 300),
        (268, 200),
        (269, 200),
        (270, 200),
        (271, 200),
        (281, 100),
        (290, 200),
        (282, 0),
    ] {
        assert_eq!(Stack::one(id).fuel_ticks(), ticks, "{id}");
    }
    for id in [99, 100] {
        let old = Stack {
            count: 2,
            ..Stack::one(id)
        };
        let saved = Furnace {
            input: Some(Stack::one(645)),
            fuel: Some(old),
            ..Default::default()
        };
        let mut furnace: Furnace =
            serde_json::from_value(serde_json::to_value(saved).unwrap()).unwrap();
        furnace.tick();
        assert_eq!((furnace.burn_left, furnace.cook_ticks), (0, 0));
        let mut pack = Pack::default();
        assert!(pack.click(Slot::Fuel, false, false, Some(&mut furnace)));
        assert_eq!(pack.cursor, Some(old));
        assert_eq!(furnace.fuel, None);
    }
}

#[test]
fn one_dried_kelp_block_smelts_twenty_raw_metals_but_not_their_blocks() {
    assert_eq!(Stack::one(4098).fuel_ticks(), 4001);
    for (raw, block, ingot) in [(645, 4101, 266), (646, 4102, 265)] {
        let mut furnace = Furnace {
            input: Some(Stack::one(block)),
            fuel: Some(Stack::one(4098)),
            ..Default::default()
        };
        furnace.tick();
        assert_eq!(furnace.fuel, Some(Stack::one(4098)));
        assert_eq!(
            Furnace::result_for(Stack {
                meta: 1,
                ..Stack::one(raw)
            }),
            None
        );
        furnace.input = Some(Stack {
            count: 21,
            ..Stack::one(raw)
        });
        for _ in 0..4001 {
            furnace.tick();
        }
        assert_eq!(furnace.input, Some(Stack::one(raw)));
        assert_eq!(
            furnace.output,
            Some(Stack {
                count: 20,
                ..Stack::one(ingot)
            })
        );
        assert_eq!((furnace.burn_left, furnace.cook_ticks), (1, 1));
        furnace.tick();
        assert_eq!((furnace.burn_left, furnace.cook_ticks), (0, 0));
        assert_eq!(furnace.input, Some(Stack::one(raw)));
    }
}

#[test]
fn resource_stacks_have_canonical_keys_and_reject_malformed_data() {
    let worn_rod = Stack {
        meta: 1,
        ..Stack::one(643)
    };
    assert!(worn_rod.valid());
    assert_eq!(Inventory::default().insert(worn_rod), None);
    assert_eq!(
        serde_json::from_value::<Stack>(serde_json::to_value(worn_rod).unwrap()).unwrap(),
        worn_rod
    );
    let blocks = RESOURCES.map(|(id, key, _, _)| (id, key));
    let materials = [
        (656, "dried_kelp"),
        (644, "netherite_ingot"),
        (645, "raw_gold"),
        (646, "raw_iron"),
    ];
    for (id, key) in blocks.into_iter().chain(materials) {
        let stack = Stack {
            count: 64,
            ..Stack::one(id)
        };
        let def = item(id).unwrap();
        assert_eq!(def.item_key, Some(key));
        assert_eq!(def.block_key, (id > 4096).then_some(key));
        assert_eq!(placement::block(stack), Block::from_launch_id(id));
        let mut results =
            creative::search(key).filter(|(slot, _, _)| creative::key(*slot as usize) == Some(key));
        let (slot, actual, label) = results.next().unwrap();
        assert!(results.next().is_none());
        assert_eq!(actual, stack);
        assert_eq!(label, def.name);
        assert_eq!(stack.fuel_ticks(), if id == 4098 { 4001 } else { 0 });
        assert_eq!(creative::stack(slot as usize), Some(stack));
        let data = serde_json::to_value(stack).unwrap();
        assert_eq!(data["meta"], serde_json::json!({"material":0}));
        assert_eq!(serde_json::from_value::<Stack>(data).unwrap(), stack);
        for invalid in [
            Stack { meta: 1, ..stack },
            Stack { count: 65, ..stack },
            Stack { count: 0, ..stack },
        ] {
            assert!(!invalid.valid());
            assert_eq!(Inventory::default().insert(invalid), Some(invalid));
            assert_eq!(placement::block(invalid), None);
            assert_eq!(invalid.fuel_ticks(), 0);
            assert!(
                serde_json::from_value::<Stack>(serde_json::to_value(invalid).unwrap()).is_err()
            );
        }
    }
}

#[test]
fn pillars_follow_the_clicked_face_while_kelp_stays_upright() {
    use Block::*;
    use rustcraft_survival::life::{Aim, Command, Explorer, Life};
    let mut w = World::new(143);
    let hit = [0, 110, 0];
    w.set(0, 110, 0, Stone);
    for (id, poses) in [
        (4097, [BoneBlockX, BoneBlock, BoneBlockZ]),
        (4099, [HayBlockX, HayBlock, HayBlockZ]),
        (4098, [DriedKelpBlock; 3]),
        (4149, [PurpurPillarX, PurpurPillar, PurpurPillarZ]),
    ] {
        for (axis, pose) in poses.into_iter().enumerate() {
            for sign in [-1, 1] {
                let mut at = hit;
                at[axis] += sign;
                w.set(at[0], at[1], at[2], Air);
                let mut life = Life::default();
                let mut actor = Explorer::default();
                actor.pack.items.belt[0] = Some(Stack::one(id));
                let aim = Aim {
                    feet: [0.5, 109., 3.5],
                    direction: [0., 0., -1.],
                    slot: 0,
                    hit: Some((hit, at)),
                    can_place: true,
                };
                life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
                if id == 4097 {
                    let mut bytes = vec![];
                    w.snapshot().write_to(&mut bytes).unwrap();
                    w = World::from_bytes(&bytes).unwrap();
                }
                assert_eq!(w.get(at[0], at[1], at[2]), pose, "{id} {axis} {sign}");
                assert_eq!(
                    pose.stone_pillar(),
                    (id != 4098).then_some((poses[1], axis))
                );
                assert_eq!(actor.pack.items.belt[0], None);
                assert_eq!(placement::pick(pose), Some(Stack::one(id)));
            }
        }
    }
}

#[test]
fn resource_materials_have_distinct_inks_and_instruments() {
    use Instrument::*;
    let mut w = World::new(7);
    for (id, ink, instrument) in [
        (4097, 191, Xylophone),
        (4098, 200, Harp),
        (4099, 208, Banjo),
        (4100, 143, Harp),
        (4101, 219, Drum),
        (4102, 225, Drum),
    ] {
        for &b in Block::ALL.iter().filter(|b| b.launch_id() == id) {
            assert!(b.is_solid());
            assert_eq!((lighting::opacity(b), b.emission()), (15, 0));
            assert_eq!(Instrument::above(b), instrument);
            w.set(4, 114, 4, b);
            let mut atlas = Atlas::default();
            let survey = atlas.survey(&w, &mut 0, [4, 4]);
            assert_eq!(survey[survey.len() / 2], ink, "{b:?}");
        }
    }
    assert_eq!(rustcraft_voxel::maps::ink(225), Some([216, 175, 147]));
}

#[test]
fn resource_tool_tiers_control_harvest_and_hoes_accelerate_both_bundles() {
    use rustcraft_survival::life::{Aim, Body, Explorer, Life};
    let mut w = World::new(7);
    let aim = Aim {
        feet: [4.5, 113., 6.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some(([4, 114, 4], [4, 114, 5])),
        can_place: false,
    };
    for (id, tool, ticks, yields) in [
        (4097, 0, 201, false),
        (4097, 270, 30, true),
        (4097, 722, 201, false),
        (4098, 0, 15, true),
        (4098, 290, 8, true),
        (4098, 722, 3, true),
        (4098, 293, 2, true),
        (4099, 278, 15, true),
        (4099, 291, 4, true),
        (4099, 722, 3, true),
        (4099, 292, 3, true),
        (4100, 257, 834, false),
        (4100, 278, 188, true),
        (4101, 274, 125, false),
        (4101, 257, 25, true),
        (4102, 270, 250, false),
        (4102, 274, 38, true),
        (4101, 285, 42, false),
        (4102, 285, 42, false),
    ] {
        let expected = yields.then(|| Stack::one(id));
        let preview = harvest(id, tool, false, true).unwrap();
        assert_eq!(
            (preview.ticks, preview.drop),
            (ticks, expected),
            "{id} {tool}"
        );
        for &b in Block::ALL.iter().filter(|b| b.launch_id() == id) {
            let mut life = Life::default();
            let mut actor = Explorer::default();
            actor.pack.items.belt[0] = (tool != 0).then(|| Stack::one(tool));
            w.set(4, 114, 4, b);
            for _ in 0..ticks {
                assert_eq!(w.get(4, 114, 4), b);
                life.act(&mut w, &mut actor, aim, true, None);
            }
            assert_eq!(w.get(4, 114, 4), Block::Air);
            let drops = life.entities.iter().filter_map(|e| match e.body {
                Body::Drop(stack) => Some(stack),
                _ => None,
            });
            assert!(drops.eq(expected), "{b:?} {tool}");
        }
    }
}

#[test]
fn copper_hoe_uses_stone_tier_and_five_speed_only_for_hoe_blocks() {
    use rustcraft_survival::{EquipmentKind, equipment};
    let tool = equipment(722);
    assert_eq!(
        (tool.kind, tool.tier, tool.speed),
        (EquipmentKind::Hoe, 2, 5)
    );
    assert_eq!(tool.tier, equipment(291).tier);
    for (block, ticks) in [
        (18, 2),
        (19, 4),
        (186, 1),
        (193, 2),
        (4173, 2),
        (4232, 4),
        (4287, 3),
        (4329, 9),
        (4331, 18),
    ] {
        let result = harvest(block, 722, false, true).unwrap();
        assert_eq!(result.ticks, ticks, "{block}");
    }
    for block in [1, 3, 15, 56] {
        let hand = harvest(block, 0, false, true).unwrap();
        let hoe = harvest(block, 722, false, true).unwrap();
        assert_eq!((hoe.ticks, hoe.drop), (hand.ticks, hand.drop), "{block}");
    }
}

#[test]
fn bone_blocks_pack_and_split_after_reload_without_spending_dye_or_losing_overflow() {
    let meal = Stack {
        meta: 15,
        ..Stack::one(351)
    };
    let white = Stack::one(721);
    let block = Stack::one(4097);
    let mut grid = CraftGrid::default();
    grid.slots.fill(Some(meal));
    let mut pack = Inventory::default();
    let dye = Some(Stack { count: 64, ..white });
    pack.belt.fill(dye);
    pack.bag.fill(dye);
    pack.belt[0] = Some(Stack { count: 63, ..block });
    pack.belt[1] = Some(Stack { count: 56, ..meal });

    let before = pack.clone();
    for i in 0..9 {
        for wrong in [None, Some(white)] {
            grid.slots[i] = wrong;
            let slots = grid.slots;
            assert_eq!(grid.result(true), None);
            assert_eq!(grid.collect(true, &mut pack), None);
            assert_eq!(grid.slots, slots);
            assert_eq!(pack, before);
        }
        grid.slots[i] = Some(meal);
    }
    assert_eq!(grid.collect(true, &mut pack), Some(block));
    assert_eq!(grid.slots, [None; 9]);
    assert_eq!(pack.belt[0], Some(Stack { count: 64, ..block }));
    let mut saved: Inventory = serde_json::from_slice(&serde_json::to_vec(&pack).unwrap()).unwrap();
    assert_eq!(saved, pack);

    // Unpack one of the 64 blocks. There is only room for eight of the nine units.
    assert!(rustcraft_survival::Pack::transfer(
        &mut saved.belt[0],
        &mut grid.slots[4],
        true
    ));
    assert_eq!(grid.collect(false, &mut saved), None);
    assert_eq!(saved, before);
    assert_eq!(grid.slots[4], Some(block));
    saved.bag[26] = None;
    assert_eq!(
        grid.collect(false, &mut saved),
        Some(Stack { count: 9, ..meal })
    );
    assert_eq!(grid.slots, [None; 9]);
    let mut expected = before;
    expected.belt[1] = Some(Stack { count: 64, ..meal });
    expected.bag[26] = Some(meal);
    assert_eq!(saved, expected);
}

#[test]
fn copper_tools_keep_stone_harvest_tier_and_reduce_mining_time_for_matching_blocks() {
    use rustcraft_survival::{EquipmentKind::*, equipment};
    for (id, class, stone, iron, block) in [
        (762, Pick, 274, 257, 1),
        (763, Shovel, 273, 256, 3),
        (764, Axe, 275, 258, 17),
    ] {
        let copper = equipment(id);
        assert_eq!((copper.kind, copper.tier, copper.speed), (class, 2, 5));
        let using = |tool| harvest(block, tool, false, true).unwrap();
        let result = using(id);
        assert!(result.ticks < using(stone).ticks);
        assert!(result.ticks >= using(iron).ticks);
        assert_eq!(result.drop, using(stone).drop);
        assert!(result.drop.is_some());
    }
    for ore in [15, 21, 56, 14, 73] {
        let drops = |tool| harvest(ore, tool, false, true).unwrap().drop;
        assert_eq!(drops(762), drops(274));
        assert_eq!(drops(762).is_some(), matches!(ore, 15 | 21));
    }
    assert_eq!(equipment(761).kind, Sword);
    assert_eq!(
        harvest(30, 761, false, true).unwrap().ticks,
        harvest(30, 272, false, true).unwrap().ticks
    );
}
