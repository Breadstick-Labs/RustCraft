use rustcraft_survival::{
    CraftGrid, Furnace, Inventory, ItemSet, RECIPES, Stack, creative, item, labels, placement,
};
use rustcraft_voxel::{Block, wood};

fn stack(id: u16, meta: u64, count: u8) -> Stack {
    Stack { id, meta, count }
}

fn grid(rows: &[&[Stack]], x: usize, y: usize, mirror: bool) -> CraftGrid {
    let mut g = CraftGrid::default();
    for (v, row) in rows.iter().enumerate() {
        for (u, &input) in row.iter().enumerate() {
            if input.id != 0 {
                let col = if mirror { row.len() - u - 1 } else { u };
                g.slots[(y + v) * 3 + x + col] = Some(input);
            }
        }
    }
    g
}

fn verify(rows: &[&[Stack]], out: Stack) {
    assert!(out.valid());
    let (w, h) = (rows[0].len(), rows.len());
    let guide = RECIPES.iter().find(|r| {
        r.output == out
            && usize::from(r.width) == w
            && usize::from(r.height) == h
            && r.inputs.iter().enumerate().all(|(i, _)| {
                r.example(i).stack.id == rows[i / w][i % w].id
                    && r.example(i).stack.meta == rows[i / w][i % w].meta
            })
    });
    assert!(guide.is_some(), "{out:?} has no matching guide entry");
    for mirror in [false, true] {
        for y in 0..=3 - h {
            for x in 0..=3 - w {
                let mut g = grid(rows, x, y, mirror);
                assert_eq!(g.result(true), Some(out), "{out:?} {g:?}");
                assert_eq!(g.result(false), (x + w <= 2 && y + h <= 2).then_some(out));
                let mut full = Inventory {
                    belt: [Some(stack(4, 0, 64)); 9],
                    bag: [Some(stack(4, 0, 64)); 27],
                };
                full.belt[1] = Some(Stack {
                    count: 65 - out.count,
                    ..out
                });
                let before = full.clone();
                let slots = g.slots;
                assert_eq!(g.collect(true, &mut full), None);
                assert_eq!(g.slots, slots);
                assert_eq!(full, before);
                full.belt[1] = Some(Stack {
                    count: 64 - out.count,
                    ..out
                });
                assert_eq!(g.collect(true, &mut full), Some(out));
                assert_eq!(full.belt[1].unwrap().count, 64);
                assert!(g.slots.iter().all(Option::is_none));
            }
        }
    }
}

#[test]
fn all_four_patterns_use_one_species_and_reject_each_mismatch() {
    let stick = Stack::one(280);
    for k in wood::ALL {
        let m = u64::from(k.meta);
        let p = stack(5, m, 1);
        for (id, count, row, height, name) in [
            (85, 3, &[p, stick, p][..], 2, "Fence"),
            (107, 1, &[stick, p, stick][..], 2, "Fence Gate"),
            (324, 3, &[p, p][..], 3, "Door"),
            (96, 2, &[p, p, p][..], 2, "Trapdoor"),
        ] {
            let out = stack(id, m, count);
            let rows = vec![row; height];
            verify(&rows, out);
            let b = placement::block(out).unwrap();
            assert_eq!(b.wood_kind(), Some(k));
            assert_eq!(
                labels::name(Some(Stack { count: 1, ..out })),
                format!("{} {name}", k.name)
            );
            assert_eq!(
                creative::PALETTE
                    .iter()
                    .filter(|&&s| s == (id, k.meta.into()))
                    .count(),
                1
            );
            assert_eq!(item(id).unwrap().limit, 64);
            assert_eq!(
                out.fuel_ticks(),
                if matches!(m, 10 | 11) {
                    0
                } else if id == 324 {
                    200
                } else {
                    300
                }
            );
            let g = grid(&rows, 0, 0, false);
            for (i, slot) in g.slots.iter().enumerate() {
                if slot != &Some(p) {
                    continue;
                }
                for other in wood::ALL.iter().filter(|other| other != &k) {
                    let mut wrong = g.clone();
                    wrong.slots[i] = Some(stack(5, other.meta.into(), 1));
                    assert_eq!(wrong.result(true), None, "{out:?} at {i} with {other:?}");
                }
            }
        }
    }
    assert!(
        grid(&[&[stick; 3][..]; 2], 0, 0, false)
            .result(true)
            .is_none()
    );
}

