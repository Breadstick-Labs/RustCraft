use super::*;
use crate::Slot;
use Creature::{Donkey, Llama, Mule, TraderLlama};

fn carrier(l: &mut Life, kind: Creature, young: bool, tamed: bool) -> u64 {
    let body = if young {
        Body::Young(kind)
    } else {
        Body::Creature(kind)
    };
    l.entity(PLACE, body, kind.max_hp());
    let id = l.next_id;
    if tamed {
        l.horses
            .entry(id)
            .or_insert_with(|| Horse::stock(kind, id))
            .tamer = Some(1);
    }
    id
}

fn act(l: &mut Life, w: &mut World, a: &mut Explorer, command: Command) {
    l.act(w, a, aim(FEET, PLACE), false, Some(command));
}

fn open(l: &mut Life, w: &mut World, a: &mut Explorer, id: u64) {
    let mut p = Player::new(1);
    p.relocate(FEET);
    p.sneaking = true;
    l.act_from(w, a, aim(FEET, PLACE), false, Some(Command::Use), Some(&p));
    assert_eq!(a.station, Station::Horse(id));
}

#[test]
fn only_tame_adult_pack_animals_attach_one_chest_and_shears_leave_it_in_place() {
    for (kind, young, tame, allowed) in [
        (Donkey, false, true, true),
        (Mule, false, true, true),
        (Donkey, true, false, false),
        (Mule, false, false, false),
        (Llama, false, true, true),
        (TraderLlama, false, true, true),
        (Llama, true, false, false),
        (TraderLlama, false, false, false),
        (Creature::Horse, false, true, false),
        (Creature::ZombieHorse, false, true, false),
        (Creature::SkeletonHorse, false, true, false),
    ] {
        for mode in [Mode::Survival, Mode::Creative] {
            let (mut l, mut w, mut a) = yard();
            a.mode = mode;
            let id = carrier(&mut l, kind, young, tame);
            let chest = Stack {
                count: 2,
                ..Stack::one(54)
            };
            a.pack.items.belt[0] = Some(chest);
            for _ in 0..2 {
                act(&mut l, &mut w, &mut a, Command::Use);
                assert_eq!(
                    a.pack.items.belt[0].unwrap().count,
                    if allowed && mode == Mode::Survival {
                        1
                    } else {
                        2
                    },
                    "{kind:?}"
                );
            }
            a.pack.items.belt[0] = Some(Stack::one(359));
            act(&mut l, &mut w, &mut a, Command::Use);
            assert_eq!(a.pack.items.belt[0], Some(Stack::one(359)));
            assert_eq!(drops(&l, Stack::one(54)), 0);
            (l, a) = checkpoint(&l, &a);
            assert!(l.valid_horses());
            assert!(l.viewer_storage(&a).is_none());
            if tame {
                open(&mut l, &mut w, &mut a, id);
                let n = if kind.llama() {
                    usize::from(llama_strength(None, w.seed(), id)) * 3
                } else {
                    15
                };
                assert_eq!(l.viewer_storage(&a), allowed.then(|| vec![None; n]));
            }
        }
    }
}

