use super::*;
use crate::{CraftGrid, placement, travel::Dimension};
use rustcraft_voxel::BellMount::*;

const P: Cell = [15, 116, 0];
const AIM: Aim = Aim {
    feet: [15.5, 115., 3.5],
    direction: [0., 0., -1.],
    slot: 0,
    hit: Some((P, [15, 116, 1])),
    can_place: false,
};

fn setup(b: Block) -> (Life, World, Explorer) {
    let mut w = World::new(33);
    let mut l = Life::default();
    w.set(15, 115, 0, Block::Stone);
    assert!(l.change(&mut w, P, b));
    l.machines.edit(&mut w, P, AIM.direction, [0, -1, 0]);
    (l, w, Explorer::default())
}

fn reload(l: &mut Life, w: &mut World) {
    let mut raw = vec![];
    w.snapshot().write_to(&mut raw).unwrap();
    *w = World::from_bytes(&raw).unwrap();
    *l = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
    l.check_storage(w);
}

#[test]
fn all_village_poses_have_one_portable_stack_and_mixed_slab_recipes() {
    let mut total = 0;
    for &b in Block::ALL
        .iter()
        .filter(|s| matches!(s.launch_id(), 4288..=4290))
    {
        let stack = Stack::one(b.launch_id());
        assert_eq!(
            rustcraft_voxel::lighting::opacity(b),
            if stack.id == 4290 { 15 } else { 0 }
        );
        let shape = rustcraft_voxel::shape::at(b, [Block::Air; 4], true);
        assert!(
            shape.parts().len() >= 4
                || b.bell_state().is_some_and(|(_, mount, _)| mount != Floor)
                    && shape.parts().len() == 3
        );
        if let Some(level) = b.compost_level() {
            assert_eq!(
                shape.parts()[0].max[1],
                [2, 3, 5, 7, 9, 11, 13, 15, 15][level as usize]
            );
        }
        assert_eq!(placement::pick(b), Some(stack));
        assert_eq!(
            placement::block(stack),
            Block::from_launch_id(b.launch_id())
        );
        assert_eq!(
            crate::mining::harvest_state(b, 0, false, true)
                .unwrap()
                .drop,
            Some(stack)
        );
        assert!(stack.valid());
        assert!(!Stack { meta: 1, ..stack }.valid());
        total += 1;
    }
    assert_eq!(total, 57);
    for (id, tool, hand, quick, fuel) in [
        (4288, 270, 150, 75, 0),
        (4289, 271, 18, 9, 300),
        (4290, 271, 75, 38, 300),
    ] {
        assert_eq!(crate::harvest(id, 0, false, true).unwrap().ticks, hand);
        assert_eq!(crate::harvest(id, tool, false, true).unwrap().ticks, quick);
        assert_eq!(Stack::one(id).fuel_ticks(), fuel);
    }
    let mut grid = CraftGrid::default();
    for (i, slot) in [0, 2, 3, 5, 6, 7, 8].into_iter().enumerate() {
        grid.slots[slot] = Some(Stack {
            meta: i as u64,
            ..Stack::one(138)
        });
    }
    assert_eq!(grid.result(true), Some(Stack::one(4289)));
    grid.slots[0] = Some(Stack::one(44));
    assert_eq!(grid.result(true), None);
    grid = CraftGrid::default();
    for i in [0, 1, 2, 7] {
        grid.slots[i] = Some(Stack {
            meta: i as u64,
            ..Stack::one(138)
        });
    }
    grid.slots[4] = Some(Stack::one(47));
    assert_eq!(grid.result(true), Some(Stack::one(4290)));
    grid = CraftGrid::default();
    for (i, id) in [340, 601, 288].into_iter().enumerate() {
        grid.slots[i] = Some(Stack::one(id));
    }
    assert_eq!(grid.result(true), Some(book(0)));
}