#[test]
fn bamboo_can_be_bundled_stripped_and_cut_but_never_smelted_into_charcoal() {
    let stalk = Stack::one(203);
    let raw = Stack::one(204);
    let boards = stack(5, 12, 1);
    let mosaic = Stack::one(205);
    verify(&[&[stalk; 3][..]; 3], raw);
    verify(&[&[stalk][..]; 2], Stack::one(280));
    for stripped in 0..=1 {
        let bundle = stack(204, stripped, 1);
        verify(&[&[bundle]], stack(5, 12, 2));
        assert_eq!(Furnace::result_for(bundle), None);
        assert_eq!(bundle.fuel_ticks(), 300);
        for face in [[1, 0, 0], [0, 1, 0], [0, 0, 1]] {
            let state = placement::block(bundle).unwrap().attached(face).unwrap();
            assert_eq!(placement::pick(state), Some(bundle));
            assert_eq!(
                state.stripped().and_then(placement::pick),
                (stripped == 0).then_some(stack(204, 1, 1))
            );
        }
    }
    assert_eq!(stalk.fuel_ticks(), 50);
    verify(&[&[stack(138, 12, 1)][..]; 2], mosaic);
    for (source, m) in [(boards, 12), (mosaic, 13)] {
        let blank = Stack::one(0);
        verify(&[&[source; 3]], stack(138, m, 6));
        verify(
            &[
                &[source, blank, blank],
                &[source, source, blank],
                &[source; 3],
            ],
            stack(141, m, 4),
        );
        assert_eq!(source.fuel_ticks(), 300);
        assert_eq!(stack(138, m, 1).fuel_ticks(), 150);
        assert_eq!(stack(141, m, 1).fuel_ticks(), 300);
    }
    let oak = Stack::one(5);
    assert_eq!(
        grid(&[&[boards, oak, boards]], 0, 0, false).result(true),
        Some(stack(44, 2, 6))
    );
    assert_eq!(
        grid(&[&[mosaic, oak, boards]], 0, 0, false).result(true),
        None
    );
}

#[test]
fn every_variant_picks_and_serializes_without_reinterpreting_historic_oak() {
    for &b in Block::ALL {
        if !b.is_joinery() {
            continue;
        }
        let held = placement::pick(b).expect("portable form");
        assert!(held.valid());
        assert_eq!(held.meta, u64::from(b.variant()));
        let id = if b.launch_id() == 64 {
            324
        } else {
            b.launch_id()
        };
        assert_eq!(held.id, id);
        let data = serde_json::to_string(&held).unwrap();
        assert_eq!(data.contains("material"), held.is_joinery());
        assert_eq!(serde_json::from_str::<Stack>(&data).unwrap(), held);
        assert!(ItemSet::Current.allows(held));
        assert_eq!(ItemSet::Elixirs.allows(held), !held.is_joinery());
        assert_eq!(ItemSet::Quarry.allows(held), !held.is_joinery());
    }
    for (id, bad) in [
        (64, 1),
        (324, 13),
        (85, 13),
        (96, 13),
        (107, 13),
        (5, 13),
        (138, 14),
        (141, 14),
        (203, 1),
        (204, 2),
        (205, 1),
    ] {
        for meta in [bad, 16, 1 << 32, u64::MAX] {
            let s = stack(id, meta, 1);
            assert!(!s.valid());
            assert_eq!(s.fuel_ticks(), 0);
        }
    }
    assert!(Stack::one(64).valid());
    for count in 1..=64 {
        let door = stack(324, 0, count);
        assert!(door.valid());
        assert_eq!(ItemSet::Elixirs.allows(door), count == 1);
        assert_eq!(ItemSet::Quarry.allows(door), count == 1);
        let data = serde_json::to_string(&door).unwrap();
        assert_eq!(data.contains("material"), count > 1);
        assert_eq!(serde_json::from_str::<Stack>(&data).unwrap(), door);
    }
    assert!(!stack(324, 0, 65).valid());
}

