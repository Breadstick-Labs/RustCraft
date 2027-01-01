mod mining;

use super::record;
use crate::{
    Stack,
    life::{Aim, Body, Explorer, Life},
    mining::{digging_state, harvest_state},
    placement,
};
use rustcraft_voxel::{Block, World, shape};
use serde_json::json;

fn tool(id: u16) -> u16 {
    match id {
        18
        | 30..=32
        | 35
        | 106
        | 147
        | 148
        | 158
        | 190
        | 193..=195
        | 197
        | 200
        | 4189
        | 4195
        | 4197
        | 4198
        | 4278
        | 4282
        | 4283 => 359,
        19 | 186..=189 | 4098 | 4099 | 4232 => 293,
        2 | 3 | 12 | 13 | 60 | 78 | 80 | 82 | 88 | 110 | 182..=185 => 277,
        5
        | 17
        | 25
        | 47
        | 53
        | 54
        | 239
        | 4250
        | 58
        | 63..=65
        | 68
        | 72
        | 84..=86
        | 4256
        | 91
        | 96
        | 99
        | 100
        | 103
        | 107
        | 125
        | 138
        | 141
        | 151..=154
        | 201
        | 204
        | 205
        | 206
        | 212
        | 213
        | 236
        | 237
        | 4246
        | 4247
        | 4257..=4272
        | 4301..=4303
        | 4327
        | 4354..=4366 => 279,
        4329..=4334 => 293,
        203 => 276,
        155 | 156 | 4159..=4162 | 4231 | 4335 | 4336 => 277,
        _ => 278,
    }
}

#[test]
fn registry_shapes_and_light_hold_for_every_neighbor_mask() {
    for (index, &b) in Block::ALL.iter().enumerate() {
        assert_eq!(b.state_id() as usize, index);
        assert_eq!(Block::from_state_id(index as u16), Some(b));
        assert!(b.emission() <= 15, "{b:?}");
        let mut collision_height = 0;
        for mask in 0..16 {
            let neighbors = std::array::from_fn(|i| {
                if mask & (1 << i) == 0 {
                    Block::Air
                } else {
                    Block::Stone
                }
            });
            for collision in [false, true] {
                let shape = shape::at(b, neighbors, collision);
                if !collision {
                    assert_eq!(
                        shape.parts().is_empty(),
                        b.is_air() || b.launch_id() == 4390,
                        "{b:?}"
                    );
                }
                for part in shape.parts() {
                    let ceiling = if collision && b.tall_barrier() {
                        24
                    } else {
                        16
                    };
                    for (axis, max) in [16, ceiling, 16].into_iter().enumerate() {
                        assert!(
                            part.min[axis] < part.max[axis] && part.max[axis] <= max,
                            "{b:?} {part:?}, mask {mask}"
                        );
                    }
                    if collision {
                        collision_height = collision_height.max(part.max[1]);
                    }
                }
            }
        }
        let id = b.launch_id();
        let pick = placement::pick(b);
        assert_eq!(
            pick.is_none(),
            matches!(
                id,
                0 | 8..=11 | 34 | 36 | 51 | 90 | 119 | 4229 | 4233 | 4382 | 4386 | 4389..=4400
            ),
            "{b:?}"
        );
        assert!(pick.is_none_or(Stack::valid), "{b:?}");
        let hardness = digging_state(b, 0, 0, false, true).map(|rate| {
            // Required work includes the harvest penalty and a fixed-point scale.
            rate.required as f64 / if rate.harvestable { 1500. } else { 5000. }
        });
        record(
            "state",
            index,
            json!({"name":format!("{b:?}"),"material":id,"variant":b.variant(),
            "base":Block::from_launch_id(id)==Some(b),"pick":pick,"height":collision_height,
            "light":b.emission(),"hardness":hardness,"instrument":format!("{:?}",rustcraft_voxel::machines::Instrument::above(b))}),
        );
    }
}