#[test]
fn bell_mounts_strikes_and_redstone_edges() {
    let (mut l, mut w, mut a) = setup(Block::Bell);
    for (d, valid) in [
        ([15, 117, 0], false),
        ([16, 116, 0], false),
        ([15, 116, 1], true),
    ] {
        let before = l.notes.len();
        l.act(
            &mut w,
            &mut a,
            Aim {
                hit: Some((P, d)),
                ..AIM
            },
            false,
            Some(Command::Use),
        );
        assert_eq!(l.notes.len(), before + usize::from(valid));
    }
    assert_eq!(l.notes.last().unwrap().instrument, Instrument::Chime);
    projectile(
        &mut l.notes,
        0,
        &mut w,
        P,
        [15.5, 116.9, 0.7],
        AIM.direction,
    );
    assert_eq!(l.notes.len(), 1);
    projectile(
        &mut l.notes,
        0,
        &mut w,
        P,
        [15.5, 116.6, 0.7],
        AIM.direction,
    );
    assert_eq!(l.notes.len(), 2);
    let switch = [16, 116, 0];
    w.set(16, 115, 0, Block::Stone);
    w.set(16, 116, 0, Block::Lever);
    l.machines.edit(&mut w, switch, AIM.direction, [0, -1, 0]);
    for (time, powered, count) in [(1, true, 3), (2, true, 3), (3, false, 3), (4, true, 4)] {
        if time != 2 {
            assert!(l.machines.interact(&mut w, switch, time));
        }
        l.time = time;
        l.step_machines(&mut w, &[AIM.feet]);
        assert_eq!(at(&mut w, P), Block::bell(0, Floor, powered));
        assert_eq!(l.notes.len(), count);
    }
    reload(&mut l, &mut w);
    assert!(l.notes.is_empty());
    assert_eq!(at(&mut w, P), Block::bell(0, Floor, true));
}

#[test]
fn wall_pair_downgrades_then_drops_on_support_loss() {
    let (mut l, mut w, _) = setup(Block::Bell);
    w.set(15, 116, 0, Block::Air);
    for (p, mount) in [
        ([15, 115, 0], Floor),
        ([15, 117, 0], Ceiling),
        ([16, 116, 0], SingleWall),
        ([14, 116, 0], DoubleWall),
    ] {
        w.set(p[0], p[1], p[2], Block::Stone);
        let (placed, _) =
            placement::prepare(&mut w, Block::Bell, (p, P), AIM.direction, [0.5; 3]).unwrap();
        assert_eq!(placed.bell_state().unwrap().1, mount);
        if mount == DoubleWall {
            assert!(l.change(&mut w, P, placed));
        }
    }
    assert!(l.change(&mut w, [14, 116, 0], Block::Air));
    l.environment.tick(&mut w, 1, &[AIM.feet]);
    assert_eq!(at(&mut w, P), Block::bell(1, SingleWall, false));
    assert!(l.change(&mut w, [16, 116, 0], Block::Air));
    l.environment.tick(&mut w, 2, &[AIM.feet]);
    assert_eq!(at(&mut w, P), Block::Air);
    assert_eq!(l.environment.detached, vec![(P, Stack::one(4288))]);
}

#[test]
fn compost_rejects_golden_dandelions_without_spending_items_or_rolling() {
    let (mut life, mut world, mut actor) = setup(Block::Composter);
    let flower = Stack {
        id: 250,
        meta: 4,
        count: 2,
    };
    actor.pack.items.belt[0] = Some(flower);
    life.act(&mut world, &mut actor, AIM, false, Some(Command::Use));
    assert_eq!(actor.pack.items.belt[0], Some(flower));
    assert_eq!(at(&mut world, P), Block::Composter);
    assert_eq!(life.compost_roll, 0);
    assert!(!life.fill_compost(&mut world, P, flower));
}

