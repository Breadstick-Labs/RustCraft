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
fn earthen_missing_disc_roll_stays_empty_after_reload() {
    let mut life = Life::default();
    life.prepare_trial_pot(34, P);
    assert_eq!(life.earthen_signal(P), Some(0));
    life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    life.prepare_trial_pot(59, P);
    assert_eq!(life.earthen_signal(P), Some(0));
}

mod pottery;