#[test]
fn llamas_keep_three_rows_of_their_own_strength_and_drop_the_rug_and_pack_once() {
    for kind in [Llama, TraderLlama] {
        for strength in 1..=5 {
            let (mut l, mut w, mut a) = yard();
            // Select a known wild strength from the existing wolf avoidance draw.
            let id = (1..10_000_u64)
                .find(|&id| {
                    let roll = mix(w.seed() ^ id);
                    1 + (roll >> 8) % if roll.is_multiple_of(25) { 5 } else { 3 } == strength
                })
                .unwrap();
            l.next_id = id - 1;
            assert_eq!(carrier(&mut l, kind, false, true), id);
            let chest = Stack::one(54);
            let rug = Stack {
                meta: 6,
                ..Stack::one(171)
            };
            for item in [rug, chest] {
                a.pack.items.belt[0] = Some(item);
                act(&mut l, &mut w, &mut a, Command::Use);
                assert_eq!(a.pack.items.belt[0], None, "{kind:?} {strength} {item:?}");
            }
            open(&mut l, &mut w, &mut a, id);
            let n = strength as u8 * 3;
            let gem = Stack::one(264);
            a.pack.items.belt[0] = Some(gem);
            for slot in [n, n - 1] {
                act(
                    &mut l,
                    &mut w,
                    &mut a,
                    Command::MoveStack(Slot::Belt(0), Slot::Chest(slot)),
                );
                assert_eq!(a.pack.items.belt[0], (slot == n).then_some(gem));
            }
            (l, a) = checkpoint(&l, &a);
            assert!(l.valid_horses());
            let visible = l.visible(FEET);
            let mut view = l.horse_view(FEET, &visible, &a, []);
            assert!(view.valid(&visible, &a, 0));
            assert_eq!(view.animals[0].cargo_slots, n);
            assert_eq!(view.animals[0].tack.armor, Some(rug));
            for corrupt in [1, 4, 14, 16, 255] {
                view.animals[0].cargo_slots = corrupt;
                assert!(!view.valid(&visible, &a, 0));
            }
            assert_eq!(l.horses[&id].strength, Some(strength as u8));
            let contents = l.viewer_storage(&a).unwrap();
            assert_eq!(contents.len(), usize::from(n));
            assert_eq!(contents.last(), Some(&Some(gem)));
            l.entities[0].health = 0;
            for _ in 0..2 {
                l.tick(&mut w, &[FEET]);
                (l, a) = checkpoint(&l, &a);
                for item in [chest, rug, gem] {
                    assert_eq!(drops(&l, item), 1);
                }
            }
        }
    }
}

#[test]
fn llama_strength_follows_the_animal_across_a_restart_and_trader_departure() {
    for kind in [Llama, TraderLlama] {
        let (mut l, mut w, mut a) = yard();
        let id = carrier(&mut l, kind, false, true);
        assert_eq!(l.horses[&id].strength, None);
        (l, a) = checkpoint(&l, &a);
        assert!(l.valid_horses());
        // Force a different strength from the wild draw to represent a calf.
        let inherited = if llama_strength(None, w.seed(), id) == 4 {
            2
        } else {
            4
        };
        l.horses.get_mut(&id).unwrap().strength = Some(inherited);
        if kind == TraderLlama {
            l.families.visitors.insert(id, 1);
        }
        (l, a) = checkpoint(&l, &a);
        a.pack.items.belt[0] = Some(Stack::one(54));
        act(&mut l, &mut w, &mut a, Command::Use);
        l.tick(&mut w, &[FEET]);
        assert!(!l.families.visitors.contains_key(&id));
        assert_eq!(l.horses[&id].cargo.len(), usize::from(inherited) * 3);
        let snapshots = l.prepare_mobs(&mut w, &[crate::life::wildlife::Observer::at(FEET)], false);
        assert_eq!(
            snapshots
                .iter()
                .find(|(_, m)| m.id == id)
                .unwrap()
                .1
                .llama_strength,
            inherited
        );
        assert!(l.valid_horses());
        for wrong in [None, Some(1)] {
            l.horses.get_mut(&id).unwrap().strength = wrong;
            assert!(!l.valid_horses());
        }
        for wrong in [0, 6, 255] {
            l.horses.get_mut(&id).unwrap().strength = Some(wrong);
            assert!(serde_json::from_slice::<Life>(&serde_json::to_vec(&l).unwrap()).is_err());
        }
        l.horses.get_mut(&id).unwrap().strength = Some(5);
        l.entities[0].body = Body::Creature(Mule);
        l.horses.get_mut(&id).unwrap().cargo.resize(15, None);
        assert!(!l.valid_horses());
    }
}

