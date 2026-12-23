use super::*;
use crate::{
    CraftGrid, ItemSet, Stack, creative,
    life::{Aim, Body, Command, Explorer, Life},
    mining::harvest_state,
    placement,
};
use rustcraft_voxel::{Block::*, Generator};

const BASE: Cell = [15, 116, 0];
const FLOOR: Cell = [15, 115, 0];
const EAST: [f32; 3] = [1., 0., 0.];
const FEET: [f32; 3] = [12.5, 115., 0.5];

fn aim(hit: Cell, adjacent: Cell) -> Aim {
    Aim {
        feet: FEET,
        direction: EAST,
        slot: 0,
        hit: Some((hit, adjacent)),
        can_place: true,
    }
}

fn arena() -> (World, Life, Explorer) {
    let mut w = World::with_generator(77, Generator::End);
    let mut l = Life::default();
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    let mut a = Explorer::default();
    w.set(15, 115, 0, Stone);
    a.pack.items.belt[0] = Some(Stack {
        count: 16,
        ..Stack::one(4379)
    });
    assert_eq!(
        l.act(&mut w, &mut a, aim(FLOOR, BASE), false, Some(Command::Use))
            .changed,
        Some(BASE)
    );
    (w, l, a)
}

fn drops(l: &Life) -> usize {
    l.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if s.id == 4379 => Some(usize::from(s.count)),
            _ => None,
        })
        .sum()
}

fn reload(w: &mut World, l: &mut Life) {
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    *w = World::from_bytes(&bytes).unwrap();
    *l = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
}

#[test]
fn portable_stack_recipe_and_all_poses() {
    let stack = Stack::one(4379);
    let entries: Vec<_> = creative::search("scaffolding")
        .filter(|(i, _, _)| creative::key(*i as usize) == Some("scaffolding"))
        .collect();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].1, Stack { count: 64, ..stack });
    assert_eq!(placement::block(stack), Some(Scaffolding));
    assert_eq!(Scaffolding.scaffolding(), Some((7, false, false)));
    assert!(ItemSet::Current.allows(stack) && !ItemSet::Chest.allows(stack));
    assert!(!Stack { meta: 1, ..stack }.valid());
    assert_eq!(stack.fuel_ticks(), 50);
    let mut grid = CraftGrid::default();
    for i in [0, 2, 3, 5, 6, 8] {
        grid.slots[i] = Some(Stack::one(203));
    }
    grid.slots[4] = Some(Stack::one(287));
    assert_eq!(grid.result(true), None);
    grid.slots.swap(1, 4);
    assert_eq!(grid.result(true), Some(Stack { count: 6, ..stack }));
    assert_eq!(grid.result(false), None);
    assert_eq!(
        Block::ALL.iter().filter(|b| b.launch_id() == 4379).count(),
        32
    );
    for distance in 0..=7 {
        for bottom in [false, true] {
            for wet in [false, true] {
                let b = Block::scaffold(distance, bottom, wet);
                assert_eq!(b.scaffolding(), Some((distance, bottom, wet)));
                assert_eq!(placement::pick(b), Some(stack));
                assert_eq!(b.water_material().is_water_source(), wet);
                assert_eq!(
                    b.with_waterlogged(!wet),
                    Block::scaffold(distance, bottom, !wet)
                );
                let hand = harvest_state(b, 0, true, false).unwrap();
                assert_eq!((hand.ticks, hand.drop), (1, Some(stack)));
            }
        }
    }
}

#[test]
fn scaffold_needs_a_full_top_face_to_reset_the_span() {
    let (mut w, mut l, mut a) = arena();
    let bridge = aim(BASE, [15, 117, 0]);
    let span = [16, 116, 0];
    let under = [16, 115, 0];
    for floor in [Slab, Fence] {
        l.change(&mut w, under, floor);
        assert_eq!(
            scaffold_state(&mut w, span, false),
            Block::scaffold(1, true, false)
        );
    }
    l.change(&mut w, under, UpperSlab);
    assert_eq!(
        l.act(&mut w, &mut a, bridge, false, Some(Command::Use))
            .changed,
        Some(span)
    );
    assert_eq!(w.get(16, 116, 0), Block::scaffold(0, false, false));
    l.change(&mut w, under, Slab);
    reload(&mut w, &mut l);
    for _ in 0..4 {
        l.tick(&mut w, &[FEET]);
    }
    assert_eq!(w.get(16, 116, 0), Block::scaffold(1, true, false));
    l.change(&mut w, FLOOR, Air);
    for _ in 0..16 {
        l.tick(&mut w, &[FEET]);
    }
    assert_eq!(w.get(16, 116, 0), Air);
    assert_eq!(drops(&l), 2);
    assert_eq!(
        l.act(&mut w, &mut a, aim(under, span), false, Some(Command::Use))
            .changed,
        None
    );
    assert_eq!(a.pack.items.belt[0].unwrap().count, 14);
}

