use super::*;
use rustcraft_voxel::Generator;

fn hollow() -> World {
    let mut w = World::with_generator(25, Generator::RegionalNether);
    for x in 3..=10 {
        for z in 3..=10 {
            for y in 108..=113 {
                let wall = x == 3 || x == 10 || z == 3 || z == 10;
                w.set(
                    x,
                    y,
                    z,
                    if wall || y == 108 {
                        Block::Stone
                    } else {
                        Block::Air
                    },
                );
            }
        }
    }
    w
}

fn pals(n: usize) -> Life {
    let mut l = Life::default();
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    l.entity(SITE, Body::Young(Hoglin), Hoglin.max_hp());
    for i in 0..n {
        let [dx, dz] = [[1., 0.], [-1., 0.], [0., 1.], [0., -1.], [1., 1.]][i];
        l.entity(
            [SITE[0] + dx, SITE[1], SITE[2] + dz],
            Body::Young(Piglin),
            Piglin.max_hp(),
        );
    }
    l
}

#[test]
fn hoglin_wild_calves_roll_independently_even_in_the_lead_slot() {
    let w = hollow();
    let mut l = Life::default();
    let mut young = 0;
    for draw in 0..4096 {
        l.admit_natural(&w, SITE, Hoglin, draw);
        let e = l.entities.pop().unwrap();
        assert_eq!(e.health, Hoglin.max_hp());
        young += usize::from(matches!(e.body, Body::Young(Hoglin)));
    }
    assert!((720..920).contains(&young), "{young} of 4096");
}

fn advance(l: &mut Life, w: &mut World) {
    l.time += 1;
    l.wildlife_step(w, &[Observer::at([6.5, 109., 29.5])]);
}

#[test]
fn hoglin_jockeys_play_in_a_stack_of_three_then_leave() {
    let mut w = hollow();
    let mut l = pals(5);
    let mut peak = 0;
    let mut first = None;
    let mut released = false;
    for tick in 1..=2200 {
        advance(&mut l, &mut w);
        assert!(l.valid_horses(), "tick {tick}");
        assert!(l.jockeys.len() <= 3);
        if !l.jockeys.is_empty() {
            let m = at(&l, 1);
            for (i, j) in l.jockeys.iter().enumerate() {
                assert_eq!(j.mount, 1);
                let y = [0.6875, 1.48, 2.2725][i];
                assert_eq!(at(&l, j.rider), above(m, y));
            }
            first.get_or_insert(l.jockeys[0].rider);
        }
        if l.jockeys.len() > peak {
            peak = l.jockeys.len();
            l = load(&l);
            let viewer = Explorer::default();
            let v = l.horse_view(SITE, &l.resident_views(), &viewer, []);
            assert_eq!(v.jockeys, l.jockeys);
            assert!(v.valid(&l.resident_views(), &viewer, 0));
        }
        released |= first.is_some_and(|id| !l.in_jockey_pair(id));
        if peak == 3 && released {
            break;
        }
    }
    assert_eq!(peak, 3);
    assert!(released);
}

fn pile(w: &mut World) -> Life {
    let mut l = pals(5);
    for _ in 0..2200 {
        advance(&mut l, w);
        if l.jockeys.len() == 3 {
            return load(&l);
        }
    }
    panic!("no three-seat stack");
}

#[test]
fn hoglin_partial_view_and_hurt_rider_keep_only_supported_seats() {
    let mut w = hollow();
    let mut l = pile(&mut w);
    let old = l.jockeys.clone();
    let viewer = Explorer::default();
    for missing in 0..3 {
        let mut visible = l.resident_views();
        visible.retain(|e| e.id != old[missing].rider);
        let v = l.horse_view(SITE, &visible, &viewer, []);
        assert_eq!(v.jockeys, old[..missing]);
        assert!(v.valid(&visible, &viewer, 0));
    }
    l.alarm_at(Some(&w), 1, 42, SITE);
    assert_eq!(l.jockeys, old);
    l.alarm_at(Some(&w), old[1].rider, 42, SITE);
    assert_eq!(load(&l).jockeys, old[..1]);
    l.release_passenger_mob(old[0].rider);
    assert!(load(&l).jockeys.is_empty());
}

#[test]
fn hoglin_stack_needs_full_headroom_and_ends_on_growth() {
    let mut w = hollow();
    let mut l = pile(&mut w);
    assert!(super::super::piglets::clear_stack(
        &mut w, SITE, 1, Hoglin, &l.jockeys
    ));
    w.set(6, 112, 6, Block::Stone);
    assert!(!super::super::piglets::clear_stack(
        &mut w, SITE, 1, Hoglin, &l.jockeys
    ));
    assert!(super::super::piglets::clear_stack(
        &mut w,
        SITE,
        1,
        Hoglin,
        &l.jockeys[..2]
    ));
    w.set(6, 112, 6, Block::Air);
    // A calf can wander closer to a wall than the adult body fits.
    l.entities[0].at = SITE;
    l.sync_jockeys();
    l.entities[0].age = Hoglin.growth_ticks() - 1;
    advance(&mut l, &mut w);
    assert!(
        matches!(l.entities[0].body, Body::Creature(Hoglin)),
        "{:?}",
        l.entities[0]
    );
    assert!(load(&l).jockeys.is_empty());
}

