use super::*;
use crate::alchemy::{Delivery, Formula, Grade, Kind};
use crate::environment::Lightning;
use rustcraft_voxel::{Generator, millwater};

fn bolt() -> Lightning {
    Lightning {
        at: [0, Y, 0],
        tick: 1,
    }
}

#[test]
fn a_villager_of_either_age_becomes_one_persistent_adult_witch_even_when_wounded() {
    for difficulty in [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard] {
        for baby in [false, true] {
            let (mut l, mut w) = arena();
            l.rules.spawn_monsters = true;
            l.rules.difficulty = difficulty;
            let body = if baby {
                Body::Young(Villager)
            } else {
                Body::Creature(Villager)
            };
            l.entity(point(0, 0), body, 1);
            let id = l.next_id;
            if baby {
                l.names.insert(id, "Bea".into());
                w.set(0, Y + 1, 0, Block::Stone);
            }
            for dose in Formula::find(Kind::Weakness, Grade::Base)
                .unwrap()
                .doses(Delivery::Drink)
            {
                l.alchemy.apply_coating(id, Villager, dose);
            }
            l.wild_since.insert(id, 0);
            l.recent_hits.remember(id, 0);
            l.burning.insert(id, 40);
            l.environment.love.insert(id, 500);
            l.environment.cooldown.insert(id, 600);
            l.creature_recovery.insert(id, (5, 4));
            l = reload(&l);
            l.strike_creatures(&mut w, bolt());
            l = reload(&l);
            let e = mob(&l, id);
            assert!(
                matches!(e.body, Body::Creature(Witch)),
                "{difficulty:?} baby{baby} {e:?}"
            );
            assert_eq!((e.at, e.health, e.form), (point(0, 0), 26, Form::Natural));
            assert_eq!(l.entities.len(), 1);
            assert_eq!(e.weapon(), crate::life::Weapon::Potion);
            assert_eq!(l.names.get(&id).map(String::as_str), baby.then_some("Bea"));
            assert!(l.alchemy.weak(id));
            assert!(!l.wild_since.contains_key(&id));
            assert!(l.recent_hits.is_empty());
            assert!(!l.creature_recovery.contains_key(&id));
            assert!(!l.burning.contains_key(&id));
            assert!(!l.environment.love.contains_key(&id));
            assert!(!l.environment.cooldown.contains_key(&id));
            l.retire_wildlife(&w, &[Observer::at(point(140, 0))]);
            assert_eq!(mob(&l, id).health, 26);
        }
    }
}

#[test]
fn adult_and_child_contacts_check_both_body_edges_without_loading_neighbors() {
    let (_, mut w) = arena();
    let before = w.loaded_count();
    for (x, y, z, adult, child) in [
        (3.244, 0., -3.244, true, true),
        (-3.246, 0., 3.246, true, false),
        (3.299, 0., 0., true, false),
        (3.301, 0., 0., false, false),
        (0., 0., -3.301, false, false),
        (0., 8.999, 0., true, true),
        (0., 9., 0., false, false),
        (0., -3.979, 0., true, true),
        (0., -3.981, 0., true, false),
        (0., -4.94, 0., true, false),
        (0., -4.96, 0., false, false),
    ] {
        let mut l = Life::default();
        for (body, expected) in [
            (Body::Creature(Villager), adult),
            (Body::Young(Villager), child),
        ] {
            l.entities.clear();
            l.entity([0.5 + x, Y as f32 + y, 0.5 + z], body, 20);
            l.strike_creatures(&mut w, bolt());
            let e = &l.entities[0];
            assert_eq!(
                matches!(e.body, Body::Creature(Witch)),
                expected,
                "{x} {y} {z} {e:?}"
            );
            assert_eq!(e.health, if expected { 26 } else { 20 });
        }
    }
    let mut l = Life::default();
    add(&mut l, Villager, 31, 0);
    add(&mut l, Villager, 32, 0);
    l.strike_creatures(
        &mut w,
        Lightning {
            at: [31, Y, 0],
            ..bolt()
        },
    );
    assert!(matches!(l.entities[0].body, Body::Creature(Witch)));
    assert!(matches!(l.entities[1].body, Body::Creature(Villager)));
    assert_eq!(w.loaded_count(), before);
}

#[test]
fn a_paid_farmers_trade_ends_with_conversion_for_both_observers() {
    use villagers::{Career, Origin, Outfit, Profession};
    let (mut l, mut w) = arena();
    let id = add(&mut l, Villager, 0, 0);
    l.entities[0].form = Form::Villager {
        outfit: Outfit {
            origin: Origin::Desert,
            profession: Profession::Farmer,
        },
        exhausted: false,
    };
    l.careers.insert(id, Career::legacy(&l.entities[0]));
    let (mut a, p) = player(37, 5);
    let (b, q) = player(52, 7);
    let offer = Profession::Farmer.offer().unwrap();
    a.pack.items.belt[0] = Some(offer.buys);
    assert!(l.villager_use(&mut w, &mut a, near(), 0, None));
    let paid = a.pack.items.clone();
    assert_ne!(paid.belt[0], Some(offer.buys));
    l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    l.rules.spawn_monsters = true;
    l = reload(&l);
    l.environment.lightning = Some(Lightning {
        tick: l.time + 1,
        ..bolt()
    });
    l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    assert_eq!(l.environment.lightning.unwrap().tick, l.time);
    l = reload(&l);
    assert!(!l.careers.contains_key(&id));
    assert!(!l.villager_use(&mut w, &mut a, near(), 0, None));
    assert_eq!(a.pack.items, paid);
    for feet in [p.feet, q.feet] {
        let view = l.visible(feet);
        assert_eq!(view.iter().filter(|e| e.id == id).count(), 1);
        let e = view.iter().find(|e| e.id == id).unwrap();
        assert!(matches!(e.body, Body::Creature(Witch)));
        assert_eq!(e.health, 26);
    }
    assert!(l.entities.iter().all(|e| !matches!(e.body, Body::Drop(_))));
    for _ in 0..65 {
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        if !l.alchemy.payloads.is_empty() {
            break;
        }
    }
    assert_eq!(l.alchemy.payloads.len(), 1);
}