#[test]
fn shared_cargo_respects_slot_and_window_limits_and_empties_once_on_death() {
    let (mut l, mut w, mut owner) = yard();
    owner.owner = 1;
    let mut guest = Explorer {
        owner: 2,
        ..Default::default()
    };
    let id = carrier(&mut l, Mule, false, true);
    owner.pack.items.belt[0] = Some(Stack::one(54));
    act(&mut l, &mut w, &mut owner, Command::Use);
    open(&mut l, &mut w, &mut owner, id);
    open(&mut l, &mut w, &mut guest, id);
    let gems = Stack {
        count: 8,
        ..Stack::one(264)
    };
    owner.pack.items.belt[0] = Some(gems);
    act(
        &mut l,
        &mut w,
        &mut owner,
        Command::QuickMove(Slot::Belt(0)),
    );
    assert_eq!(l.viewer_storage(&guest).unwrap()[0], Some(gems));
    act(
        &mut l,
        &mut w,
        &mut guest,
        Command::Click(Slot::Chest(0), true),
    );
    let shipment = Stack { count: 4, ..gems };
    let four = Some(shipment);
    for slot in [15, 255] {
        act(
            &mut l,
            &mut w,
            &mut guest,
            Command::Click(Slot::Chest(slot), false),
        );
        assert_eq!(guest.pack.cursor, four);
    }
    act(
        &mut l,
        &mut w,
        &mut guest,
        Command::Click(Slot::Chest(14), false),
    );
    assert_eq!(l.viewer_storage(&owner).unwrap()[14], four);
    assert_eq!(guest.pack.cursor, None);

    (l, owner) = checkpoint(&l, &owner);
    let take = Command::Click(Slot::Chest(0), false);
    act(&mut l, &mut w, &mut owner, take);
    act(&mut l, &mut w, &mut guest, take);
    assert_eq!(owner.pack.cursor, four);
    assert_eq!(guest.pack.cursor, None);
    w.set(0, 110, 1, Block::Stone);
    act(
        &mut l,
        &mut w,
        &mut guest,
        Command::QuickMove(Slot::Chest(14)),
    );
    assert_eq!(guest.station, Station::Closed);
    assert!(l.viewer_storage(&guest).is_none());
    w.set(0, 110, 1, Block::Air);
    l.entities.iter_mut().find(|e| e.id == id).unwrap().health = 0;
    l.tick(&mut w, &[FEET]);
    act(&mut l, &mut w, &mut owner, take);
    assert_eq!(owner.station, Station::Closed);
    assert_eq!(owner.pack.items.belt[0], four);
    assert_eq!(owner.pack.cursor, None);
    (l, owner) = checkpoint(&l, &owner);
    l.tick(&mut w, &[FEET]);
    assert!(l.viewer_storage(&owner).is_none());
    assert_eq!(drops(&l, Stack::one(54)), 1);
    assert_eq!(drops(&l, shipment), 1);
}

#[test]
fn mounted_guest_and_departure_return_the_cursor_without_carrying_a_window() {
    let (mut l, mut w, mut a) = yard();
    a.owner = 2;
    let id = carrier(&mut l, Donkey, false, true);
    for item in [54, 329] {
        a.pack.items.belt[0] = Some(Stack::one(item));
        act(&mut l, &mut w, &mut a, Command::Use);
    }
    act(&mut l, &mut w, &mut a, Command::Use);
    assert_eq!(a.mount, Some(Ride::Horse(id)));
    act(&mut l, &mut w, &mut a, Command::Inventory);
    assert_eq!(a.station, Station::Horse(id));
    let gem = Some(Stack::one(264));
    a.pack.items.belt[0] = gem;
    act(
        &mut l,
        &mut w,
        &mut a,
        Command::MoveStack(Slot::Belt(0), Slot::Chest(14)),
    );
    assert_eq!(l.viewer_storage(&a).unwrap()[14], gem);
    act(
        &mut l,
        &mut w,
        &mut a,
        Command::Click(Slot::Chest(14), false),
    );
    assert_eq!(a.pack.cursor, gem);
    l.depart_in(&mut w, &mut a, FEET);
    assert_eq!(a.mount, None);
    assert_eq!(a.station, Station::Closed);
    assert_eq!(a.pack.items.belt[0], gem);
    assert_eq!(a.pack.cursor, None);
    assert!(l.viewer_storage(&a).is_none());
    assert_eq!(l.storage_view(&Station::Horse(id)), Some(vec![None; 15]));
}

