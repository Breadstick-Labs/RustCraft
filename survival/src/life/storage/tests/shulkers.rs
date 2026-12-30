use super::*;
use crate::{CraftGrid, creative, travel::Dimension};

const FACES: [Cell; 6] = [
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, -1],
    [1, 0, 0],
    [0, 0, 1],
    [-1, 0, 0],
];

fn place_box(l: &mut Life, w: &mut World, a: &mut Explorer, face: Cell) -> bool {
    let support = std::array::from_fn(|i| P[i] - face[i]);
    w.set(support[0], support[1], support[2], Block::Stone);
    let mut target = aim(P);
    target.hit = Some((support, P));
    l.act(w, a, target, false, Some(Command::Use)).changed == Some(P)
}

fn mine_box(l: &mut Life, w: &mut World, a: &mut Explorer) {
    for _ in 0..80 {
        if l.act(w, a, aim(P), true, None).changed == Some(P) {
            return;
        }
    }
    panic!("expected box to break");
}

fn take_drop(l: &mut Life) -> Stack {
    assert_eq!(l.entities.len(), 1);
    let Body::Drop(s) = l.entities.pop().unwrap().body else {
        panic!()
    };
    assert!(s.is_shulker_box() && s.valid());
    s
}

#[test]
fn shulker_all_colors_faces_slots_and_half_block_clearance() {
    let mut world = World::new(77);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let mut states = std::collections::BTreeSet::new();
    world.set(P[0], P[1], P[2], Block::Dirt);
    actor.pack.items.belt[0] = Some(Stack::one(4337));
    assert!(!place_box(&mut life, &mut world, &mut actor, FACES[0]));
    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(4337)));
    world.set(P[0], P[1], P[2], Block::Air);
    for (index, id) in (4337..=4353).enumerate() {
        let stack = Stack::one(id);
        let slot = creative::search("")
            .find(|(_, s, _)| *s == stack)
            .unwrap()
            .0;
        assert!(
            creative::key(slot as usize)
                .unwrap()
                .ends_with("shulker_box")
        );
        assert!(!Stack { count: 2, ..stack }.valid());
        for face in FACES {
            actor.pack.items.belt[0] = Some(stack);
            assert!(
                place_box(&mut life, &mut world, &mut actor, face),
                "{id} {face:?}"
            );
            let block = at(&mut world, P);
            assert_eq!(block.shulker_face(), face);
            assert!(states.insert(block.state_id()));
            assert_eq!(crate::placement::pick(block), Some(stack));
            assert!(actor.pack.items.belt[0].is_none());
            let [x, y, z] = std::array::from_fn(|i| P[i] + face[i]);
            world.set(x, y, z, Block::Glass);
            command(&mut life, &mut world, &mut actor, P, Command::Use);
            assert_eq!(actor.station, Station::Closed);
            if face[1] != 0 {
                let slab = Block::from_launch_id(44).unwrap().slab().unwrap();
                for (b, clear) in [(slab.lower, face[1] < 0), (slab.upper, face[1] > 0)] {
                    world.set(x, y, z, b);
                    assert_eq!(life.open_storage(&mut world, P), clear);
                }
            }
            world.set(x, y, z, Block::Air);
            command(&mut life, &mut world, &mut actor, P, Command::Use);
            assert_eq!(actor.station, Station::Chest(P));
            assert_eq!(life.viewer_storage(&actor).unwrap().len(), 27);
            actor.pack.cursor = Some(DIAMONDS);
            command(
                &mut life,
                &mut world,
                &mut actor,
                P,
                Command::Click(Slot::Chest(26), false),
            );
            command(&mut life, &mut world, &mut actor, P, Command::Close);
            assert_eq!(life.chest(P).unwrap()[26], Some(DIAMONDS));
            actor.mode = if index % 2 == 0 {
                Mode::Survival
            } else {
                Mode::Creative
            };
            mine_box(&mut life, &mut world, &mut actor);
            let packed = take_drop(&mut life);
            assert_eq!(packed.id, id);
            assert_ne!(packed.meta, 0);
            actor.pack.items.belt[0] = Some(packed);
            assert!(
                place_box(&mut life, &mut world, &mut actor, face),
                "{id} {face:?}"
            );
            assert!(actor.pack.items.belt[0].is_none());
            assert_eq!(life.chest(P).unwrap()[26], Some(DIAMONDS));
            assert!(!life.exact_home(packed));
            *life.storage_slot(P, 26).unwrap() = None;
            mine_box(&mut life, &mut world, &mut actor);
            if actor.mode == Mode::Survival {
                assert_eq!(take_drop(&mut life), stack);
            }
            assert!(life.entities.is_empty());
            actor.mode = Mode::Survival;
            for [dx, dy, dz] in FACES {
                world.set(P[0] + dx, P[1] + dy, P[2] + dz, Block::Air);
            }
        }
    }
    assert_eq!(states.len(), 102);
}