// Drive the same action as a held click. Count actual ticks and collect the
// loose stacks before the actor has a chance to pick any of them up.
fn break_block(
    w: &mut World,
    b: Block,
    held: impl Into<Option<Stack>>,
    time: u64,
    support: Block,
) -> (Option<u32>, Vec<Stack>) {
    let mut life = Life::default();
    life.time = time;
    let mut player = Explorer::default();
    let held = held.into();
    player.pack.items.belt[0] = held;
    let hit = [15, 116 + i32::from(b.is_upper_door()), -16];
    w.set(15, 115, -16, support);
    w.set(15, 116, -16, b);
    w.set(15, 117, -16, Block::Air);
    if b.is_upper_door() {
        w.set(15, 116, -16, b.door_partner([15, 117, -16]).unwrap().1);
        w.set(15, 117, -16, b);
    }
    let aim = Aim {
        feet: [15.5, 115., -13.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some((hit, [15, hit[1], -15])),
        can_place: false,
    };
    let mut elapsed = None;
    for tick in 1..=6000 {
        let out = life.act(w, &mut player, aim, true, None);
        if out.changed.is_some() {
            assert_eq!(out.changed, Some([15, 116, -16]));
            elapsed = Some(tick);
            break;
        }
        if player.progress == 0. {
            break;
        }
        assert!(
            player.progress > 0. && player.progress < 1.,
            "{b:?} tick {tick}"
        );
    }
    let mut drops: Vec<_> = life
        .entities
        .iter()
        .filter_map(|e| {
            if let Body::Drop(s) = e.body {
                Some(s)
            } else {
                None
            }
        })
        .collect();
    assert!(drops.iter().copied().all(Stack::valid), "{b:?}: {drops:?}");
    drops.sort_by_key(|s| s.id);
    if b == Block::UnstableTnt {
        assert!(life.machines.primed(time).eq([(hit, 80)]));
    }
    if matches!(b.launch_id(), 215 | 217) && held.is_some_and(|s| matches!(s.id, 278 | 279)) {
        assert_eq!(
            player.pack.items.belt[0], held,
            "{b:?} instant cut should preserve the tool"
        );
    }
    if elapsed.is_none() {
        assert_eq!(w.loaded_cell(hit), Some(b));
        assert_eq!(w.get(hit[0], hit[1], hit[2]), b.effective());
        assert!(drops.is_empty());
        assert_eq!(player.pack.items.belt[0], held);
    }
    (elapsed, drops)
}

#[test]
fn every_state_mines_to_the_right_inventory_form_or_stays_protected() {
    let mut w = World::new(64);
    // Only an egg with no escape ledge is available for ordinary harvesting.
    let mut island = World::with_generator(64, rustcraft_voxel::Generator::Void);
    let silk_pick = enchanted(278, 33, 1);
    let silk_axe = enchanted(279, 33, 1);
    for &b in Block::ALL {
        let id = b.launch_id();
        let held = tool(id);
        let world = if b == Block::DragonEgg {
            &mut island
        } else {
            &mut w
        };
        let (ticks, drops) = break_block(world, b, Stack::one(held), 5, Block::Air);
        let protected = b.is_hall_fixture()
            || matches!(id, 0 | 7..=11 | 34 | 36 | 90 | 119 | 120 | 4229 | 4382 | 4389 | 4390 | 4392..=4400);
        assert_eq!(ticks.is_none(), protected, "{b:?}");
        let mut observations =
            json!({"material":id,"name":format!("{b:?}"),"tool":held,"ticks":ticks,"drops":drops});
        if !protected {
            assert_eq!(
                ticks.unwrap(),
                harvest_state(b, held, false, true).unwrap().ticks,
                "{b:?}"
            );
            let removed = if let Some((count @ 2..=4, stage)) = b.turtle_eggs() {
                Block::turtle_egg(count - 1, stage)
            } else if b.is_waterlogged() {
                Block::Water
            } else {
                Block::Air
            };
            assert_eq!(world.get(15, 116, -16), removed, "{b:?}");
            if matches!(id, 203..=205) {
                // Compare a blade through each bamboo stage and an axe
                // through the processed blocks with an unsuitable pick.
                let baseline = break_block(&mut w, b, Stack::one(278), 5, Block::Air);
                let (fast, slow) = if id == 203 { (1, 30) } else { (8, 60) };
                assert_eq!(ticks, Some(fast), "{b:?}");
                assert_eq!(baseline, (Some(slow), drops.clone()), "{b:?}");
            }
            if matches!(id, 72 | 206..=208) {
                let hand = break_block(&mut w, b, None, 2, Block::Stone);
                assert_eq!(hand, (Some(15), vec![placement::pick(b).unwrap()]));
                assert_eq!(drops, hand.1);
            }
            if id == 171 {
                for tool in [None, Some(Stack::one(359))] {
                    let actual = break_block(&mut w, b, tool, 2, Block::Stone);
                    assert_eq!(actual, (Some(3), vec![placement::pick(b).unwrap()]));
                }
            }
            if b.is_waterlogged() {
                let hand = break_block(&mut w, b, None, 2, Block::Stone);
                let bare = harvest_state(b, 0, false, true).unwrap();
                assert_eq!(hand, (Some(bare.ticks), bare.drop.into_iter().collect()));
                assert_eq!(w.get(15, 116, -16), Block::Water);
            }
            match id {
                4376 => {
                    assert!(drops.is_empty(), "{b:?}");
                    assert_eq!(
                        break_block(&mut w, b, silk_pick, 5, Block::Air).1,
                        [Stack::one(id)]
                    );
                    assert_eq!(w.get(15, 116, -16), removed);
                }
                4335 | 4336 | 4374 => {
                    assert!(drops.is_empty(), "{b:?}");
                    assert!(
                        break_block(&mut w, b, silk_pick, 5, Block::Air)
                            .1
                            .is_empty(),
                        "{b:?} with Silk Touch"
                    );
                }
                4329..=4334 => {
                    assert!(drops.is_empty(), "{b:?}");
                    let silk = break_block(&mut w, b, silk_pick, 5, Block::Air).1;
                    let mut expected = Stack::one(id);
                    if id == 4334 {
                        expected.count = b.sculk_faces().count() as u8;
                    }
                    assert_eq!(silk, [expected], "{b:?} with Silk Touch");
                }
                4327 => {
                    assert!(drops.is_empty(), "{b:?}");
                    assert_eq!(
                        break_block(&mut w, b, silk_axe, 5, Block::Air).1,
                        [Stack::one(4327)]
                    );
                }
                4328 => {
                    assert_eq!(
                        drops,
                        [Stack {
                            count: 4,
                            ..Stack::one(336)
                        }],
                        "{b:?}"
                    );
                    let silk = break_block(&mut w, b, silk_pick, 5, Block::Air).1;
                    if b.pot_cracked() {
                        assert_eq!(silk, drops);
                    } else {
                        assert_eq!(silk, [Stack::one(4328)]);
                    }
                }
                215..=217 => {
                    let variant = u64::from(b.variant());
                    let portable = Stack {
                        id,
                        meta: variant,
                        count: 1,
                    };
                    let expected = if id == 216 {
                        vec![Stack {
                            meta: 5 + variant % 5,
                            ..portable
                        }]
                    } else {
                        vec![]
                    };
                    assert_eq!(drops, expected, "{b:?}");
                    let ticks_for_diamond = Some(if id == 216 { 6 } else { 1 });
                    assert_eq!(ticks, ticks_for_diamond, "{b:?}");
                    // A rolled enchantment can also include Efficiency. Compare
                    // the actual products independently from basic pick timing.
                    let (elapsed, pick) = break_block(&mut w, b, silk_pick, 5, Block::Air);
                    assert!(elapsed.is_some());
                    assert_eq!(pick, [portable], "{b:?} with Silk Touch pick");
                    assert_eq!(w.get(15, 116, -16), removed, "{b:?} with Silk Touch pick");
                    let (elapsed, axe) = break_block(&mut w, b, silk_axe, 5, Block::Air);
                    assert!(elapsed.is_some());
                    let cut = if id != 216 && variant < 5 {
                        vec![portable]
                    } else {
                        vec![]
                    };
                    assert_eq!(axe, cut, "{b:?} with Silk Touch axe");
                    assert_eq!(w.get(15, 116, -16), removed, "{b:?} with Silk Touch axe");
                    observations["silk_pick"] = json!(pick);
                    observations["silk_axe"] = json!(axe);
                }
                236 | 237 => {
                    // Natural nests need Silk Touch. A hive always comes
                    // back, but loses the honey if it was broken normally.
                    let (ground, axe, plain) = if id == 236 {
                        (9, 2, vec![])
                    } else {
                        (18, 3, vec![Stack::one(237)])
                    };
                    assert_eq!(held, 279);
                    assert_eq!(ticks, Some(axe), "{b:?}");
                    assert_eq!(drops, plain, "{b:?}");
                    let hand = break_block(&mut w, b, None, 5, Block::Air);
                    assert_eq!(hand, (Some(ground), plain), "{b:?}");
                    let level = b.honey().unwrap();
                    let (_, silk) = break_block(&mut w, b, enchanted(278, 33, 1), 5, Block::Air);
                    assert_eq!(
                        silk,
                        [Stack {
                            meta: level.into(),
                            ..Stack::one(id)
                        }],
                        "{b:?}"
                    );
                    record(
                        "apiary_harvest",
                        b.state_id(),
                        json!({"level":level,"hand_ticks":hand.0,"hand":hand.1,"silk":silk}),
                    );
                }
                6 if matches!(b.hanging_propagule(), Some(0..=3)) => {
                    assert!(drops.is_empty(), "{b:?}")
                }
                4289 if b.compost_level() == Some(8) => {
                    assert_eq!(drops, [crate::life::BONE_MEAL, Stack::one(id)], "{b:?}");
                }
                _ if b.infested_host().is_some() => assert!(drops.is_empty(), "{b:?}"),
                46 if b == Block::UnstableTnt => {
                    assert!(drops.is_empty());
                    let (_, silk) = break_block(&mut w, b, silk_pick, 5, Block::Air);
                    assert!(silk.is_empty());
                }
                92 if let Some((id, _)) = b.cake_candle() => {
                    assert_eq!(drops, [Stack::one(id)], "{b:?}");
                    let (_, silk) = break_block(&mut w, b, silk_pick, 5, Block::Stone);
                    assert_eq!(silk, drops, "{b:?} with Silk Touch");
                }
                20 | 51 | 52 | 79 | 92 | 95 | 102 | 160 | 253 | 4171 | 4172 | 4178 | 4226
                | 4233 | 4318 | 4319 | 4385 | 4386 | 4391 => {
                    assert!(drops.is_empty(), "{b:?}")
                }
                4253 => {
                    let age = b.sweet_berry_age().unwrap();
                    if age < 2 {
                        assert!(drops.is_empty(), "{b:?}");
                    } else {
                        assert_eq!(drops.len(), 1, "{b:?}");
                        assert_eq!(drops[0].id, crate::orchard::SWEET_BERRIES);
                        assert!((age - 1..=age).contains(&drops[0].count));
                    }
                }
                4254 => {
                    let count = if b.cocoa_age() == Some(2) { 3 } else { 1 };
                    assert_eq!(
                        drops,
                        [Stack {
                            count,
                            ..Stack::one(crate::orchard::COCOA_BEANS)
                        }],
                        "{b:?}"
                    );
                }
                4367 if b.beetroot_age() == Some(3) => {
                    assert_eq!(drops.len(), 2);
                    assert!(drops.contains(&Stack::one(crate::orchard::BEETROOT)));
                    assert!(
                        drops.iter().any(|s| s.id == crate::orchard::BEETROOT_SEEDS
                            && (1..=4).contains(&s.count))
                    );
                }
                4368 if b.pitcher_age() == Some(4) => {
                    assert_eq!(drops, [Stack::one(Block::PitcherPlant.launch_id())]);
                }
                4255 => {
                    let mut tubers = 0;
                    let mut poisonous = 0;
                    for drop in &drops {
                        match drop.id {
                            crate::orchard::POTATO => tubers += drop.count,
                            crate::orchard::POISONOUS_POTATO => poisonous += drop.count,
                            _ => panic!("unexpected {b:?} harvest {drop:?}"),
                        }
                    }
                    if b.potato_age() == Some(7) {
                        assert!((2..=5).contains(&tubers) && poisonous <= 1, "{drops:?}");
                    } else {
                        assert_eq!((tubers, poisonous), (1, 0));
                    }
                }
                4246 => assert_eq!(
                    drops,
                    [Stack {
                        id: 263,
                        meta: 1,
                        count: 2
                    }]
                ),
                4247 => assert_eq!(drops, [Stack::one(4231)]),
                4235 => assert_eq!(
                    drops,
                    [Stack {
                        count: 4,
                        ..Stack::one(655)
                    }]
                ),
                4236..=4239 => assert!(drops.is_empty(), "{b:?}"),
                13 => assert!(matches!(
                    &drops[..],
                    [Stack {
                        id: 13 | 318,
                        count: 1,
                        ..
                    }]
                )),
                59 => {
                    let ripe = b == Block::Wheat;
                    assert_eq!(drops.len(), 1 + usize::from(ripe));
                    assert_eq!(drops[0].id, 295);
                    assert_eq!(drops[0].meta, 0);
                    assert!((1..=if ripe { 4 } else { 1 }).contains(&drops[0].count));
                    assert_eq!(
                        drops.get(1).copied(),
                        (b == Block::Wheat).then_some(Stack::one(296))
                    );
                }
                99 | 100 | 104 | 105 | 4273 | 4274 if drops.is_empty() => {}
                162 if b == Block::NetherQuartzOre => assert_eq!(drops, [Stack::one(560)]),
                167 if matches!(b, Block::Deepslate | Block::DeepslateX | Block::DeepslateZ) => {
                    assert_eq!(
                        drops,
                        [Stack {
                            meta: 1,
                            ..Stack::one(167)
                        }]
                    );
                }
                180 => {
                    assert_eq!(drops.len(), 1);
                    assert_eq!((drops[0].id, drops[0].meta), (585, 0));
                    let range = if b.carrot_age() == Some(7) {
                        2..=5
                    } else {
                        1..=1
                    };
                    assert!(range.contains(&drops[0].count));
                }
                4189 | 4198 => {
                    let meta = if id == 4189 { 2 } else { 1 };
                    assert_eq!(
                        drops,
                        [Stack {
                            id: 31,
                            meta,
                            count: 2
                        }],
                        "{b:?}"
                    );
                }
                4302 => assert!(drops.is_empty() || drops == [Stack::one(650)]),
                4303 => assert!(drops.is_empty()),
                189 if b.moss_fringe_mask() != 0 => assert!(drops.is_empty()),
                249 => {
                    let mut contents = vec![Stack::one(249)];
                    if let Some(plant) = b.potted_plant() {
                        let stack = placement::pick(plant).unwrap();
                        assert_eq!(placement::pick(b), Some(stack));
                        contents.push(stack);
                    }
                    contents.sort_by_key(|s| s.id);
                    assert_eq!(drops, contents, "{b:?}");
                }
                199 => {
                    let fruit = if b.berries() {
                        vec![Stack::one(199)]
                    } else {
                        vec![]
                    };
                    assert_eq!(drops, fruit, "{b:?}");
                }
                174 if b == Block::GildedBlackstone => {
                    assert!(matches!(
                        drops.as_slice(),
                        [Stack {
                            id: 174,
                            meta: 4,
                            count: 1
                        }] | [Stack {
                            id: 371,
                            meta: 0,
                            count: 2..=5
                        }]
                    ));
                }
                _ => {
                    let item = match id {
                        1 => 4,
                        2 | 60 | 110 | 184 | 185 => 3,
                        14 | 4106 => 645,
                        15 | 4107 => 646,
                        16 | 4104 => 263,
                        21 | 4108 => 775,
                        4110 => 371,
                        47 => 340,
                        55 | 73 | 74 | 4109 => 331,
                        56 | 4105 => 264,
                        142 | 143 => 388,
                        218 if matches!(b, Block::CopperOre | Block::DeepslateCopperOre) => 604,
                        157 if b.nylium() => 87,
                        78 | 80 => 332,
                        82 => 337,
                        89 => 348,
                        4114 => 649,
                        99 => 39,
                        100 => 40,
                        103 => 360,
                        240 => 49,
                        4307 | 4308 => 653,
                        _ => placement::pick(b).expect("placeable inventory form").id,
                    };
                    let variant = if item == id || matches!(id, 26 | 43 | 63 | 64 | 68 | 212 | 213)
                    {
                        u64::from(b.variant())
                    } else {
                        0
                    };
                    assert_eq!(drops.len(), 1, "{b:?} {drops:?}");
                    assert_eq!((drops[0].id, drops[0].meta), (item, variant), "{b:?}");
                    let range = match id {
                        240 => 8..=8,
                        21 | 4108 => 4..=9,
                        4110 => 2..=6,
                        218 if item == 604 => 2..=5,
                        _ if b.is_double_slab() => 2..=2,
                        47 => 3..=3,
                        73 | 74 | 4109 => 4..=5,
                        78 => {
                            let count = b.snow_layers().unwrap();
                            count..=count
                        }
                        80 | 82 => 4..=4,
                        89 | 115 => 2..=4,
                        4114 => 2..=3,
                        99 | 100 => 1..=2,
                        103 => 3..=7,
                        104 | 105 | 4273 | 4274 => 1..=3,
                        4304 if b.shelf().unwrap().1 => 2..=2,
                        4307 => 1..=3,
                        4308 => {
                            let faces = b.resin_faces().count_ones() as u8;
                            faces..=faces
                        }
                        4192 | 4199 => {
                            let n = b.flower_count().unwrap();
                            n..=n
                        }
                        198 => {
                            let n = b.litter_count().unwrap();
                            n..=n
                        }
                        4278 => {
                            let count = b.lichen_faces().unwrap().count_ones() as u8;
                            count..=count
                        }
                        4281 => {
                            let count = b.pickle_count().unwrap();
                            count..=count
                        }
                        4283 => 2..=2,
                        4200..=4216 => {
                            let (count, _) = b.candle().unwrap();
                            count..=count
                        }
                        _ => 1..=1,
                    };
                    assert!(
                        range.contains(&drops[0].count),
                        "{b:?} expected {range:?}, got {drops:?}"
                    );
                }
            }
        }
        record("harvest", b.state_id(), observations);
    }
}

fn enchanted(id: u16, effect: u8, rank: u8) -> Stack {
    let spells = (0..4096)
        .filter_map(|seed| crate::enchant::roll(id, 40, seed))
        .find(|s| s.level(effect) == rank)
        .expect("reachable tool enchantment");
    let mut gear = Stack::one(id);
    gear.enchant(spells);
    gear
}

#[test]
fn harvest_ranges_are_reachable_replayable_and_bounded() {
    let mut w = World::new(12);
    // min, max, maximum with Fortune III
    for (b, item, lo, hi, cap) in [
        (Block::Bookshelf, 340, 3, 3, 3),
        (Block::Snow, 332, 4, 4, 4),
        (Block::Clay, 337, 4, 4, 4),
        (Block::DoubleSlab, 44, 2, 2, 2),
        (Block::LapisOre, 775, 4, 9, 36),
        (Block::EmeraldOre, 388, 1, 1, 4),
        (Block::DeepslateEmeraldOre, 388, 1, 1, 4),
        (Block::CopperOre, 604, 2, 5, 20),
        (Block::DeepslateCopperOre, 604, 2, 5, 20),
        (Block::EmeraldBlock, 144, 1, 1, 1),
        (Block::RedstoneOre, 331, 4, 5, 8),
        (Block::GlowingOre, 331, 4, 5, 8),
        (Block::GoldOre, 645, 1, 1, 4),
        (Block::IronOre, 646, 1, 1, 4),
        (Block::AncientDebris, 4103, 1, 1, 1),
        (Block::DeepslateCoalOre, 263, 1, 1, 4),
        (Block::DeepslateDiamondOre, 264, 1, 1, 4),
        (Block::DeepslateGoldOre, 645, 1, 1, 4),
        (Block::DeepslateIronOre, 646, 1, 1, 4),
        (Block::DeepslateLapisOre, 775, 4, 9, 36),
        (Block::DeepslateRedstoneOre, 331, 4, 5, 8),
        (Block::DeepslateGlowingOre, 331, 4, 5, 8),
        (Block::NetherGoldOre, 371, 2, 6, 24),
        (Block::Melon, 360, 3, 7, 9),
        (Block::Glowstone, 348, 2, 4, 4),
        (Block::SeaLantern, 649, 2, 3, 5),
    ] {
        let id = tool(b.launch_id());
        for (gear, max) in [(Stack::one(id), hi), (enchanted(id, 35, 3), cap)] {
            let mut span = (u8::MAX, 0);
            for t in 0..256 {
                let (ticks, drops) = break_block(&mut w, b, gear, t, Block::Stone);
                assert!(ticks.is_some());
                assert_eq!(drops.len(), 1, "{b:?}");
                assert_eq!((drops[0].id, drops[0].meta), (item, 0), "{b:?}");
                let count = drops[0].count;
                assert!(
                    (lo..=max).contains(&count),
                    "{b:?} time {t} yielded {count}, expected {lo} to {max}"
                );
                span = (span.0.min(count), span.1.max(count));
                if t % 32 == 0 {
                    assert_eq!(break_block(&mut w, b, gear, t, Block::Stone).1, drops);
                }
            }
            assert_eq!(span, (lo, max), "{b:?}, gear {gear:?}");
            let fortune = gear.spells().level(35);
            record(
                "yield",
                format!("{b:?}/{fortune}"),
                json!({"material":b.launch_id(),"item":item,"fortune":fortune,"min":span.0,"max":span.1,"samples":256}),
            );
        }
    }
}

#[test]
fn silk_preserves_the_material_and_clears_temporary_state() {
    let mut w = World::new(41);
    for b in [
        Block::Stone,
        Block::Grass,
        Block::CoalOre,
        Block::Glass,
        Block::GlassPane,
        Block::Ice,
        Block::Clay,
        Block::Snow,
        Block::SnowLayer,
        Block::BrownMushroomBlock,
        Block::RedMushroomBlock,
        Block::Melon,
        Block::Glowstone,
        Block::SeaLantern,
        Block::Bookshelf,
        Block::RedstoneOre,
        Block::GlowingOre,
        Block::LapisOre,
        Block::DiamondOre,
        Block::EmeraldOre,
        Block::DeepslateEmeraldOre,
        Block::CopperOre,
        Block::DeepslateCopperOre,
        Block::EmeraldBlock,
        Block::Mycelium,
        Block::PlacedSpruceLeaves,
    ]
    .into_iter()
    .chain(Block::ALL.iter().copied().filter(|b| {
        matches!(b.launch_id(), 14 | 15 | 160 | 253 | 4103..=4110)
            || b.nylium()
            || b.nether_vine() != 0
    })) {
        // Use an enchantable pick to test Silk Touch independently of shears.
        let id = if b.launch_id() == 18 || b.nether_vine() != 0 {
            278
        } else {
            tool(b.launch_id())
        };
        let (ticks, drops) = break_block(&mut w, b, enchanted(id, 33, 1), 2, Block::Stone);
        assert!(ticks.is_some());
        assert_eq!(drops, [placement::pick(b).unwrap()], "{b:?}");
        let removed = if b.is_waterlogged() {
            Block::Water
        } else {
            Block::Air
        };
        assert_eq!(w.get(15, 116, -16), removed);
        record(
            "silk",
            format!("{b:?}"),
            json!({"material":b.launch_id(),"drops":drops}),
        );
    }
}

#[test]
fn creative_mushroom_caps_and_farmland_keep_their_pick_and_silk_drops_distinct() {
    use crate::creative;
    use Block::{BrownMushroomBlock, Farmland, RedMushroomBlock};

    let mut world = World::new(41);
    for (block, key, label) in [
        (
            BrownMushroomBlock,
            "brown_mushroom_block",
            "Brown Mushroom Block",
        ),
        (RedMushroomBlock, "red_mushroom_block", "Red Mushroom Block"),
        (Farmland, "farmland", "Farmland"),
    ] {
        let id = block.launch_id();
        let one = Stack::one(id);
        let full = Stack { count: 64, ..one };
        for query in [key, label, &id.to_string()] {
            let mut hits = creative::search(query).filter(|(_, s, _)| s.id == id);
            let (slot, stack, title) = hits.next().expect(key);
            assert_eq!(creative::key(slot.into()), Some(key));
            assert_eq!(title, label);
            assert_eq!(stack, full);
            assert!(hits.next().is_none(), "{query}");
        }
        let saved = serde_json::to_value(full).unwrap();
        let restored: Stack = serde_json::from_value(saved).unwrap();
        assert_eq!(restored, full);
        assert_eq!(placement::block(restored), Some(block));
        assert_eq!(placement::pick(block), Some(one));

        let silk = enchanted(tool(id), 33, 1);
        let (_, drops) = break_block(&mut world, block, silk, 2, Block::Stone);
        let expected = if block == Farmland {
            Stack::one(3)
        } else {
            one
        };
        assert_eq!(drops, [expected], "{key}");
    }
}

#[test]
fn supported_ice_leaves_water_only_where_it_can_persist() {
    use rustcraft_voxel::Generator;
    for generator in [
        Generator::Uplands,
        Generator::EmeraldHighlands,
        Generator::MasonVillages,
        Generator::Woodlands,
        Generator::WoodlandsWilderness,
        Generator::Quarry,
        Generator::QuarryWilderness,
        Generator::Bamboo,
        Generator::BambooWilderness,
        Generator::LushCaves,
        Generator::LushCavesWilderness,
        Generator::Reefs,
        Generator::ReefsWilderness,
        Generator::Apiaries,
        Generator::ApiariesWilderness,
        Generator::Nether,
        Generator::NetherGroves,
        Generator::NetherQuarry,
    ] {
        let mut w = World::with_generator(64, generator);
        for support in [Block::Stone, Block::Water, Block::Air] {
            let (_, drops) = break_block(&mut w, Block::Ice, Stack::one(278), 1, support);
            assert!(drops.is_empty());
            let cell = w.get(15, 116, -16);
            let wet = support != Block::Air && !generator.is_nether();
            assert_eq!(
                cell,
                if wet { Block::Water } else { Block::Air },
                "{generator:?} / {support:?}"
            );
            record(
                "ice",
                format!("{generator:?}/{support:?}"),
                json!({"material":79,"water":cell.is_water()}),
            );
        }
    }
}

#[test]
fn nylium_needs_a_pick_but_its_canopy_drops_by_hand_and_breaks_fastest_with_a_hoe() {
    use Block::*;
    let mut w = World::new(77);
    for block in [CrimsonNylium, WarpedNylium] {
        for (held, ticks, expected) in [
            (None, 40, vec![]),
            (Some(Stack::one(293)), 40, vec![]),
            (Some(Stack::one(278)), 2, vec![Stack::one(87)]),
        ] {
            let result = break_block(&mut w, block, held, 12, Stone);
            assert_eq!(result, (Some(ticks), expected), "{block:?} {held:?}");
        }
    }
    for block in [NetherWartBlock, WarpedWartBlock, Shroomlight] {
        for (tool, ticks) in [
            (0, 30),
            (278, 30),
            (290, 15),
            (291, 8),
            (292, 5),
            (293, 4),
            (294, 3),
        ] {
            let held = (tool != 0).then(|| Stack::one(tool));
            let result = break_block(&mut w, block, held, 12, Stone);
            assert_eq!(
                result,
                (Some(ticks), vec![placement::pick(block).unwrap()]),
                "{block:?} {tool}"
            );
        }
    }
}

#[test]
fn tool_tiers_time_actual_breaks_without_granting_drops_to_a_weaker_tool() {
    let mut world = World::new(77);
    // For each material grade try a pick, axe, shovel and hoe, including
    // the wrong tools. A quick break does not imply a successful harvest.
    let grades = [
        ("wood", [270, 271, 269, 290]),
        ("stone", [274, 275, 273, 291]),
        ("iron", [257, 258, 256, 292]),
        ("diamond", [278, 279, 277, 293]),
        ("gold", [285, 286, 284, 294]),
    ];
    for &b in Block::ALL {
        let id = b.launch_id();
        if id == 0 || Block::from_launch_id(id) != Some(b) {
            continue;
        }
        let (hand, bare_drops) = break_block(&mut world, b, None, 12, Block::Stone);
        let mut times = json!({"hand":hand});
        let mut returns = json!({"hand":bare_drops});
        let (shears, sheared) = break_block(&mut world, b, Stack::one(359), 12, Block::Stone);
        assert_eq!(shears.is_some(), hand.is_some(), "{b:?}, shears");
        if matches!(id, 18 | 30..=32 | 35 | 106 | 147 | 148) {
            assert_eq!(sheared, [Stack::one(id)], "{b:?}");
        }
        times["shears"] = json!(shears);
        returns["shears"] = json!(sheared);
        let mut previous = hand;
        // These drops require a pickaxe of at least the indicated grade.
        let minimum = match id {
            1
            | 4
            | 16
            | 23
            | 24
            | 43..=45
            | 48
            | 61
            | 62
            | 67
            | 87
            | 98
            | 101
            | 108
            | 109
            | 112..=114
            | 116
            | 118
            | 121
            | 128..=137
            | 140
            | 145
            | 146
            | 157
            | 214
            | 226
            | 254
            | 4104
            | 4110
            | 4148..=4151
            | 4153
            | 4217
            | 4219..=4222 => Some(1),
            15
            | 21
            | 22
            | 42
            | 218..=221
            | 224
            | 225
            | 227
            | 229
            | 241
            | 4107
            | 4108
            | 4163..=4170 => Some(2),
            14 | 41 | 56 | 57 | 73 | 74 | 142..=144 | 4105 | 4106 | 4109 => Some(3),
            49 | 4103 | 4223 => Some(4),
            _ => None,
        };
        if minimum.is_some() || matches!(id, 30 | 78 | 80) {
            assert!(bare_drops.is_empty(), "{b:?}, hand");
        }
        if id == 228 {
            assert_eq!(
                bare_drops,
                [Stack {
                    id: 228,
                    meta: u64::from(b.variant()),
                    count: 1
                }],
                "{b:?}"
            );
        }
        if matches!(id, 70 | 117) {
            assert_eq!(bare_drops, [Stack::one(if id == 70 { 70 } else { 379 })]);
            assert_eq!(sheared, bare_drops);
        }
        for (i, (name, tools)) in grades.into_iter().enumerate() {
            let grade = if name == "gold" { 1 } else { i + 1 };
            let mut best = hand;
            for (kind, item) in ["pick", "axe", "shovel", "hoe"].into_iter().zip(tools) {
                let (ticks, drops) = break_block(&mut world, b, Stack::one(item), 12, Block::Stone);
                assert_eq!(ticks.is_some(), hand.is_some(), "{b:?} {item}");
                assert!(ticks <= hand, "{b:?} {item} slower than hand");
                if let Some(required) = minimum {
                    assert_eq!(
                        !drops.is_empty(),
                        kind == "pick" && grade >= required,
                        "{b:?} {item}"
                    );
                } else if matches!(id, 70 | 71 | 117 | 228 | 240) {
                    assert_eq!(drops, bare_drops, "{b:?} {item}");
                } else if matches!(id, 78 | 80) {
                    assert_eq!(!drops.is_empty(), kind == "shovel", "{b:?} {item}");
                }
                best = best.min(ticks);
                let tool = format!("{name}_{kind}");
                times[&tool] = json!(ticks);
                returns[&tool] = json!(drops);
            }
            if name != "gold" {
                assert!(best <= previous, "{b:?} {name} progression");
                previous = best;
            }
        }
        // These families used to fall through to a hand-only control
        // or inherit the hardness of a different staircase material.
        let timing = match b {
            Block::StoneButton
            | Block::StonePlate
            | Block::BrewingStand
            | Block::LightWeightedPressurePlate
            | Block::HeavyWeightedPressurePlate => Some(("pick", [15, 8, 4, 3, 2, 2])),
            Block::Sponge => Some(("hoe", [18, 9, 5, 3, 3, 2])),
            Block::Leaves => Some(("hoe", [6, 3, 2, 1, 1, 1])),
            Block::Vines => Some(("axe", [6, 3, 2, 1, 1, 1])),
            Block::InfestedStone => Some(("pick", [23, 12, 6, 4, 3, 2])),
            Block::WoodPlate | Block::OakButton => Some(("axe", [15, 8, 4, 3, 2, 2])),
            Block::StandingSign
            | Block::WallSign
            | Block::OakHangingSign
            | Block::OakWallHangingSign => Some(("axe", [30, 15, 8, 5, 4, 3])),
            _ if b.chain_axis().is_some() => Some(("pick", [500, 75, 38, 25, 19, 13])),
            Block::Trapdoor => Some(("axe", [90, 45, 23, 15, 12, 8])),
            Block::StoneBrickStairs => Some(("pick", [150, 23, 12, 8, 6, 4])),
            _ => None,
        };
        if let Some((preferred, expected)) = timing {
            assert_eq!(times["hand"], expected[0], "{b:?} by hand");
            for ((grade, _), ticks) in grades.iter().zip(&expected[1..]) {
                let tool = format!("{grade}_{preferred}");
                assert_eq!(times[&tool], *ticks, "{b:?} with {tool}");
            }
        }
        record(
            "tools",
            id,
            json!({"name":format!("{b:?}"),"material":id,
            "ticks":times,"drops":returns}),
        );
    }
}

#[test]
fn froglight_and_dark_stone_drops_require_the_correct_tool_even_with_silk() {
    use Block::*;
    let mut world = World::new(64);
    let mut silk = Stack::one(278);
    let mut iron = Stack::one(257);
    for tool in [&mut silk, &mut iron] {
        tool.enchant(crate::enchant::Enchantments(1 << 42));
        assert_eq!(tool.spells().level(33), 1);
    }
    assert_eq!(
        break_block(&mut world, Glass, None, 5, Air),
        (Some(9), vec![])
    );
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4224 | 4225 | 4227 | 4228))
    {
        for held in [None, Some(silk)] {
            assert_eq!(
                break_block(&mut world, b, held, 5, Air),
                (Some(9), vec![Stack::one(b.launch_id())]),
                "{b:?}"
            );
        }
    }
    for held in [None, Some(silk), Some(enchanted(278, 32, 3))] {
        assert_eq!(
            break_block(&mut world, ReinforcedDeepslate, held, 5, Air),
            (Some(1650), vec![])
        );
    }
    for (held, ticks, drops) in [
        (iron, 834, vec![]),
        (Stack::one(278), 188, vec![Stack::one(4223)]),
        (silk, 188, vec![Stack::one(4223)]),
    ] {
        assert_eq!(
            break_block(&mut world, CryingObsidian, held, 5, Air),
            (Some(ticks), drops)
        );
    }
}