#[test]
fn cargo_keeps_one_packed_box_after_save_and_releases_it_on_death_or_void() {
    use crate::travel::Dimension;
    let valid = |l: &Life, a: &Explorer| {
        Life::check_custody([(Dimension::Overworld, l)].into_iter(), [a].into_iter()).is_ok()
    };
    for (kind, void) in [Donkey, Mule, Llama, TraderLlama]
        .into_iter()
        .flat_map(|kind| [(kind, false), (kind, true)])
    {
        let (mut l, mut w, mut a) = yard();
        let id = carrier(&mut l, kind, false, true);
        a.pack.items.belt[0] = Some(Stack::one(54));
        act(&mut l, &mut w, &mut a, Command::Use);
        open(&mut l, &mut w, &mut a, id);
        let here = [5, 109, 5];
        let gem = Some(Stack::one(264));
        assert!(l.change(&mut w, here, Block::ShulkerBox));
        *l.storage_slot(here, 26).unwrap() = gem;
        assert!(l.change(&mut w, here, Block::Air));
        let Body::Drop(parcel) = l.entities.pop().unwrap().body else {
            panic!("packed box missing");
        };
        assert!(parcel.is_shulker_box() && parcel.meta != 0);
        a.pack.items.belt[1] = Some(parcel);
        act(&mut l, &mut w, &mut a, Command::QuickMove(Slot::Belt(1)));
        (l, a) = checkpoint(&l, &a);
        assert_eq!(l.viewer_storage(&a).unwrap()[0], Some(parcel));
        assert!(valid(&l, &a));
        a.pack.cursor = Some(parcel);
        assert!(!valid(&l, &a));
        a.pack.cursor = None;

        // Expiry removes a trader and an untamed escort, never the tamed pack.
        if kind == TraderLlama {
            l.families.visitors.insert(id, 1);
            for visitor in [Creature::WanderingTrader, TraderLlama] {
                l.entity(
                    [5., PLACE[1], 0.],
                    Body::Creature(visitor),
                    visitor.max_hp(),
                );
                l.families.visitors.insert(l.next_id, 1);
            }
            let escort = l.next_id;
            l.tick(&mut w, &[FEET]);
            assert!(l.families.visitors.is_empty());
            assert!(
                !l.entities
                    .iter()
                    .any(|e| e.id == escort || e.id == escort - 1)
            );
            assert!(valid(&l, &a));
        }
        l.entity([4., PLACE[1], 0.], Body::Creature(Creature::Zombie), 20);
        let zombie = l.next_id;
        l.rules.difficulty = crate::Difficulty::Peaceful;
        l.tick(&mut w, &[FEET]);
        assert!(!l.entities.iter().any(|e| e.id == zombie));
        assert!(valid(&l, &a));
        l.wild_since.insert(id, 0);
        l.tick(&mut w, &[[FEET[0] + 200., FEET[1], FEET[2]]]);
        assert_eq!(l.horses[&id].cargo[0], Some(parcel));
        assert!(valid(&l, &a));

        let e = l.entities.iter_mut().find(|e| e.id == id).unwrap();
        e.health = 0;
        if void {
            e.at[1] = (w.min_y() - 80) as f32;
        }
        l.tick(&mut w, &[FEET]);
        assert!(valid(&l, &a));
        act(
            &mut l,
            &mut w,
            &mut a,
            Command::Click(Slot::Chest(0), false),
        );
        assert_eq!(a.station, Station::Closed);
        assert!(!l.horses.contains_key(&id));
        (l, a) = checkpoint(&l, &a);
        assert!(valid(&l, &a));
        assert_eq!(drops(&l, parcel), usize::from(!void));
        assert_eq!(drops(&l, Stack::one(54)), usize::from(!void));
        assert_eq!(l.exact_home(parcel), !void);
        if !void {
            assert_eq!(l.shulkers.packed[&parcel.meta][26], gem);
            let drop = l
                .entities
                .iter()
                .find(|e| matches!(e.body, Body::Drop(s) if s == parcel))
                .unwrap();
            assert!(crate::life::dist(drop.at, PLACE) < 1.);
        }
    }
}

