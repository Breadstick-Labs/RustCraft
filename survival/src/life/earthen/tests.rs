use super::*;
use crate::{progress::Mode, travel::Dimension};

const P: Cell = [15, 115, 0];
const AIM: Aim = Aim {
    feet: [15.5, 114., 3.5],
    direction: [0., 0., -1.],
    slot: 0,
    hit: Some((P, [15, 115, 1])),
    can_place: true,
};

#[test]
fn earthen_authored_book_has_one_owner_after_insertion_and_reload() {
    for b in [Block::chiseled_bookshelf(2, 0), Block::DecoratedPot] {
        for mode in [Mode::Survival, Mode::Creative] {
            let (mut life, mut world) = (Life::default(), World::new(31));
            let mut actor = Explorer {
                mode,
                ..Default::default()
            };
            assert!(life.change(&mut world, P, b));
            let forged = Stack {
                meta: 4,
                ..Stack::one(386)
            };
            actor.pack.items.belt[0] = Some(forged);
            assert_eq!(
                life.act(&mut world, &mut actor, AIM, false, Some(Command::Use))
                    .changed,
                None
            );
            actor.pack.items.belt[0] = Some(Stack::one(386));
            let mut text = ['\0'; 32];
            text[0] = 'A';
            let write = Command::WriteBook {
                slot: 0,
                expected: 0,
                revision: 0,
                page: 0,
                text,
            };
            life.act(&mut world, &mut actor, AIM, false, Some(write));
            let book = actor.pack.items.belt[0].unwrap();
            assert_ne!(book.meta, 0);
            assert_eq!(
                life.act(&mut world, &mut actor, AIM, false, Some(Command::Use))
                    .changed,
                Some(P)
            );
            assert!(Life::valid_books([(Dimension::Overworld, &life)], [&actor]));
            assert!(actor.pack.items.belt[0].is_none());
            life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            if b.shelf_mask().is_some() {
                assert_eq!(life.earthen_signal(P), Some(2));
                life.act(&mut world, &mut actor, AIM, false, Some(Command::Use));
            } else {
                actor.pack.items.belt[0] = life.empty_earthen(&mut world, P, None, |_| true);
            }
            assert_eq!(actor.pack.items.belt[0], Some(book));
            assert!(Life::valid_books([(Dimension::Overworld, &life)], [&actor]));
            let player = rustcraft_voxel::player::Player::new(31);
            assert_eq!(life.book_view(&actor, &player).held.unwrap().pages, ["A"]);
        }
    }
}

#[test]
fn a_shelved_knowledge_book_preserves_both_lessons_until_read() {
    let book = Stack::knowledge_book("C043+SPYGLASS").unwrap();
    for offhand in [false, true] {
        let (mut life, mut world) = (Life::default(), World::new(31));
        let mut actor = Explorer::default();
        assert!(life.change(&mut world, P, Block::chiseled_bookshelf(2, 0)));
        if offhand {
            actor.gear.offhand = Some(book);
        } else {
            actor.pack.items.belt[0] = Some(book);
        }
        let placed = life.act(&mut world, &mut actor, AIM, false, Some(Command::Use));
        assert_eq!(placed.changed, Some(P));
        assert!(actor.gear.offhand.is_none() && actor.pack.items.belt[0].is_none());
        assert_eq!(actor.journal.learned_recipes(), 0);
        life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        assert_eq!(life.earthen_signal(P), Some(2));
        life.act(&mut world, &mut actor, AIM, false, Some(Command::Use));
        assert_eq!(actor.pack.items.belt[0], Some(book));
        assert_eq!(life.empty_earthen(&mut world, P, None, |_| true), None);
        assert_eq!(actor.journal.learned_recipes(), 0);
        let air = Aim { hit: None, ..AIM };
        life.act(&mut world, &mut actor, air, false, Some(Command::Use));
        assert!(actor.pack.items.belt[0].is_none());
        for key in book.lessons().unwrap().into_iter().flatten() {
            assert!(actor.journal.knows(key));
        }
    }
}

#[test]
fn earthen_creative_pot_transfers_grants_once_and_copies_ordinary_items() {
    let (mut life, mut world) = (Life::default(), World::new(31));
    let mut actor = Explorer {
        mode: Mode::Creative,
        ..Default::default()
    };
    assert!(life.change(&mut world, P, Block::DecoratedPot));
    for id in (4389..=4391).chain(4394..=4400) {
        let grant = Stack {
            meta: if id == 4390 { 9 } else { 0 },
            ..Stack::one(id)
        };
        let stone = Stack::one(1);
        actor.pack.items.belt[0] = Some(stone);
        life.act(&mut world, &mut actor, AIM, false, Some(Command::Use));
        assert_eq!(actor.pack.items.belt[0], Some(stone));
        actor.pack.items.belt[0] = Some(grant);
        life.act(&mut world, &mut actor, AIM, false, Some(Command::Use));
        assert_eq!(actor.pack.items.belt[0], Some(grant));
        assert_eq!(
            life.empty_earthen(&mut world, P, None, |_| true),
            Some(stone)
        );

        life.act(&mut world, &mut actor, AIM, false, Some(Command::Use));
        assert_eq!(actor.pack.items.belt[0], None, "{grant:?}");
        life.act(&mut world, &mut actor, AIM, false, Some(Command::Use));
        life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        assert_eq!(
            life.empty_earthen(&mut world, P, None, |_| true),
            Some(grant)
        );
        assert_eq!(life.empty_earthen(&mut world, P, None, |_| true), None);
    }
}