#[test]
fn amethyst_silk_and_fortune_respect_growth_stage_and_tool() {
    use Block::*;
    let mut w = World::new(64);
    let silk_pick = enchanted(278, 33, 1);
    let silk_axe = enchanted(279, 33, 1);
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4234..=4239))
    {
        let crystal = b.amethyst_facing().is_some();
        let cluster = b.launch_id() == 4235;
        let portable = vec![Stack::one(b.launch_id())];
        let shards = |count| {
            vec![Stack {
                count,
                ..Stack::one(655)
            }]
        };
        assert_eq!(
            break_block(&mut w, b, None, 5, Stone),
            (
                Some(if crystal { 45 } else { 150 }),
                if cluster { shards(2) } else { vec![] }
            )
        );
        let pick = if b == AmethystBlock {
            portable.clone()
        } else if cluster {
            shards(4)
        } else {
            vec![]
        };
        assert_eq!(
            break_block(&mut w, b, Stack::one(270), 5, Stone),
            (Some(23), pick)
        );
        for tool in [silk_pick, silk_axe] {
            let expected = if crystal || b == AmethystBlock && tool == silk_pick {
                portable.clone()
            } else {
                vec![]
            };
            assert_eq!(
                break_block(&mut w, b, tool, 5, Stone).1,
                expected,
                "{b:?} {tool:?}"
            );
            assert_eq!(
                w.get(15, 116, -16),
                if b.is_waterlogged() { Water } else { Air }
            );
        }
    }
    for level in 1u8..=3 {
        // Isolate each Fortune rank without a high-level table roll upgrading it.
        let [pick, axe] = [278, 279].map(|id| {
            let mut tool = Stack::one(id);
            tool.enchant(crate::enchant::Enchantments(u64::from(level) << 48));
            assert_eq!(tool.spells().level(35), level);
            tool
        });
        let mut seen = std::collections::BTreeSet::new();
        for time in 0..64 {
            let drops = break_block(&mut w, WetAmethystClusterEast, pick, time, Stone).1;
            assert_eq!(drops.len(), 1);
            assert_eq!(drops[0].id, 655);
            seen.insert(drops[0].count);
            assert_eq!(
                break_block(&mut w, AmethystCluster, axe, time, Stone).1,
                [Stack {
                    count: 2,
                    ..Stack::one(655)
                }]
            );
        }
        assert_eq!(seen, (1..=level + 1).map(|n| 4 * n).collect());
    }
}

