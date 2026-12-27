use super::*;

const FARM: [Creature; 5] = [Chicken, Cow, Mooshroom, Pig, Sheep];

fn pen(kind: Creature, l: &mut Life, dx: f32, dy: f32, dz: f32) -> (u64, u64) {
    let [x, y, z] = point(0, 0);
    l.entity([x, y, z], Body::Young(kind), kind.max_hp());
    let child = l.next_id;
    l.entity(
        [x + dx, y + dy, z + dz],
        Body::Creature(kind),
        kind.max_hp(),
    );
    (child, l.next_id)
}

#[test]
fn juvenile_farm_animals_search_around_their_bounds_and_stop_close_by() {
    let (empty, mut w) = arena();
    for kind in FARM {
        let edge = if kind == Chicken { 8.35 } else { 8.675 };
        for (dx, dy, dz, found) in [
            (2.99, 0., 0., false),
            (3., 0., 0., true),
            (7.9, 0., 0., true),
            (8.1, 0., 0., true),
            (edge - 0.01, 0., 0., true),
            (edge + 0.01, 0., 0., false),
            (8., 0., 8., true),
            (5., 6., 0., false),
            (15.9, 0., 0., false),
            (16.1, 0., 0., false),
        ] {
            let mut l = empty.clone();
            let (child, adult) = pen(kind, &mut l, dx, dy, dz);
            l.tick(&mut w, &[point(0, -5)]);
            let plan = l.brains[&child].plan;
            assert_eq!(
                matches!(plan.goal, Goal::Follow | Goal::Gather),
                found,
                "{kind:?} {dx} {dy} {dz} {plan:?}"
            );
            if found {
                assert_eq!(plan.goal, Goal::Follow);
                assert_eq!(plan.focus, Some(Focus::Creature(adult)));
            }
        }
    }
}

#[test]
fn a_juvenile_keeps_its_chosen_adult_through_reload_until_sixteen_blocks() {
    let (empty, mut w) = arena();
    let players = [point(0, -5)];
    for kind in FARM {
        let mut base = empty.clone();
        let (child, adult) = pen(kind, &mut base, 6., 0., 0.);
        base.tick(&mut w, &players);
        assert_eq!(base.brains[&child].plan.goal, Goal::Follow);
        for (distance, retain) in [
            (2.99, false),
            (3., true),
            (15.9, true),
            (16., true),
            (16.1, false),
        ] {
            let mut l = reload(&base);
            let [x, y, z] = point(0, 0);
            l.entities[0].at = [x, y, z];
            l.entities[1].at = [x + distance, y, z];
            let rival = add(&mut l, kind, -4, 0);
            l.brains.get_mut(&child).unwrap().next_thought = 0;
            l.tick(&mut w, &players);
            let plan = l.brains[&child].plan;
            let chosen = if retain {
                Some(adult)
            } else if distance > 16. {
                Some(rival)
            } else {
                None
            };
            assert_eq!(
                plan.focus,
                chosen.map(Focus::Creature),
                "{kind:?} {distance} {plan:?}"
            );
            assert_eq!(plan.goal == Goal::Follow, chosen.is_some());
        }
        let mut l = reload(&base);
        l.entities.retain(|e| e.id != adult);
        l.brains.get_mut(&child).unwrap().next_thought = 0;
        l.tick(&mut w, &players);
        assert_ne!(l.brains[&child].plan.goal, Goal::Follow);
    }
}

#[test]
fn kids_require_a_visible_adult_between_five_and_sixteen_blocks_but_kits_never_follow() {
    let (empty, mut w) = arena();
    for blocked in [false, true] {
        if blocked {
            for y in Y..=Y + 2 {
                w.set(2, y, 0, Block::Stone);
            }
        }
        for kind in [Goat, Rabbit] {
            for distance in [4.99, 5., 7.9, 8.1, 15.9, 16., 16.1] {
                let mut l = empty.clone();
                let (child, adult) = pen(kind, &mut l, distance, 0., 0.);
                l.tick(&mut w, &[point(0, -5)]);
                let plan = l.brains[&child].plan;
                let follow = kind == Goat && !blocked && (5.0..=16.0).contains(&distance);
                assert_eq!(
                    matches!(plan.goal, Goal::Follow | Goal::Gather),
                    follow,
                    "{kind:?} {blocked} {distance} {plan:?}"
                );
                assert_eq!(plan.focus, follow.then_some(Focus::Creature(adult)));
            }
        }
        // Other farm animals sense their adult even through the wall.
        let mut l = empty.clone();
        let (child, adult) = pen(Cow, &mut l, 6., 0., 0.);
        l.tick(&mut w, &[point(0, -5)]);
        assert_eq!(l.brains[&child].plan.focus, Some(Focus::Creature(adult)));
    }
}

#[test]
fn juvenile_switches_from_an_adult_to_a_nearby_food_lure() {
    let (empty, mut w) = arena();
    for kind in FARM.into_iter().chain([Goat]) {
        let mut l = empty.clone();
        let (child, adult) = pen(kind, &mut l, 6., 0., 0.);
        let (mut a, p) = player(42, -6);
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(l.brains[&child].plan.focus, Some(Focus::Creature(adult)));
        a.pack.items.belt[0] = Some(Stack::one(match kind {
            Chicken => 295,
            Pig => crate::alchemy::CARROT,
            _ => 296,
        }));
        l.brains.get_mut(&child).unwrap().next_thought = 0;
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(l.brains[&child].plan.goal, Goal::Follow);
        assert_eq!(l.brains[&child].plan.destination, p.feet, "{kind:?}");
    }
}