#[test]
fn earthen_creative_pot_moves_a_packed_box_instead_of_copying_it() {
    let (mut life, mut world) = (Life::default(), World::new(31));
    let mut actor = Explorer {
        mode: Mode::Creative,
        ..Default::default()
    };
    assert!(life.change(&mut world, P, Block::ShulkerBox));
    *life.storage_slot(P, 0).unwrap() = Some(Stack::one(264));
    assert!(life.change(&mut world, P, Block::DecoratedPot));
    let Body::Drop(packed) = life.entities.pop().unwrap().body else {
        panic!()
    };
    assert!(packed.has_payload());
    actor.pack.items.belt[0] = Some(packed);
    life.act(&mut world, &mut actor, AIM, false, Some(Command::Use));
    assert!(Life::valid_apiaries(
        [(Dimension::Overworld, &life)],
        [&actor]
    ));
    assert!(actor.pack.items.belt[0].is_none());
    life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    assert_eq!(
        life.empty_earthen(&mut world, P, None, |_| true),
        Some(packed)
    );
    assert_eq!(
        life.shulkers.take(packed).unwrap()[0],
        Some(Stack::one(264))
    );
}

#[test]
fn earthen_corridor_pot_key_opens_an_ordinary_vault_only_once() {
    let (mut life, mut world) = (Life::default(), World::new(59));
    life.prepare_pot(&world, P);
    let key = life.earthen.stacks().next().unwrap();
    assert_eq!(key, Stack::one(675));
    life.retire_earthen(P, Block::Air);
    let Body::Drop(drop) = life.entities.pop().unwrap().body else {
        panic!()
    };
    assert_eq!(drop, key);
    assert!(life.change(&mut world, P, Block::vault(2, false, 1)));
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(drop);
    life.act(&mut world, &mut actor, AIM, false, Some(Command::Use));
    assert_eq!(at(&mut world, P), Block::vault(2, false, 2));
    assert!(actor.pack.items.belt[0].is_none());
    assert!(life.change(&mut world, P, Block::DecoratedPot));
    assert!(life.empty_earthen(&mut world, P, None, |_| true).is_none());
}

#[test]
fn earthen_old_disc_roll_stays_empty_after_reload() {
    let mut life = Life::default();
    let old = World::with_generator(34, rustcraft_voxel::Generator::Watersheds);
    life.prepare_trial_pot(&old, P);
    assert_eq!(life.earthen_signal(P), Some(0));
    life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    let current = World::new(34);
    life.prepare_trial_pot(&current, P);
    assert_eq!(
        life.pot_at(&current, P, Block::DecoratedPot),
        Some(Stack::one(4328))
    );
    assert_eq!(life.earthen_signal(P), Some(0));
}

mod pottery;

#[test]
fn shelf_fronts_use_equal_thirds_and_the_lower_book_row_owns_the_midline() {
    for turn in 0..4 {
        let books = Block::chiseled_bookshelf(turn, 0);
        let wood = Block::wood_shelf(0, turn, 0, false);
        for (x, col) in [(0.32, 0), (0.34, 1), (0.66, 1), (0.68, 2)] {
            for (y, row) in [(0.501, 0), (0.5, 1), (0.499, 1)] {
                let (eye, face) = match turn {
                    0 => ([1. - x, y, -1.], [0, 0, -1]),
                    1 => ([2., y, 1. - x], [1, 0, 0]),
                    2 => ([x, y, 2.], [0, 0, 1]),
                    _ => ([-1., y, x], [-1, 0, 0]),
                };
                let ray = face.map(|v| -(v as f32));
                assert_eq!(slot_at(books, [0; 3], face, eye, ray), Some(row * 3 + col));
                assert_eq!(slot_at(wood, [0; 3], face, eye, ray), Some(col));
                assert_eq!(slot_at(books, [0; 3], [0, 1, 0], eye, ray), None);
            }
        }
    }
}

#[test]
fn an_empty_chiseled_slot_takes_the_click_unless_the_builder_sneaks() {
    for offhand in [false, true] {
        let (mut life, mut w, mut a) = (Life::default(), World::new(31), Explorer::default());
        assert!(life.change(&mut w, P, Block::chiseled_bookshelf(2, 0)));
        let front = AIM.hit.unwrap().1;
        let mut player = Player::new(31);
        player.relocate(AIM.feet);
        player.yaw = 0.;
        player.pitch = 0.;
        let hand = if offhand { Hand::Off } else { Hand::Main };
        *a.stack_in_mut(hand, 0) = Some(Stack::one(1));
        for sneak in [false, true] {
            player.sneaking = sneak;
            let result = life.act_from(
                &mut w,
                &mut a,
                AIM,
                false,
                Some(Command::Use),
                Some(&player),
            );
            assert_eq!(result.changed, sneak.then_some(front));
            assert_eq!(
                at(&mut w, front),
                if sneak { Block::Stone } else { Block::Air }
            );
            assert_eq!(a.stack_in(hand, 0), (!sneak).then_some(Stack::one(1)));
            assert_eq!(at(&mut w, P).shelf_mask(), Some(0));
        }
    }
}