#[test]
fn rime_mining_clears_cracks_and_never_creates_a_frosted_item() {
    use Block::*;
    for generator in [
        rustcraft_voxel::Generator::Uplands,
        rustcraft_voxel::Generator::Nether,
    ] {
        let mut w = World::with_generator(64, generator);
        for b in [
            BrittleIce3,
            FrostedIce2,
            WetIceCrystalDown,
            HangingIcicleBase,
        ] {
            for silk in [false, true] {
                let tool = if silk {
                    enchanted(278, 33, 1)
                } else {
                    Stack::one(278)
                };
                let (ticks, drops) = break_block(&mut w, b, tool, 5, Stone);
                let drop =
                    b == WetIceCrystalDown || b == HangingIcicleBase || (silk && b == BrittleIce3);
                assert!(ticks.is_some());
                assert_eq!(
                    drops,
                    if drop {
                        vec![Stack::one(b.launch_id())]
                    } else {
                        vec![]
                    }
                );
                let water =
                    b == WetIceCrystalDown || (b == FrostedIce2 && !silk && !generator.is_nether());
                assert_eq!(w.get(15, 116, -16), if water { Water } else { Air });
            }
        }
    }
}

#[test]
fn snow_shovels_recover_drift_depth_and_silk_compacts_only_a_complete_stack() {
    let mut w = World::new(12);
    for n in 1..=8 {
        let b = Block::snow_layer(n).unwrap();
        let balls = Stack {
            count: n,
            ..Stack::one(332)
        };
        let silk = if n == 8 {
            Stack::one(80)
        } else {
            Stack {
                count: n,
                ..Stack::one(78)
            }
        };
        for tool in [Stack::one(277), enchanted(277, 35, 3)] {
            assert_eq!(break_block(&mut w, b, tool, 1, Block::Stone).1, [balls]);
        }
        assert_eq!(
            break_block(&mut w, b, enchanted(277, 33, 1), 1, Block::Stone).1,
            [silk]
        );
        for tool in [None, Some(enchanted(278, 33, 1))] {
            assert!(break_block(&mut w, b, tool, 1, Block::Stone).1.is_empty());
        }
        assert!(crate::mining::blast_drop(b).is_none());
    }
}

