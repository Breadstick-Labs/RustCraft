use super::*;
use crate::alchemy::Effect;

fn flower(meta: u64) -> Stack {
    Stack {
        meta,
        ..Stack::one(250)
    }
}

fn stew(meta: u64) -> Stack {
    Stack {
        meta,
        ..Stack::one(682)
    }
}

#[test]
fn only_brown_adults_take_a_flower_and_milk_does_not_spend_it() {
    let (empty, mut w) = arena();
    for (item, meta, effect, ticks) in [
        (flower(9), 5, Effect::NightVision, 100),
        (Stack::one(4370), 5, Effect::NightVision, 100),
        (flower(6), 4, Effect::Weakness, 140),
        (flower(8), 4, Effect::Weakness, 140),
        (flower(10), 4, Effect::Weakness, 140),
        (flower(11), 4, Effect::Weakness, 140),
    ] {
        for (young, coat) in [(false, 1), (false, 0), (true, 1), (true, 0)] {
            let (mut a, mut p) = farmer(Survival);
            p.pitch = (Mooshroom.species().dimensions(young)[1] * 0.5 - 1.62).atan2(2.);
            let mut l = empty.clone();
            let body = if young {
                Body::Young(Mooshroom)
            } else {
                Body::Creature(Mooshroom)
            };
            l.entity(point(0, -2), body, 10);
            l.entities[0].fleece = coat;
            let fed = !young && coat == 1;
            let mirror = Life {
                entities: l.visible(p.feet),
                ..Life::default()
            };
            assert_eq!(
                mirror.feeding_target_stack(&mut w, &p, None, item),
                fed.then_some(Mooshroom)
            );
            a.pack.items.belt[0] = Some(item);
            press(&mut l, &mut w, &mut a, &p, Use);
            assert_eq!(
                a.pack.items.belt[0],
                (!fed).then_some(item),
                "{item:?} {body:?} {coat}"
            );
            assert!(l.environment.love.is_empty());
            if young {
                l.entities[0].body = Body::Creature(Mooshroom);
            }
            a.pack.items.belt[0] = Some(Stack::one(325));
            press(&mut l, &mut w, &mut a, &p, Use);
            assert_eq!(a.pack.items.belt[0], Some(Stack::one(335)));
            for first in [true, false] {
                l = reload(&l);
                a.pack.items.belt[0] = Some(Stack::one(281));
                press(&mut l, &mut w, &mut a, &p, Use);
                let result = a.pack.items.belt[0].unwrap();
                if first && fed {
                    assert_eq!(result, stew(meta));
                    let dose = result.stew_effect().unwrap();
                    assert_eq!((dose.effect, dose.ticks), (effect, ticks));
                } else {
                    assert_eq!(result, Stack::one(282));
                }
            }
        }
    }
}

#[test]
fn a_pending_serving_stays_with_its_animal_through_lightning_and_two_farmers() {
    let (mut l, mut w) = arena();
    let (mut a, p) = farmer(Survival);
    let (mut b, _) = player(99, 0);
    let id = add(&mut l, Mooshroom, 0, -2);
    l.entities[0].fleece = 1;
    add(&mut l, Mooshroom, 8, 0);
    a.pack.items.belt[0] = Some(Stack {
        count: 2,
        ..flower(9)
    });
    press(&mut l, &mut w, &mut a, &p, Use);
    assert_eq!(a.pack.items.belt[0], Some(flower(9)));
    b.pack.items.belt[0] = Some(flower(6));
    press(&mut l, &mut w, &mut b, &p, Use);
    assert_eq!(b.pack.items.belt[0], Some(flower(6)));
    assert!(b.journal.used.is_empty());
    l.entities.reverse();
    l.strike_creatures(
        &mut w,
        crate::environment::Lightning {
            at: [0, Y, -2],
            tick: l.time,
        },
    );
    l = reload(&l);
    assert_eq!(mob(&l, id).fleece, 0);
    for (actor, product) in [(&mut b, stew(5)), (&mut a, Stack::one(282))] {
        actor.pack.items.belt[0] = Some(Stack::one(281));
        press(&mut l, &mut w, actor, &p, Use);
        assert_eq!(actor.pack.items.belt[0], Some(product));
    }
    assert_eq!(a.journal.used[&250], 1);
}

