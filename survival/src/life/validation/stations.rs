use super::*;
use crate::{
    CraftGrid, Inventory, Slot, creative,
    mining::harvest_state,
    placement,
    stations::{Finish, PATTERNS, map_action, preview},
    stonecutting::Target,
};
use rustcraft_voxel::{Block::*, machines::Instrument};

const SITE: Cell = [0, 116, -2];
const ANCHOR: Cell = [0, 115, -2];
const LOOK: Aim = Aim {
    hit: Some((SITE, [0, 116, -1])),
    can_place: true,
    ..AIM
};

fn act(l: &mut Life, w: &mut World, a: &mut Explorer, cmd: Command) {
    l.act(w, a, LOOK, false, Some(cmd));
}

fn fill(l: &mut Life, w: &mut World, a: &mut Explorer, input: [Stack; 2]) {
    a.pack.items.bag[..2].copy_from_slice(&input.map(Some));
    for i in 0..2 {
        act(l, w, a, Command::QuickMove(Slot::Bag(i)));
    }
    assert_eq!(a.pack.grid.slots[..2], input.map(Some));
}

fn finish(input: [Stack; 2], pattern: u8, target: Target) -> Command {
    Command::Finish(Finish {
        station: SITE,
        input,
        pattern,
        target,
    })
}

#[test]
fn recipes_positions_tools_and_four_loom_facings() {
    let mut w = World::new(64);
    w.set(0, 115, -2, Stone);
    for (i, (block, key, ingredient)) in [
        (CartographyTable, "cartography_table", 339),
        (FletchingTable, "fletching_table", 318),
        (Loom, "loom", 287),
    ]
    .into_iter()
    .enumerate()
    {
        let id = 4291 + i as u16;
        let stack = Stack::one(id);
        assert_eq!(creative::key(1521 + i), Some(key));
        assert_eq!(creative::stack(1521 + i).unwrap().id, id);
        assert_eq!(stack.fuel_ticks(), 300);
        let mut grid = CraftGrid::default();
        grid.slots[0] = Some(Stack::one(ingredient));
        for idx in [3, 4, 6, 7] {
            if idx < 6 || block != Loom {
                grid.slots[idx] = Some(Stack {
                    meta: idx as u64 % 4,
                    ..Stack::one(5)
                });
            }
        }
        assert_eq!(grid.result(true), None);
        grid.slots[1] = grid.slots[0];
        if block != Loom {
            assert_eq!(grid.result(false), None);
        }
        assert_eq!(
            grid.collect(block != Loom, &mut Inventory::default()),
            Some(stack)
        );
        assert_eq!(grid.slots, [None; 9]);
        for (j, direction) in [[0., 0., 1.], [-1., 0., 0.], [0., 0., -1.], [1., 0., 0.]]
            .into_iter()
            .enumerate()
        {
            let mut l = Life::default();
            let mut a = Explorer::default();
            a.pack.items.belt[0] = Some(stack);
            let aim = Aim {
                hit: Some((ANCHOR, SITE)),
                direction,
                ..LOOK
            };
            assert_eq!(
                l.act(&mut w, &mut a, aim, false, Some(Command::Use))
                    .changed,
                Some(SITE)
            );
            let b = at(&mut w, SITE);
            assert_eq!(b.launch_id(), id);
            assert_eq!(b.loom_turn(), (block == Loom).then_some(j as u8));
            assert_eq!(placement::pick(b), Some(stack));
            assert_eq!(Instrument::above(b), Instrument::Bass);
            for (tool, ticks) in [(0, 75), (271, 38), (279, 10)] {
                let h = harvest_state(b, tool, false, true).unwrap();
                assert_eq!((h.ticks, h.drop), (ticks, Some(stack)));
            }
            act(&mut l, &mut w, &mut a, Command::Use);
            assert_eq!(
                a.station,
                match block {
                    CartographyTable => Station::Cartography(SITE, None),
                    Loom => Station::Loom(SITE),
                    _ => Station::Closed,
                }
            );
            w.set(0, 116, -2, Air);
        }
    }
}

