use super::*;

const FEET: Point = [8.5, 116., 8.5];
const OBSERVER: Point = [8.5, 116., 12.5];

fn neighbors(beds: bool) -> (Life, World) {
    let mut l = Life::default();
    let mut w = World::new(65);
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    for x in 2..15 {
        for z in 2..15 {
            w.set(x, 115, z, Block::Stone);
        }
    }
    if beds {
        for x in 8..=10 {
            w.set(x, 116, 4, Block::BedHeadNorth);
            w.set(x, 116, 5, Block::BedFootNorth);
        }
    }
    l.set_world_time(0);
    for dx in [0., 1.] {
        l.entity(
            [FEET[0] + dx, FEET[1], FEET[2]],
            Body::Creature(Creature::Villager),
            20,
        );
    }
    (l, w)
}

fn stock(l: &mut Life, id: u64, items: &[Stack]) {
    let farm = l
        .careers
        .entry(id)
        .or_default()
        .farm
        .get_or_insert_with(Default::default);
    for &s in items {
        assert_eq!(farm.store(s), None);
    }
}

fn count(l: &Life, id: u64, item: u16) -> u16 {
    l.careers
        .get(&id)
        .and_then(|c| c.farm.as_ref())
        .map_or(0, |f| f.count(item))
}

fn kids(l: &Life) -> usize {
    l.entities
        .iter()
        .filter(|e| matches!(e.body, Body::Young(Creature::Villager)))
        .count()
}

fn advance(l: &mut Life, w: &mut World, n: usize) {
    for _ in 0..n {
        l.tick(w, &[OBSERVER, OBSERVER]);
    }
}

#[test]
fn neighbors_breed_from_mixed_stores_and_use_their_food_once() {
    let (mut l, mut w) = neighbors(true);
    stock(
        &mut l,
        1,
        &[stack(BREAD, 2), stack(CARROT, 3), stack(POTATO, 1)],
    );
    stock(&mut l, 2, &[stack(BEETROOT, 12)]);
    advance(&mut l, &mut w, 80);
    assert_eq!(kids(&l), 1);
    for item in [BREAD, CARROT, POTATO] {
        assert_eq!(count(&l, 1, item), 0);
    }
    assert_eq!(count(&l, 2, BEETROOT), 0);
    for id in [1, 2] {
        assert!(l.environment.cooldown[&id] > l.time);
        stock(&mut l, id, &[stack(BREAD, 3)]);
    }
    advance(&mut l, &mut w, 100);
    assert_eq!(kids(&l), 1);
    assert_eq!((count(&l, 1, BREAD), count(&l, 2, BREAD)), (3, 3));
}

#[test]
fn a_completed_attempt_without_a_spare_bed_uses_each_meal() {
    let (mut l, mut w) = neighbors(false);
    stock(&mut l, 1, &[stack(CARROT, 12)]);
    stock(&mut l, 2, &[stack(BREAD, 3)]);
    advance(&mut l, &mut w, 80);
    assert_eq!(kids(&l), 0);
    assert_eq!((count(&l, 1, CARROT), count(&l, 2, BREAD)), (0, 0));
    assert!(l.environment.cooldown.is_empty());
}

#[test]
fn one_neighbor_can_pick_up_a_meal_and_receive_a_loose_gift() {
    let (mut l, mut w) = neighbors(false);
    l.drop_stack(FEET, stack(BREAD, 40));
    l.entities[2].age = 100;
    advance(&mut l, &mut w, 1);
    assert_eq!(count(&l, 1, BREAD), 20);
    let loose = l
        .entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if e.health > 0 && s.id == BREAD => Some(s.count),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(loose, [20]);
    assert_eq!(count(&l, 2, BREAD), 0);
}

