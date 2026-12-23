use super::*;
use crate::{
    CraftGrid, Inventory, ItemSet, Slot, creative,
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
        assert_eq!(ItemSet::Current.palette(1521 + i).unwrap().id, id);
        assert_eq!(ItemSet::Chest.palette(1521 + i), None);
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
    for pattern in 1..=32 {
        for meta in 0..16 {
            let result = preview(
                [
                    base,
                    Stack {
                        meta,
                        ..Stack::one(351)
                    },
                ],
                pattern,
            )
            .unwrap();
            assert_eq!(
                result.banner_layers().collect::<Vec<_>>(),
                [(pattern, 15 - meta as u8)]
            );
            assert!(ItemSet::Current.allows(result));
            assert!(!ItemSet::Chest.allows(result));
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
        let dye = Stack {
            meta: u64::from(pattern % 16),
            ..Stack::one(351)
        };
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
        assert_eq!(map_action(info, Some(input[1])), Some(label));
        assert_eq!(a.chart.len(), 31 * 31);
        assert!(a.chart.iter().any(|&ink| ink != 0));
        assert_eq!(a.chart, l.atlas.preview(sheet).unwrap().2);
        let next = l.atlas.next_sheet();
        let cmd = finish(input, 0, Target::Cursor);
        a.pack.items.belt.fill(Some(Stack::one(1)));
        a.pack.items.bag.fill(Some(Stack::one(1)));
        if id != 358 {
            a.pack.cursor = Some(Stack::one(1));
        }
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
            assert_eq!(a.pack.items.belt[0], Some(map));
            assert_eq!(map, result);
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