#[test]
fn compost_uses_the_plant_variant_and_spends_only_accepted_stacks() {
    for (id, meta, expected) in [
        (657, 0, Some(30)),  // sweet berries
        (4279, 0, Some(30)), // kelp
        (4282, 0, Some(30)), // seagrass
        (4278, 0, Some(50)), // glow lichen
        (658, 0, Some(65)),  // cocoa beans
        (659, 0, Some(65)),  // potato
        (4256, 0, Some(65)), // carved pumpkin
        (4281, 0, Some(65)), // sea pickle
        (4303, 0, Some(65)), // mushroom stem
        (4304, 0, Some(65)), // shelf mushroom
        (4305, 0, Some(65)), // closed eyeblossom
        (4306, 0, Some(65)), // open eyeblossom
        (660, 0, Some(85)),  // baked potato
        (661, 0, None),      // poisonous potato
        (250, 3, Some(65)),  // cornflower
        (250, 5, Some(65)),  // lily of the valley
    ] {
        let item = Stack { id, meta, count: 1 };
        assert!(item.valid());
        assert_eq!(chance(item), expected, "{item:?}");
        let (mut life, mut world, mut actor) = setup(Block::Composter);
        actor.pack.items.belt[0] = Some(item);
        life.act(&mut world, &mut actor, AIM, false, Some(Command::Use));
        assert_eq!(actor.pack.items.belt[0], expected.is_none().then_some(item));
        assert_eq!(
            at(&mut world, P),
            Block::composter(u8::from(expected.is_some()))
        );
    }
}

#[test]
fn compost_waits_a_second_consumes_failures_and_yields_once() {
    let (mut l, mut w, mut a) = setup(Block::Composter);
    for (id, rate) in [
        (295, Some(30)),
        (684, Some(30)),
        (687, Some(30)),
        (688, Some(30)),
        (685, Some(65)),
        (4369, Some(85)),
        (4370, Some(85)),
        (360, Some(50)),
        (296, Some(65)),
        (297, Some(85)),
        (354, Some(100)),
        (720, Some(100)),
        (280, None),
    ] {
        assert_eq!(chance(Stack::one(id)), rate);
    }
    assert!(!l.fill_compost(&mut w, P, Stack::one(280)));
    assert!(l.fill_compost(&mut w, P, Stack::one(295)));
    assert_eq!(at(&mut w, P), Block::composter(1));
    a.pack.items.belt[0] = Some(Stack {
        count: 64,
        ..Stack::one(295)
    });
    let mut failed = false;
    while at(&mut w, P).compost_level().unwrap() < 7 {
        let before = at(&mut w, P);
        let n = a.pack.items.belt[0].unwrap().count;
        l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
        assert_eq!(a.pack.items.belt[0].unwrap().count, n - 1);
        failed |= before == at(&mut w, P);
    }
    assert!(failed);
    assert!(!l.fill_compost(&mut w, P, Stack::one(354)));
    l.environment.tick(&mut w, 10, &[AIM.feet]);
    reload(&mut l, &mut w);
    l.environment.tick(&mut w, 19, &[AIM.feet]);
    assert_eq!(l.village_signal(P, at(&mut w, P)), Some(7));
    assert_eq!(
        crate::mining::extra_drop(at(&mut w, P), 0, crate::mining::HarvestRoll::new(0, 0, P)),
        None
    );
    l.environment.tick(&mut w, 20, &[AIM.feet]);
    assert_eq!(l.village_signal(P, at(&mut w, P)), Some(8));
    assert_eq!(
        crate::mining::extra_drop(at(&mut w, P), 0, crate::mining::HarvestRoll::new(0, 0, P)),
        Some(BONE_MEAL)
    );
    a.pack.items.belt[0] = None;
    for _ in 0..2 {
        l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    }
    assert_eq!(at(&mut w, P), Block::Composter);
    assert_eq!(
        l.entities
            .iter()
            .filter(|e| matches!(e.body,Body::Drop(s) if s==BONE_MEAL))
            .count(),
        1
    );
}

fn write(expected: u64, revision: u32, page: u8, value: char) -> Command {
    let mut text = ['\0'; 32];
    text[0] = value;
    Command::WriteBook {
        slot: 0,
        expected,
        revision,
        page,
        text,
    }
}