#[test]
fn a_mixed_attempt_without_a_bed_cannot_reuse_direct_bread() {
    let (mut l, mut w) = neighbors(false);
    stock(&mut l, 2, &[stack(BEETROOT, 24)]);
    let mut a = Explorer {
        owner: 42,
        ..Explorer::default()
    };
    a.pack.items.belt[0] = Some(stack(BREAD, 3));
    let aim = Aim {
        feet: [8.5, 116., 10.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: None,
        can_place: false,
    };
    assert!(l.villager_use(&mut w, &mut a, aim, 0, None));
    assert_eq!(a.pack.items.belt[0], None);
    advance(&mut l, &mut w, 80);
    assert_eq!(kids(&l), 0);
    assert!(l.environment.cooldown.is_empty());
    assert_eq!(count(&l, 2, BEETROOT), 12);
    assert!(!l.environment.love.contains_key(&1));
    assert_eq!(l.families.forget(1), None);
    l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    assert!(!l.pay_villager_meals([1, 2]));
    assert_eq!(count(&l, 2, BEETROOT), 12);
}

#[test]
fn direct_bread_pays_once_even_if_that_parent_also_has_stores() {
    let (mut l, mut w) = neighbors(true);
    stock(&mut l, 1, &[stack(POTATO, 12)]);
    stock(&mut l, 2, &[stack(BEETROOT, 12)]);
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(stack(BREAD, 6));
    let aim = Aim {
        feet: [8.5, 116., 10.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: None,
        can_place: false,
    };
    for _ in 0..2 {
        assert!(l.villager_use(&mut w, &mut a, aim, 0, None));
        assert_eq!(a.pack.items.belt[0], Some(stack(BREAD, 3)));
    }
    advance(&mut l, &mut w, 30);
    assert_eq!(count(&l, 2, BEETROOT), 12);
    l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    advance(&mut l, &mut w, 50);
    assert_eq!(kids(&l), 1);
    assert_eq!((count(&l, 1, POTATO), count(&l, 2, BEETROOT)), (12, 0));
    assert!(l.environment.love.is_empty());
}

#[test]
fn neither_parent_pays_when_one_cannot_afford_a_meal() {
    let (mut l, mut w) = neighbors(true);
    stock(&mut l, 1, &[stack(POTATO, 12)]);
    stock(&mut l, 2, &[stack(BEETROOT, 11), stack(WHEAT, 24)]);
    assert!(!l.pay_villager_meals([1, 1]));
    assert!(!l.pay_villager_meals([1, 2]));
    advance(&mut l, &mut w, 80);
    assert_eq!(kids(&l), 0);
    assert_eq!((count(&l, 1, POTATO), count(&l, 2, BEETROOT)), (12, 11));
}

#[test]
fn meals_follow_slot_order_and_leftovers_count_toward_the_next_attempt() {
    let (mut l, mut w) = neighbors(false);
    stock(&mut l, 1, &[stack(CARROT, 11), stack(BREAD, 1)]);
    stock(
        &mut l,
        2,
        &[stack(SEEDS, 7), stack(BREAD, 1), stack(CARROT, 11)],
    );
    assert!(l.pay_villager_meals([1, 2]));
    advance(&mut l, &mut w, 22);
    l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    assert_eq!(l.careers[&1].farm.as_ref().unwrap().remainder, 3);
    assert_eq!(l.careers[&2].farm.as_ref().unwrap().remainder, 0);
    assert_eq!((count(&l, 2, SEEDS), count(&l, 2, CARROT)), (7, 3));
    for id in [1, 2] {
        stock(&mut l, id, &[stack(BREAD, 2)]);
        assert!(!l.careers[&id].willing());
        stock(&mut l, id, &[stack(POTATO, 1)]);
        assert!(l.careers[&id].willing());
    }
    assert!(l.pay_villager_meals([1, 2]));
    for c in l.careers.values() {
        let f = c.farm.as_ref().unwrap();
        assert_eq!((f.remainder, f.food()), (0, 0));
    }
}

#[test]
fn old_farms_default_to_zero_and_invalid_remainders_are_rejected() {
    let mut saved = serde_json::to_value(Farm::default()).unwrap();
    saved.as_object_mut().unwrap().remove("remainder");
    assert_eq!(
        serde_json::from_value::<Farm>(saved.clone())
            .unwrap()
            .remainder,
        0
    );
    for value in [4, 255, 256, -1] {
        saved["remainder"] = value.into();
        assert!(serde_json::from_value::<Farm>(saved.clone()).is_err());
    }
}

#[test]
fn sharing_distinguishes_size_nutrition_and_profession() {
    use Profession::{Farmer, Unemployed};
    let hungry = Neighbor {
        at: FEET,
        needs_food: true,
        job: Unemployed,
    };
    let full = Neighbor {
        needs_food: false,
        ..hungry
    };
    let farmer = Neighbor {
        job: Farmer,
        ..full
    };
    let mut f = Farm::default();
    for (n, give) in [
        (6, None),
        (24, None),
        (25, Some(1)),
        (32, Some(8)),
        (33, Some(16)),
        (64, Some(32)),
    ] {
        f.slots[0] = Some(stack(BREAD, n));
        assert_eq!(
            f.gifts(Unemployed, hungry).next().map(|(_, s)| s.count),
            give
        );
        assert!(f.gifts(Unemployed, full).next().is_none());
        assert_eq!(f.gifts(Farmer, full).next().map(|(_, s)| s.count), give);
    }
    f.slots[0] = Some(stack(BREAD, 25));
    f.slots[1] = Some(stack(SEEDS, 25));
    let hungry_farmer = Neighbor {
        needs_food: true,
        ..farmer
    };
    assert_eq!(
        f.gifts(Unemployed, hungry_farmer).collect::<Vec<_>>(),
        [(0, Stack::one(BREAD)), (1, Stack::one(SEEDS))]
    );
    f.slots[1] = None;
    f.slots[0] = Some(stack(WHEAT, 32));
    assert!(f.gifts(Farmer, hungry).next().is_none());
    f.slots[1] = Some(stack(WHEAT, 1));
    assert_eq!(f.gifts(Farmer, full).next(), Some((0, stack(WHEAT, 8))));
    assert!(f.gifts(Unemployed, hungry).next().is_none());
    assert_eq!(f.gifts(Farmer, farmer).next(), Some((0, stack(WHEAT, 8))));
    f.slots[1] = None;
    for s in [
        Stack::one(SEEDS),
        Stack::one(BEETROOT_SEEDS),
        Stack::one(WHEAT),
        BONE_MEAL,
    ] {
        f.slots[0] = Some(Stack { count: 25, ..s });
        assert_eq!(f.gifts(Unemployed, farmer).next(), Some((0, s)));
        assert!(f.gifts(Farmer, farmer).next().is_none());
        assert!(f.gifts(Farmer, hungry).next().is_none());
    }
}

#[test]
fn walls_and_distance_prevent_gifts() {
    for (gap, wall) in [(2., true), (2.5, false)] {
        let (mut l, mut w) = neighbors(false);
        l.entities[1].at[0] = FEET[0] + gap;
        if wall {
            for y in 116..=118 {
                w.set(9, y, 8, Block::Stone);
            }
        }
        stock(&mut l, 1, &[stack(BREAD, 60)]);
        advance(&mut l, &mut w, 1);
        assert_eq!(count(&l, 1, BREAD), 60);
    }
}

#[test]
fn only_farmers_collect_bone_meal_and_players_keep_priority() {
    let (mut l, mut w) = neighbors(false);
    l.entities[1].at[0] += 4.;
    for s in [BONE_MEAL, Stack::one(SEEDS), Stack::one(BREAD)] {
        l.drop_stack(FEET, s);
        l.entities.last_mut().unwrap().age = 50;
    }
    l.tick(&mut w, &[FEET]);
    assert_eq!(count(&l, 1, BREAD), 0);
    advance(&mut l, &mut w, 20);
    assert_eq!((count(&l, 1, BREAD), count(&l, 1, SEEDS)), (1, 1));
    assert_eq!(count(&l, 1, BONE_MEAL.id), 0);
    // Keep the new post and the loose meal within reach at assignment.
    w.set(7, 116, 8, Block::Composter);
    l.entities[0].at = FEET;
    l.time += 20;
    let m = Mob::snapshot(&l.entities[0], &l.environment, false, l.time).unwrap();
    l.assign_work(&mut w, &[(0, m)], &[]);
    assert_eq!(
        l.entities[0].villager().unwrap().profession,
        Profession::Farmer
    );
    assert_eq!(count(&l, 1, BONE_MEAL.id), 1);
}

fn bread_in_transit(l: &Life) -> u16 {
    l.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if s.id == BREAD && e.health > 0 => Some(u16::from(s.count)),
            _ => None,
        })
        .sum()
}

