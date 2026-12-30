use super::*;
use crate::enchant::SOUL_SPEED;
use Creature::{Piglin, PiglinBrute, Pigman};

mod food;
mod guard;
mod nuggets;
mod stash;
mod view;

fn reload(l: &mut Life) {
    *l = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
    assert!(l.valid_barters());
}

fn drops(l: &Life) -> Vec<Stack> {
    l.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) => Some(s),
            _ => None,
        })
        .collect()
}

fn buyer() -> (Explorer, Player) {
    let (mut a, p) = player(8, 3);
    a.gear.armor[0] = Some(Stack::one(314));
    a.pack.items.belt[0] = Some(Stack::one(266));
    (a, p)
}

#[test]
fn every_ticket_produces_one_valid_stack_at_the_expected_weight_and_rank() {
    let mut ticket = 0;
    for (id, meta, weight, min, max) in [
        (403, 0, 5, 1, 1),
        (309, 0, 8, 1, 1),
        (373, 8195, 8, 1, 1),
        (373, 16387, 8, 1, 1),
        (373, 0, 10, 1, 1),
        (452, 0, 10, 10, 36),
        (368, 0, 10, 2, 4),
        (4373, 0, 10, 1, 1),
        (287, 0, 20, 3, 9),
        (560, 0, 20, 5, 12),
        (49, 0, 40, 1, 1),
        (4223, 0, 40, 1, 3),
        (385, 0, 40, 1, 1),
        (334, 0, 40, 2, 4),
        (88, 0, 40, 2, 8),
        (405, 0, 40, 2, 8),
        (582, 0, 40, 6, 12),
        (13, 0, 40, 8, 16),
        (174, 3, 40, 8, 16),
    ] {
        for _ in 0..weight {
            let mut seen = BTreeSet::new();
            for amount in 0..32 {
                let s = super::super::barter::reward(ticket, amount);
                assert!(s.valid(), "{ticket} {s:?}");
                assert_eq!(s.id, id);
                seen.insert(s.count);
                if matches!(id, 403 | 309) {
                    assert_eq!(s.spells().level(SOUL_SPEED), 1 + (amount % 3) as u8);
                    assert_eq!(s.damage(), 0);
                } else {
                    assert_eq!(s.meta, meta);
                }
            }
            assert_eq!(seen, (min..=max).collect());
            ticket += 1;
        }
    }
    assert_eq!(ticket, 469);
}

#[test]
fn one_pile_two_claimants_never_duplicate_an_ingot() {
    for count in 1..=3 {
        for reverse in [false, true] {
            let (mut l, mut w) = arena();
            add(&mut l, Piglin, -1, 0);
            add(&mut l, Piglin, 1, 0);
            l.drop_stack(
                point(0, 0),
                Stack {
                    count,
                    ..Stack::one(266)
                },
            );
            l.entities.last_mut().unwrap().age = 10;
            if reverse {
                l.entities.reverse();
            }
            ticks(&mut l, &mut w, point(20, 0), 1);
            reload(&mut l);
            let claims = l.brains.values().filter(|b| b.inspecting_gold()).count();
            assert_eq!(claims, usize::from(count.min(2)));
            assert_eq!(
                drops(&l),
                if count == 3 {
                    vec![Stack::one(266)]
                } else {
                    vec![]
                }
            );
            ticks(&mut l, &mut w, point(20, 0), 119);
            reload(&mut l);
            assert!(drops(&l).iter().all(|s| s.id == 266));
            ticks(&mut l, &mut w, point(20, 0), 1);
            assert_eq!(drops(&l).iter().filter(|s| s.id != 266).count(), claims);
        }
    }
}

#[test]
fn armor_and_observer_order_do_not_redirect_a_visible_payout() {
    for reverse in [false, true] {
        for blocked in [false, true] {
            let (mut l, mut w) = arena();
            let (mut a, p) = buyer();
            let (b, mut q) = player(1, -4);
            q.feet[2] = 0.5;
            add(&mut l, Piglin, 0, 0);
            assert!(l.offer_gold(&mut a, 0, 0));
            if blocked {
                w.set(1, Y + 1, 0, Block::Stone);
            }
            let mut viewers = [(&a, &p), (&b, &q)];
            if reverse {
                viewers.reverse();
            }
            for _ in 0..119 {
                l.tick_players(&mut w, viewers);
            }
            reload(&mut l);
            assert!(drops(&l).is_empty());
            l.tick_players(&mut w, viewers);
            assert_eq!(drops(&l).len(), 1);
            let id = l.entities.last().unwrap().id;
            reload(&mut l);
            let at = mob(&l, id).at;
            l.tick_players(&mut w, viewers);
            assert_eq!(mob(&l, id).at[0] < at[0], blocked);
        }
    }
}