fn view(l: &Life, a: &Explorer) -> BookView {
    let mut player = Player::new(33);
    player.feet = AIM.feet;
    l.book_view(a, &player)
}

#[test]
fn shared_reading_guarded_editing_pulse_and_custody() {
    let (mut l, mut w, mut a) = setup(Block::Lectern);
    a.owner = 7;
    a.pack.items.belt[0] = Some(book(0));
    l.act(&mut w, &mut a, AIM, false, Some(write(0, 0, 0, 'A')));
    let id = a.pack.items.belt[0].unwrap().meta;
    assert_ne!(id, 0);
    for (rev, index, value) in [
        (1, 1, 'B'),
        (2, 2, 'C'),
        (1, 1, 'X'),
        (3, 4, 'Y'),
        (3, 0, '\n'),
    ] {
        l.act(
            &mut w,
            &mut a,
            AIM,
            false,
            Some(write(id, rev, index, value)),
        );
    }
    a.owner = 8;
    l.act(&mut w, &mut a, AIM, false, Some(write(id, 3, 0, 'Z')));
    let held = view(&l, &a).held.unwrap();
    assert!(!held.editable);
    assert_eq!(held.pages, ["A", "B", "C"]);
    assert_eq!(held.revision, 3);
    a.owner = 7;
    l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    assert!(a.pack.items.belt[0].is_none());
    assert_eq!(l.village_signal(P, at(&mut w, P)), Some(1));
    let mut reader = Explorer {
        owner: 8,
        ..Default::default()
    };
    let expected = view(&l, &reader).visible[0].ticket;
    let turn = |from, to| Command::TurnPage {
        at: P,
        expected,
        from,
        to,
    };
    let far = Aim {
        feet: [0.; 3],
        ..AIM
    };
    for (aim, cmd) in [
        (far, turn(0, 1)),
        (AIM, turn(0, 2)),
        (AIM, turn(1, 2)),
        (AIM, Command::TakeBook { at: P, expected: 0 }),
    ] {
        l.act(&mut w, &mut reader, aim, false, Some(cmd));
        assert_eq!(l.village_signal(P, at(&mut w, P)), Some(1));
    }
    l.act(&mut w, &mut reader, AIM, false, Some(turn(0, 1)));
    assert_eq!(l.village_signal(P, at(&mut w, P)), Some(8));
    assert_eq!(l.machines.signal(P), 15);
    assert_eq!(at(&mut w, P), Block::lectern(0, true, true));
    reload(&mut l, &mut w);
    assert_eq!(view(&l, &a).visible[0].text, "B");
    assert!(Life::valid_books(
        [(Dimension::Overworld, &l)],
        [&a, &reader]
    ));
    for t in 1..=2 {
        l.machines.tick(&mut w, t);
        assert_eq!(at(&mut w, P), Block::lectern(0, true, t == 1));
    }
    l.time = 3;
    l.act(&mut w, &mut reader, AIM, false, Some(turn(1, 2)));
    assert_eq!(l.village_signal(P, at(&mut w, P)), Some(15));
    l.act(
        &mut w,
        &mut a,
        AIM,
        false,
        Some(Command::TakeBook { at: P, expected }),
    );
    assert_eq!(l.village_signal(P, at(&mut w, P)), Some(0));
    assert_eq!(a.pack.items.belt[0], Some(book(id)));
    assert!(Life::valid_books([(Dimension::Overworld, &l)], [&a]));
    reader.pack.items.belt[1] = Some(book(id));
    assert!(!Life::valid_books(
        [(Dimension::Overworld, &l)],
        [&a, &reader]
    ));
    reader.pack.items.belt[1] = None;
    l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    l.act(
        &mut w,
        &mut reader,
        AIM,
        false,
        Some(Command::TakeBook { at: P, expected }),
    );
    assert_ne!(view(&l, &reader).visible[0].ticket, expected);
    l.change(&mut w, P, Block::Air);
    l.reconcile_cell(&mut w, P);
    assert_eq!(
        l.entities
            .iter()
            .filter(|e| matches!(e.body,Body::Drop(s) if s==book(id)))
            .count(),
        1
    );
    assert!(Life::valid_books([(Dimension::Overworld, &l)], [&a]));
}

