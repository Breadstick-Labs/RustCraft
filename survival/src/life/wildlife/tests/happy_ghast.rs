use super::*;
use crate::environment::{CLOUD_BASE, CLOUD_HEIGHT, Weather};
use Creature::HappyGhast;

#[test]
fn snowballs_lure_adults_and_only_a_bare_adult_wants_a_harness() {
    let (arena, mut world) = arena();
    for (equipped, item, x, follow, fly) in [
        (false, 332, 6, true, false),
        (false, 332, 7, true, true),
        (false, 708, 16, true, true),
        (false, 708, 17, false, false),
        (true, 708, 10, false, false),
        (true, 332, 10, true, true),
    ] {
        let mut l = arena.clone();
        let id = add(&mut l, HappyGhast, 0, 0);
        if equipped {
            let mut mount = horses::Horse::stock(HappyGhast, id);
            mount.tack.armor = Some(Stack::one(708));
            l.horses.insert(id, mount);
        }
        let (mut a, p) = player(55, x);
        a.gear.offhand = Some(Stack::one(item));
        l.tick_players(&mut world, [(&a, &p)]);
        assert_eq!(
            l.brains[&id].plan.goal == Goal::Follow,
            follow,
            "{equipped} {item} {x}"
        );
        if follow {
            assert_eq!(mob(&l, id).at[0] > 0.5, fly);
        }
    }
}

#[test]
fn a_ghastling_prefers_a_visible_player_then_an_adult() {
    let (mut l, mut world) = arena();
    let id = add(&mut l, HappyGhast, 0, 0);
    l.entities[0].body = Body::Young(HappyGhast);
    add(&mut l, HappyGhast, -7, 0);
    let (a, mut p) = player(55, 10);
    l.tick_players(&mut world, [(&a, &p)]);
    let x = mob(&l, id).at[0];
    assert!(x > 0.5);
    p.feet = point(20, 0);
    l.tick_players(&mut world, [(&a, &p)]);
    assert!(mob(&l, id).at[0] < x);
}

#[test]
fn open_precipitation_or_cloud_contact_accelerates_recovery() {
    let (mut l, mut w) = arena();
    let x = (-20..20)
        .find(|&x| Weather::Rain.local(&w, x, 0).is_some())
        .unwrap();
    add(&mut l, HappyGhast, x, 0);
    let e = &mut l.entities[0];
    let base = e.at[1];
    let mut heal = |age, weather, y, roof| {
        w.set(x, Y + 5, 0, if roof { Block::Stone } else { Block::Air });
        e.age = age;
        e.health = 11;
        e.at[1] = y;
        let me = Mob::snapshot(e, &l.environment, false, 0).unwrap();
        super::super::happy_ghast::recover(&mut w, weather, me, e, 0);
        e.health
    };
    assert_eq!(heal(19, Weather::Rain, base, false), 11);
    assert_eq!(heal(20, Weather::Rain, base, false), 12);
    assert_eq!(heal(20, Weather::Rain, base, true), 11);
    assert_eq!(heal(20, Weather::Clear, base, false), 11);
    assert_eq!(heal(600, Weather::Clear, base, false), 12);
    assert_eq!(heal(20, Weather::Clear, CLOUD_BASE - 4., false), 12);
    assert_eq!(
        heal(20, Weather::Clear, CLOUD_BASE + CLOUD_HEIGHT + 0.1, false),
        11
    );
}