#[test]
fn loom_accepts_only_known_layers_and_preserves_every_dye_color() {
    let base = Stack::one(4257);
    assert_eq!(PATTERNS.len(), 32);
    let meal = Stack {
        meta: 15,
        ..Stack::one(351)
    };
    assert_eq!(Station::Loom(SITE).input_slot(meal), None);
    assert_eq!(preview([base, meal], 1), None);
    for pattern in 1..=32 {
        for meta in 0..16 {
            let dye = Stack::dye(meta).unwrap();
            assert_eq!(Station::Loom(SITE).input_slot(dye), Some(Slot::Grid(1)));
            let result = preview([base, dye], pattern).unwrap();
            assert_eq!(
                result.banner_layers().collect::<Vec<_>>(),
                [(pattern, 15 - meta)]
            );
            assert!(result.valid());
        }
    }
    for meta in [1, 33 << 4, 16 << 10, 1 << 60, u64::MAX] {
        let bad = Stack { meta, ..base };
        assert!(serde_json::from_value::<Stack>(serde_json::to_value(bad).unwrap()).is_err());
        assert!(!bad.valid());
    }
    for pattern in [0, 33, 255] {
        assert!(preview([base, Stack::one(351)], pattern).is_none());
    }
}

#[test]
fn six_layers_survive_carry_save_mount_and_removal() {
    let mut l = Life::default();
    let mut w = World::new(32);
    let mut a = Explorer::default();
    w.set(0, 116, -2, LoomWest);
    act(&mut l, &mut w, &mut a, Command::Use);
    let mut design = Stack::one(4261);
    let mut layers = vec![];
    for pattern in [4, 15, 7, 31, 2, 32] {
        let dye = Stack::dye(pattern % 16).unwrap();
        let input = [design, dye];
        fill(&mut l, &mut w, &mut a, input);
        let cmd = finish(input, pattern, Target::Cursor);
        act(&mut l, &mut w, &mut a, cmd);
        act(&mut l, &mut w, &mut a, cmd);
        assert_eq!(a.pack.grid.slots, [None; 9]);
        design = a.pack.cursor.take().unwrap();
        layers.push((pattern, 15 - pattern % 16));
        assert_eq!(design.banner_layers().collect::<Vec<_>>(), layers);
        assert_eq!(reload(&design), design);
    }
    let input = [design, Stack::one(351)];
    fill(&mut l, &mut w, &mut a, input);
    act(&mut l, &mut w, &mut a, finish(input, 1, Target::Cursor));
    assert!(a.pack.cursor.is_none());
    assert_eq!(a.pack.grid.slots[..2], input.map(Some));
    act(&mut l, &mut w, &mut a, Command::Close);
    a = reload(&a);
    assert_eq!(a.pack.items.belt[0], Some(design));
    for mine in [false, true] {
        let mut a = a.clone();
        let mut l = Life::default();
        w.set(0, 116, -2, Air);
        w.set(0, 115, -2, Stone);
        let aim = Aim {
            hit: Some((ANCHOR, SITE)),
            ..LOOK
        };
        assert_eq!(
            l.act(&mut w, &mut a, aim, false, Some(Command::Use))
                .changed,
            Some(SITE)
        );
        l = reload(&l);
        assert_eq!(l.furnishings.banners.get(&SITE), Some(&design));
        if mine {
            for _ in 0..30 {
                l.act(&mut w, &mut a, LOOK, true, None);
            }
        } else {
            assert!(l.environment.set(&mut w, 5, ANCHOR, Air));
            for t in 6..=7 {
                l.environment.tick(&mut w, t, &[aim.feet]);
            }
            l.release_detached(&mut w);
        }
        assert_eq!(at(&mut w, SITE), Air);
        assert!(l.furnishings.banners.is_empty());
        assert_eq!(drops(&l), [design.id]);
        assert!(matches!(l.entities[0].body,Body::Drop(s) if s==design));
    }
}

#[test]
fn private_inputs_return_on_replacement_cancel_reload_and_lost_reach() {
    for block in [CartographyTable, Loom] {
        for route in 0..4 {
            let mut l = Life::default();
            let mut w = World::new(91);
            let mut a = Explorer::default();
            w.set(0, 116, -2, block);
            act(&mut l, &mut w, &mut a, Command::Use);
            let loom = block == Loom;
            let input = if loom {
                [Stack::one(4272), Stack::one(351)]
            } else {
                [
                    Stack {
                        meta: 1,
                        ..Stack::one(358)
                    },
                    Stack::one(339),
                ]
            };
            fill(&mut l, &mut w, &mut a, input);
            let cmd = finish(input, u8::from(loom), Target::Cursor);
            let mut other = Explorer::default();
            act(&mut l, &mut w, &mut other, Command::Use);
            act(&mut l, &mut w, &mut other, cmd);
            assert_eq!(other.pack.cursor, None);
            match route {
                0 => {
                    w.set(0, 116, -2, Stone);
                }
                1 => act(&mut l, &mut w, &mut a, Command::Close),
                2 => {
                    a = reload(&a);
                    l = reload(&l);
                }
                _ => {
                    l.validate_station(&mut w, &mut a, [50.; 3]);
                }
            }
            act(&mut l, &mut w, &mut a, cmd);
            assert_eq!(a.station, Station::Closed);
            assert_eq!(a.pack.cursor, None);
            assert_eq!(a.pack.grid.slots, [None; 9]);
            assert_eq!(a.pack.items.belt[..2], input.map(Some));
        }
    }
}