#[test]
fn shulker_all_gestures_reject_nested_boxes_and_stale_windows() {
    let (mut w, mut l, mut a) = (World::new(77), Life::default(), Explorer::default());
    place(&mut l, &mut w, P, Block::ShulkerBox);
    command(&mut l, &mut w, &mut a, P, Command::Use);
    *l.storage_slot(P, 0).unwrap() = Some(DIAMONDS);
    for id in 4337..=4353 {
        let s = Stack::one(id);
        a.pack.items.belt[0] = Some(s);
        for cmd in [
            Command::QuickMove(Slot::Belt(0)),
            Command::MoveStack(Slot::Belt(0), Slot::Chest(1)),
            Command::SwapBelt(Slot::Chest(0), 0),
            Command::MoveStack(Slot::Chest(0), Slot::Belt(0)),
        ] {
            command(&mut l, &mut w, &mut a, P, cmd);
            assert_eq!(a.pack.items.belt[0], Some(s));
        }
        a.pack.cursor = a.pack.items.belt[0].take();
        let mut spread = Spread::default();
        assert!(spread.visit(Slot::Chest(1), s, None));
        for cmd in [
            Command::Click(Slot::Chest(0), false),
            Command::Click(Slot::Chest(1), true),
            Command::Spread(spread),
        ] {
            command(&mut l, &mut w, &mut a, P, cmd);
            assert_eq!(a.pack.cursor, Some(s));
        }
        a.pack.cursor = None;
        assert_eq!(l.chest(P).unwrap()[0], Some(DIAMONDS));
        assert!(l.chest(P).unwrap()[1..].iter().all(Option::is_none));
    }
    l.change(&mut w, P, Block::Air);
    l.change(&mut w, P, Block::ShulkerBox);
    command(
        &mut l,
        &mut w,
        &mut a,
        P,
        Command::Click(Slot::Chest(0), false),
    );
    assert_eq!(a.station, Station::Closed);
    assert_eq!(a.pack.cursor, None);
    assert_eq!(l.entities.len(), 1);
}