#[test]
fn full_inventory_handles_single_and_stacked_bowls_once() {
    for (mode, count) in [(Survival, 1), (Survival, 2), (Creative, 2)] {
        let (mut l, mut w) = arena();
        let (mut a, p) = farmer(mode);
        add(&mut l, Mooshroom, 0, -2);
        l.entities[0].fleece = 1;
        a.pack.items.belt.fill(Some(Stack::one(1)));
        a.pack.items.bag.fill(Some(Stack::one(1)));
        a.pack.items.belt[0] = Some(flower(10));
        press(&mut l, &mut w, &mut a, &p, Use);
        assert_eq!(
            a.pack.items.belt[0],
            (mode == Creative).then_some(flower(10))
        );
        let input = Stack {
            count,
            ..Stack::one(281)
        };
        a.pack.items.belt[0] = Some(input);
        press(&mut l, &mut w, &mut a, &p, Use);
        press(&mut l, &mut w, &mut a, &p, RepeatUse);
        if mode == Creative {
            assert_eq!(a.pack.items.belt[0], Some(input));
            assert!(drops(&l).is_empty());
        } else if count == 1 {
            assert_eq!(a.pack.items.belt[0], Some(stew(4)));
            assert!(drops(&l).is_empty());
        } else {
            assert_eq!(a.pack.items.belt[0], Some(Stack::one(281)));
            assert_eq!(drops(&l), [stew(4)]);
        }
        assert_eq!(a.journal.used[&281], 1);
        a.pack.items.belt[1] = None;
        a.pack.items.belt[0] = Some(Stack::one(281));
        press(&mut l, &mut w, &mut a, &p, Use);
        assert_eq!(
            a.pack.items.belt[usize::from(mode == Creative)],
            Some(Stack::one(282))
        );
    }
}

#[test]
fn shearing_and_death_discard_a_prepared_serving() {
    for change in ["brown", "red", "death"] {
        let (mut l, mut w) = arena();
        let (mut a, p) = farmer(Survival);
        let id = add(&mut l, Mooshroom, 0, -2);
        l.entities[0].fleece = 1;
        assert!(
            serde_json::to_value(&l.families)
                .unwrap()
                .get("stews")
                .is_none()
        );
        a.pack.items.belt[0] = Some(flower(9));
        press(&mut l, &mut w, &mut a, &p, Use);
        l = reload(&l);
        assert_eq!(l.families.stews[&id], stew(5));
        if change == "death" {
            let animal = l.entities.remove(0);
            l.finish_creature(&mut w, animal, 0);
        } else {
            if change == "red" {
                l.strike_creatures(
                    &mut w,
                    crate::environment::Lightning {
                        at: [0, Y, -2],
                        tick: l.time,
                    },
                );
            }
            a.pack.items.belt[0] = Some(Stack::one(359));
            press(&mut l, &mut w, &mut a, &p, Use);
            assert!(matches!(mob(&l, id).body, Body::Creature(Cow)));
            assert_eq!(
                drops(&l),
                [Stack {
                    count: 5,
                    ..Stack::one(if change == "red" { 40 } else { 39 })
                }]
            );
        }
        assert!(reload(&l).families.stews.is_empty());
    }
}

#[test]
fn invalid_supplies_and_unrelated_saved_items_cannot_be_served() {
    let (mut l, mut w) = arena();
    let (mut a, p) = farmer(Survival);
    let id = add(&mut l, Mooshroom, 0, -2);
    l.entities[0].fleece = 1;
    for item in [
        flower(25),
        Stack {
            count: 0,
            ..flower(9)
        },
        Stack::one(39),
    ] {
        a.pack.items.belt[0] = Some(item);
        assert!(!l.pet_use(&mut a, 0, 0, item.id));
        assert!(l.families.stews.is_empty());
    }
    l.families.stews.insert(id, Stack::one(264));
    l = reload(&l);
    a.pack.items.belt[0] = Some(Stack::one(281));
    press(&mut l, &mut w, &mut a, &p, Use);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(282)));
}