#[test]
fn cartography_clones_share_but_lock_and_zoom_fork_only_after_capacity_check() {
    let mut l = Life::default();
    let mut w = World::new(7);
    w.set(4, 127, 4, Stone);
    w.set(0, 116, -2, CartographyTable);
    let mut sheet = 0;
    let original = l.atlas.survey(&w, &mut sheet, [0, 0]);
    let map = Stack {
        meta: 65537,
        ..Stack::one(358)
    };
    for (id, label) in [(358, "Clone"), (102, "Lock"), (339, "Zoom out")] {
        let mut a = Explorer::default();
        act(&mut l, &mut w, &mut a, Command::Use);
        let input = [map, Stack::one(id)];
        fill(&mut l, &mut w, &mut a, input);
        let Station::Cartography(_, info) = a.station else {
            panic!()
        };
        assert_eq!(info, Some((3, false)));
        assert_eq!(
            map_action(info, Some(input[0]), Some(input[1])),
            Some(label)
        );
        assert_eq!(a.chart.len(), 31 * 31);
        assert!(a.chart.iter().any(|&ink| ink != 0));
        assert_eq!(a.chart, l.atlas.preview(sheet).unwrap().2);
        let next = l.atlas.next_sheet();
        let cmd = finish(input, 0, Target::Cursor);
        a.pack.items.belt.fill(Some(Stack::one(1)));
        a.pack.items.bag.fill(Some(Stack::one(1)));
        a.pack.cursor = if id == 358 {
            Some(Stack { count: 63, ..map })
        } else {
            Some(Stack::one(1))
        };
        act(&mut l, &mut w, &mut a, cmd);
        assert_eq!(a.pack.grid.slots[..2], input.map(Some));
        assert_eq!(l.atlas.next_sheet(), next);
        a.pack.cursor = None;
        a.pack.items.belt[0] = None;
        act(&mut l, &mut w, &mut a, cmd);
        let result = a.pack.cursor.unwrap();
        assert_eq!(result.map_dimension(), Some(Dimension::Overworld));
        assert_eq!(a.pack.grid.slots, [None; 9]);
        assert!(a.chart.is_empty());
        if id == 358 {
            assert_eq!(a.pack.items.belt[0], None);
            assert_eq!(Stack { count: 2, ..map }, result);
            assert_eq!(l.atlas.next_sheet(), next);
        } else {
            assert_eq!(Some(result.meta as u16), next);
            assert_eq!(a.pack.items.belt[0], None);
        }
    }
    let mut l = reload(&l);
    w.set(4, 127, 4, Sand);
    assert_ne!(l.atlas.survey(&w, &mut sheet, [0, 0]), original);
    assert_eq!(l.atlas.survey(&w, &mut 2, [0, 0]), original);
    let (level, locked, inks) = l.atlas.preview(3).unwrap();
    assert_eq!((level, locked), (4, false));
    assert!(inks.iter().all(|i| *i == 0));
    assert_eq!(l.atlas.fork(2, true), None);
    assert_eq!(l.atlas.fork(2, false), None);
    assert_eq!(l.atlas.fork(3, false), None);
    let mut a = Explorer::default();
    act(&mut l, &mut w, &mut a, Command::Use);
    let foreign = [
        Stack {
            meta: 131073,
            ..map
        },
        Stack::one(102),
    ];
    fill(&mut l, &mut w, &mut a, foreign);
    assert_eq!(a.station, Station::Cartography(SITE, None));
    act(&mut l, &mut w, &mut a, finish(foreign, 0, Target::Cursor));
    assert_eq!(a.pack.grid.slots[..2], foreign.map(Some));
    assert_eq!(a.pack.cursor, None);
}