// Start with seats earned by ordinary play. Give the occupants enough play
// time to still be riding when both clocks finish, without other combatants.
fn leaving_nether() -> Life {
    let mut l = pile(&mut hollow());
    l.entities
        .retain(|e| l.jockeys.iter().any(|j| j.contains(e.id)));
    l.brains
        .retain(|&id, _| l.jockeys.iter().any(|j| j.contains(id)));
    for j in &l.jockeys {
        l.brains.get_mut(&j.rider).unwrap().play = Some(Play::Ride(600));
    }
    l.entities[0].at = SITE;
    l.sync_jockeys();
    load(&l)
}

#[test]
fn hoglin_conversion_keeps_each_level_as_exposure_finishes_independently() {
    for first in [None, Some(Hoglin), Some(Piglin)] {
        let mut l = leaving_nether();
        let links = l.jockeys.clone();
        let mut w = pen();
        // Give one side an earlier exposure start without changing its age.
        for e in &mut l.entities {
            let mut m = e.collision_body().unwrap();
            if first == Some(m.kind) {
                let b = l.brains.get_mut(&e.id).unwrap();
                for _ in 0..100 {
                    assert!(!b.exposure(e, &mut m, false, l.time));
                }
            }
        }
        for tick in 1..=330 {
            advance(&mut l, &mut w);
            assert_eq!(l.jockeys, links, "first {first:?} tick {tick}");
            if [200, 201, 300, 301, 330].contains(&tick) {
                l = load(&l);
                let changed = |k| tick > if first == Some(k) { 200 } else { 300 };
                let host = if changed(Hoglin) { Zoglin } else { Hoglin };
                let passenger = if changed(Piglin) { Pigman } else { Piglin };
                let base = unique(&l.entities, 1).unwrap();
                assert!(matches!(base.body,Body::Young(k) if k == host));
                for (level, j) in links.iter().enumerate() {
                    let e = unique(&l.entities, j.rider).unwrap();
                    assert!(matches!(e.body,Body::Young(k) if k == passenger));
                    assert_eq!(l.jockey_vehicle(e), Some(host));
                    assert_eq!(e.at, above(base.at, [0.6875, 1.48, 2.2725][level]));
                    assert_eq!(e.health, passenger.max_hp(), "a mount hit its own rider");
                }
            }
        }
    }
}

#[test]
fn zoglin_attacks_an_unrelated_pigman_and_never_recruits_new_passengers() {
    let mut l = leaving_nether();
    let mut w = pen();
    for _ in 0..301 {
        advance(&mut l, &mut w);
    }
    let links = l.jockeys.clone();
    assert_eq!(links.len(), 3);
    let [x, y, z] = at(&l, 1);
    l.entity([x + 0.8, y, z], Body::Young(Pigman), Pigman.max_hp());
    let other = l.entities.last().unwrap().id;
    for _ in 0..32 {
        advance(&mut l, &mut w);
    }
    assert!(unique(&l.entities, other).unwrap().health < Pigman.max_hp());
    assert_eq!(l.jockeys, links);
    for (i, j) in links.iter().enumerate() {
        let mut interrupted = load(&l);
        interrupted
            .entities
            .iter_mut()
            .find(|e| e.id == j.rider)
            .unwrap()
            .health = 0;
        advance(&mut interrupted, &mut w);
        let expected = if i == 0 {
            vec![Jockey {
                mount: links[1].rider,
                rider: links[2].rider,
            }]
        } else {
            links[..i].to_vec()
        };
        assert_eq!(load(&interrupted).jockeys, expected);
    }
    let mut unmounted = load(&l);
    unmounted.entities[0].health = 0;
    advance(&mut unmounted, &mut w);
    let expected = links[1..]
        .iter()
        .map(|j| Jockey {
            mount: links[0].rider,
            rider: j.rider,
        })
        .collect::<Vec<_>>();
    assert_eq!(load(&unmounted).jockeys, expected);
    l.release_passenger_mob(links[0].rider);
    l.entity(at(&l, 1), Body::Young(Piglin), Piglin.max_hp());
    let seeker = l.entities.last().unwrap().id;
    let mut nether = hollow();
    advance(&mut l, &mut nether);
    l.brains.get_mut(&seeker).unwrap().play = Some(Play::Seek(120));
    advance(&mut l, &mut nether);
    assert!(load(&l).jockeys.is_empty());
}

