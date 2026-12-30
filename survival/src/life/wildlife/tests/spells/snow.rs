use super::*;

#[test]
fn snow_checks_full_exposure_on_active_turns_even_after_a_pause() {
    for (delay, dry, first) in [
        (0, 0, 160),
        (20, 0, 160),
        (21, 0, 200),
        (0, 158, 160),
        (0, 159, 200),
    ] {
        for pause in [0, 1, 150] {
            let (mut l, mut w) = arena();
            let id = add(&mut l, Vex, 0, 0);
            let (mut a, p) = player(42, 6);
            a.mode = crate::progress::Mode::Creative;
            let mut hp = mob(&l, id).health;
            let mut hits = Vec::new();
            for t in 1..=240 {
                if t == pause {
                    for _ in 0..73 {
                        l.tick(&mut w, &[]);
                    }
                    reload(&mut l);
                }
                if t == delay + 1 || dry > 0 && t == dry + 1 {
                    w.set(0, Y, 0, Block::PowderSnow);
                } else if t == dry {
                    w.set(0, Y, 0, Block::Air);
                }
                l.entities.iter_mut().find(|e| e.id == id).unwrap().at = point(0, 0);
                if t % 17 == 0 || t == first {
                    reload(&mut l);
                }
                l.tick_players(&mut w, [(&a, &p)]);
                let next = mob(&l, id).health;
                if hp != next {
                    assert_eq!(next + 1, hp);
                    hp = next;
                    hits.push(t);
                }
            }
            assert_eq!(
                hits,
                (first..=240).step_by(40).collect::<Vec<_>>(),
                "delay={delay} dry={dry} pause={pause}"
            );
            assert_eq!(l.alchemy.powder_phase.contains_key(&id), pause > 0);
            l.entities.clear();
            l.time = 5999;
            l.tick(&mut w, &[]);
            assert!(l.alchemy.powder_phase.is_empty());
        }
    }
}

#[test]
fn old_exposure_clamps_before_thaw_and_reloads_only_bounded_clocks() {
    use serde_json::{from_value, json, to_value};
    let (mut l, mut w) = arena();
    let id = add(&mut l, Vex, 0, 0);
    let (mut a, p) = player(44, 5);
    a.mode = crate::progress::Mode::Creative;
    w.set(0, Y, 0, Block::PowderSnow);
    l.tick_players(&mut w, [(&a, &p)]);
    l.entities[0].age = 157;
    let mut old = to_value(&l).unwrap();
    let cold = &mut old["alchemy"][1];
    assert_eq!(cold["powder"][id.to_string()], 1);
    assert!(cold.get("powder_phase").is_none());
    cold["powder"][id.to_string()] = json!(180);
    assert!(from_value::<Life>(old.clone()).is_err());
    old["alchemy"][1]["powder"][id.to_string()] = json!(179);
    let mut valid: Life = from_value(old.clone()).unwrap();
    old["alchemy"][1]["powder_phase"] = json!({(id.to_string()):40});
    assert!(from_value::<Life>(old).is_err());
    let hp = mob(&valid, id).health;
    for t in 158..=160 {
        valid.entities[0].at = point(0, 0);
        w.set(
            0,
            Y,
            0,
            if t == 158 {
                Block::Air
            } else {
                Block::PowderSnow
            },
        );
        valid.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(mob(&valid, id).health, hp - u16::from(t == 160));
        let v = to_value(&valid).unwrap();
        assert_eq!(v["alchemy"][1]["powder"][id.to_string()], t - 20);
    }
}

#[test]
fn cold_uses_body_susceptibility_even_when_growth_stops_or_skips() {
    for (kind, damage) in [
        (Cow, 1),
        (Strider, 5),
        (Blaze, 5),
        (MagmaCube, 5),
        (PolarBear, 0),
        (SnowGolem, 0),
        (Skeleton, 0),
    ] {
        let (mut l, _) = arena();
        let id = add(&mut l, kind, 0, 0);
        let e = &mut l.entities[0];
        e.health = 20;
        let alchemy = &mut l.alchemy;
        for t in 1..=200 {
            if kind == Cow {
                e.body = Body::Young(Cow);
                e.age = if t < 20 { 0 } else { t + 6009 };
            } else {
                e.age = t;
            }
            let pulse = alchemy.cold_pulse(e, kind, true);
            alchemy.powder_contact(e, kind, true, pulse);
            assert_eq!(
                e.health,
                20 - damage * (u16::from(t >= 160) + u16::from(t >= 200)),
                "{kind:?} id {id} turn {t}"
            );
        }
    }
}