#[test]
fn wrong_item_species_and_hidden_gold_never_begin_an_exchange() {
    for kind in [Piglin, PiglinBrute, Pigman] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, kind, 0, 0);
        let (mut a, _) = buyer();
        for currency in [41, 371, 265] {
            a.pack.items.belt[0] = Some(Stack::one(currency));
            assert!(!l.offer_gold(&mut a, 0, 0));
            assert_eq!(a.pack.items.belt[0], Some(Stack::one(currency)));
        }
        l.drop_stack(point(2, 0), Stack::one(266));
        l.entities.last_mut().unwrap().age = 10;
        if kind == Piglin {
            for y in Y..=Y + 2 {
                w.set(1, y, 0, Block::Stone);
            }
        }
        ticks(&mut l, &mut w, point(20, 0), 1);
        assert!(!l.brains[&id].inspecting_gold());
        assert_eq!(drops(&l), [Stack::one(266)]);
        reload(&mut l);
        if kind == Piglin {
            for y in Y..=Y + 2 {
                w.set(1, y, 0, Block::Air);
            }
        }
        ticks(&mut l, &mut w, point(20, 0), 12);
        assert_eq!(l.brains[&id].inspecting_gold(), kind == Piglin);
    }
}

#[test]
fn interruption_by_attack_confiscates_but_instant_death_returns_the_ingot() {
    for lethal in [false, true] {
        let (mut l, mut w) = arena();
        let (mut a, _) = buyer();
        let id = add(&mut l, Piglin, 0, -2);
        if lethal {
            l.entities[0].health = 1;
        }
        let press = Aim {
            feet: point(0, 0),
            ..aim(0.)
        };
        l.act(&mut w, &mut a, press, false, Some(Command::Use));
        assert_eq!(a.pack.items.belt[0], None);
        reload(&mut l);
        l.act(&mut w, &mut a, press, true, Some(Command::Attack));
        reload(&mut l);
        assert_eq!(
            drops(&l).into_iter().filter(|s| s.id == 266).count(),
            usize::from(lethal)
        );
        if !lethal {
            assert!(mob(&l, id).health < 20);
            assert!(!l.brains[&id].inspecting_gold());
            let (_, mut nether) = arena_in(w.generator().nether());
            a.pack.items.belt[0] = Some(Stack::one(266));
            ticks(&mut l, &mut nether, point(20, 0), 399);
            reload(&mut l);
            assert!(drops(&l).is_empty());
            assert!(!l.offer_gold(&mut a, 0, 0));
            ticks(&mut l, &mut nether, point(20, 0), 1);
            assert!(l.offer_gold(&mut a, 0, 0));
        }
    }
}

#[test]
fn absence_pauses_the_clock_and_conversion_releases_the_held_item_once() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Piglin, 0, 0);
    let (mut a, _) = buyer();
    ticks(&mut l, &mut w, point(20, 0), 190);
    assert!(l.offer_gold(&mut a, 0, 0));
    ticks(&mut l, &mut w, point(88, 0), 150);
    reload(&mut l);
    assert!(l.brains[&id].inspecting_gold());
    ticks(&mut l, &mut w, point(20, 0), 110);
    reload(&mut l);
    assert!(drops(&l).is_empty());
    ticks(&mut l, &mut w, point(20, 0), 1);
    assert!(matches!(mob(&l, id).body, Body::Creature(Pigman)));
    assert_eq!(drops(&l), [Stack::one(266)]);
    reload(&mut l);
    ticks(&mut l, &mut w, point(20, 0), 20);
    assert_eq!(drops(&l), [Stack::one(266)]);
}

#[test]
fn saved_timer_bounds_and_ownership_are_checked() {
    let (mut l, _) = arena();
    let id = add(&mut l, Piglin, 0, 0);
    let (mut a, _) = buyer();
    assert!(l.offer_gold(&mut a, 0, 0));
    let data = serde_json::to_value(&l.brains[&id]).unwrap();
    for (looking, refusing) in [(121, 0), (1, 1), (0, 401)] {
        let mut broken = data.clone();
        broken["barter"]["looking"] = looking.into();
        broken["barter"]["refusing"] = refusing.into();
        assert!(serde_json::from_value::<Brain>(broken).is_err());
    }
    l.entities[0].body = Body::Creature(PiglinBrute);
    assert!(!l.valid_barters());
    l.entities[0].body = Body::Creature(Piglin);
    let mut kept = data.clone();
    kept["barter"]["kept"] = true.into();
    l.brains.insert(id, serde_json::from_value(kept).unwrap());
    assert!(!l.valid_barters());
    l.entities[0].body = Body::Young(Piglin);
    assert!(l.valid_barters());
    let mut legacy = data;
    legacy.as_object_mut().unwrap().remove("barter");
    let brain = serde_json::from_value::<Brain>(legacy).unwrap();
    assert!(!brain.inspecting_gold());
}