#[test]
fn hoglin_play_timers_reject_invalid_durations_and_load_legacy_brains() {
    let mut l = pals(1);
    advance(&mut l, &mut hollow());
    let mut saved = serde_json::to_value(&l).unwrap();
    assert!(saved["brains"]["2"]["play"].is_object());
    saved["brains"]["2"].as_object_mut().unwrap().remove("play");
    let restored: Life = serde_json::from_value(saved.clone()).unwrap();
    assert!(restored.valid_horses());
    for (phase, limit) in [("Wait", 800u16), ("Seek", 120), ("Ride", 600)] {
        for n in [1, limit, 0, limit + 1, u16::MAX] {
            saved["brains"]["2"]["play"] = serde_json::json!({(phase):n});
            assert_eq!(
                serde_json::from_value::<Life>(saved.clone()).is_ok(),
                (1..=limit).contains(&n),
                "{phase} {n}"
            );
        }
    }
}

#[test]
fn converted_seats_need_clearance_and_contiguous_support() {
    let mut l = leaving_nether();
    let mut w = pen();
    for _ in 0..301 {
        advance(&mut l, &mut w);
    }
    let links = l.jockeys.clone();
    assert_eq!(links.len(), 3);
    w.set(6, 112, 6, Block::Stone);
    assert!(!super::super::piglets::clear_stack(
        &mut w, SITE, 1, Zoglin, &links
    ));
    assert!(super::super::piglets::clear_stack(
        &mut w,
        SITE,
        1,
        Zoglin,
        &links[..2]
    ));
    let mut partial = l.resident_views();
    partial.retain(|e| e.id != links[1].rider);
    let viewer = Explorer::default();
    let shown = l.horse_view(SITE, &partial, &viewer, []);
    assert_eq!(shown.jockeys, links[..1]);
    assert!(shown.valid(&partial, &viewer, 0));
    for fault in 0..6 {
        let mut bad = load(&l);
        let rider = bad
            .entities
            .iter_mut()
            .find(|e| e.id == links[1].rider)
            .unwrap();
        match fault {
            0 => rider.at[1] += 0.125,
            1 => rider.health = Pigman.max_hp() + 1,
            2 => rider.body = Body::Creature(Pigman),
            3 => bad.jockeys.swap(0, 2),
            4 => bad.entities.retain(|e| e.id != links[1].rider),
            _ => {
                bad.entity(
                    above(at(&l, 1), 3.065),
                    Body::Young(Pigman),
                    Pigman.max_hp(),
                );
                bad.jockeys.push(Jockey {
                    mount: 1,
                    rider: bad.next_id,
                });
            }
        }
        assert!(!bad.valid_horses(), "accepted {fault}");
    }
}

#[test]
fn detached_piglets_keep_clearance_and_cannot_board_another_calf() {
    let mut l = leaving_nether();
    let links = l.jockeys.clone();
    let base = links[0].rider;
    let upper = links[2].rider;
    l.entities.retain(|e| e.id != 1);
    l.brains.remove(&1);
    l.sync_jockeys();
    let detached = load(&l).jockeys;
    assert_eq!(detached.len(), 2);
    assert!(detached.iter().all(|j| j.mount == base));
    assert!(l.brains[&base].play.is_none());
    assert!(matches!(l.brains[&upper].play, Some(Play::Ride(600))));
    let mut w = hollow();
    let room = |w: &mut World, links: &[Jockey]| {
        super::super::piglets::clear_stack(w, SITE, base, Piglin, links)
    };
    assert!(room(&mut w, &detached));
    w.set(6, 111, 6, Block::Stone);
    assert!(!room(&mut w, &detached));
    assert!(room(&mut w, &detached[..1]));
    w.set(6, 111, 6, Block::Air);
    let mut close = at(&l, base);
    close[0] += 0.125;
    l.entity(close, Body::Young(Hoglin), Hoglin.max_hp());
    l.brains.get_mut(&base).unwrap().play = Some(Play::Seek(120));
    advance(&mut l, &mut w);
    assert_eq!(load(&l).jockeys, detached);
    let mut bad = l.clone();
    bad.jockeys.swap(0, 1);
    assert!(!bad.valid_horses());
    let mut next = at(&l, base);
    next[1] += 2.3775;
    l.entity(next, Body::Young(Piglin), Piglin.max_hp());
    l.jockeys.push(Jockey {
        mount: base,
        rider: l.entities.last().unwrap().id,
    });
    assert!(!l.valid_horses(), "no fourth piglet");
}

#[test]
fn dying_lower_rider_holds_its_level_until_rewards_are_resolved() {
    let mut l = leaving_nether();
    let links = l.jockeys.clone();
    let id = links[0].rider;
    let above = at(&l, links[1].rider);
    l.entities.iter_mut().find(|e| e.id == id).unwrap().health = 0;
    let seats = l.sync_jockeys();
    assert_eq!(l.jockeys, links);
    assert!(!seats.contains_key(&id));
    assert_eq!(at(&l, links[1].rider), above);
    l.entities.retain(|e| e.id != id);
    l.release_passenger_mob(id);
    assert_eq!(
        l.jockeys,
        [Jockey {
            mount: links[1].rider,
            rider: links[2].rider
        }]
    );
    assert_eq!(at(&l, links[1].rider), above);
    let e = unique(&l.entities, links[2].rider).unwrap();
    assert_eq!(l.jockey_vehicle(e), Some(Piglin));
}