#[test]
fn a_single_empty_creative_shelf_copies_plain_items_and_moves_private_cargo() {
    let (mut life, mut w) = (Life::default(), World::new(31));
    let mut actor = Explorer {
        mode: Mode::Creative,
        ..Default::default()
    };
    assert!(life.change(&mut w, P, Block::ShulkerBox));
    *life.storage_slot(P, 0).unwrap() = Some(Stack::one(264));
    assert!(life.change(&mut w, P, Block::wood_shelf(0, 2, 0, false)));
    let Body::Drop(packed) = life.entities.pop().unwrap().body else {
        panic!()
    };
    assert!(packed.has_payload());
    // The shulker still needs exactly one owner while trading plain stacks.
    actor.pack.items.belt[1] = Some(packed);
    let stone = Stack {
        count: 32,
        ..Stack::one(1)
    };
    for (offer, stored, held) in [
        (Some(stone), Some(stone), Some(stone)),
        (Some(Stack::one(4)), Some(Stack::one(4)), Some(stone)),
        (None, None, Some(Stack::one(4))),
        (Some(packed), Some(packed), None),
        (None, None, Some(packed)),
    ] {
        if offer == Some(packed) {
            assert_eq!(actor.pack.items.belt[1].take(), offer);
        }
        actor.pack.items.belt[0] = offer;
        let out = life.act(&mut w, &mut actor, AIM, false, Some(Command::Use));
        assert_eq!(out.changed, Some(P));
        assert_eq!(actor.pack.items.belt[0], held);
        let shelf = life.furnishings.shelves.get(&P).and_then(|s| s.slots[1]);
        assert_eq!(shelf, stored);
        life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        assert!(Life::valid_apiaries(
            [(Dimension::Overworld, &life)],
            [&actor]
        ));
    }
    assert_eq!(
        life.shulkers.take(packed).unwrap()[0],
        Some(Stack::one(264))
    );
}

#[test]
fn sensors_distinguish_book_changes_single_shelf_swaps_and_powered_rows() {
    let books = Block::chiseled_bookshelf(2, 0);
    let wood = Block::wood_shelf(0, 2, 0, false);
    let row = Block::wood_shelf(0, 2, 1, false);
    let sensor = [16, 115, 0];
    for (b, held, take, frequency) in [
        (books, 340, false, 11),
        (books, 340, true, 11),
        (books, 1, false, 0),
        (wood, 1, false, 3),
        (wood, 1, true, 3),
        (wood, 533, true, 0),
        (row, 1, false, 6),
    ] {
        let (mut life, mut w, mut actor) = (Life::default(), World::new(31), Explorer::default());
        assert!(life.change(&mut w, P, b));
        let item = Stack::one(held);
        if take {
            if b == books {
                assert!(life.fill_earthen(&mut w, P, item, Some(1)));
            } else {
                life.furnishings.shelves.insert(
                    P,
                    crate::furnishings::Shelf {
                        id: b.launch_id(),
                        slots: [None, Some(item), None],
                    },
                );
            }
        } else {
            actor.pack.items.belt[if b == row { 6 } else { 0 }] = Some(item);
        }
        w.set(sensor[0], sensor[1], sensor[2], Block::SculkSensor);
        life.act(&mut w, &mut actor, AIM, false, Some(Command::Use));
        if take {
            assert_eq!(actor.pack.items.belt[0], Some(item));
        }
        life.machines.tick(&mut w, 1);
        assert_eq!(
            life.machines.sculk_frequency(sensor),
            frequency,
            "{b:?} {held} {take}"
        );
    }
}

#[test]
fn a_secondary_hand_offer_cannot_exchange_the_selected_hotbar_stack() {
    for power in [0, 1] {
        let (mut life, mut w, mut a) = (Life::default(), World::new(31), Explorer::default());
        assert!(life.change(&mut w, P, Block::wood_shelf(0, 2, power, false)));
        a.pack.items.belt[0] = Some(Stack::one(264));
        a.pack.items.belt[8] = Some(Stack::one(4));
        a.gear.offhand = Some(Stack::one(1));
        let before = a.pack.items.belt;
        let result = a.with_hand(Hand::Off, |a| life.use_earthen(&mut w, a, AIM, None));
        assert!(result.is_none());
        assert_eq!(a.pack.items.belt, before);
        assert_eq!(a.gear.offhand, Some(Stack::one(1)));
        assert!(life.furnishings.shelves.is_empty());
    }
}