#[test]
fn shulker_dye_wash_reload_transport_and_reject_ticket_replay() {
    let mut grid = CraftGrid::default();
    for (i, id) in [(0, 683), (3, 54), (6, 683)] {
        grid.slots[i] = Some(Stack::one(id));
    }
    assert_eq!(grid.result(false), None);
    assert_eq!(grid.result(true), Some(Stack::one(4337)));
    let (mut w, mut l, mut a) = (World::new(77), Life::default(), Explorer::default());
    place(&mut l, &mut w, P, Block::ShulkerBox);
    *l.storage_slot(P, 4).unwrap() = Some(DIAMONDS);
    reload(&mut l, &mut w);
    mine_box(&mut l, &mut w, &mut a);
    let packed = take_drop(&mut l);
    for id in 4337..=4353 {
        for meta in 0..16 {
            let mut recipe = CraftGrid::default();
            recipe.slots[0] = Some(Stack { id, ..packed });
            recipe.slots[4] = Stack::dye(meta);
            let colored = 4353 - u16::from(meta);
            assert_eq!(
                recipe.result(false),
                (id != colored).then_some(Stack {
                    id: colored,
                    ..packed
                })
            );
            if id == colored {
                let before = recipe.slots;
                assert_eq!(recipe.collect(false, &mut a.pack.items), None);
                assert_eq!(recipe.slots, before);
            }
            recipe.slots[1] = Some(Stack::one(683));
            assert_eq!(recipe.result(false), None);
        }
    }
    a.mode = Mode::Creative;
    a.pack.items.belt[0] = Some(Stack { id: 4353, ..packed });
    place(&mut l, &mut w, Q, Block::CauldronTwo);
    command(&mut l, &mut w, &mut a, Q, Command::Use);
    assert_eq!(at(&mut w, Q), Block::CauldronOne);
    assert_eq!(a.pack.items.belt[0], Some(packed));
    reload(&mut l, &mut w);
    let mut nether = Life::default();
    let mut nw = World::with_generator(77, Generator::Nether);
    place(&mut nether, &mut nw, P, Block::ShulkerBox);
    *nether.storage_slot(P, 4).unwrap() = Some(Stack::one(265));
    nether.change(&mut nw, P, Block::Air);
    let other = take_drop(&mut nether);
    assert_eq!(other.meta >> 2, packed.meta >> 2);
    assert_ne!(other.meta, packed.meta);
    nether.drop_stack(center(P), other);
    let valid = |l: &Life, n: &Life, a: &Explorer| {
        Life::valid_apiaries([(Dimension::Overworld, l), (Dimension::Nether, n)], [a])
    };
    assert!(valid(&l, &nether, &a));
    a.pack.cursor = Some(packed);
    assert!(!valid(&l, &nether, &a));
    assert!(
        Spread::CREATIVE_FILL
            .placement(Slot::Bag(0), packed, None)
            .is_none()
    );
    a.pack.cursor = None;
    a.ender[8] = a.pack.items.belt[0].take();
    a.journey.dimension = Dimension::Nether;
    assert!(!valid(&l, &nether, &a));
    nether.bring_homes(l.take_homes(&a));
    assert!(valid(&l, &nether, &a));
    assert!(!l.exact_home(packed));
    a.journey.dimension = Dimension::Overworld;
    l.bring_homes(nether.take_homes(&a));
    a.pack.items.belt[0] = a.ender[8].take();
    assert!(place_box(&mut l, &mut w, &mut a, FACES[0]));
    assert_eq!(l.chest(P).unwrap()[4], Some(DIAMONDS));
    assert!(valid(&l, &nether, &a));
    a.pack.items.belt[0] = Some(packed);
    assert!(!valid(&l, &nether, &a));
    assert!(!l.exact_home(packed));
    // A stale serial must not let a second persona claim a later parcel.
    mine_box(&mut l, &mut w, &mut a);
    let fresh = take_drop(&mut l);
    assert_ne!(fresh.meta, packed.meta);
    let mut second = Explorer::default();
    second.pack.items.belt[0] = Some(fresh);
    assert!(!place_box(&mut l, &mut w, &mut a, FACES[0]));
    assert!(place_box(&mut l, &mut w, &mut second, FACES[0]));
    assert_eq!(l.chest(P).unwrap()[4], Some(DIAMONDS));
    for meta in [1, 2, 3, 7, 1 << 53, u64::MAX] {
        assert!(!Stack { meta, ..packed }.valid());
    }
}