#[test]
fn cargo_records_reject_invalid_size_owner_item_or_species() {
    let (mut l, mut w, mut a) = yard();
    let id = carrier(&mut l, Donkey, false, true);
    let legacy = serde_json::to_value(&l.horses[&id]).unwrap();
    assert!(legacy.get("cargo").is_none());
    a.pack.items.belt[0] = Some(Stack::one(54));
    act(&mut l, &mut w, &mut a, Command::Use);
    assert!(l.valid_horses());
    let visible = l.visible(FEET);
    let mut public = l.horse_view(FEET, &visible, &a, []);
    assert_eq!(public.animals[0].cargo_slots, 15);
    assert!(public.valid(&visible, &a, 0));
    for n in [1, 14, 16, 255] {
        public.animals[0].cargo_slots = n;
        assert!(!public.valid(&visible, &a, 0));
        l.horses
            .get_mut(&id)
            .unwrap()
            .cargo
            .resize(n as usize, None);
        assert!(!l.valid_horses());
    }
    let h = l.horses.get_mut(&id).unwrap();
    h.cargo.resize(15, None);
    h.cargo[14] = Some(Stack {
        count: 0,
        ..Stack::one(264)
    });
    assert!(serde_json::from_slice::<Life>(&serde_json::to_vec(&l).unwrap()).is_err());
    let h = l.horses.get_mut(&id).unwrap();
    h.cargo[14] = None;
    h.tamer = None;
    assert!(!l.valid_horses());
    public.animals[0].cargo_slots = 15;
    public.animals[0].tame = false;
    assert!(!public.valid(&visible, &a, 0));
    l.horses.get_mut(&id).unwrap().tamer = Some(1);
    l.entities[0].body = Body::Creature(Creature::Horse);
    assert!(!l.valid_horses());
    public.animals[0].tame = true;
    assert!(!public.valid(&l.visible(FEET), &a, 0));
}

#[test]
fn selected_pack_survives_view_overflow_and_a_late_drag_never_leaks_items() {
    use crate::life::Spread;
    let (mut l, mut w, mut a) = yard();
    let id = carrier(&mut l, Donkey, false, true);
    a.pack.items.belt[0] = Some(Stack::one(54));
    act(&mut l, &mut w, &mut a, Command::Use);
    open(&mut l, &mut w, &mut a, id);
    for _ in 0..Life::VIEW_LIMIT {
        l.entity(FEET, Body::Creature(Creature::Chicken), 4);
    }
    assert!(l.visible(FEET).iter().all(|e| e.id != id));
    let entities = l.visible_for(FEET, &a.station);
    assert_eq!(entities.len(), Life::VIEW_LIMIT);
    assert_eq!(
        l.horse_view(FEET, &entities, &a, [])
            .animal(id)
            .unwrap()
            .cargo_slots,
        15
    );
    l.entities.retain(|e| e.id == id);
    let gem = Stack::one(264);
    let pile = Stack { count: 4, ..gem };
    let mut brush = Spread::default();
    for i in [0, 14, 15, 53] {
        assert!(brush.visit(Slot::Chest(i), pile, None));
    }
    a.pack.cursor = Some(pile);
    act(&mut l, &mut w, &mut a, Command::Spread(brush));
    assert_eq!(a.pack.cursor.unwrap().count, 2);
    for i in [0, 14] {
        assert_eq!(l.viewer_storage(&a).unwrap()[i], Some(gem));
    }
    act(
        &mut l,
        &mut w,
        &mut a,
        Command::SwapBelt(Slot::Chest(14), 1),
    );
    assert_eq!(a.pack.items.belt[1], Some(gem));
    l.entities[0].at[0] += 6.;
    act(&mut l, &mut w, &mut a, Command::Spread(brush));
    assert_eq!(a.station, Station::Closed);
    assert_eq!(a.pack.cursor, None);
    assert_eq!(
        a.pack
            .items
            .belt
            .iter()
            .flatten()
            .map(|s| s.count)
            .sum::<u8>(),
        3
    );
    assert_eq!(l.horses[&id].cargo[0], Some(gem));
    assert!(l.horses[&id].cargo[1..].iter().all(Option::is_none));
    l.wild_since.insert(id, 0);
    l.time = 1000;
    l.tick(&mut w, &[[FEET[0] + 200., FEET[1], FEET[2]]]);
    assert_eq!(l.horses[&id].cargo[0], Some(gem));
}