#[test]
fn bounded_view_checks_duplicates_and_payloads_before_replacing_the_scene() {
    let design = preview([Stack::one(4257), Stack::one(351)], 1).unwrap();
    let mut decor = crate::furnishings::Furnishings::default();
    for i in 0..320 {
        decor.banners.insert([i % 16, 116, i / 16], design);
    }
    let mut scene = decor.view(AIM.feet);
    assert_eq!(scene.banners.len(), 256);
    for invalid in [
        decor.banners.into_iter().collect(),
        vec![(SITE, design); 2],
        vec![(SITE, Stack::one(4257))],
        vec![(SITE, Stack { count: 2, ..design })],
    ] {
        assert!(scene.receive_banners(invalid).is_none());
        assert_eq!(scene.banners.len(), 256);
    }
}

#[test]
fn older_atlases_recover_original_zoom_and_unlocked_status() {
    let mut life = Life::default();
    let mut world = World::new(12);
    world.set(4, 127, 4, Stone);
    let mut sheet = 0;
    let view = life.atlas.survey(&world, &mut sheet, [0, 0]);
    let mut old = serde_json::to_value(&life.atlas).unwrap();
    let fields = old["sheets"][0].as_object_mut().unwrap();
    assert_eq!(fields.remove("level"), Some(json!(3)));
    assert_eq!(fields.remove("locked"), Some(json!(false)));
    life.atlas = serde_json::from_value(old).unwrap();
    let (level, locked, _) = life.atlas.preview(sheet).unwrap();
    assert_eq!((level, locked), (3, false));
    assert_eq!(life.atlas.survey(&world, &mut sheet, [0, 0]), view);
    world.set(4, 127, 4, Sand);
    assert_ne!(life.atlas.survey(&world, &mut sheet, [0, 0]), view);
}

#[test]
fn loom_enforces_exact_inputs_and_destinations_before_consumption() {
    let mut l = Life::default();
    let mut w = World::new(44);
    let mut a = Explorer::default();
    w.set(0, 116, -2, Loom);
    act(&mut l, &mut w, &mut a, Command::Use);
    let input = [
        Stack {
            count: 2,
            ..Stack::one(4257)
        },
        Stack {
            count: 2,
            ..Stack::one(351)
        },
    ];
    a.pack.cursor = Some(input[1]);
    act(&mut l, &mut w, &mut a, Command::Click(Slot::Grid(0), false));
    assert_eq!(a.pack.cursor.take(), Some(input[1]));
    fill(&mut l, &mut w, &mut a, input);
    let mut request = Finish {
        station: SITE,
        input,
        pattern: 11,
        target: Target::Slot(Slot::Belt(2)),
    };
    for bad in [
        Finish {
            station: ANCHOR,
            ..request
        },
        Finish {
            pattern: 33,
            ..request
        },
        Finish {
            input: [input[0], Stack::one(351)],
            ..request
        },
        Finish {
            target: Target::Slot(Slot::Grid(1)),
            ..request
        },
    ] {
        act(&mut l, &mut w, &mut a, Command::Finish(bad));
        assert_eq!(a.pack.grid.slots[..2], input.map(Some));
    }
    for _ in 0..2 {
        act(&mut l, &mut w, &mut a, Command::Finish(request));
    }
    let once = preview(input, 11).unwrap();
    assert_eq!(a.pack.items.belt[2], Some(once));
    request.input = input.map(|s| Stack::one(s.id));
    assert_eq!(a.pack.grid.slots[..2], request.input.map(Some));
    request.target = Target::Inventory;
    act(&mut l, &mut w, &mut a, Command::Finish(request));
    assert_eq!(a.pack.items.belt[2], Some(Stack { count: 2, ..once }));
    assert_eq!(a.pack.grid.slots, [None; 9]);
}