#[test]
fn shulker_explosion_dispenser_and_piston_reissue_only_once() {
    let (mut w, mut l) = (World::new(77), Life::default());
    let block = Block::GreenShulkerBox;
    w.set(Q[0], Q[1], Q[2], Block::Air);
    w.set(Q[0], Q[1] - 1, Q[2], Block::Air);
    place(&mut l, &mut w, P, block);
    *l.storage_slot(P, 26).unwrap() = Some(DIAMONDS);
    w.set(P[0], P[1], P[2], Block::Air);
    l.apply_blast(
        &mut w,
        rustcraft_voxel::machines::Blast {
            at: P,
            center: P.map(|n| n as f32 + 0.5),
            power: 4.,
            broken: [(P, block)].into(),
            ..Default::default()
        },
    );
    l.reconcile_cell(&mut w, P);
    let packed = take_drop(&mut l);
    place(&mut l, &mut w, P, Block::Dispenser);
    let lever = [P[0] - 1, P[1], P[2]];
    place(&mut l, &mut w, lever, Block::Lever);
    assert!(
        l.machines
            .load_dispenser(&mut w, P, packed.id, packed.meta, 1)
    );
    reload(&mut l, &mut w);
    assert!(l.machines.interact(&mut w, lever, 0));
    for tick in 1..=8 {
        l.time = tick;
        l.step_machines(&mut w, &[center(P)]);
    }
    assert_eq!(at(&mut w, Q), Block::GreenShulkerBoxEast);
    assert_eq!(l.chest(Q).unwrap()[26], Some(DIAMONDS));
    assert!(!l.exact_home(packed));
    assert_eq!(l.machines.stored_stacks().next(), None);
    w.set(Q[0], Q[1], Q[2], Block::PistonHeadEast);
    l.displaced_harvest(&mut w, Q, Block::GreenShulkerBoxEast, [1, 0, 0]);
    l.reconcile_cell(&mut w, Q);
    let next = take_drop(&mut l);
    assert_eq!(next.id, packed.id);
    assert_ne!(next.meta, packed.meta);
    assert!(l.exact_home(next));
    assert!(!l.exact_home(packed));
}

#[test]
fn shulker_destroyed_drop_spills_once_alongside_hopper_pickups() {
    let (mut w, mut l) = (World::new(77), Life::default());
    place(&mut l, &mut w, P, Block::BlueShulkerBox);
    *l.storage_slot(P, 6).unwrap() = Some(DIAMONDS);
    l.change(&mut w, P, Block::Air);
    l.entities[0].health = 0;
    place(&mut l, &mut w, Q, Block::Hopper);
    // The standard drop height (+0.3) lies below the hopper intake.
    l.drop_stack(Q.map(|x| x as f32 + 0.5), Stack::one(265));
    for _ in 0..3 {
        l.tick(&mut w, &[center(P)]);
    }
    assert_eq!(l.hopper(Q).unwrap()[0], Some(Stack::one(265)));
    assert_eq!(drops(&l, 264), [DIAMONDS]);
    assert!(Life::valid_apiaries([(Dimension::Overworld, &l)], []));
}

#[test]
fn shulker_observers_see_only_first_open_and_last_close() {
    let (mut l, mut w) = (Life::default(), World::new(77));
    let (mut a, mut b) = (Explorer::default(), Explorer::default());
    let lever = [P[0] - 1, P[1], P[2]];
    for id in 4337..=4353 {
        let block = Block::from_launch_id(id).unwrap();
        place(&mut l, &mut w, P, block);
        w.set(P[0], P[1] + 1, P[2], Block::Air);
        if id == 4337 {
            place(&mut l, &mut w, lever, Block::Lever);
            l.machines.edit(&mut w, lever, [1., 0., 0.], [1, 0, 0]);
            assert!(l.machines.interact(&mut w, lever, 0));
            place(&mut l, &mut w, Q, Block::Observer);
            l.machines.edit(&mut w, Q, [-1., 0., 0.], [0, -1, 0]);
        }
        let pulse = |l: &mut Life, w: &mut World| {
            std::array::from_fn::<_, 6, _>(|_| {
                l.time += 1;
                l.step_machines(w, &[]);
                l.machines.signal(Q)
            })
        };
        pulse(&mut l, &mut w);
        assert_eq!(l.machines.adjacent(&mut w, Q), 15, "{id}");
        w.set(P[0], P[1] + 1, P[2], Block::Stone);
        command(&mut l, &mut w, &mut a, P, Command::Use);
        assert_eq!(a.station, Station::Closed);
        assert_eq!(pulse(&mut l, &mut w), [0; 6]);
        assert_eq!(l.machines.adjacent(&mut w, Q), 15);
        w.set(P[0], P[1] + 1, P[2], Block::Air);
        for (actor, expected) in [(&mut a, [0, 0, 15, 15, 0, 0]), (&mut b, [0; 6])] {
            command(&mut l, &mut w, actor, P, Command::Use);
            assert_eq!(actor.station, Station::Chest(P));
            assert!(l.validate_station(&mut w, actor, aim(P).feet));
            assert_eq!(pulse(&mut l, &mut w), expected);
            assert_eq!(l.machines.signal(P), 0);
            assert_eq!(l.machines.adjacent(&mut w, Q), 0);
        }
        l.close(&mut a, aim(P).feet);
        assert_eq!(pulse(&mut l, &mut w), [0; 6]);
        assert_eq!(l.machines.adjacent(&mut w, Q), 0);
        l.depart(&mut b, aim(P).feet);
        assert_eq!(pulse(&mut l, &mut w), [0, 0, 15, 15, 0, 0]);
        assert_eq!(l.machines.adjacent(&mut w, Q), 15);
    }
}

