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