#[test]
fn vine_masks_target_only_marked_faces_and_return_one_cutting_per_cell() {
    let mut w = World::new(12);
    for mask in 0..=64 {
        let Some(b) = Block::vine(mask) else {
            assert!(mask == 0 || mask == 64 || mask & 4 != 0);
            continue;
        };
        assert_eq!(b.vine_faces(), mask);
        assert_eq!(placement::replaceable(b), mask.count_ones() < 5);
        assert_eq!(placement::pick(b), Some(Stack::one(106)));
        assert!(b.ticks_randomly());
        assert!(shape::at(b, [Block::Air; 4], true).parts().is_empty());
        let pick = shape::at(b, [Block::Air; 4], false);
        assert_eq!(pick.parts().len(), mask.count_ones() as usize);
        for (i, d) in Block::FACE_OFFSETS.into_iter().enumerate() {
            let axis = i / 2;
            let panel = pick.parts().iter().any(|part| {
                if d[axis] < 0 {
                    part.max[axis] == 1
                } else {
                    part.min[axis] == 15
                }
            });
            assert_eq!(panel, mask & (1 << i) != 0);
        }
        assert_eq!(
            break_block(&mut w, b, Stack::one(359), 1, Block::Air).1,
            [Stack::one(106)]
        );
        assert!(break_block(&mut w, b, None, 1, Block::Air).1.is_empty());
        w.set(-16, 100 + i32::from(mask), 15, b);
    }
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut restored = World::from_bytes(&bytes).unwrap();
    for mask in 1..64 {
        if let Some(b) = Block::vine(mask) {
            assert_eq!(restored.get(-16, 100 + i32::from(mask), 15), b);
        }
    }
}