#[test]
fn invalid_books_and_cross_dimension_ownership() {
    let (mut l, mut w, mut a) = setup(Block::Lectern);
    for s in [Stack::one(340), book(3), book(4)] {
        a.pack.items.belt[0] = Some(s);
        l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
        assert_eq!(at(&mut w, P), Block::Lectern);
        assert_eq!(a.pack.items.belt[0], Some(s));
    }
    assert!(!book(3).valid());
    assert!(!book(1 << 53).valid());
    a.pack.items.belt[0] = Some(book(0));
    l.act(&mut w, &mut a, AIM, false, Some(write(0, 0, 0, 'X')));
    let mut nether = Life::default();
    nether.bring_homes(l.take_homes(&a));
    a.journey.dimension = Dimension::Nether;
    assert!(Life::valid_books(
        [(Dimension::Overworld, &l), (Dimension::Nether, &nether)],
        [&a]
    ));
    assert_eq!(view(&nether, &a).held.unwrap().pages, ["X"]);
}

#[test]
fn an_authored_book_moves_with_a_packed_ender_chest_box_and_expires_with_it() {
    let (mut l, mut w, mut a) = setup(Block::ShulkerBox);
    a.pack.items.belt[0] = Some(book(0));
    l.act(&mut w, &mut a, AIM, false, Some(write(0, 0, 0, 'X')));
    let authored = a.pack.items.belt[0].take().unwrap();
    assert_ne!(authored.meta, 0);
    a.ender[3] = Some(authored);
    assert!(Life::valid_books([(Dimension::Overworld, &l)], [&a]));
    l.environment.chests.entry(P).or_insert([None; 27])[8] = a.ender[3].take();
    assert!(l.change(&mut w, P, Block::Air));
    let packed = l
        .entities
        .iter()
        .find_map(|e| match e.body {
            Body::Drop(s) if s.is_shulker_box() => Some(s),
            _ => None,
        })
        .unwrap();
    l.entities.clear();
    a.ender[3] = Some(packed);
    let mut n = Life::default();
    n.bring_homes(l.take_homes(&a));
    a.journey.dimension = Dimension::Nether;
    let layers = [(Dimension::Overworld, &l), (Dimension::Nether, &n)];
    assert!(Life::valid_books(layers, [&a]));
    assert!(Life::valid_apiaries(layers, [&a]));
    n.discard_home(a.ender[3].take().unwrap());
    assert!(Life::valid_books(
        [(Dimension::Overworld, &l), (Dimension::Nether, &n)],
        [&a]
    ));
}