#[test]
fn ominous_layers_name_and_copy_limits_survive_each_wash() {
    let layers = [
        (29, 9),
        (1, 8),
        (5, 7),
        (30, 8),
        (6, 15),
        (18, 8),
        (28, 8),
        (30, 15),
    ];
    let mut flag = Stack::ominous_banner();
    let plain = Stack::one(4257);
    assert_eq!(flag.id, plain.id);
    assert_eq!(flag.meta, 7_250_917_969_934_442_969);
    assert_eq!(flag.fuel_ticks(), 300);
    assert_eq!(creative::stack(1490), Some(Stack { count: 16, ..plain }));
    assert!(Stack { count: 16, ..flag }.valid_for_transfer());
    for bad in [
        Stack { count: 17, ..flag },
        Stack { id: 4258, ..flag },
        Stack {
            meta: flag.meta ^ 1,
            ..flag
        },
        Stack {
            meta: flag.meta | (1 << 60),
            ..flag
        },
    ] {
        assert!(!bad.valid_for_transfer());
        assert!(serde_json::from_value::<Stack>(serde_json::to_value(bad).unwrap()).is_err());
    }
    let mut inventory = Inventory::default();
    for item in [plain, flag, flag] {
        assert_eq!(inventory.insert(item), None);
    }
    assert_eq!(inventory.belt[0], Some(plain));
    assert_eq!(inventory.belt[1], Some(Stack { count: 2, ..flag }));
    for n in (0..=8).rev() {
        assert!(flag.is_ominous_banner());
        assert_eq!(flag == Stack::ominous_banner(), n == 8);
        if n <= 6 {
            // The original save format has only the six loom slots.
            let old = Stack {
                meta: flag.meta & ((1 << 60) - 1),
                ..plain
            };
            assert_eq!(reload(&old), old);
            assert_eq!(old.banner_layers().collect::<Vec<_>>(), layers[..n]);
            assert!(!old.is_ominous_banner());
            assert_ne!(old, flag);
        }
        assert!(flag.valid_for_transfer());
        assert_eq!(crate::labels::name(Some(flag)), "Ominous Banner");
        assert_eq!(reload(&flag), flag);
        assert_eq!(flag.banner_layers().collect::<Vec<_>>(), layers[..n]);
        let dyed = preview([flag, Stack::one(351)], 2);
        assert_eq!(dyed.is_some(), n < 6);
        if let Some(dyed) = dyed {
            assert_eq!(dyed.wash_banner(), Some(flag));
        }
        for slot in [0, 1] {
            let mut grid = CraftGrid::default();
            let original = Stack { count: 2, ..flag };
            grid.slots[slot] = Some(original);
            for wrong in [Stack::one(4258), flag] {
                grid.slots[1 - slot] = Some(wrong);
                assert_eq!(grid.result(false), None);
            }
            let copy = (1..=6).contains(&n);
            grid.slots[1 - slot] = Some(Stack { count: 3, ..plain });
            assert_eq!(
                grid.collect(false, &mut Inventory::default()),
                copy.then_some(flag)
            );
            assert_eq!(grid.slots[slot], Some(original));
            assert_eq!(
                grid.slots[1 - slot],
                Some(Stack {
                    count: if copy { 2 } else { 3 },
                    ..plain
                })
            );
            if copy {
                assert_eq!(crate::crafting::container_item(original, flag), Some(flag));
            }
        }
        if n > 0 {
            flag = flag.wash_banner().unwrap();
        }
    }
    assert_ne!(flag, plain);
    assert!(flag.wash_banner().is_none());
}

#[test]
fn ominous_cauldron_splits_one_item_per_water_level() {
    let mut w = World::new(32);
    let mut l = Life::default();
    let mut a = Explorer::default();
    let flag = Stack::ominous_banner();
    a.pack.items.belt[0] = Some(Stack { count: 2, ..flag });
    w.set(0, 116, -2, CauldronFull);
    act(&mut l, &mut w, &mut a, Command::Use);
    let washed = flag.wash_banner().unwrap();
    assert_eq!(a.pack.items.belt[0], Some(flag));
    assert_eq!(a.pack.items.belt[1], Some(washed));
    assert_eq!(at(&mut w, SITE), Block::cauldron(2));
    a.pack.items.belt.swap(0, 1);
    act(&mut l, &mut w, &mut a, Command::Use);
    assert_eq!(a.pack.items.belt[0], washed.wash_banner());
    assert_eq!(at(&mut w, SITE), Block::cauldron(1));
}