#[test]
fn surplus_is_thrown_and_can_be_collected_after_a_reload() {
    let (mut l, mut w) = neighbors(false);
    l.entities[1].at[0] += 1.;
    stock(&mut l, 1, &[stack(BREAD, 60)]);
    advance(&mut l, &mut w, 1);
    assert_eq!((count(&l, 1, BREAD), bread_in_transit(&l)), (30, 30));
    assert_eq!(count(&l, 2, BREAD), 0);
    l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    advance(&mut l, &mut w, 24);
    assert_eq!(
        (
            count(&l, 1, BREAD),
            count(&l, 2, BREAD),
            bread_in_transit(&l)
        ),
        (24, 30, 6)
    );
    advance(&mut l, &mut w, 20);
    assert_eq!((count(&l, 1, BREAD), count(&l, 2, BREAD)), (24, 36));
    assert_eq!(bread_in_transit(&l), 0);
}

#[test]
fn a_hopper_can_intercept_a_gift_before_its_recipient() {
    let (mut l, mut w) = neighbors(false);
    l.entities[1].at[0] += 1.;
    let drain = [10, 115, 8];
    assert!(l.change(&mut w, drain, Block::Hopper));
    l.machines.edit(&mut w, drain, [1., 0., 0.], [0, -1, 0]);
    stock(&mut l, 1, &[stack(BREAD, 40)]);
    advance(&mut l, &mut w, 24);
    let caught = l
        .hopper(drain)
        .unwrap()
        .iter()
        .flatten()
        .filter(|s| s.id == BREAD)
        .map(|s| u16::from(s.count))
        .sum::<u16>();
    assert_eq!(caught, 20);
    assert_eq!(
        count(&l, 1, BREAD) + count(&l, 2, BREAD) + bread_in_transit(&l) + caught,
        40
    );
}