#[test]
fn nested_library_and_loaded_gear_have_one_owner_after_travel_and_two_restarts() {
    let (mut home, mut world, mut offline) = setup(Block::ShulkerBox);
    offline.owner = u64::MAX - 16;
    offline.pack.items.belt[0] = Some(book(0));
    home.act(
        &mut world,
        &mut offline,
        AIM,
        false,
        Some(write(0, 0, 0, 'Ω')),
    );
    let authored = offline.pack.items.belt[0].take().unwrap();
    let tag = home
        .library
        .engrave(&world, Stack::one(421), TagName::new("Honey").unwrap())
        .unwrap();
    let bucket = crate::fish::Fish::Cod.bucket(1).unwrap();
    let specimen = home
        .library
        .seal_pond(&world, bucket, TagName::new("Minnow").unwrap())
        .unwrap();
    let mut bow = Stack {
        meta: 464 | (23 << 13) | (3 << 58),
        ..Stack::one(532)
    };
    bow.load_arrow(Stack::one(crate::alchemy::SPECTRAL));
    let expected = [authored, tag, specimen, bow, Stack::ominous_banner()];
    assert!(expected.iter().all(|s| s.valid()));
    assert!(bow.meta > (1 << 53) && expected[4].meta > (1 << 53));
    for (i, stack) in (0u8..).zip(expected) {
        *home.storage_slot(P, i).unwrap() = Some(stack);
    }
    assert!(home.change(&mut world, P, Block::Air));
    let Body::Drop(packed) = home.entities.pop().unwrap().body else {
        panic!("expected a packed box");
    };
    offline.ender[3] = Some(packed);
    let mut away = Life::default();
    let audit = |l: &Life, n: &Life, player: &Explorer| {
        Life::check_custody(
            [(Dimension::Overworld, l), (Dimension::Nether, n)].into_iter(),
            [player].into_iter(),
        )
    };
    audit(&home, &away, &offline).unwrap();
    away.bring_homes(home.take_homes(&offline));
    offline.journey.teleported(Dimension::Nether);
    for _ in 0..2 {
        let bytes = serde_json::to_vec(&(&home, &away, &offline)).unwrap();
        (home, away, offline) = serde_json::from_slice(&bytes).unwrap();
        audit(&home, &away, &offline).unwrap();
        assert_eq!(offline.owner, u64::MAX - 16);
        assert_eq!(away.library.books[&authored.meta].pages, ["Ω"]);
        assert_eq!(away.library.tag_name(tag), Some("Honey"));
        assert_eq!(
            away.library.pond(specimen).unwrap().name.to_string(),
            "Minnow"
        );
        assert_eq!(away.library.pond(specimen).unwrap().bucket, bucket);
        let slots = &away.shulkers.packed[&packed.meta];
        assert_eq!(slots[..5], expected.map(Some));
        assert_eq!(
            slots[3].unwrap().loaded_arrow(),
            Some(Stack::one(crate::alchemy::SPECTRAL))
        );
        for stolen in [authored, tag, specimen, packed] {
            offline.pack.cursor = Some(stolen);
            assert!(audit(&home, &away, &offline).is_err());
            offline.pack.cursor = None;
        }
    }
    home.bring_homes(away.take_homes(&offline));
    offline.journey.teleported(Dimension::Overworld);
    audit(&home, &away, &offline).unwrap();
    assert_eq!(home.shulkers.packed[&packed.meta][..5], expected.map(Some));
    home.discard_home(offline.ender[3].take().unwrap());
    audit(&home, &away, &offline).unwrap();
    assert!(home.library.pond(specimen).is_none());
    assert!(home.library.tag_name(tag).is_none());
    assert!(!home.library.books.contains_key(&authored.meta));
}

#[test]
fn blank_lecterns_and_malformed_books_do_not_bypass_page_limits() {
    let (mut l, mut w, mut a) = setup(Block::Lectern);
    a.pack.items.belt[0] = Some(book(0));
    let mut malformed = write(0, 0, 0, '\0');
    if let Command::WriteBook { ref mut text, .. } = malformed {
        text[2] = 'X';
    }
    for cmd in [malformed, write(0, 0, 100, 'Y')] {
        l.act(&mut w, &mut a, AIM, false, Some(cmd));
        assert_eq!(a.pack.items.belt[0], Some(book(0)));
    }
    l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    assert_eq!(l.village_signal(P, at(&mut w, P)), Some(15));
    let mut client = view(&l, &a);
    assert!(client.valid());
    let expected = client.visible[0].ticket;
    client.visible[0].pages = 0;
    assert!(!client.valid());
    l.act(
        &mut w,
        &mut a,
        AIM,
        false,
        Some(Command::TakeBook { at: P, expected }),
    );
    l.act(&mut w, &mut a, AIM, false, Some(write(0, 0, 0, 'Z')));
    let id = a.pack.items.belt[0].unwrap().meta;
    assert!(Life::valid_books([(Dimension::Overworld, &l)], [&a]));
    l.library
        .books
        .get_mut(&id)
        .unwrap()
        .pages
        .push("z".repeat(33));
    assert!(!Life::valid_books([(Dimension::Overworld, &l)], [&a]));
    assert!(!view(&l, &a).valid());
}