#[test]
fn bridge_seventh_span_falls_once_and_resumes_in_air() {
    let (mut w, mut l, mut a) = arena();
    w.set(22, 110, 0, Stone);
    let bridge = aim(BASE, [15, 117, 0]);
    for distance in 1..=7 {
        let x = 15 + distance;
        assert_eq!(
            l.act(&mut w, &mut a, bridge, false, Some(Command::Use))
                .changed,
            Some([x, 116, 0])
        );
        assert_eq!(
            w.get(x, 116, 0),
            Block::scaffold(distance as u8, true, false)
        );
    }
    assert_eq!(
        l.act(&mut w, &mut a, bridge, false, Some(Command::Use))
            .changed,
        None
    );
    assert_eq!(a.pack.items.belt[0].unwrap().count, 8);
    for _ in 0..4 {
        l.tick(&mut w, &[FEET]);
    }
    assert_eq!(w.get(22, 116, 0), Air);
    assert_eq!(
        l.environment.falling_blocks().next().unwrap().1,
        Stack::one(4379)
    );
    reload(&mut w, &mut l);
    for _ in 0..32 {
        l.tick(&mut w, &[FEET]);
    }
    assert_eq!(w.get(22, 111, 0), Block::scaffold(0, false, false));
    assert_eq!(w.get(21, 116, 0), Block::scaffold(6, true, false));
    assert_eq!(l.environment.falling_blocks().count(), 0);
    assert_eq!(drops(&l), 0);
}

#[test]
fn bucket_mining_and_alternate_support_across_seam() {
    let (mut w, mut l, mut a) = arena();
    w.set(17, 115, 0, Stone);
    let bridge = aim(BASE, [15, 117, 0]);
    let center = [16, 116, 0];
    for p in [center, [17, 116, 0]] {
        assert_eq!(
            l.act(&mut w, &mut a, bridge, false, Some(Command::Use))
                .changed,
            Some(p)
        );
    }
    let middle = aim(center, [16, 117, 0]);
    for (bucket, wet) in [(326, true), (325, false), (326, true)] {
        a.pack.items.belt[0] = Some(Stack::one(bucket));
        l.act(&mut w, &mut a, middle, false, Some(Command::Use));
        assert_eq!(w.get(16, 116, 0), Block::scaffold(1, true, wet));
        assert_eq!(
            a.pack.items.belt[0],
            Some(Stack::one(if wet { 325 } else { 326 }))
        );
    }
    a.pack.items.belt[0] = Some(Stack::one(278));
    l.act(&mut w, &mut a, bridge, true, None);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(278)));
    for _ in 0..4 {
        l.tick(&mut w, &[FEET]);
    }
    assert_eq!(w.get(16, 116, 0), Block::scaffold(1, true, true));
    assert_eq!(drops(&l), 1);
    assert!(l.change(&mut w, [17, 115, 0], Air));
    reload(&mut w, &mut l);
    for _ in 0..16 {
        l.tick(&mut w, &[FEET]);
    }
    assert_eq!(w.get(16, 116, 0), Water);
    assert!(w.get(17, 116, 0).scaffolding().is_none());
    assert_eq!(drops(&l), 3);
    assert_eq!(l.environment.falling_blocks().count(), 0);
}

#[test]
fn side_hit_grows_tower_and_sneak_uses_face() {
    let (mut w, mut l, mut a) = arena();
    let mut p = Player::new(77);
    p.relocate(FEET);
    p.yaw = std::f32::consts::FRAC_PI_2;
    p.pitch = 0.;
    assert!(p.target(&mut w).is_none());
    for (sneak, expected) in [
        (false, [15, 117, 0]),
        (false, [15, 118, 0]),
        (true, [14, 116, 0]),
    ] {
        p.sneaking = sneak;
        let t = placement::target(&mut w, &p, a.pack.items.belt[0]).unwrap();
        assert_eq!(t.hit, (BASE, [14, 116, 0]));
        assert_eq!(t.destination, expected);
        assert!(t.clear_of(&p));
        let out = l.act_from(
            &mut w,
            &mut a,
            aim(t.hit.0, t.hit.1),
            false,
            Some(Command::Use),
            Some(&p),
        );
        assert_eq!(out.changed, Some(expected));
    }
    p.sneaking = false;
    p.relocate([15.5, 115., 0.5]);
    p.pitch = -1.;
    let t = placement::target(&mut w, &p, a.pack.items.belt[0]).unwrap();
    assert_eq!(t.hit.0, BASE);
    assert_eq!(t.destination, [16, 116, 0]);
    w.set(15, 119, 0, Stone);
    p.pitch = 0.;
    let count = a.pack.items.belt[0].unwrap().count;
    assert_eq!(
        l.act_from(
            &mut w,
            &mut a,
            aim(BASE, [14, 116, 0]),
            false,
            Some(Command::Use),
            Some(&p)
        )
        .changed,
        None
    );
    assert_eq!(a.pack.items.belt[0].unwrap().count, count);
    a.pack.items.belt[0] = Some(Stack::one(359));
    l.act(&mut w, &mut a, aim(BASE, [14, 116, 0]), true, None);
    assert_eq!(a.pack.items.belt[0].unwrap().meta, 1);
    for _ in 0..10 {
        l.tick(&mut w, &[FEET]);
    }
    assert_eq!(drops(&l), 4);
}
