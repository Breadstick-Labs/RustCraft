use super::*;
use rustcraft_survival::{
    life::{Aim, Body, Cell, Command, Explorer, Life, Station},
    progress::Mode,
};
use rustcraft_voxel::{
    World,
    player::Player,
    signs::{Board, Mount},
};

const P: Cell = [0, 115, -1];
const NORTH: Cell = [0, 115, -2];
const UP: Cell = [0, 116, -1];
const DOWN: Cell = [0, 114, -1];

fn look(h: Cell, p: Cell, rotation: u8) -> Aim {
    let (sin, cos) = (f32::from(rotation) * std::f32::consts::TAU / 16.).sin_cos();
    Aim {
        feet: [
            p[0] as f32 + 0.5 - 3. * sin,
            p[1] as f32,
            p[2] as f32 + 0.5 + 3. * cos,
        ],
        direction: [sin, 0., -cos],
        slot: 0,
        hit: Some((h, p)),
        can_place: true,
    }
}
fn read(w: &mut World, [x, y, z]: Cell) -> Block {
    w.get(x, y, z)
}
fn set(w: &mut World, [x, y, z]: Cell, b: Block) {
    w.set(x, y, z, b);
}
fn press(l: &mut Life, w: &mut World, a: &mut Explorer, aim: Aim, sneak: bool) -> Option<Cell> {
    let mut player = Player::new(2);
    player.relocate(aim.feet);
    player.sneaking = sneak;
    l.act_from(w, a, aim, false, Some(Command::Use), Some(&player))
        .changed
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

fn check_legacy_sign_block(held: Stack, mode: Mode) {
    let mut w = World::new(902);
    for (support, base, site) in [
        (DOWN, Block::Stone, Block::Air),
        (NORTH, Block::Stone, Block::Water),
        (UP, Block::Stone, Block::Air),
        (DOWN, Block::Hopper, Block::Water),
    ] {
        let mut l = Life::default();
        let mut a = Explorer::default();
        a.mode = mode;
        a.pack.items.belt[0] = Some(held);
        if held.valid() {
            a.pack.items =
                serde_json::from_slice(&serde_json::to_vec(&a.pack.items).unwrap()).unwrap();
        }
        set(&mut w, P, site);
        set(&mut w, support, base);
        let aim = look(support, P, 0);
        assert_eq!(
            press(&mut l, &mut w, &mut a, aim, base == Block::Hopper),
            None
        );
        let repeat = l.act(&mut w, &mut a, aim, false, Some(Command::RepeatUse));
        assert_eq!(repeat.changed, None);
        assert_eq!(a.station, Station::Closed);
        assert_eq!(a.pack.items.belt[0], Some(held));
        assert!(a.journal.used.is_empty());
        assert_eq!(read(&mut w, P), site);
        assert!(l.furnishings.signs.is_empty());
        assert!(l.furnishings.attachments.is_empty());
        assert!(l.change(&mut w, support, Block::Air));
        assert!(drops(&l).is_empty());
    }
}

#[test]
fn legacy_sign_blocks_cannot_place_unattached_boards() {
    for id in [63, 68] {
        let full = Stack {
            count: 64,
            ..Stack::one(id)
        };
        assert!(full.valid());
        assert_eq!(full.fuel_ticks(), 300);
        assert!(placement::block(full).unwrap().is_sign());
        for (meta, count) in [(0, 1), (0, 64), (0, 0), (0, 65), (1, 1)] {
            let held = Stack { id, meta, count };
            assert_eq!(held.valid(), meta == 0 && (1..=64).contains(&count));
            for mode in [Mode::Survival, Mode::Creative, Mode::Hardcore] {
                check_legacy_sign_block(held, mode);
            }
        }
    }
}

#[test]
fn holding_a_legacy_sign_block_still_allows_normal_station_use() {
    let mut w = World::new(19);
    for (base, station) in [
        (Block::Chest, Station::Chest(DOWN)),
        (Block::Hopper, Station::Hopper(DOWN)),
    ] {
        for id in [63, 68] {
            let mut l = Life::default();
            let mut a = Explorer::default();
            let held = Some(Stack::one(id));
            a.pack.items.belt[0] = held;
            set(&mut w, DOWN, base);
            set(&mut w, P, Block::Air);
            assert_eq!(press(&mut l, &mut w, &mut a, look(DOWN, P, 0), false), None);
            assert_eq!(a.station, station);
            assert_eq!(a.pack.items.belt[0], held);
        }
    }
}

#[test]
fn every_species_and_mount_keeps_its_face_anchor_and_item() {
    let mut w = World::new(902);
    for k in wood::ALL {
        for rotation in 0..16 {
            for wet in [false, true] {
                for (mount, h, base) in [
                    (Mount::Post, DOWN, Block::Stone),
                    (Mount::Parallel, UP, Block::Stone),
                    (Mount::Converging, UP, Block::IronChain),
                    (
                        Mount::Wall,
                        match rotation {
                            0 => NORTH,
                            4 => [1, 115, -1],
                            8 => [0, 115, 0],
                            _ => [-1, 115, -1],
                        },
                        Block::Stone,
                    ),
                    (
                        Mount::Bracket,
                        if rotation % 8 == 0 {
                            NORTH
                        } else {
                            [-1, 115, -1]
                        },
                        Block::Stone,
                    ),
                ] {
                    if (mount.side() || mount == Mount::Parallel) && rotation % 4 != 0 {
                        continue;
                    }
                    let mut l = Life::default();
                    let mut a = Explorer::default();
                    let board = Board {
                        kind: k.meta,
                        mount,
                        rotation,
                        wet,
                    };
                    let s = stack(board.item(), u64::from(k.meta));
                    a.pack.items.belt[0] = Some(Stack { count: 2, ..s });
                    let facing = if mount == Mount::Bracket {
                        (rotation + 4) % 16
                    } else {
                        rotation
                    };
                    let aim = look(h, P, facing);
                    set(&mut w, P, if wet { Block::Water } else { Block::Air });
                    set(&mut w, h, base);
                    assert_eq!(
                        press(&mut l, &mut w, &mut a, aim, false),
                        Some(P),
                        "{board:?}"
                    );
                    let b = read(&mut w, P);
                    assert_eq!(b.sign(), Some(board));
                    assert_eq!(a.station, Station::Sign(P));
                    assert_eq!(a.pack.items.belt[0], Some(s));
                    assert_eq!(a.journal.used[&s.id], 1);
                    assert_eq!(
                        l.furnishings.attachments.get(&P),
                        (mount != Mount::Bracket).then_some(&h)
                    );
                    assert!(l.furnishings.set_sign(&mut w, P, 0, b"right way"));
                    assert!(l.change(&mut w, h, Block::Air));
                    if mount == Mount::Bracket {
                        assert_eq!(read(&mut w, P), b);
                        assert_eq!(l.furnishings.signs[&P][0], "right way");
                        assert!(drops(&l).is_empty());
                    } else {
                        assert_eq!(read(&mut w, P), if wet { Block::Water } else { Block::Air });
                        assert!(
                            l.furnishings.signs.is_empty() && l.furnishings.attachments.is_empty()
                        );
                        assert_eq!(drops(&l), vec![s]);
                        assert!(!l.validate_station(&mut w, &mut a, aim.feet));
                    }
                }
            }
        }
    }
}
#[test]
fn ordinary_press_uses_a_station_and_sneak_places_instead() {
    for mode in [Mode::Survival, Mode::Creative, Mode::Hardcore] {
        for (base, station) in [
            (Block::Chest, Station::Chest(DOWN)),
            (Block::Hopper, Station::Hopper(DOWN)),
        ] {
            let mut w = World::new(19);
            let mut l = Life::default();
            let mut a = Explorer::default();
            a.mode = mode;
            let s = stack(323, 12);
            a.pack.items.belt[0] = Some(s);
            let aim = look(DOWN, P, 15);
            set(&mut w, DOWN, base);
            assert_eq!(press(&mut l, &mut w, &mut a, aim, false), None);
            assert_eq!(a.station, station);
            assert_eq!(a.pack.items.belt[0], Some(s));
            l.act(&mut w, &mut a, aim, false, Some(Command::Close));
            assert_eq!(press(&mut l, &mut w, &mut a, aim, true), Some(P));
            assert_eq!(read(&mut w, P).sign().unwrap().rotation, 15);
            assert_eq!(a.pack.items.belt[0], (mode == Mode::Creative).then_some(s));
            assert_eq!(a.station, Station::Sign(P));
            assert_eq!(read(&mut w, DOWN), base);
            l.act(&mut w, &mut a, aim, false, Some(Command::Close));
            a.pack.items.belt[0] = Some(stack(600, 9));
            set(&mut w, P, Block::Air);
            set(&mut w, UP, Block::Stone);
            let aim = look(UP, P, 3);
            assert_eq!(press(&mut l, &mut w, &mut a, aim, true), Some(P));
            let sign = read(&mut w, P).sign().unwrap();
            assert_eq!((sign.mount, sign.rotation), (Mount::Converging, 3));
        }
    }
}

#[test]
fn unsupported_or_blocked_requests_are_no_ops() {
    let mut w = World::new(9);
    let mut l = Life::default();
    for (h, base, id) in [
        (UP, Block::Stone, 323),
        (DOWN, Block::Stone, 600),
        (NORTH, Block::Torch, 323),
        (NORTH, Block::IronChain, 600),
        (UP, Block::IronChainX, 600),
        (UP, Block::Air, 600),
        (NORTH, Block::Leaves, 600),
        ([1, 116, 0], Block::Stone, 600),
    ] {
        let mut a = Explorer::default();
        let s = stack(id, 11);
        a.pack.items.belt[0] = Some(s);
        set(&mut w, h, base);
        let aim = look(h, P, 1);
        assert_eq!(
            press(&mut l, &mut w, &mut a, aim, false),
            None,
            "{h:?} {base:?}"
        );
        assert_eq!(read(&mut w, P), Block::Air);
        assert_eq!(a.station, Station::Closed);
        assert_eq!(a.pack.items.belt[0], Some(s));
    }
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(stack(600, 3));
    set(&mut w, NORTH, Block::Stone);
    let aim = look(NORTH, P, 0);
    for bad in [
        Aim {
            feet: [0.5, 115., -0.5],
            ..aim
        },
        Aim {
            feet: [100., 115., 0.],
            ..aim
        },
        Aim {
            can_place: false,
            ..aim
        },
    ] {
        assert_eq!(press(&mut l, &mut w, &mut a, bad, false), None);
    }
    assert!(l.furnishings.signs.is_empty() && a.journal.used.is_empty());
}

fn reload(l: &Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap()
}
#[test]
fn both_bucket_directions_preserve_the_writing_and_attachment() {
    let mut w = World::new(14);
    for (base, id) in [(NORTH, 323), (DOWN, 323), (UP, 600), (NORTH, 600)] {
        for site in [
            Block::Air,
            Block::FlowingWater,
            Block::FallingWater,
            Block::Water,
        ] {
            let mut l = Life::default();
            let mut a = Explorer::default();
            a.pack.items.belt[0] = Some(stack(id, 10));
            set(&mut w, base, Block::Stone);
            set(&mut w, P, site);
            let aim = look(base, P, 3);
            assert_eq!(press(&mut l, &mut w, &mut a, aim, false), Some(P));
            let original = read(&mut w, P);
            assert_eq!(original.is_waterlogged(), site == Block::Water);
            let text = if id == 600 {
                assert!(!l.furnishings.set_sign(&mut w, P, 3, b"Water level"));
                "High water"
            } else {
                "Water level"
            };
            assert!(l.furnishings.set_sign(&mut w, P, 3, text.as_bytes()));
            let h = l.furnishings.attachments.get(&P).copied();
            l.act(&mut w, &mut a, aim, false, Some(Command::Close));
            let aim = look(P, [0, 115, 0], 3);
            a.pack.items.belt[0] = Some(Stack::one(if site == Block::Water { 325 } else { 326 }));
            for i in 0..2 {
                assert_eq!(press(&mut l, &mut w, &mut a, aim, false), Some(P));
                let wet = (site == Block::Water) == (i == 1);
                assert_eq!(read(&mut w, P), original.with_waterlogged(wet));
                assert_eq!(
                    a.pack.items.belt[0],
                    Some(Stack::one(if wet { 325 } else { 326 }))
                );
                assert_eq!(a.station, Station::Closed);
                l = reload(&l);
                assert_eq!(l.furnishings.signs[&P][3], text);
                assert_eq!(l.furnishings.attachments.get(&P), h.as_ref());
                assert!(drops(&l).is_empty());
            }
        }
    }
}

#[test]
fn each_axis_has_a_chain_but_only_a_vertical_one_carries_a_sign() {
    let mut w = World::new(18);
    for anchor in [DOWN, UP, NORTH, [0, 115, 0], [1, 115, -1], [-1, 115, -1]] {
        for site in [Block::Air, Block::Water, Block::FlowingWater] {
            let axis = (0..3).find(|&i| anchor[i] != P[i]).unwrap();
            let mut l = Life::default();
            let mut a = Explorer::default();
            set(&mut w, anchor, Block::Stone);
            set(&mut w, P, site);
            let aim = look(anchor, P, 0);
            a.pack.items.belt[0] = Some(Stack::one(214));
            assert_eq!(press(&mut l, &mut w, &mut a, aim, false), Some(P));
            assert_eq!(read(&mut w, P), Block::chain(axis, site == Block::Water));
            assert_eq!(a.pack.items.belt[0], None);
            l.change(&mut w, anchor, Block::Air);
            set(&mut w, DOWN, Block::Air);
            assert_eq!(read(&mut w, P), Block::chain(axis, site == Block::Water));
            let s = stack(600, 11);
            a.pack.items.belt[0] = Some(s);
            assert_eq!(
                press(&mut l, &mut w, &mut a, look(P, DOWN, 13), false),
                (axis == 1).then_some(DOWN)
            );
            if axis == 1 {
                let b = read(&mut w, DOWN).sign().unwrap();
                assert_eq!((b.mount, b.rotation), (Mount::Converging, 13));
                assert!(l.change(&mut w, P, Block::Air));
                assert_eq!(drops(&l), vec![s]);
            } else {
                assert_eq!(a.pack.items.belt[0], Some(s));
            }
        }
    }
}

#[test]
fn a_whole_run_releases_once_across_unloaded_borders_after_reopening() {
    let mut w = World::new(2);
    let mut l = Life::default();
    let start = [-19, 115, -1];
    let mut h = start;
    set(&mut w, h, Block::Stone);
    let mut a = Explorer::default();
    let mut items = Vec::new();
    for x in -18..19 {
        let p = [x, 115, -1];
        let s = stack(323, (x + 18) as u64 % 13);
        items.push(s);
        a.pack.items.belt[0] = Some(s);
        let aim = look(h, p, 12);
        assert_eq!(press(&mut l, &mut w, &mut a, aim, true), Some(p));
        l.act(&mut w, &mut a, aim, false, Some(Command::Close));
        h = p;
    }
    l = reload(&l);
    for p in w.loaded_positions().collect::<Vec<_>>() {
        w.unload(p);
    }
    assert!(l.change(&mut w, start, Block::Air));
    assert!(l.furnishings.signs.is_empty() && l.furnishings.attachments.is_empty());
    assert_eq!(drops(&l), items);
    for x in -18..19 {
        assert_eq!(read(&mut w, [x, 115, -1]), Block::Air);
    }
    assert!(!l.change(&mut w, start, Block::Air));
    assert_eq!(drops(&reload(&l)), items);
}

fn recovered_wall(rotation: u8) -> (World, Life, Cell) {
    let anchor = match rotation {
        0 => NORTH,
        4 => [1, 115, -1],
        8 => [0, 115, 0],
        _ => [-1, 115, -1],
    };
    let mut l = Life::default();
    let mut w = World::new(10);
    // The saved attachment determines the facing of a raw wall sign.
    set(&mut w, anchor, Block::Stone);
    set(&mut w, P, Block::WallSign);
    l.furnishings.attachments.insert(P, anchor);
    assert!(l.furnishings.set_sign(&mut w, P, 3, b"Old wall"));
    let mut bytes = vec![];
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut w = World::from_bytes(&bytes).unwrap();
    assert_eq!(read(&mut w, P), Block::WallSign);
    (w, reload(&l), anchor)
}

#[test]
fn recovered_wall_faces_stay_thin_and_reject_obstructed_or_unsupported_hits() {
    for rotation in [0, 4, 8, 12] {
        let (mut w, l, anchor) = recovered_wall(rotation);
        assert_eq!(l.furnishings.attachments[&P], anchor);
        let mut player = Player::new(10);
        let aim = look(anchor, P, rotation);
        player.relocate([aim.feet[0], 114., aim.feet[2]]);
        player.pitch = 0.;
        player.yaw = f32::from(rotation) * std::f32::consts::TAU / 16.;
        let (hit, local) = player.target_local(&mut w).unwrap();
        assert_eq!(hit.cell.to_array(), P);
        let axis = if rotation % 8 == 0 { 2 } else { 0 };
        let depth = if anchor[axis] > P[axis] { 0.875 } else { 0.125 };
        assert!((local[axis] - depth).abs() < 1e-5, "{rotation}: {local:?}");
        let occluder = std::array::from_fn(|i| 2 * P[i] - anchor[i]);
        set(&mut w, occluder, Block::Stone);
        assert_eq!(player.target(&mut w).unwrap().cell.to_array(), occluder);
        set(&mut w, occluder, Block::Air);
        set(&mut w, anchor, Block::Air);
        assert!(player.target(&mut w).is_none_or(|h| h.cell.to_array() != P));
    }
}

#[test]
fn recovered_wall_follows_its_saved_support_through_both_bucket_edits() {
    for rotation in [0, 4, 8, 12] {
        let (mut w, mut l, anchor) = recovered_wall(rotation);
        let mut a = Explorer::default();
        a.pack.items.belt[0] = Some(Stack::one(326));
        for wet in [true, false] {
            assert_eq!(
                press(&mut l, &mut w, &mut a, look(P, P, rotation), false),
                Some(P)
            );
            assert_eq!(
                read(&mut w, P).sign(),
                Some(Board {
                    kind: 0,
                    mount: Mount::Wall,
                    rotation,
                    wet
                })
            );
            l = reload(&l);
            assert_eq!(l.furnishings.attachments[&P], anchor);
            assert_eq!(l.furnishings.signs[&P][3], "Old wall");
            assert_eq!(
                a.pack.items.belt[0],
                Some(Stack::one(if wet { 325 } else { 326 }))
            );
            assert!(drops(&l).is_empty());
        }
    }
}

#[test]
fn waterlogging_an_oak_sign_preserves_the_live_editor_and_support() {
    for (b, support, adjacent, turn) in [
        (Block::StandingSign, DOWN, [0, 115, 0], 0),
        (Block::WallSign, [0, 115, 0], NORTH, 8),
    ] {
        let mut w = World::new(21);
        let mut life = Life::default();
        set(&mut w, support, Block::Stone);
        set(&mut w, P, b);
        life.furnishings.signs.insert(P, Default::default());
        life.furnishings.attachments.insert(P, support);
        let mut author = Explorer::default();
        let mut worker = Explorer::default();
        let aim = look(P, adjacent, turn);
        let water = Some(Stack::one(326));
        assert_eq!(press(&mut life, &mut w, &mut author, aim, false), None);
        assert_eq!(author.station, Station::Sign(P));
        worker.pack.items.belt[0] = water;
        assert_eq!(press(&mut life, &mut w, &mut worker, aim, false), Some(P));
        assert_eq!(read(&mut w, P), b.with_waterlogged(true));
        let edit = Some(Command::WriteSign(0, ['a'; 15]));
        life.act(&mut w, &mut author, aim, false, edit);
        assert_eq!(author.station, Station::Sign(P));
        assert_eq!(life.furnishings.signs[&P][0], "a".repeat(15));
        assert_eq!(life.furnishings.attachments[&P], support);
    }
}

#[test]
fn a_moving_or_crushed_support_releases_only_its_own_boards() {
    let trigger = [13, 114, 0];
    let base = [16, 114, 0];
    for support in [Block::Stone, Block::Melon] {
        for wet in [false, true] {
            for (p, id, falls) in [
                ([16, 115, 0], 323, true),
                ([16, 114, 1], 323, true),
                ([16, 113, 0], 600, true),
                ([16, 114, 1], 600, false),
            ] {
                let (mut l, mut w, mut a) = (Life::default(), World::new(79), Explorer::default());
                for (site, material) in [
                    ([14, 114, 0], Block::Piston),
                    (trigger, Block::Lever),
                    ([15, 114, 0], Block::Stone),
                    (base, support),
                    ([17, 114, 0], Block::Air),
                    ([18, 114, 0], Block::Air),
                    ([15, 114, 2], Block::Stone),
                ] {
                    l.change(&mut w, site, material);
                    l.machines.edit(&mut w, site, [1., 0., 0.], [0, -1, 0]);
                }
                // This board touches the moving row but belongs to the next wall.
                let neighbor = [15, 114, 1];
                let held = stack(id, 3);
                for (h, q, item) in [([15, 114, 2], neighbor, stack(323, 2)), (base, p, held)] {
                    set(&mut w, q, if wet { Block::Water } else { Block::Air });
                    a.pack.items.belt[0] = Some(item);
                    let aim = look(h, q, 0);
                    assert_eq!(press(&mut l, &mut w, &mut a, aim, true), Some(q));
                    l.act(&mut w, &mut a, aim, false, Some(Command::Close));
                }
                assert!(l.machines.interact(&mut w, trigger, l.time));
                l.tick(&mut w, &[]);
                assert_eq!(read(&mut w, base), Block::Stone);
                assert_eq!(
                    read(&mut w, [17, 114, 0]) == Block::Stone,
                    support == Block::Stone
                );
                if falls {
                    assert_eq!(read(&mut w, p), if wet { Block::Water } else { Block::Air });
                }
                l = reload(&l);
                for _ in 0..3 {
                    l.tick(&mut w, &[]);
                }
                assert_eq!(l.furnishings.signs.contains_key(&p), !falls);
                assert!(l.furnishings.signs.contains_key(&neighbor));
                assert_eq!(
                    l.furnishings.attachments.get(&neighbor),
                    Some(&[15, 114, 2])
                );
                assert_eq!(read(&mut w, p).is_sign(), !falls);
                assert!(read(&mut w, neighbor).is_sign());
                let recovered: Vec<_> = drops(&l)
                    .into_iter()
                    .filter(|s| matches!(s.id, 323 | 600))
                    .collect();
                assert_eq!(recovered, if falls { vec![held] } else { vec![] });
            }
        }
    }
}

#[test]
fn aligned_hanging_boards_share_parallel_loops_unless_the_builder_sneaks() {
    let mut w = World::new(36);
    for (mount, upper, look_turn, sneak, expected_mount, expected_turn) in [
        (Mount::Parallel, 0, 1, false, Mount::Parallel, 0),
        (Mount::Converging, 8, 15, false, Mount::Parallel, 0),
        (Mount::Converging, 4, 13, false, Mount::Parallel, 12),
        (Mount::Bracket, 4, 9, false, Mount::Parallel, 8),
        (Mount::Bracket, 0, 5, false, Mount::Parallel, 4),
        (Mount::Bracket, 0, 1, false, Mount::Converging, 1),
        (Mount::Converging, 1, 1, false, Mount::Converging, 1),
        (Mount::Parallel, 0, 5, false, Mount::Converging, 5),
        (Mount::Parallel, 0, 9, true, Mount::Converging, 9),
        (Mount::Bracket, 0, 13, true, Mount::Converging, 13),
    ] {
        let mut l = Life::default();
        let mut a = Explorer::default();
        let board = Board {
            kind: 2,
            mount,
            rotation: upper,
            wet: false,
        };
        set(&mut w, UP, board.block().unwrap());
        set(&mut w, P, Block::Air);
        let item = stack(600, 9);
        a.pack.items.belt[0] = Some(item);
        assert_eq!(
            press(&mut l, &mut w, &mut a, look(UP, P, look_turn), sneak),
            Some(P)
        );
        let lower = read(&mut w, P).sign().unwrap();
        assert_eq!(
            (lower.mount, lower.rotation, lower.kind),
            (expected_mount, expected_turn, 9)
        );
        assert_eq!(a.station, Station::Sign(P));
        assert_eq!(a.pack.items.belt[0], None);
        assert_eq!(l.furnishings.attachments.get(&P), Some(&UP));
        let mut restored = reload(&l);
        assert!(restored.change(&mut w, UP, Block::Air));
        assert_eq!(read(&mut w, P), Block::Air);
        assert_eq!(drops(&restored), [item]);
    }
}

#[test]
fn hanging_sign_items_edit_the_writing_faces_and_extend_the_beam_only_at_its_ends() {
    let mut w = World::new(36);
    for rotation in [0, 4, 8, 12] {
        let board = Board {
            kind: 7,
            mount: Mount::Bracket,
            rotation,
            wet: false,
        };
        let facing = board.facing_rotation();
        let front = board.normal();
        for end in [false, true] {
            for reverse in [false, true] {
                let mut l = Life::default();
                let mut a = Explorer::default();
                let sign = stack(600, 1);
                a.pack.items.belt[0] = Some(sign);
                let delta = if end {
                    [front[2], 0., -front[0]]
                } else {
                    front
                };
                let side = if reverse { -1 } else { 1 };
                let target = std::array::from_fn(|i| P[i] + side * delta[i] as i32);
                set(&mut w, P, board.block().unwrap());
                set(&mut w, target, Block::Air);
                let aim = look(
                    P,
                    target,
                    if !end && reverse {
                        (facing + 8) % 16
                    } else {
                        facing
                    },
                );
                let placed = press(&mut l, &mut w, &mut a, aim, false);
                if end {
                    assert_eq!(placed, Some(target));
                    assert_eq!(a.station, Station::Sign(target));
                    assert_eq!(read(&mut w, target).sign().unwrap().mount, Mount::Bracket);
                    assert_eq!(a.pack.items.belt[0], None);
                } else {
                    assert_eq!(placed, None);
                    assert_eq!(a.station, Station::Sign(P));
                    assert_eq!(a.editing_back(), reverse);
                    assert_eq!(read(&mut w, target), Block::Air);
                    assert_eq!(a.pack.items.belt[0], Some(sign));
                }
            }
        }
    }
}

#[test]
fn an_exposed_wall_sign_back_uses_the_saved_support_and_the_same_ray_as_the_front() {
    for rotation in [0, 4, 8, 12] {
        let (mut w, mut l, anchor) = recovered_wall(rotation);
        let mut player = Player::new(10);
        let back = (rotation + 8) % 16;
        let from = look(anchor, P, back);
        player.relocate([from.feet[0], 114., from.feet[2]]);
        player.pitch = 0.;
        player.yaw = f32::from(back) * std::f32::consts::TAU / 16.;
        let aim = |w: &mut World| Aim {
            feet: player.feet,
            direction: player.forward().to_array(),
            slot: 0,
            hit: placement::target(w, &player, None).map(|t| t.hit),
            can_place: false,
        };
        // A solid backing occludes the ray. The upper half of a slab's
        // cell is clear at eye height, so the same ray reaches the board.
        assert_eq!(aim(&mut w).hit.unwrap().0, anchor);
        assert!(l.change(&mut w, anchor, Block::OakSlab));
        let exposed = aim(&mut w);
        assert_eq!(exposed.hit.unwrap().0, P);
        let mut editor = Explorer::default();
        l.act_from(
            &mut w,
            &mut editor,
            exposed,
            false,
            Some(Command::Use),
            Some(&player),
        );
        assert_eq!(editor.station, Station::Sign(P));
        assert!(editor.editing_back());
        l.act_from(
            &mut w,
            &mut editor,
            exposed,
            false,
            Some(Command::WriteSign(3, ['B'; 15])),
            Some(&player),
        );

        // Covering the back during editing blocks a stale write. Keep
        // both faces intact even when the newly covered face is hidden.
        assert!(l.change(&mut w, anchor, Block::Stone));
        let covered = aim(&mut w);
        assert_eq!(covered.hit.unwrap().0, anchor);
        l.act_from(
            &mut w,
            &mut editor,
            covered,
            false,
            Some(Command::WriteSign(3, ['X'; 15])),
            Some(&player),
        );
        let mut restored = reload(&l);
        for chunk in w.loaded_positions().collect::<Vec<_>>() {
            w.unload(chunk);
        }
        let view = restored.furnishings.view(player.feet);
        let raw = w.edited_block(P).unwrap();
        let board = view.board(P, raw).unwrap();
        assert_eq!(board.rotation, rotation);
        assert!(board.back_from(P, player.feet));
        assert_eq!(view.signs[&P][3], "Old wall");
        assert_eq!(view.signs.face(&P, true).unwrap()[3], "B".repeat(15));
        assert!(w.loaded_block(P).is_none());
        assert!(restored.change(&mut w, anchor, Block::Air));
        assert_eq!(read(&mut w, P), Block::Air);
        assert!(restored.furnishings.signs.face(&P, true).is_none());
        assert_eq!(drops(&restored), [Stack::one(323)]);
    }
}
