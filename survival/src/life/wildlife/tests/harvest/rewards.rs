use super::*;

#[test]
fn only_credited_kills_earn_rods_membranes_emeralds_and_nautilus_drops() {
    for (kind, id, low, high, mean, scaling) in [
        (Breeze, crate::alchemy::BREEZE_ROD, 1, 2, 1.5, 1.5),
        (Phantom, crate::alchemy::MEMBRANE, 0, 1, 0.5, 0.5),
        (Evoker, 388, 0, 1, 0.5, 0.5),
        (Vindicator, 388, 0, 1, 0.5, 0.5),
        (Nautilus, 691, 0, 1, 0.05, 0.01),
        (ZombieNautilus, 367, 0, 3, 1.5, 0.5),
    ] {
        let e = victim(kind);
        let mut l = Life::default();
        for level in 0..=3 {
            let mut total = 0;
            for t in 0..4096 {
                l.time = t;
                l.creature_loot(&e, level);
                assert_eq!(count(&l, id), 0);
                l.player_loot(&e, level);
                let n = count(&l, id);
                let (min, max) = match kind {
                    Breeze => (low + level, high + 2 * level),
                    Nautilus => (low, high),
                    _ => (low, high + level),
                };
                assert!((u32::from(min)..=u32::from(max)).contains(&n));
                total += n;
                l.entities.clear();
            }
            let expected = mean + f64::from(level) * scaling;
            let tolerance = if kind == Nautilus { 0.015 } else { 0.09 };
            assert!(
                (f64::from(total) / 4096. - expected).abs() < tolerance,
                "{kind:?} {level} {total}"
            );
        }
    }
}

#[test]
fn saddle_catalyst_and_bamboo_are_fixed_but_string_and_flesh_scale() {
    for (kind, id, low, high) in [
        (Ravager, 329, 1, 1),
        (Evoker, 705, 1, 1),
        (Warden, 4331, 1, 1),
        (Panda, 203, 1, 1),
        (Strider, 287, 2, 5),
        (Zoglin, 367, 1, 3),
        (CamelHusk, 367, 2, 3),
    ] {
        let mut e = victim(kind);
        let mut l = Life::default();
        for level in [0, 3] {
            let hi = high + if low == high { 0 } else { level };
            let mut total = 0;
            for t in 0..2048 {
                l.time = t;
                l.creature_loot(&e, level);
                let n = count(&l, id);
                assert!(
                    (u32::from(low)..=u32::from(hi)).contains(&n),
                    "{kind:?} {n}"
                );
                total += n;
                l.entities.clear();
            }
            assert!(total.abs_diff(u32::from(low + hi) * 1024) < 200);
        }
        if matches!(kind, Panda | Strider | Zoglin) {
            e.body = Body::Young(kind);
            l.creature_loot(&e, 0);
            assert_eq!(count(&l, id) > 0, kind == Zoglin);
        }
    }
}

#[test]
fn witch_drops_redstone_and_draws_independent_weighted_ingredients() {
    let e = victim(Witch);
    let mut l = Life::default();
    for level in [0, 3] {
        let ids = [348, 353, 375, 374, 289, 280];
        let mut totals = [0; 6];
        let mut dust = 0;
        let mut repeats = 0;
        for t in 0..8192 {
            l.time = t;
            l.creature_loot(&e, level);
            let n = count(&l, 331);
            assert!((4..=8 + u32::from(level)).contains(&n));
            dust += n;
            for (i, id) in ids.iter().enumerate() {
                let n = count(&l, *id);
                totals[i] += n;
                repeats += u32::from(n > 2 + u32::from(level));
            }
            l.entities.clear();
        }
        assert!(repeats > 0);
        assert!(dust.abs_diff(8192 * 6 + 4096 * u32::from(level)) < 640);
        for (i, n) in totals.into_iter().enumerate() {
            let weight = if i == 5 { 2 } else { 1 };
            let expected = 8192 * (2 + u32::from(level)) * weight / 7;
            assert!(
                n.abs_diff(expected) < expected / 9,
                "{level} {} {n}",
                ids[i]
            );
        }
    }
}

#[test]
fn one_winning_skull_roll_still_requires_kill_credit_after_reload() {
    // This victim always dies at t159. Vary only the last hit's ownership
    // or age, holding the skull draw constant through the checkpoint.
    for (arrow, age, expected) in [
        (Some(Some(7)), None, 1),
        (Some(None), None, 0),
        (None, Some(99), 1),
        (None, Some(100), 0),
        (None, None, 0),
    ] {
        let (mut life, mut w) = arena();
        life.time = 158;
        let id = add(&mut life, WitherSkeleton, 0, 0);
        if let Some(owner) = arrow {
            life.entities[0].health = 1;
            life.launch_projectile(above(point(-2, 0), 0.5), [2.2, 0., 0.], 262, owner);
        } else {
            if let Some(ticks) = age {
                life.recent_hits.remember(id, 159 - ticks);
            }
            life.entities[0].health = 0;
        }
        let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        ticks(&mut life, &mut w, point(10, 0), 2);
        assert!(!life.entities.iter().any(|e| e.id == id));
        assert_eq!(count(&life, 4325), expected, "{arrow:?} {age:?}");
    }
}

#[test]
fn ranged_kills_roll_nonmonster_rares_once_without_counting_a_monster() {
    let (initial, mut w) = arena();
    let viewer = point(10, 0);
    for (kind, rare) in [(Rabbit, 586), (Nautilus, 691)] {
        for wind in [false, true] {
            for (owner, prior) in [
                (Some(7), None),
                (Some(7), Some(99)),
                (None, Some(99)),
                (None, Some(100)),
                (None, None),
            ] {
                let mut life = initial.clone();
                life.entity(point(0, 0), Body::Creature(kind), 1);
                let victim = life.entities[0].clone();
                // Choose a winning roll for the world step that will hit.
                let at = (200..4096)
                    .find(|&time| {
                        crate::life::loot::player_drop(&victim, time, 0, &life.burning).is_some()
                    })
                    .unwrap();
                life.time = at - 1;
                if let Some(age) = prior {
                    life.recent_hits.remember(victim.id, at - age);
                }
                let from = above(point(-1, 0), 0.25);
                if wind {
                    life.cast_wind(from, [1., 0., 0.], owner);
                } else {
                    life.launch_projectile(from, [1.4, 0., 0.], 262, owner);
                }
                let mut life: Life =
                    serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
                life.tick(&mut w, &[viewer]);
                assert!(
                    !life.entities.iter().any(|e| e.id == victim.id),
                    "{kind:?} wind={wind}"
                );
                let paid = owner.is_some() || prior == Some(99);
                for _ in 0..2 {
                    assert_eq!(
                        count(&life, rare),
                        u32::from(paid),
                        "{kind:?} wind={wind} owner={owner:?} prior={prior:?}"
                    );
                    assert!(life.ranged_kills.is_empty());
                    assert!(life.recent_hits.is_empty());
                    life.tick(&mut w, &[viewer]);
                }
            }
        }
    }
}
