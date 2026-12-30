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
        &mut l.bells,
        &mut l.notes,
        0,
        &mut w,
        P,
        [15.5, 116.9, 0.7],
        AIM.direction,
    );
    assert_eq!(l.notes.len(), 1);
    projectile(
        &mut l.bells,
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
        (4173, 0, Some(85)), // straw bed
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

#[test]
fn signing_checks_the_live_author_and_revision_and_survives_a_lectern() {
    let (mut l, mut w, mut a) = setup(Block::Lectern);
    a.owner = 7;
    a.set_book_author(" Rowan ");
    a.pack.items.belt[0] = Some(book(0));
    l.act(&mut w, &mut a, AIM, false, Some(write(0, 0, 0, 'A')));
    let draft = a.pack.items.belt[0].unwrap();
    let id = draft.meta;
    let sign = |revision, title| Command::SignBook {
        slot: 0,
        expected: id,
        revision,
        title,
    };
    let mut title = ['\0'; 15];
    title[..4].copy_from_slice(&[' ', 'L', 'o', 'g']);
    let mut gap = title;
    gap[2] = '\0';
    for (owner, cmd) in [
        (8, sign(1, title)),
        (7, sign(0, title)),
        (7, sign(1, [' '; 15])),
        (7, sign(1, gap)),
        (7, sign(1, ['😄'; 15])),
    ] {
        a.owner = owner;
        l.act(&mut w, &mut a, AIM, false, Some(cmd));
        assert_eq!(a.pack.items.belt[0], Some(draft));
    }
    l.act(&mut w, &mut a, AIM, false, Some(sign(1, title)));
    let sealed = Stack { id: 845, ..draft };
    assert_eq!(a.pack.items.belt[0], Some(sealed));
    assert_eq!(sealed.stack_limit(), Some(1));
    assert_eq!(Stack::one(845).stack_limit(), Some(16));
    assert!(!sealed.grantable());
    assert!(Life::valid_books([(Dimension::Overworld, &l)], [&a]));
    a.pack.items.belt[0] = Some(draft);
    assert!(!Life::valid_books([(Dimension::Overworld, &l)], [&a]));
    l.act(&mut w, &mut a, AIM, false, Some(write(id, 2, 0, 'B')));
    assert!(view(&l, &a).held.is_none());
    a.pack.items.belt[0] = Some(sealed);
    l.act(&mut w, &mut a, AIM, false, Some(write(id, 2, 0, 'C')));
    l.act(&mut w, &mut a, AIM, false, Some(sign(2, ['X'; 15])));
    let m = view(&l, &a).held.unwrap();
    assert_eq!(m.pages, ["A"]);
    assert!(!m.editable);
    let sig = m.signature.unwrap();
    assert_eq!(sig.title, "Log");
    assert_eq!(sig.author, "Rowan");
    assert_eq!(sig.generation, 0);
    l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    assert!(a.pack.items.belt[0].is_none());
    let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    let shared = view(&l, &a);
    assert!(shared.valid());
    let reading = &shared.visible[0];
    assert_eq!(reading.signature.as_ref(), Some(&sig));
    assert_eq!(reading.text, "A");
    l.act(
        &mut w,
        &mut a,
        AIM,
        false,
        Some(Command::TakeBook {
            at: P,
            expected: reading.ticket,
        }),
    );
    assert_eq!(a.pack.items.belt[0], Some(sealed));
    assert!(Life::valid_books([(Dimension::Overworld, &l)], [&a]));
}

#[test]
fn a_blank_book_can_be_signed_once_and_its_view_cannot_claim_edit_access() {
    let (mut l, mut w, mut a) = setup(Block::Lectern);
    a.pack.items.belt[0] = Some(book(0));
    let cmd = Command::SignBook {
        slot: 0,
        expected: 0,
        revision: 0,
        title: ['A'; 15],
    };
    l.act(&mut w, &mut a, AIM, false, Some(cmd));
    let id = l.library.issued();
    l.act(&mut w, &mut a, AIM, false, Some(cmd));
    assert_eq!(l.library.issued(), id);
    let mut public = view(&l, &a);
    assert!(public.valid());
    let m = public.held.as_mut().unwrap();
    assert_eq!(m.pages, [""]);
    assert_eq!(m.signature.as_ref().unwrap().author, "Explorer");
    m.editable = true;
    assert!(!public.valid());
    assert!(Life::valid_books([(Dimension::Overworld, &l)], [&a]));
}

#[test]
fn copies_have_independent_custody_and_stop_after_two_generations() {
    let (mut l, mut w, mut a) = setup(Block::Lectern);
    a.set_book_author("Rowan");
    a.pack.items.belt[0] = Some(book(0));
    l.act(&mut w, &mut a, AIM, false, Some(write(0, 0, 0, 'Z')));
    let ticket = a.pack.items.belt[0].unwrap().meta;
    l.act(
        &mut w,
        &mut a,
        AIM,
        false,
        Some(Command::SignBook {
            slot: 0,
            expected: ticket,
            revision: 1,
            title: ['B'; 15],
        }),
    );
    let original = a.pack.items.belt[0].take().unwrap();
    a.station = Station::Pack;
    a.owner = 83;
    a.pack.grid.slots[0] = Some(original);
    a.pack.grid.slots[1] = Some(book(0));
    a.pack.grid.slots[3] = Some(book(0));
    a.pack.cursor = Some(Stack::one(1));
    let take = Command::TakeOutput(Slot::CraftResult);
    assert_eq!(view(&l, &a).paper_result, Stack::checked(845, 0, 2));
    let high = l.library.issued();
    l.act(&mut w, &mut a, AIM, false, Some(take));
    assert_eq!(l.library.issued(), high);
    assert_eq!(view(&l, &a).paper_result, Stack::checked(845, 0, 2));
    a.pack.cursor = None;
    l.act(&mut w, &mut a, AIM, false, Some(take));
    let first = a.pack.cursor.take().unwrap();
    let other = a.pack.items.belt[0].unwrap();
    assert_ne!(first, other);
    assert_eq!(first.id, 845);
    assert_eq!(other.id, 845);
    assert_eq!(a.pack.grid.slots[0], Some(original));
    assert_eq!(view(&l, &a).paper_result, None);
    a.pack.items.belt[1] = a.pack.grid.slots[0].replace(first);
    a.pack.grid.slots[1] = Some(book(0));
    assert_eq!(view(&l, &a).paper_result, Stack::checked(845, 0, 1));
    l.act(
        &mut w,
        &mut a,
        AIM,
        false,
        Some(Command::QuickMove(Slot::CraftResult)),
    );
    let second = a.pack.items.belt[2].unwrap();
    a.pack.items.belt[2] = a.pack.grid.slots[0].replace(second);
    a.pack.grid.slots[1] = Some(book(0));
    assert_eq!(view(&l, &a).paper_result, None);
    l.act(&mut w, &mut a, AIM, false, Some(take));
    assert!(a.pack.cursor.is_none());
    assert_eq!(a.pack.grid.slots[1], Some(book(0)));
    for (s, generation) in [(original, 0), (first, 1), (other, 1), (second, 2)] {
        let v = &l.library.books[&s.meta];
        let sig = v.signature.as_ref().unwrap();
        assert_eq!(v.pages, ["Z"]);
        assert_eq!(sig.author, "Rowan");
        assert_eq!(sig.generation, generation);
    }
    assert!(Life::valid_books([(Dimension::Overworld, &l)], [&a]));
}

#[test]
fn learning_is_personal_and_persistent_even_when_the_page_was_already_known() {
    use crate::progress::Mode;
    let lesson = Stack::knowledge_book("C043+SPYGLASS").unwrap();
    for mode in [Mode::Survival, Mode::Creative] {
        let (mut l, mut w, mut a) = setup(Block::Lectern);
        a.mode = mode;
        let aim = Aim { hit: None, ..AIM };
        for n in 1..=2 {
            a.pack.items.belt[0] = Some(lesson);
            l.act(&mut w, &mut a, aim, false, Some(Command::Use));
            assert_eq!(
                a.pack.items.belt[0],
                (mode == Mode::Creative).then_some(lesson)
            );
            assert_eq!(a.journal.learned_recipes(), 2);
            assert_eq!(a.journal.used[&846], n);
            a = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
            for key in lesson.lessons().unwrap().into_iter().flatten() {
                assert!(a.journal.knows(key));
                assert!(!Explorer::default().journal.knows(key));
            }
        }
        a.pack.items.belt[0] = Some(Stack::one(846));
        l.act(&mut w, &mut a, aim, false, Some(Command::Use));
        assert_eq!(
            a.pack.items.belt[0],
            (mode == Mode::Creative).then_some(Stack::one(846))
        );
        assert_eq!(a.journal.used[&846], 2);
    }
}

#[test]
fn offhand_name_tag_appears_once_in_the_owners_private_book_view() {
    let mut life = Life::default();
    let mut world = World::new(33);
    let mut actor = Explorer::default();
    let mut engrave = |label: &str| {
        life.library
            .engrave(&world, Stack::one(421), TagName::new(label).unwrap())
            .unwrap()
    };
    let carried = engrave("Honey");
    actor.pack.items.belt[AIM.slot] = Some(carried);
    actor.ender[0] = Some(engrave("Nest"));
    life.act(&mut world, &mut actor, AIM, false, Some(Command::SwapHands));
    let save = serde_json::to_vec(&(life, actor)).unwrap();
    let (life, actor): (Life, Explorer) = serde_json::from_slice(&save).unwrap();
    assert_eq!(actor.gear.offhand, Some(carried));
    assert_eq!(actor.pack.items.belt[AIM.slot], None);
    let view = life.book_view(&actor, &Player::new(33));
    assert!(view.valid());
    assert_eq!(view.tags, [(carried.meta, "Honey".to_owned())]);
}

#[test]
fn offhand_edits_follow_the_selected_slot_and_never_retarget_another_book() {
    let (mut life, mut world, mut actor) = setup(Block::Lectern);
    actor.owner = 7;
    actor.gear.offhand = Some(book(0));
    let (address, held) = actor.book_hand(0);
    assert_eq!(held, Some(book(0)));
    assert_ne!(address, 0);
    let mut edit = write(0, 0, 0, 'L');
    if let Command::WriteBook { ref mut slot, .. } = edit {
        *slot = u8::try_from(address).unwrap();
    }
    let mut send = |a: &mut Explorer, aim, cmd| {
        life.act(&mut world, a, aim, false, Some(cmd));
    };
    // An old command for hotbar slot zero must never edit a left-hand
    // draft even when both items would have ticket zero.
    send(&mut actor, AIM, write(0, 0, 0, 'R'));
    send(&mut actor, Aim { slot: 1, ..AIM }, edit);
    assert_eq!(actor.gear.offhand, Some(book(0)));
    actor.pack.items.belt[0] = Some(book(0));
    send(&mut actor, AIM, edit);
    assert_eq!(actor.book_hand(0), (0, Some(book(0))));
    assert_eq!(actor.gear.offhand, Some(book(0)));
    actor.pack.items.belt[0] = Some(Stack::one(4));
    send(&mut actor, AIM, edit);
    assert_eq!(actor.book_hand(0), (0, Some(Stack::one(4))));
    assert_eq!(actor.gear.offhand, Some(book(0)));
    actor.pack.items.belt[0] = None;
    send(&mut actor, AIM, edit);
    let draft = actor.gear.offhand.unwrap();
    assert_ne!(draft.meta, 0);
    assert_eq!(view(&life, &actor).held.unwrap().pages, ["L"]);
    assert_eq!(actor.pack.items.belt[0], None);
    assert!(Life::valid_books([(Dimension::Overworld, &life)], [&actor]));

    let mut title = ['\0'; 15];
    title[0] = 'T';
    let sign = Command::SignBook {
        slot: address as u8,
        expected: draft.meta,
        revision: 1,
        title,
    };
    std::mem::swap(&mut actor.gear.offhand, &mut actor.pack.items.belt[0]);
    life.act(&mut world, &mut actor, AIM, false, Some(sign));
    assert_eq!(actor.pack.items.belt[0], Some(draft));
    std::mem::swap(&mut actor.gear.offhand, &mut actor.pack.items.belt[0]);
    actor.owner = 8;
    life.act(&mut world, &mut actor, AIM, false, Some(sign));
    assert_eq!(actor.gear.offhand, Some(draft));
    assert!(!view(&life, &actor).held.unwrap().editable);
    actor.owner = 7;
    life.act(&mut world, &mut actor, AIM, false, Some(sign));
    let signed = Stack { id: 845, ..draft };
    assert_eq!(actor.gear.offhand, Some(signed));
    assert_eq!(actor.offhand_view().unwrap().stack, Stack::one(845));
    reload(&mut life, &mut world);
    let reading = view(&life, &actor).held.unwrap();
    assert_eq!(reading.pages, ["L"]);
    assert_eq!(reading.signature.as_ref().unwrap().title, "T");
    assert!(!reading.editable);
    assert!(view(&life, &Explorer::default()).held.is_none());

    // A nested manuscript retains its private ticket. The bundle preview
    // can name the item, never read its title or pages.
    actor.station = Station::Pack;
    actor.pack.cursor = Some(Stack::one(780));
    let click = |right| Some(Command::Click(Slot::Offhand, right));
    life.act(&mut world, &mut actor, AIM, false, click(false));
    let bundle = actor.pack.cursor.unwrap();
    assert_eq!(bundle.bundle_weight(), Some(64));
    assert!(actor.gear.offhand.is_none() && view(&life, &actor).held.is_none());
    assert!(Life::valid_books([(Dimension::Overworld, &life)], [&actor]));
    let preview = life.bundle_view(&actor, None);
    assert!(preview.valid_for(&actor, None));
    assert_eq!(
        preview.next_out(bundle).unwrap().0,
        crate::item(845).unwrap().name
    );
    reload(&mut life, &mut world);
    life.act(&mut world, &mut actor, AIM, false, click(true));
    assert_eq!(actor.gear.offhand, Some(signed));
    assert_eq!(view(&life, &actor).held, Some(reading));
    assert!(Life::valid_books([(Dimension::Overworld, &life)], [&actor]));
}

#[test]
fn bell_resonance_rechecks_the_original_raiders_and_refreshes_only_shorter_glows() {
    use crate::alchemy::{Dose, Effect};
    use Creature::*;
    let (mut l, mut w, mut a) = setup(Block::Bell);
    let origin = P.map(|v| v as f32 + 0.5);
    let point = |d: f32| [origin[0] + d, origin[1], origin[2]];
    let mut ids = Vec::new();
    for (kind, range) in [
        (Pillager, 31.75),
        (Illusioner, 47.75),
        (Witch, 37.),
        (Ravager, 46.),
        (Vindicator, 41.),
        (Evoker, 44.),
        (Vex, 2.),
        (Pillager, 10.),
        (Pillager, 12.),
        (Pillager, 50.),
        (Pillager, 20.),
    ] {
        l.entity(point(range), Body::Creature(kind), 10);
        ids.push(l.next_id);
    }
    l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    for tick in 1..45 {
        l.time = tick;
        l.tick_bells(&w);
        assert!(l.alchemy.active(ids[0], Effect::Glowing).is_none());
    }
    // The triggering raider can leave the inner area. The final check
    // excludes dead, escaped, newly spawned and originally distant mobs.
    l.entities[0].at = point(47.);
    l.entities[7].at = point(48.);
    l.entities[8].health = 0;
    l.entities[9].at = point(3.);
    l.entity(point(8.), Body::Creature(Pillager), 10);
    ids.push(l.next_id);
    l.alchemy.apply_coating(
        ids[10],
        Pillager,
        Dose {
            effect: Effect::Glowing,
            ticks: 200,
            amplifier: 0,
            splash: false,
        },
    );
    l.time = 45;
    l.tick_bells(&w);
    let status = l.elixir_view(origin, &l.visible(origin), &a, []);
    for (i, &id) in ids.iter().enumerate() {
        let ticks = match i {
            0..=5 => Some(60),
            10 => Some(200),
            _ => None,
        };
        assert_eq!(
            l.alchemy.active(id, Effect::Glowing).map(|d| d.ticks),
            ticks,
            "{i}"
        );
        assert_eq!(status.creature(id).glowing, ticks.is_some(), "{i}");
    }
    for tick in 46..=105 {
        l.time = tick;
        l.alchemy.finish_step(&l.entities, tick);
        l.tick_bells(&w);
        assert_eq!(
            l.alchemy.active(ids[0], Effect::Glowing).is_some(),
            tick < 105
        );
    }
}

#[test]
fn bell_listens_after_five_ticks_and_cancels_on_removal_or_reload() {
    use crate::alchemy::Effect;
    for event in [
        "ordinary", "note", "outside", "late", "broken", "reload", "repeat",
    ] {
        let (mut l, mut w, mut a) = setup(Block::Bell);
        let mut at = P.map(|v| v as f32 + 0.5);
        at[0] += if matches!(event, "outside" | "late") {
            32.
        } else {
            4.
        };
        l.entity(at, Body::Creature(Creature::Pillager), 20);
        let id = l.next_id;
        if event == "note" {
            l.notes.push(Note {
                tick: 0,
                at: P,
                pitch: 12,
                instrument: Instrument::Chime,
            });
        } else {
            l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
        }
        let mut first = None;
        for tick in 1..=91 {
            l.time = tick;
            match (event, tick) {
                ("broken", 12) => {
                    assert!(l.change(&mut w, P, Block::Air));
                    assert!(l.change(&mut w, P, Block::Bell));
                }
                ("reload", 12) => {
                    reload(&mut l, &mut w);
                    assert_eq!(w.get(P[0], P[1], P[2]), Block::Bell);
                }
                ("repeat", 12) => {
                    l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
                }
                ("late", 49) | ("outside", 50) => l.entities[0].at = P.map(|v| v as f32 + 0.5),
                _ => {}
            }
            l.tick_bells(&w);
            if l.alchemy.active(id, Effect::Glowing).is_some() {
                first = Some(tick);
                break;
            }
        }
        assert_eq!(
            first,
            match event {
                "ordinary" => Some(45),
                "late" => Some(89),
                "repeat" => Some(52),
                _ => None,
            },
            "{event}"
        );
    }
}

#[test]
fn bell_reuses_the_first_search_for_sixty_ticks_even_with_repeated_strikes() {
    use crate::alchemy::Effect;
    let (mut l, w, _) = setup(Block::Bell);
    ring(&mut l.bells, &mut l.notes, 0, P);
    l.time = 1;
    l.tick_bells(&w);
    let strike = |l: &mut Life| ring(&mut l.bells, &mut l.notes, l.time, P);
    strike(&mut l);
    assert_eq!(l.bells.heard(1).collect::<Vec<_>>(), [P]);
    l.entity(center(P), Body::Creature(Creature::Witch), 24);
    let id = l.next_id;
    for tick in 2..=106 {
        l.time = tick;
        if matches!(tick, 12 | 60 | 61) {
            strike(&mut l);
        }
        l.tick_bells(&w);
        assert_eq!(l.alchemy.active(id, Effect::Glowing).is_some(), tick == 106);
    }
}