#[test]
fn ominous_mounts_keep_one_design_through_restart_pick_and_removal() {
    let flag = Stack::ominous_banner();
    for i in 0u8..20 {
        let mut w = World::new(32);
        let mut l = Life::default();
        let mut a = Explorer::default();
        a.pack.items.belt[0] = Some(flag);
        let offset = if i < 16 {
            [0, -1, 0]
        } else {
            [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]][usize::from(i - 16)]
        };
        let [x, y, z] = std::array::from_fn(|j| SITE[j] + offset[j]);
        w.set(x, y, z, Stone);
        let angle = f32::from(i) * std::f32::consts::TAU / 16.;
        let aim = Aim {
            hit: Some(([x, y, z], SITE)),
            direction: [angle.sin(), -0.3, -angle.cos()],
            ..LOOK
        };
        assert_eq!(
            l.act(&mut w, &mut a, aim, false, Some(Command::Use))
                .changed,
            Some(SITE)
        );
        assert!(a.pack.items.belt[0].is_none());
        let mut bytes = vec![];
        w.snapshot().write_to(&mut bytes).unwrap();
        w = World::from_bytes(&bytes).unwrap();
        l = reload(&l);
        l.check_storage(&w);
        let pose = at(&mut w, SITE).banner().unwrap();
        assert_eq!(pose.color, 0);
        assert_eq!(pose.wall, i >= 16);
        assert_eq!(pose.rotation, if i < 16 { i } else { (i - 16) * 4 });
        a.mode = Mode::Creative;
        act(&mut l, &mut w, &mut a, Command::PickBlock);
        assert_eq!(a.pack.items.belt[0].take(), Some(flag));
        a.mode = Mode::Survival;
        if i % 2 == 0 {
            for _ in 0..30 {
                l.act(&mut w, &mut a, LOOK, true, None);
            }
        } else {
            assert!(l.environment.set(&mut w, 5, [x, y, z], Air));
            for t in 6..=7 {
                l.environment.tick(&mut w, t, &[aim.feet]);
            }
            l.release_detached(&mut w);
        }
        assert_eq!(at(&mut w, SITE), Air);
        assert!(l.furnishings.banners.is_empty());
        assert_eq!(drops(&l), [flag.id]);
        assert!(matches!(l.entities[0].body,Body::Drop(s) if s==flag));
    }
}

#[test]
fn ominous_banner_can_only_be_taken_from_the_palette_in_creative() {
    let slot = 1639;
    let full = Stack {
        count: 16,
        ..Stack::ominous_banner()
    };
    assert_eq!(creative::key(slot), Some("ominous_banner"));
    assert_eq!(
        creative::search("ominous banner").collect::<Vec<_>>(),
        [(slot as u16, full, "Ominous Banner".into())]
    );
    for mode in [Mode::Creative, Mode::Survival] {
        let mut a = Explorer::default();
        let mut w = World::new(32);
        let mut l = Life::default();
        a.mode = mode;
        for cmd in [
            Command::Inventory,
            Command::CreativeSlot(slot as u16),
            Command::Close,
        ] {
            act(&mut l, &mut w, &mut a, cmd);
        }
        assert_eq!(
            a.pack.items.belt[0],
            (mode == Mode::Creative).then_some(full)
        );
    }
}

#[test]
fn reusable_stencils_authorize_exactly_one_motif_in_the_third_loom_slot() {
    use crate::stations::{STENCILS, pattern_name, stencil_pattern, weave};
    for (i, &(id, name)) in STENCILS.iter().enumerate() {
        let stencil = Stack::one(id);
        let pattern = 35 + i as u8;
        assert_eq!(stencil_pattern(stencil), Some(pattern));
        assert_eq!(pattern_name(pattern), Some(name));
        assert_eq!(Station::Loom(SITE).input_slot(stencil), Some(Slot::Grid(2)));
        assert_eq!(Station::Cartography(SITE, None).input_slot(stencil), None);
        for color in 0..16 {
            let input = [
                Stack::one(4257 + u16::from(color)),
                Stack::dye(color).unwrap(),
            ];
            assert!(preview(input, pattern).is_none());
            assert!(weave(input, 1, Some(stencil)).is_none());
            assert!(weave(input, pattern, Some(Stack { meta: 1, ..stencil })).is_none());
            let result = weave(input, pattern, Some(stencil)).unwrap();
            assert_eq!(
                result.banner_layers().collect::<Vec<_>>(),
                [(pattern, 15 - color)]
            );
            assert_eq!(reload(&result), result);
            assert_eq!(result.wash_banner(), Some(input[0]));
        }
        let (mut life, mut world, mut actor) =
            (Life::default(), World::new(32), Explorer::default());
        world.set(0, 116, -2, LoomWest);
        act(&mut life, &mut world, &mut actor, Command::Use);
        let input = [Stack::one(4259), Stack::dye(5).unwrap()];
        fill(&mut life, &mut world, &mut actor, input);
        let request = finish(input, pattern, Target::Cursor);
        act(&mut life, &mut world, &mut actor, request);
        assert!(actor.pack.cursor.is_none());
        let other = Stack::one(STENCILS[(i + 1) % STENCILS.len()].0);
        actor.pack.items.bag[2] = Some(other);
        act(
            &mut life,
            &mut world,
            &mut actor,
            Command::QuickMove(Slot::Bag(2)),
        );
        assert_eq!(actor.pack.grid.slots[2], Some(other));
        act(&mut life, &mut world, &mut actor, request);
        assert!(actor.pack.cursor.is_none());
        assert_eq!(actor.pack.grid.slots[..2], input.map(Some));
        actor.pack.cursor = Some(stencil);
        act(
            &mut life,
            &mut world,
            &mut actor,
            Command::Click(Slot::Grid(2), false),
        );
        assert_eq!(actor.pack.cursor.take(), Some(other));
        for _ in 0..2 {
            act(&mut life, &mut world, &mut actor, request);
        }
        assert_eq!(
            actor.pack.cursor.take(),
            weave(input, pattern, Some(stencil))
        );
        assert_eq!(actor.pack.grid.slots[..3], [None, None, Some(stencil)]);
        act(&mut life, &mut world, &mut actor, Command::Close);
        assert_eq!(actor.pack.items.belt[0], Some(stencil));
        assert_eq!(actor.pack.grid.slots, [None; 9]);
    }
    for pattern in [0, 33, 34, 45, 63] {
        assert_eq!(pattern_name(pattern), None);
        assert_eq!(stencil_pattern(Stack::one(u16::from(pattern))), None);
    }
}

