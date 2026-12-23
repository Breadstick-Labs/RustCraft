use rustcraft_survival::{
    CraftGrid, Inventory, Stack, creative,
    life::{Aim, Body, Command, Explorer, Life},
    placement,
};
use rustcraft_voxel::{Block, Block::*, World, lighting, shape};

const P: [i32; 3] = [15, 116, 0];
const TOP: [i32; 3] = [15, 117, 0];
const FLOOR: [i32; 3] = [15, 115, 0];
type Plant = (&'static str, Block, Option<Block>, Option<(u64, u8)>);
const PLANTS: [Plant; 13] = [
    ("cactus_flower", CactusFlower, None, Some((9, 1))),
    ("firefly_bush", FireflyBush, None, None),
    ("large_fern", LargeFern, Some(LargeFernUpper), None),
    ("lilac", Lilac, Some(LilacUpper), Some((13, 2))),
    ("peony", Peony, Some(PeonyUpper), Some((9, 2))),
    ("pink_petals", PinkPetals, None, Some((9, 1))),
    ("red_shrub", RedShrub, None, None),
    ("rose_bush", RoseBush, Some(RoseBushUpper), Some((1, 2))),
    ("short_dry_grass", ShortDryGrass, None, None),
    ("sunflower", Sunflower, Some(SunflowerUpper), Some((11, 2))),
    ("tall_dry_grass", TallDryGrass, None, None),
    (
        "tall_grass",
        DoubleTallGrass,
        Some(DoubleTallGrassUpper),
        None,
    ),
    ("wildflowers", Wildflowers, None, Some((11, 1))),
];

fn aim(hit: [i32; 3], adj: [i32; 3]) -> Aim {
    Aim {
        feet: [15.5, 116., -3.5],
        direction: [0., -0.3, 1.],
        slot: 3,
        hit: Some((hit, adj)),
        can_place: true,
    }
}

fn setup(soil: Block) -> (World, Life, Explorer) {
    let mut w = World::new(43);
    w.set(15, 115, 0, soil);
    (w, Life::default(), Explorer::default())
}

fn drops(l: &Life) -> Vec<Stack> {
    l.entities
        .iter()
        .filter_map(|e| {
            if let Body::Drop(s) = e.body {
                Some(s)
            } else {
                None
            }
        })
        .collect()
}

fn reload(w: &mut World, l: &mut Life) {
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    *w = World::from_bytes(&bytes).unwrap();
    *l = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
}

#[test]
fn meadow_inventory_recipes_selection_and_legacy_stacks() {
    for (legacy, meta) in [(TallGrass, 0), (GrassTuft, 1), (Fern, 2)] {
        assert_eq!(
            placement::block(Stack {
                meta,
                ..Stack::one(31)
            }),
            Some(legacy)
        );
        assert_eq!(legacy.meadow_half(), None);
    }
    assert_eq!((TallGrass.state_id(), GrassTuft.state_id()), (31, 160));
    for (i, (key, b, upper, dye)) in PLANTS.into_iter().enumerate() {
        let s = Stack::one(4187 + i as u16);
        assert_eq!(creative::key(1417 + i), Some(key));
        assert_eq!(placement::block(s), Some(b));
        assert_eq!(s.fuel_ticks(), if b.dry_grass() { 100 } else { 0 });
        assert_eq!(b.meadow_partner(P), upper.map(|x| (TOP, x)));
        assert!(!Stack { meta: 1, ..s }.valid());
        for &pose in Block::ALL.iter().filter(|p| p.launch_id() == s.id) {
            assert_eq!(placement::pick(pose), Some(s));
            if !matches!(b, PinkPetals | Wildflowers) {
                assert_eq!((pose.plant_turn(), pose.flower_count()), (None, None));
            }
            assert_eq!(pose.bee_plant(), dye.is_some());
            assert!(!pose.is_solid() && !pose.can_waterlog());
            assert_eq!(
                (lighting::opacity(pose), pose.emission()),
                (0, if b == FireflyBush { 2 } else { 0 })
            );
            assert!(shape::at(pose, [Air; 4], true).bounds().is_none());
            assert!(shape::at(pose, [Air; 4], false).bounds().is_some());
        }
        let mut grid = CraftGrid::default();
        grid.slots[0] = Some(s);
        assert_eq!(
            grid.collect(false, &mut Inventory::default()),
            dye.map(|(meta, count)| Stack {
                id: 351,
                meta,
                count
            }),
            "{b:?}"
        );
    }
}

#[test]
fn meadow_both_halves_survive_reload_and_break_only_once() {
    for (_, b, upper, _) in PLANTS {
        for hit in [P, TOP] {
            if hit == TOP && upper.is_none() {
                continue;
            }
            let (mut w, mut l, mut a) = setup(Grass);
            let stack = Stack::one(b.launch_id());
            a.pack.items.belt[3] = Some(stack);
            if upper.is_some() {
                for block in [Stone, Water] {
                    w.set(15, 117, 0, block);
                    assert!(
                        l.act(&mut w, &mut a, aim(FLOOR, P), false, Some(Command::Use))
                            .changed
                            .is_none()
                    );
                    assert_eq!(a.pack.items.belt[3], Some(stack));
                    assert_eq!(w.get(15, 116, 0), Air);
                }
                w.set(15, 117, 0, Air);
            }
            assert_eq!(
                l.act(&mut w, &mut a, aim(FLOOR, P), false, Some(Command::Use))
                    .changed,
                Some(P),
                "{b:?}"
            );
            assert_eq!(a.pack.items.belt[3], None);
            reload(&mut w, &mut l);
            assert_eq!(w.get(15, 116, 0), b);
            assert_eq!(w.get(15, 117, 0), upper.unwrap_or(Air));
            let expected = match b {
                LargeFern => Stack {
                    id: 31,
                    count: 2,
                    meta: 2,
                },
                DoubleTallGrass => Stack {
                    id: 31,
                    count: 2,
                    meta: 1,
                },
                _ => stack,
            };
            if b.dry_grass() || expected.id == 31 {
                a.pack.items.belt[3] = Some(Stack::one(359));
            }
            l.act(&mut w, &mut a, aim(hit, [15, 116, 1]), true, None);
            assert_eq!(w.get(15, 116, 0), Air);
            assert_eq!(w.get(15, 117, 0), Air);
            assert_eq!(drops(&l), vec![expected], "{b:?} at {hit:?}");
        }
    }
}

#[test]
fn meadow_growth_uses_both_ends_of_each_world_and_never_consumes_a_block_above_the_ceiling() {
    use rustcraft_voxel::Generator;
    for generator in [Generator::Tall, Generator::Cages] {
        let mut w = World::with_generator(43, generator);
        let dose = Stack {
            meta: 15,
            ..Stack::one(351)
        };
        for y in [w.min_y() + 1, w.max_y() - 2, w.max_y() - 1] {
            let floor = [15, y - 1, 0];
            let at = [15, y, 0];
            let head = [15, y + 1, 0];
            let room = w.contains_y(head[1]);
            let mut l = Life::default();
            let mut a = Explorer::default();
            let use_on = |hit, adj| Aim {
                feet: [15.5, y as f32, -3.5],
                ..aim(hit, adj)
            };
            for (start, stack, end, above) in [
                (Air, Stack::one(4196), Sunflower, SunflowerUpper),
                (Fern, dose, LargeFern, LargeFernUpper),
            ] {
                w.set(15, y - 1, 0, Grass);
                w.set(15, y, 0, start);
                if room {
                    w.set(15, y + 1, 0, Air);
                }
                a.pack.items.belt[3] = Some(stack);
                let ray = if start == Air {
                    use_on(floor, at)
                } else {
                    use_on(at, head)
                };
                let result = l.act(&mut w, &mut a, ray, false, Some(Command::Use));
                assert_eq!(
                    result.changed,
                    room.then_some(at),
                    "{generator:?} {y} {start:?}"
                );
                assert_eq!(a.pack.items.belt[3], (!room).then_some(stack));
                assert_eq!(w.get(15, y, 0), if room { end } else { start });
                if room {
                    assert_eq!(w.get(15, y + 1, 0), above);
                }
            }
            // Only one neighboring cell can receive a spreading plant.
            for x in 14..=16 {
                for z in -1..=1 {
                    for h in y - 1..=y + i32::from(room) {
                        w.set(x, h, z, Stone);
                    }
                }
            }
            w.set(15, y - 1, 0, Grass);
            w.set(15, y, 0, FireflyBush);
            w.set(16, y - 1, 0, Mud);
            w.set(16, y, 0, Air);
            a.pack.items.belt[3] = Some(dose);
            let result = l.act(&mut w, &mut a, use_on(at, head), false, Some(Command::Use));
            assert_eq!(result.changed, Some(at), "{generator:?} {y}");
            assert_eq!(w.get(16, y, 0), FireflyBush);
        }
    }
}

#[test]
fn meadow_support_loss_and_flood_do_not_duplicate_pickups() {
    for (_, b, upper, _) in PLANTS {
        for flood in [false, true] {
            let (mut w, mut l, _) = setup(Grass);
            let plant = if b.flower_count().is_some() {
                b.flower_patch(3, 4)
            } else {
                b
            };
            l.change(&mut w, P, plant);
            if let Some(top) = upper {
                l.change(&mut w, TOP, top);
            }
            if flood {
                l.change(&mut w, if upper.is_some() { TOP } else { P }, Water);
            } else {
                l.change(&mut w, FLOOR, Air);
            }
            for _ in 0..2 {
                l.tick(&mut w, &[aim(FLOOR, P).feet]);
            }
            assert!(!w.get(15, 116, 0).is_meadow());
            assert!(!w.get(15, 117, 0).is_meadow());
            let items = drops(&l);
            match b {
                LargeFern | DoubleTallGrass => {
                    assert!(items.is_empty() || items == [Stack::one(295)])
                }
                ShortDryGrass | TallDryGrass => assert!(items.is_empty()),
                _ => assert_eq!(
                    items,
                    vec![Stack {
                        count: plant.flower_count().unwrap_or(1),
                        ..Stack::one(b.launch_id())
                    }],
                    "{b:?} flood={flood}"
                ),
            }
        }
    }
}

#[test]
fn meadow_patches_hold_the_first_facing_and_stop_at_four() {
    for b in [PinkPetals, Wildflowers] {
        for (turn, dir) in [[0., 0., 1.], [-1., 0., 0.], [0., 0., -1.], [1., 0., 0.]]
            .into_iter()
            .enumerate()
        {
            let (mut w, mut l, mut a) = setup(Mud);
            let s = Stack::one(b.launch_id());
            a.pack.items.belt[3] = Some(Stack { count: 5, ..s });
            for count in 1..=5 {
                let use_at = if count == 1 {
                    Aim {
                        direction: dir,
                        ..aim(FLOOR, P)
                    }
                } else {
                    aim(P, P)
                };
                let out = l.act(&mut w, &mut a, use_at, false, Some(Command::Use));
                assert_eq!(out.changed, (count <= 4).then_some(P));
                reload(&mut w, &mut l);
                let pose = w.get(15, 116, 0);
                assert_eq!(pose.plant_turn(), Some(turn as u8));
                assert_eq!(pose.flower_count(), Some(count.min(4)));
                assert_eq!(placement::pick(pose), Some(s));
            }
            assert_eq!(a.pack.items.belt[3], Some(s));
        }
    }
}

#[test]
fn meadow_meal_copies_tall_flowers_and_wildflowers_but_fills_petals_first() {
    for (b, upper) in [
        (Lilac, LilacUpper),
        (Peony, PeonyUpper),
        (RoseBush, RoseBushUpper),
        (Sunflower, SunflowerUpper),
        (PinkPetals, Air),
        (Wildflowers, Air),
    ] {
        let (mut w, mut l, mut a) = setup(Grass);
        let hit = if upper == Air { P } else { TOP };
        l.change(&mut w, P, if hit == P { b.flower_patch(2, 2) } else { b });
        l.change(&mut w, TOP, upper);
        for n in 1..=if b == PinkPetals { 3 } else { 1 } {
            a.pack.items.belt[3] = Some(Stack {
                meta: 15,
                ..Stack::one(351)
            });
            assert_eq!(
                l.act(&mut w, &mut a, aim(hit, hit), false, Some(Command::Use))
                    .changed,
                Some(hit),
                "{b:?}"
            );
            assert_eq!(a.pack.items.belt[3], None);
            assert_eq!(w.get(15, 117, 0), upper);
            if b == PinkPetals {
                assert_eq!(w.get(15, 116, 0), b.flower_patch(2, (n + 2).min(4)));
                if n < 3 {
                    assert!(drops(&l).is_empty());
                    continue;
                }
            } else if b == Wildflowers {
                assert_eq!(w.get(15, 116, 0), b.flower_patch(2, 2));
            }
            assert_eq!(drops(&l), vec![Stack::one(b.launch_id())]);
        }
    }
}

#[test]
fn meadow_fireflies_need_darkness_and_never_supply_extra_block_light() {
    let mut count = 0;
    for tick in 1..=10000 {
        assert!(FireflyBush.firefly_spawn(tick, P, 14).is_none());
        assert!(RedShrub.firefly_spawn(tick, P, 0).is_none());
        if let Some(([x, y, z], life)) = FireflyBush.firefly_spawn(tick, P, 13) {
            assert!(x.abs_diff(P[0]) <= 5 && z.abs_diff(P[2]) <= 5 && (116..=121).contains(&y));
            assert!((200..=300).contains(&life));
            count += 1;
        }
    }
    assert!((6800..=7200).contains(&count));
}

#[test]
fn meadow_meal_needs_room_and_spreads_to_one_supported_neighbor() {
    let dose = Stack {
        meta: 15,
        ..Stack::one(351)
    };
    for (b, next, above) in [
        (GrassTuft, DoubleTallGrass, DoubleTallGrassUpper),
        (Fern, LargeFern, LargeFernUpper),
        (ShortDryGrass, TallDryGrass, Air),
    ] {
        let (mut w, mut l, mut a) = setup(Grass);
        l.change(&mut w, P, b);
        a.pack.items.belt[3] = Some(dose);
        if above != Air {
            l.change(&mut w, TOP, Stone);
            assert_eq!(
                l.act(&mut w, &mut a, aim(P, TOP), false, Some(Command::Use))
                    .changed,
                None
            );
            assert_eq!(a.pack.items.belt[3], Some(dose));
            assert_eq!(w.get(15, 116, 0), b);
            l.change(&mut w, TOP, Air);
        }
        assert_eq!(
            l.act(&mut w, &mut a, aim(P, TOP), false, Some(Command::Use))
                .changed,
            Some(P)
        );
        assert_eq!(w.get(15, 116, 0), next);
        assert_eq!(w.get(15, 117, 0), above);
    }
    for b in [TallDryGrass, FireflyBush, RedShrub] {
        let (mut w, mut l, mut a) = setup(Grass);
        l.change(&mut w, P, b);
        a.pack.items.belt[3] = Some(dose);
        assert_eq!(
            l.act(&mut w, &mut a, aim(P, TOP), false, Some(Command::Use))
                .changed,
            None
        );
        assert_eq!(a.pack.items.belt[3], Some(dose));
        l.change(&mut w, [16, 116, 0], if b.dry_grass() { Sand } else { Mud });
        assert_eq!(
            l.act(&mut w, &mut a, aim(P, TOP), false, Some(Command::Use))
                .changed,
            Some(P)
        );
        assert_eq!(w.get(15, 116, 0), b);
        assert_eq!(
            w.get(16, 117, 0),
            if b.dry_grass() { ShortDryGrass } else { b }
        );
        assert_eq!(a.pack.items.belt[3], None);
    }
}

#[test]
fn meadow_replacing_grass_clears_its_partner_without_seeds_or_unrelated_blocks() {
    for (low, high) in [
        (DoubleTallGrass, DoubleTallGrassUpper),
        (LargeFern, LargeFernUpper),
    ] {
        for hit in [P, TOP] {
            let (mut w, mut l, mut a) = setup(Grass);
            l.change(&mut w, P, low);
            l.change(&mut w, TOP, high);
            a.pack.items.belt[3] = Some(Stack::one(1));
            let out = l.act(&mut w, &mut a, aim(hit, hit), false, Some(Command::Use));
            assert_eq!(out.changed, Some(hit));
            assert_eq!(w.get(15, 116, 0), if hit == P { Stone } else { Air });
            assert_eq!(w.get(15, 117, 0), if hit == TOP { Stone } else { Air });
            assert!(drops(&l).is_empty());
        }
        let (mut w, mut l, _) = setup(Grass);
        l.change(&mut w, P, low);
        w.set(15, 117, 0, Stone);
        l.change(&mut w, P, Air);
        assert_eq!(w.get(15, 117, 0), Stone);
    }
}

#[test]
fn meadow_lava_spares_only_the_documented_drops() {
    for b in [RedShrub, FireflyBush, Wildflowers, PinkPetals] {
        let (mut w, mut l, _) = setup(Mud);
        l.change(&mut w, P, b);
        l.change(&mut w, P, Lava);
        let expected = (b != RedShrub).then_some(Stack::one(b.launch_id()));
        assert!(drops(&l).into_iter().eq(expected), "{b:?}");
    }
}

#[test]
fn meadow_moss_respects_the_grass_available_to_the_placing_peer() {
    use rustcraft_survival::ItemSet;
    // At tick zero, both moss tables select tall grass at this site.
    for moss in [MossBlock, PaleMossBlock] {
        for (items, low, high) in [
            (ItemSet::Current, DoubleTallGrass, DoubleTallGrassUpper),
            (ItemSet::Chest, TallGrass, Air),
        ] {
            let mut w = World::new(442);
            let mut l = Life::default();
            let mut a = Explorer::default();
            a.item_set = items;
            a.pack.items.belt[3] = Some(Stack {
                meta: 15,
                ..Stack::one(351)
            });
            w.set(15, 115, 0, moss);
            let out = l.act(&mut w, &mut a, aim(FLOOR, P), false, Some(Command::Use));
            assert_eq!(out.changed, Some(FLOOR));
            assert_eq!(a.pack.items.belt[3], None);
            assert_eq!(w.get(15, 116, 0), low, "{moss:?} {items:?}");
            assert_eq!(w.get(15, 117, 0), high);
        }
    }
}