#[test]
fn stale_window_cannot_close_a_new_shulker_or_hold_it_open_across_reload() {
    let (mut l, mut w) = (Life::default(), World::new(77));
    let (mut stale, mut current) = (Explorer::default(), Explorer::default());
    let lever = [P[0] - 1, P[1], P[2]];
    place(&mut l, &mut w, P, Block::ShulkerBox);
    w.set(P[0], P[1] + 1, P[2], Block::Air);
    place(&mut l, &mut w, lever, Block::Lever);
    l.machines.edit(&mut w, lever, [1., 0., 0.], [1, 0, 0]);
    assert!(l.machines.interact(&mut w, lever, 0));
    l.time += 1;
    l.step_machines(&mut w, &[]);
    assert_eq!(l.machines.adjacent(&mut w, Q), 15);
    command(&mut l, &mut w, &mut stale, P, Command::Use);
    assert_eq!(stale.station, Station::Chest(P));
    assert_eq!(l.machines.adjacent(&mut w, Q), 0);
    place(&mut l, &mut w, P, Block::BlueShulkerBox);
    assert_eq!(l.machines.adjacent(&mut w, Q), 15);
    command(&mut l, &mut w, &mut current, P, Command::Use);
    assert!(!l.validate_station(&mut w, &mut stale, aim(P).feet));
    assert_eq!(l.machines.adjacent(&mut w, Q), 0);
    reload(&mut l, &mut w);
    assert_eq!(l.machines.adjacent(&mut w, Q), 15);
}

#[test]
fn a_wire_still_climbs_an_open_shulker_but_cannot_feed_back_down() {
    for uphill in [false, true] {
        let (mut l, mut w, mut a) = (Life::default(), World::new(77), Explorer::default());
        let high = [15, 116, 4];
        let lever = if uphill { [17, 115, 4] } else { [14, 116, 4] };
        place(&mut l, &mut w, P, Block::ShulkerBoxSouth);
        w.set(15, 115, 5, Block::Air);
        w.set(16, 116, 4, Block::Air);
        place(&mut l, &mut w, Q, Block::RedstoneWire);
        assert!(l.change(&mut w, high, Block::RedstoneWire));
        l.machines.edit(&mut w, high, [1., 0., 0.], [0, -1, 0]);
        place(&mut l, &mut w, lever, Block::Lever);
        l.machines.tick(&mut w, 0);
        command(&mut l, &mut w, &mut a, P, Command::Use);
        assert_eq!(a.station, Station::Chest(P));
        let (source, other) = if uphill { (Q, high) } else { (high, Q) };
        assert!(l.machines.interact(&mut w, lever, 1));
        l.machines.tick(&mut w, 1);
        assert_eq!(l.machines.signal(source), 15);
        assert_eq!(l.machines.signal(other), if uphill { 14 } else { 0 });
        assert_eq!(
            rustcraft_voxel::shape::wire_faces(Q, |p| at(&mut w, p)).count(),
            1
        );
        l.close(&mut a, aim(P).feet);
        l.machines.tick(&mut w, 2);
        assert_eq!(l.machines.signal(other), if uphill { 14 } else { 0 });
        l.machines.neighbor_change(other);
        l.machines.tick(&mut w, 3);
        assert_eq!(l.machines.signal(other), 14);
    }
}