#[test]
fn paper_and_material_make_six_stencils_without_substituting_other_flowers_or_heads() {
    for (id, material, meta) in [
        (765, 106, 0),
        (766, 4320, 0),
        (767, 45, 0),
        (769, 250, 7),
        (772, 701, 0),
        (774, 4325, 0),
    ] {
        let mut grid = CraftGrid::default();
        grid.slots[0] = Some(Stack {
            meta,
            ..Stack::one(material)
        });
        grid.slots[4] = Some(Stack::one(339));
        assert_eq!(
            grid.collect(false, &mut Inventory::default()),
            Some(Stack::one(id))
        );
        assert_eq!(grid.slots, [None; 9]);
    }
    for material in [250, 4321, 322, 4330] {
        let mut grid = CraftGrid::default();
        grid.slots[0] = Some(Stack::one(material));
        grid.slots[4] = Some(Stack::one(339));
        assert!(grid.result(false).is_none());
    }
}

#[test]
fn cartography_preserves_all_sixteen_routes_and_only_spends_one_blank() {
    let mut life = Life::default();
    let mut world = World::new(7);
    world.set(0, 116, -2, CartographyTable);
    let next = life.atlas.next_sheet();
    for id in 820..=835 {
        let mut actor = Explorer::default();
        act(&mut life, &mut world, &mut actor, Command::Use);
        // A route seven blocks east and five north. This is not a sheet ID.
        let route = Stack::checked(id, (16_000_007 << 25) | 15_999_995, 3).unwrap();
        let blank = Stack::one(358);
        let input = [route, blank];
        assert_eq!(actor.station.input_slot(Stack::one(id)), None);
        assert_eq!(actor.station.input_slot(route), Some(Slot::Grid(0)));
        fill(&mut life, &mut world, &mut actor, input);
        assert_eq!(actor.station, Station::Cartography(SITE, None));
        assert!(actor.chart.is_empty());
        assert_eq!(map_action(None, Some(route), Some(blank)), Some("Clone"));
        let commit = finish(input, 0, Target::Cursor);
        for stale in [
            Stack {
                meta: route.meta + 1,
                ..route
            },
            Stack { count: 2, ..route },
            Stack::one(id),
        ] {
            act(
                &mut life,
                &mut world,
                &mut actor,
                finish([stale, blank], 0, Target::Cursor),
            );
            assert!(actor.pack.cursor.is_none());
            assert_eq!(actor.pack.grid.slots[..2], input.map(Some));
        }
        for bad in [339, 102] {
            let extra = Stack::one(bad);
            actor.pack.grid.slots[1] = Some(extra);
            assert_eq!(map_action(Some((0, false)), Some(route), Some(extra)), None);
            act(
                &mut life,
                &mut world,
                &mut actor,
                finish([route, extra], 0, Target::Cursor),
            );
            assert_eq!(actor.pack.grid.slots[..2], [Some(route), Some(extra)]);
            assert!(actor.pack.cursor.is_none());
        }
        actor.pack.grid.slots[1] = Some(blank);
        actor.pack.items.belt.fill(Some(Stack::one(1)));
        actor.pack.items.bag.fill(Some(Stack::one(1)));
        act(
            &mut life,
            &mut world,
            &mut actor,
            finish(input, 0, Target::Inventory),
        );
        for blocked in [
            Stack { count: 63, ..route },
            Stack {
                meta: route.meta + 1,
                ..route
            },
        ] {
            actor.pack.cursor = Some(blocked);
            act(&mut life, &mut world, &mut actor, commit);
            assert_eq!(actor.pack.cursor, Some(blocked));
            assert_eq!(actor.pack.grid.slots[..2], input.map(Some));
            assert!(!actor.journal.made.contains_key(&id));
        }
        actor.pack.cursor = Some(Stack { count: 62, ..route });
        act(&mut life, &mut world, &mut actor, commit);
        let expected = Stack { count: 64, ..route };
        assert_eq!(actor.pack.cursor, Some(expected));
        assert_eq!(reload(&expected), expected);
        assert_eq!(
            actor.pack.grid.slots[..2],
            [Some(Stack { count: 2, ..route }), None]
        );
        assert_eq!(actor.journal.made[&id], 2);
        assert_eq!(life.atlas.next_sheet(), next);
        // The delayed command cannot mint another pair.
        actor.pack.cursor = None;
        act(&mut life, &mut world, &mut actor, commit);
        assert!(actor.pack.cursor.is_none());
        assert_eq!(actor.journal.made[&id], 2);

        // The same currently marked route can also merge into a requested
        // slot, then into a different stack through quick move.
        for (remaining, target, index) in [
            (2, Target::Slot(Slot::Bag(2)), 2),
            (1, Target::Inventory, 3),
        ] {
            actor.pack.items.bag[index] = Some(Stack { count: 62, ..route });
            actor.pack.grid.slots[1] = Some(blank);
            let fewer = Stack {
                count: remaining,
                ..route
            };
            act(
                &mut life,
                &mut world,
                &mut actor,
                finish([fewer, blank], 0, target),
            );
            assert_eq!(actor.pack.items.bag[index], Some(expected));
        }
        assert_eq!(actor.pack.grid.slots[..2], [None, None]);
        assert_eq!(actor.journal.made[&id], 6);
        assert_eq!(life.atlas.next_sheet(), next);
    }
}

