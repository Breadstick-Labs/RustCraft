use super::*;
use crate::travel::Dimension;
use pandas::Meal;

fn restart(life: &Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap()
}

fn safe(life: &Life) -> bool {
    Life::check_custody(
        [(Dimension::Overworld, life)].into_iter(),
        std::iter::empty(),
    )
    .is_ok()
}

fn bamboo() -> Stack {
    Stack {
        count: 64,
        ..Stack::one(203)
    }
}

fn offer(life: &mut Life, food: Stack, x: i32) {
    life.drop_stack(point(x, 0), food);
    life.entities.last_mut().unwrap().age = 10;
}

#[test]
fn adult_forages_then_finishes_a_whole_meal_after_a_checkpoint() {
    for food in [bamboo(), Stack::one(354)] {
        let (mut l, mut w) = arena();
        let id = panda(&mut l, 0, 0, 0, false);
        let player = point(-17, 0);
        assert!(
            serde_json::to_value(&l).unwrap()["families"]
                .get("panda_meals")
                .is_none()
        );
        l = restart(&l);
        offer(&mut l, food, 5);
        ticks(&mut l, &mut w, player, 55);
        assert!(mob(&l, id).at[0] > 2.);
        assert_eq!(l.entities.len(), 1);
        assert!(safe(&l));
        assert_eq!(l.physical_stacks().filter(|s| *s == food).count(), 1);
        let Meal::Biting { food: held, left } = l.families.panda_meals[&id] else {
            panic!()
        };
        assert_eq!(held, food);
        let visible = l.visible(player);
        let view = visible.iter().find(|e| e.id == id).unwrap();
        assert!(view.panda_chewing() && view.valid_pose());
        l = restart(&l);
        // Chewing advances with the animal, even if the pickup rule changes.
        // Neither saving nor leaving a dormant column consumes a bite.
        l.rules.mob_griefing = false;
        l.tick(&mut w, &[]);
        ticks(&mut l, &mut w, player, usize::from(left - 1));
        assert!(matches!(
            l.families.panda_meals[&id],
            Meal::Biting { left: 1, .. }
        ));
        ticks(&mut l, &mut w, player, 1);
        assert!(l.families.panda_meals.is_empty());
        assert!(!l.physical_stacks().any(|item| item == food));
        assert!(!l.resident_views()[0].panda_chewing());
        assert!(safe(&l));
    }
}

#[test]
fn only_one_adult_can_claim_a_stack_and_only_one_death_pays_it_out() {
    let (mut l, mut w) = arena();
    panda(&mut l, 0, 0, 0, false);
    panda(&mut l, 1, 0, 0, false);
    offer(&mut l, bamboo(), 0);
    ticks(&mut l, &mut w, point(-17, 0), 1);
    l = restart(&l);
    assert_eq!(l.families.panda_meals.len(), 1);
    let id = *l.families.panda_meals.keys().next().unwrap();
    assert_eq!(l.physical_stacks().filter(|s| *s == bamboo()).count(), 1);
    let mut dead = mob(&l, id).clone();
    dead.health = 0;
    l.creature_loot(&dead, 0);
    l.creature_loot(&dead, 0);
    assert_eq!(
        l.entities
            .iter()
            .filter(|e| matches!(e.body, Body::Drop(s) if s == bamboo()))
            .count(),
        1
    );
    assert!(l.families.panda_meals.is_empty());
    assert!(safe(&l));
}

#[test]
fn a_warning_interrupts_chewing_and_returns_the_entire_stack_with_a_cooldown() {
    let (mut l, mut w) = arena();
    let id = panda(&mut l, 0, 0, 0, false);
    offer(&mut l, bamboo(), 0);
    ticks(&mut l, &mut w, point(-17, 0), 10);
    l = restart(&l);
    let (actor, p) = player(41, -2);
    l.alarm(id, actor.owner, p.feet);
    l.tick_players(&mut w, [(&actor, &p)]);
    l = restart(&l);
    assert!(matches!(
        l.families.panda_meals[&id],
        Meal::Cooling(200..=3180)
    ));
    assert!(!l.resident_views().iter().any(ActorView::panda_chewing));
    ticks(&mut l, &mut w, point(-17, 0), 20);
    assert_eq!(
        l.entities
            .iter()
            .filter(|e| matches!(e.body, Body::Drop(s) if s == bamboo()))
            .count(),
        1
    );
    assert_eq!(l.physical_stacks().filter(|s| *s == bamboo()).count(), 1);
    assert!(safe(&l));
}

#[test]
fn a_panda_respects_pickup_delays_walls_age_and_the_griefing_rule() {
    let (mut l, mut w) = arena();
    panda(&mut l, 0, 0, 0, false);
    panda(&mut l, 5, 0, 0, true);
    for y in Y..Y + 3 {
        for z in -4..=4 {
            w.set(2, y, z, Block::Stone);
        }
    }
    let observer = point(-17, 0);
    offer(&mut l, Stack::one(260), 0);
    offer(&mut l, bamboo(), 5);
    ticks(&mut l, &mut w, observer, 10);
    assert!(l.families.panda_meals.is_empty());
    let at = l.entities[0].at;
    l.drop_stack(at, Stack::one(354));
    ticks(&mut l, &mut w, observer, 1);
    assert!(l.families.panda_meals.is_empty());
    l.rules.mob_griefing = false;
    l.entities.last_mut().unwrap().age = 10;
    ticks(&mut l, &mut w, observer, 1);
    assert!(l.families.panda_meals.is_empty());
    l.rules.mob_griefing = true;
    ticks(&mut l, &mut w, observer, 1);
    assert_eq!(l.families.panda_meals.len(), 1);
    assert_eq!(
        l.families.panda_meals[&l.entities[0].id].food(),
        Some(Stack::one(354))
    );
}

#[test]
fn saves_reject_forged_panda_meals_and_future_owners() {
    let (mut l, _) = arena();
    let id = panda(&mut l, 0, 0, 0, false);
    let meal = Meal::Biting {
        food: bamboo(),
        left: 80,
    };
    l.families.panda_meals.insert(id, meal);
    assert!(safe(&l));
    for invalid in [
        Meal::Biting {
            food: Stack::one(260),
            left: 40,
        },
        Meal::Biting {
            food: Stack {
                count: 65,
                ..bamboo()
            },
            left: 100,
        },
        Meal::Biting {
            food: bamboo(),
            left: 0,
        },
        Meal::Biting {
            food: bamboo(),
            left: 121,
        },
        Meal::Cooling(0),
        Meal::Cooling(3181),
    ] {
        l.families.panda_meals.insert(id, invalid);
        assert!(!safe(&l), "{invalid:?}");
    }
    l.families.panda_meals.insert(id, meal);
    l.entities[0].body = Body::Young(Panda);
    assert!(!safe(&l));
    l.entities[0].body = Body::Creature(Panda);
    l.families.panda_meals.insert(id + 1, meal);
    assert!(!safe(&l));
    let birth = panda(&mut l, 4, 0, 0, false);
    assert_eq!(birth, id + 1);
    assert!(!l.families.panda_meals.contains_key(&birth));
    assert!(safe(&l));
}