#[test]
fn single_legacy_doors_survive_palette_drop_transfer_and_quick_move_limits() {
    use rustcraft_survival::{
        Slot,
        life::{Aim, Command, Explorer, Life, Spread, Station},
    };
    let door = Stack::one(324);
    let index = creative::PALETTE
        .iter()
        .position(|&s| s == (324, 0))
        .unwrap();
    let mut w = rustcraft_voxel::World::new(12);
    let mut life = Life::default();
    let aim = Aim {
        slot: 0,
        feet: [0.5, 115., 0.5],
        direction: [0., 0., -1.],
        hit: None,
        can_place: false,
    };
    for set in [
        ItemSet::Original,
        ItemSet::Quarry,
        ItemSet::Elixirs,
        ItemSet::Current,
    ] {
        let mut a = Explorer::default();
        a.station = Station::Pack;
        a.item_set = set;
        let cap = if set.supports_joinery() { 64 } else { 1 };
        assert_eq!(set.palette(index), Some(Stack { count: cap, ..door }));
        assert!(set.palette(997).is_some() == set.supports_joinery());
        for _ in 0..2 {
            assert_eq!(a.pack.items.insert_for(set, door), None);
        }
        assert_eq!(a.pack.items.belt[0].unwrap().count, cap.min(2));
        if set.supports_joinery() {
            continue;
        }
        let run = |l: &mut Life, w: &mut rustcraft_voxel::World, a: &mut Explorer, cmd| {
            l.act(w, a, aim, false, Some(cmd));
            let stacks = a
                .pack
                .items
                .belt
                .iter()
                .chain(&a.pack.items.bag)
                .chain([&a.pack.cursor])
                .flatten();
            assert_eq!(stacks.clone().count(), 2);
            assert!(stacks.into_iter().all(|&s| s == door));
        };
        run(
            &mut life,
            &mut w,
            &mut a,
            Command::MoveStack(Slot::Belt(0), Slot::Belt(1)),
        );
        run(
            &mut life,
            &mut w,
            &mut a,
            Command::Click(Slot::Belt(0), false),
        );
        run(
            &mut life,
            &mut w,
            &mut a,
            Command::Click(Slot::Belt(1), true),
        );
        assert_eq!(a.pack.cursor, Some(door));
        let mut spread = Spread::default();
        assert!(spread.visit(Slot::Belt(1), door, None));
        run(&mut life, &mut w, &mut a, Command::Spread(spread));
        assert_eq!(a.pack.cursor, Some(door));
        run(&mut life, &mut w, &mut a, Command::QuickMove(Slot::Belt(1)));
        run(&mut life, &mut w, &mut a, Command::Close);
        assert!(a.pack.cursor.is_none());
    }
}

#[test]
fn wooden_fuels_follow_item_definitions_and_reject_unknown_species() {
    for id in [
        5, 17, 85, 96, 107, 138, 141, 151, 152, 153, 203, 204, 205, 324,
    ] {
        let duration = item(id).unwrap().fuel;
        assert!(duration > 0);
        for meta in (0..=16).chain([1 << 32, u64::MAX]) {
            let s = stack(id, meta, 1);
            let expected = if s.valid() && !matches!(meta, 10 | 11) {
                duration
            } else {
                0
            };
            assert_eq!(s.fuel_ticks(), expected, "{s:?}");
        }
    }
    // The historic block stack is distinct from the portable door.
    assert_eq!(Stack::one(64).fuel_ticks(), 300);
    assert_eq!(Stack::one(324).fuel_ticks(), 200);
}