#[test]
fn cartography_takes_one_pair_from_stacked_inputs_and_checks_room_for_both_copies() {
    let mut life = Life::default();
    let mut world = World::new(7);
    world.set(0, 116, -2, CartographyTable);
    let mut sheet = 0;
    life.atlas.survey(&world, &mut sheet, [0, 0]);
    let map = Stack::chart(sheet, Dimension::Overworld);
    let route = Stack::one(822).mark_map([12, -41]).unwrap();
    for source in [map, route] {
        let mut actor = Explorer::default();
        act(&mut life, &mut world, &mut actor, Command::Use);
        let input = [
            Stack { count: 3, ..source },
            Stack::checked(358, 0, 64).unwrap(),
        ];
        fill(&mut life, &mut world, &mut actor, input);
        let request = finish(input, 0, Target::Cursor);
        actor.pack.cursor = Some(Stack {
            count: 63,
            ..source
        });
        act(&mut life, &mut world, &mut actor, request);
        assert_eq!(actor.pack.grid.slots[..2], input.map(Some));
        assert_eq!(actor.pack.cursor.unwrap().count, 63);
        actor.pack.cursor = Some(Stack {
            count: 62,
            ..source
        });
        act(&mut life, &mut world, &mut actor, request);
        assert_eq!(
            actor.pack.cursor,
            Some(Stack {
                count: 64,
                ..source
            })
        );
        assert_eq!(actor.pack.grid.slots[0], Some(Stack { count: 2, ..source }));
        assert_eq!(actor.pack.grid.slots[1], Stack::checked(358, 0, 63));
        actor.pack.cursor = None;
        act(&mut life, &mut world, &mut actor, request);
        assert_eq!(actor.pack.cursor, None);
        assert_eq!(actor.journal.made[&source.id], 2);
    }
    assert_eq!(life.atlas.next_sheet(), Some(sheet + 1));
}