#[test]
fn juvenile_gold_stays_with_a_juvenile_past_the_normal_growth_boundary() {
    let (mut l, w) = arena();
    let (_, mut nether) = arena_in(w.generator().nether());
    let id = add(&mut l, Piglin, 0, 0);
    let e = &mut l.entities[0];
    e.body = Body::Young(Piglin);
    e.age = Piglin.growth_ticks() - 2;
    l.drop_stack(point(0, 0), Stack::one(266));
    l.entities.last_mut().unwrap().age = 10;
    ticks(&mut l, &mut nether, point(20, 0), 1);
    assert!(l.brains[&id].inspecting_gold());
    reload(&mut l);
    ticks(&mut l, &mut nether, point(20, 0), 120);
    reload(&mut l);
    assert!(matches!(mob(&l, id).body, Body::Young(Piglin)));
    assert!(!l.brains[&id].inspecting_gold());
    assert!(drops(&l).is_empty());
}

#[test]
fn a_new_piglin_cannot_collect_an_unallocated_brains_payment() {
    let (mut l, mut w) = arena();
    let (mut a, _) = buyer();
    l.spawn_creature(point(0, 0), Piglin);
    let id = l.next_id;
    assert!(l.offer_gold(&mut a, 0, 0));
    ticks(&mut l, &mut w, point(20, 0), 119);
    reload(&mut l);
    let check =
        |l: &Life| Life::check_custody([(a.journey.dimension, l)].into_iter(), [&a].into_iter());
    assert!(check(&l).is_ok());
    for invalid in [0, l.next_id + 1, u64::MAX] {
        let mut save = serde_json::to_value(&l).unwrap();
        save["brains"][invalid.to_string()] = save["brains"][id.to_string()].clone();
        let mut copy = serde_json::from_value::<Life>(save).unwrap();
        assert!(check(&copy).is_err());
        if invalid == l.next_id + 1 {
            // Defend direct deserialization callers that do not load a full save.
            let child = add(&mut copy, Piglin, 1, 0);
            assert_eq!(child, invalid);
            assert!(!copy.brains.contains_key(&child));
            ticks(&mut copy, &mut w, point(20, 0), 1);
            assert_eq!(drops(&copy).len(), 1);
        }
    }
    // A retired body may legitimately disappear one tick before its brain.
    l.entities.retain(|e| e.id != id);
    assert!(check(&l).is_ok());
    add(&mut l, Piglin, 1, 0);
    ticks(&mut l, &mut w, point(20, 0), 1);
    assert!(drops(&l).is_empty());
}

#[test]
fn peaceful_keeps_a_paid_piglin_through_the_last_inspection_tick() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Piglin, 0, 0);
    let (mut actor, _) = buyer();
    assert!(l.offer_gold(&mut actor, 0, 0));
    ticks(&mut l, &mut w, point(6, 0), 119);
    assert!(l.brains[&id].inspecting_gold());
    l.rules.difficulty = Difficulty::Peaceful;
    reload(&mut l);
    ticks(&mut l, &mut w, point(6, 0), 1);
    assert!(!l.brains[&id].inspecting_gold());
    assert_eq!(drops(&l).len(), 1);
    assert_ne!(drops(&l)[0].id, 266);
}

#[test]
fn only_successful_direct_or_thrown_gold_without_armor_distracts_a_piglin() {
    use crate::progress::Goal as Award;
    for (armored, tossed) in [(true, false), (true, true), (false, true), (false, false)] {
        let (mut l, mut w) = arena();
        add(&mut l, Piglin, 0, 0);
        let (mut a, p) = buyer();
        if !armored {
            a.gear.armor.fill(None);
        }
        if tossed {
            l.drop_stack(point(0, 0), a.pack.items.belt[0].take().unwrap());
            let id = l.next_id;
            l.pickups.toss(id, [0.; 3], a.owner);
            l.entities.last_mut().unwrap().age = 40;
            reload(&mut l);
            l.tick_players(&mut w, [(&a, &p)]);
            assert!(l.brains.values().any(|b| b.inspecting_gold()));
        } else {
            assert!(l.offer_gold(&mut a, 0, 0));
        }
        l.record_progress(&mut a, p.feet);
        assert_eq!(a.journal.has(Award::DistractPiglin), !armored);
        assert!(!a.journal.has(Award::Trade));
    }
}