#[test]
fn a_full_sleep_cycle_can_rejoin_the_age_clock_but_saturation_cannot() {
    let (mut l, _) = arena();
    let id = add(&mut l, Cow, 0, 0);
    let e = &mut l.entities[0];
    for age in 1..=80 {
        e.age = age;
        assert_eq!(l.alchemy.cold_pulse(e, Cow, age > 40), age == 80);
        assert_eq!(l.alchemy.powder_phase.contains_key(&id), age < 40);
    }
    e.age = u32::MAX;
    for step in 1..=81 {
        let phase = (u32::MAX - 1) % 40;
        assert_eq!(
            l.alchemy.cold_pulse(e, Cow, true),
            (phase + step).is_multiple_of(40)
        );
    }
}

#[test]
fn a_new_body_cannot_inherit_saved_cold_while_a_paused_body_keeps_it() {
    use serde_json::{from_value, json, to_value};
    let (mut l, mut w) = arena();
    let old = add(&mut l, Vex, 0, 0);
    let (mut a, p) = player(42, 6);
    a.mode = crate::progress::Mode::Creative;
    for x in [0, 2] {
        w.set(x, Y, 0, Block::PowderSnow);
    }
    for _ in 0..20 {
        l.entities[0].at = point(0, 0);
        l.tick_players(&mut w, [(&a, &p)]);
    }
    l.tick(&mut w, &[]);
    let next = l.next_id + 1;
    let save = to_value(&l).unwrap();
    let cold = &save["alchemy"][1];
    assert_eq!(cold["powder"][old.to_string()], 20);
    assert_eq!(cold["powder_phase"][old.to_string()], 20);
    for (exposure, phase) in [(false, true), (true, false), (true, true)] {
        let mut edited = save.clone();
        let cold = &mut edited["alchemy"][1];
        if exposure {
            cold["powder"][next.to_string()] = json!(140);
        }
        if phase {
            cold["powder_phase"][next.to_string()] = json!(20);
        }
        let mut restored: Life = from_value(edited).unwrap();
        let new = add(&mut restored, Vex, 2, 0);
        assert_eq!(new, next);
        let initial = [old, new].map(|id| mob(&restored, id).health);
        let mut hits = [None, None];
        for turn in 1..=160 {
            if turn == 139 {
                reload(&mut restored);
            }
            for (i, x) in [0, 2].into_iter().enumerate() {
                restored.entities[i].at = point(x, 0);
            }
            restored.tick_players(&mut w, [(&a, &p)]);
            for (i, id) in [old, new].into_iter().enumerate() {
                if mob(&restored, id).health < initial[i] {
                    hits[i].get_or_insert(turn);
                }
            }
        }
        assert_eq!(hits, [Some(140), Some(160)], "{exposure} {phase}");
    }
}

#[test]
fn frost_damage_reaches_heads_and_shoulders_but_not_touching_faces() {
    let (arena, mut w) = arena();
    for (height, x, cold) in [
        (0, 0.55, false),
        (0, 0.6, true),
        (1, 0.6, true),
        (2, 0.6, false),
    ] {
        let mut l = arena.clone();
        l.entity(point(0, 0), Body::Creature(Cow), Cow.max_hp());
        let id = l.entities[0].id;
        w.set(1, Y + height, 0, Block::PowderSnow);
        for tick in 0..160 {
            if tick == 140 {
                reload(&mut l);
            }
            l.entities[0].at = [x, Y as f32, 0.5];
            l.tick(&mut w, &[point(6, 0)]);
        }
        assert_eq!(
            mob(&l, id).health,
            Cow.max_hp() - u16::from(cold),
            "{x} {height}"
        );
        w.set(1, Y + height, 0, Block::Air);
    }
}