#[test]
fn disabled_spawning_peaceful_and_traders_keep_ordinary_lightning_damage() {
    for (kind, difficulty, enabled) in [
        (Villager, Difficulty::Peaceful, true),
        (Villager, Difficulty::Normal, false),
        (WanderingTrader, Difficulty::Hard, true),
    ] {
        let (mut l, mut w) = arena();
        l.rules.spawn_monsters = enabled;
        l.rules.difficulty = difficulty;
        let id = add(&mut l, kind, 0, 0);
        l.strike_creatures(&mut w, bolt());
        let e = mob(&l, id);
        assert!(matches!(e.body,Body::Creature(k) if k==kind));
        assert_eq!(e.health, 15);
        assert!(l.burning.contains_key(&id));
    }
}

#[test]
fn the_staffed_mill_keeps_its_trader_and_can_still_sell_one_basket() {
    let mut w = World::with_generator(64, Generator::Landmarks);
    let mut l = Life::default();
    let y = millwater::deck(w.seed()) + 1;
    l.tick_mill(&mut w, &[[26.5, y as f32, 0.5]]);
    let id = l.mill.as_ref().unwrap().trader.unwrap();
    let at = cell(mob(&l, id).at);
    l.strike_creatures(&mut w, Lightning { at, ..bolt() });
    l = reload(&l);
    assert!(matches!(mob(&l, id).body, Body::Creature(Villager)));
    assert_eq!(mob(&l, id).health, 15);
    let desk = l.mill.as_ref().unwrap().counter.unwrap();
    let (mut a, _) = player(37, 0);
    a.pack.items.belt[0] = Some(Stack {
        id: 124,
        count: 2,
        meta: 0,
    });
    assert!(l.use_counter(&mut w, &mut a, near(), desk));
    assert_eq!(
        a.pack.items.belt[0],
        Some(Stack {
            id: 297,
            count: 2,
            meta: 0
        })
    );
    assert_eq!(l.mill.as_ref().unwrap().stock, 0);
}

#[test]
fn lightning_converts_the_first_intersecting_villager_but_not_the_next_float_out() {
    // Strike column [6, 116, 6]. The nearest representable point inside
    // each face differs by age because the strike tests the original body.
    let (_, mut w) = arena();
    let strike = Lightning {
        at: [6, Y, 6],
        ..bolt()
    };
    let mut misses = Vec::new();
    for (body, left, right, low) in [
        (
            Body::Creature(Villager),
            3.2_f32,
            9.8_f32.next_down(),
            111.05_f32,
        ),
        (Body::Young(Villager), 3.255, 9.745, 112.02_f32.next_up()),
    ] {
        for (axis, inner, outer) in [
            (0, left, left.next_down()),
            (0, right, right.next_up()),
            (2, left, left.next_down()),
            (2, right, right.next_up()),
            (1, low, low.next_down()),
            (1, 125_f32.next_down(), 125.),
        ] {
            for (pos, hit) in [(inner, true), (outer, false)] {
                let mut l = Life::default();
                let mut at = point(6, 6);
                at[axis] = pos;
                l.entity(at, body, 20);
                l.strike_creatures(&mut w, strike);
                let e = &l.entities[0];
                if matches!(e.body, Body::Creature(Witch)) != hit {
                    misses.push((body, at, hit));
                }
            }
        }
    }
    assert!(misses.is_empty(), "{misses:?}");
}

#[test]
fn lightning_releases_the_reserved_post_and_bed_only_after_conversion() {
    use villagers::Profession::{Farmer, Unemployed};
    let (mut l, mut w) = arena();
    l.set_world_time(6000);
    l.rules.spawn_monsters = true;
    w.set(1, Y, 0, Block::Composter);
    w.set(0, Y, -2, Block::Bed);
    let id = add(&mut l, Villager, 0, 0);
    let observer = point(0, 2);
    ticks(&mut l, &mut w, observer, 1);
    let post = Some([1, Y, 0]);
    assert_eq!(l.careers[&id].claimed_post(&w, Farmer), post);
    assert!(!l.spare_bed(&mut w, observer));
    for (difficulty, x, converted) in [
        (Difficulty::Normal, 0, true),
        (Difficulty::Normal, -4, false),
        (Difficulty::Peaceful, 0, false),
    ] {
        let mut run = reload(&l);
        run.rules.difficulty = difficulty;
        run.strike_creatures(
            &mut w,
            Lightning {
                at: [x, Y, 0],
                ..bolt()
            },
        );
        run = reload(&run);
        assert_eq!(run.spare_bed(&mut w, observer), converted);
        assert_eq!(run.careers.contains_key(&id), !converted);
        let other = add(&mut run, Villager, 2, 0);
        ticks(&mut run, &mut w, observer, 1);
        run = reload(&run);
        assert!(!run.spare_bed(&mut w, observer));
        assert_eq!(run.careers.len(), 1);
        let holder = if converted { other } else { id };
        assert_eq!(run.careers[&holder].claimed_post(&w, Farmer), post);
        let expected = if converted { Farmer } else { Unemployed };
        assert_eq!(mob(&run, other).villager().unwrap().profession, expected);
    }
}
