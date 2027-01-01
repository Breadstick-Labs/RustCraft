use super::*;

mod healing;

fn splash(l: &mut Life, w: &mut World, kind: Kind) {
    let projectile = l.entities[0].id + 1;
    let dose = Formula::find(kind, Grade::Base)
        .unwrap()
        .stack(Delivery::Splash);
    l.alchemy.payloads.insert(projectile, dose);
    l.impacts = vec![Impact {
        projectile,
        item: 373,
        at: AIM.feet,
        owner: Some(1),
    }];
    l.release_bottles(w);
    advance(l);
}

fn advance(l: &mut Life) {
    l.time += 1;
    l.alchemy
        .tick(&l.impacts, &mut l.entities, &l.environment.owner, &l.horses);
    l.alchemy.finish_step(&l.entities, l.time);
}

#[test]
fn player_and_witch_with_the_same_id_are_different_sources_after_reload() {
    let mut l = Life::default();
    let mut w = arena();
    l.entity(AIM.feet, Body::Creature(Creature::Witch), 26);
    let id = l.entities[0].id;
    let mut a = Explorer {
        owner: id,
        ..Default::default()
    };
    a.pack.items.belt[0] = Some(
        Formula::find(Kind::Harming, Grade::Strong)
            .unwrap()
            .stack(Delivery::Splash),
    );
    l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    assert!(a.pack.items.belt[0].is_none());
    l = reload(&l);
    while l.impacts.is_empty() {
        l.tick(&mut w, &[AIM.feet]);
        assert!(l.time < 10);
    }
    assert_eq!(l.impacts[0].owner, Some(id));
    assert_eq!(l.entities.iter().find(|e| e.id == id).unwrap().health, 25);
    assert_eq!(l.alchemy.witch_damage[&id], 80);
}

#[test]
fn resistance_and_witch_magic_stack_before_rounding_even_after_save() {
    let mut w = arena();
    for (amplifier, hundredths) in [(None, 90), (Some(0), 72), (Some(3), 18), (Some(4), 0)] {
        let mut l = Life::default();
        l.entity(AIM.feet, Body::Creature(Creature::Witch), 26);
        // The player and creature namespaces overlap.
        let id = l.entities[0].id;
        assert_eq!(id, 1);
        if let Some(amplifier) = amplifier {
            l.alchemy.absorb(
                id,
                Dose {
                    effect: Effect::Resistance,
                    amplifier,
                    ticks: 900,
                    splash: false,
                },
                true,
            );
        }
        for i in 1..=25u16 {
            splash(&mut l, &mut w, Kind::Harming);
            assert_eq!(
                l.alchemy.player_hits.get(&id).copied(),
                (hundredths > 0).then_some(id)
            );
            assert_eq!(
                l.entities[0].health,
                26 - i * hundredths / 100,
                "{amplifier:?}, {i}"
            );
            if i == 1 || i == 9 || i == 20 {
                l = reload(&l);
            }
        }
    }
}

#[test]
fn poison_pulses_carry_only_a_fraction_and_leave_the_last_point() {
    let mut l = Life::default();
    l.entity(AIM.feet, Body::Creature(Creature::Witch), 4);
    let id = l.entities[0].id;
    l.alchemy.absorb(
        id,
        Dose {
            effect: Effect::Poison,
            amplifier: 0,
            ticks: 750,
            splash: false,
        },
        true,
    );
    for n in 1..=750 {
        advance(&mut l);
        let pulses = 1 + (n - 1) / 25;
        assert_eq!(
            l.entities[0].health,
            4 - (pulses * 15 / 100).min(3),
            "tick {n}"
        );
        if n == 127 || n == 400 {
            l = reload(&l);
        }
    }
}

#[test]
fn recovery_clears_overhealed_debt_and_invalid_or_stale_fractions_cannot_survive() {
    let mut l = Life::default();
    let mut w = arena();
    l.entity(AIM.feet, Body::Creature(Creature::Witch), 26);
    assert!(serde_json::to_value(&l).unwrap()["alchemy"].is_object());
    splash(&mut l, &mut w, Kind::Harming);
    let mut saved = serde_json::to_value(&l).unwrap();
    assert!(l.alchemy.potion_wounded(&l.entities[0], 26));
    let key = l.entities[0].id.to_string();
    assert_eq!(saved["alchemy"][1]["witch_damage"][&key], 90);
    for n in [0, 100, 200] {
        saved["alchemy"][1]["witch_damage"][&key] = json!(n);
        assert!(serde_json::from_value::<Life>(saved.clone()).is_err());
    }
    l = reload(&l);
    splash(&mut l, &mut w, Kind::Healing);
    assert!(!l.alchemy.potion_wounded(&l.entities[0], 26));
    splash(&mut l, &mut w, Kind::Harming);
    assert_eq!(l.entities[0].health, 26);
    l.entities.clear();
    l.alchemy.finish_step(&l.entities, 20);
    assert!(serde_json::to_value(&l).unwrap()["alchemy"].is_object());
}

#[test]
fn splash_rounds_at_the_body_before_magic_resistance() {
    let mut w = arena();
    for (x, hundredths) in [
        (0., 90),
        (1., 75),
        (2., 60),
        (3., 30),
        (3.999, 15),
        (4., 15),
        (4.1, 0),
        (4.4, 0),
        (4.6, 0),
    ] {
        let mut l = Life::default();
        let mut at = AIM.feet;
        at[0] += x;
        l.entity(at, Body::Creature(Creature::Witch), 26);
        let id = l.entities[0].id;
        splash(&mut l, &mut w, Kind::Harming);
        assert_eq!(l.entities[0].health, 26);
        assert_eq!(
            l.alchemy.witch_damage.get(&id).copied().unwrap_or(0),
            hundredths,
            "x={x}"
        );
        assert_eq!(l.alchemy.player_hits.contains_key(&id), hundredths > 0);
    }
}

#[test]
fn an_older_flask_has_a_bounded_margin_after_reloading_midair() {
    let mut w = arena();
    for (age, expected) in [
        (0, 1091),
        (1, 1091),
        (2, 1114),
        (3, 1136),
        (4, 1159),
        (5, 1181),
        (6, 1204),
        (7, 1226),
        (8, 1226),
        (50, 1226),
    ] {
        for owner in [None, Some(8)] {
            let mut l = Life::default();
            let mut at = AIM.feet;
            at[0] += 2.;
            l.entity(at, Body::Creature(Creature::Witch), 26);
            let target = l.next_id;
            let shot = l.launch_projectile([0.5, 112.05, 0.5], [0., -0.2, 0.], 373, owner);
            let dose = Formula::find(Kind::Slowness, Grade::Base)
                .unwrap()
                .stack(Delivery::Splash);
            l.alchemy.payloads.insert(shot, dose);
            l.entities.last_mut().unwrap().age = age;
            l = reload(&l);
            l.tick(&mut w, &[[6.5, 112., 0.5]]);
            assert_eq!(l.impacts.len(), 1);
            assert_eq!(l.impacts[0].owner, owner);
            // The block sweep stops just above the floor.
            assert!(dist(l.impacts[0].at, AIM.feet) < 1e-8);
            let effect = l.alchemy.active(target, Effect::Slowness).unwrap();
            // The creature has spent the first step of its effect.
            assert_eq!(effect.ticks, expected - 1, "age={age}, owner={owner:?}");
        }
    }
}

#[test]
fn an_aged_flask_still_requires_overlap_with_the_initial_splash_box() {
    let mut w = arena();
    let dose = Formula::find(Kind::Slowness, Grade::Base)
        .unwrap()
        .stack(Delivery::Splash);
    for (offset, fresh, mature) in [
        ([4.424, 0., 0.], 0, 135),
        ([4.426, 0., 0.], 0, 0),
        ([0., 1.25, 0.], 1350, 1485),
        ([0., 2.249, 0.], 900, 1035),
        ([0., 2.25, 0.], 0, 0),
        ([3., 1., 3.], 127, 338),
        ([3.5, 1., 3.5], 0, 22),
    ] {
        for (age, expected) in [(0, fresh), (7, mature)] {
            let mut l = Life::default();
            l.entity(offset, Body::Creature(Creature::Witch), 26);
            let id = l.next_id;
            let shot = id + 1;
            l.alchemy.payloads.insert(shot, dose);
            l.alchemy.bottle_hits.insert(shot, (age, None));
            l.impacts.push(Impact {
                projectile: shot,
                item: 373,
                at: [0.; 3],
                owner: None,
            });
            l.release_bottles(&mut w);
            assert!(l.alchemy.bottle_hits.is_empty());
            advance(&mut l);
            let effect = l.alchemy.active(id, Effect::Slowness);
            assert_eq!(
                effect.map_or(0, |d| d.ticks + 1),
                expected,
                "{offset:?}, age={age}"
            );
        }
    }
}

#[test]
fn catalyst_checks_the_last_damaging_splash_separately_from_kill_credit() {
    use crate::progress::Goal;
    for (first, second, direct) in [
        ((Some(17), None), (None, Some(3)), false),
        ((None, Some(3)), (Some(17), None), true),
        ((Some(17), None), (None, None), true), // A dispenser has no attacker.
    ] {
        let mut w = arena();
        w.set(1, 112, 0, Block::SculkCatalyst);
        let mut l = Life::default();
        l.entity(AIM.feet, Body::Creature(Creature::Creeper), 7);
        for (shot, (owner, witch)) in [(10, first), (11, second)] {
            let dose = Formula::find(Kind::Harming, Grade::Base)
                .unwrap()
                .stack(Delivery::Splash);
            l.alchemy.payloads.insert(shot, dose);
            l.alchemy.bottle_hits.insert(shot, (5, witch));
            l.impacts.push(Impact {
                projectile: shot,
                item: 373,
                at: AIM.feet,
                owner,
            });
        }
        l.release_bottles(&mut w);
        let kills = l.apply_bottles();
        assert_eq!(kills.len(), usize::from(second.0.is_some()));
        let victim = l.entities.remove(0);
        assert_eq!(victim.health, 0);
        l.finish_creature(&mut w, victim, 0);
        let mut actor = Explorer {
            owner: 17,
            ..Default::default()
        };
        l.deliver_progress(&mut actor);
        assert!(actor.journal.has(Goal::Enemy));
        assert_eq!(actor.journal.has(Goal::SculkKill), direct);
    }
}

#[test]
fn simultaneous_impacts_keep_their_own_margin_and_owner() {
    let mut w = arena();
    let mut l = Life::default();
    for (shot, age, owner) in [(11, 7, Some(5)), (12, 0, None)] {
        let dose = Formula::find(Kind::Slowness, Grade::Base)
            .unwrap()
            .stack(Delivery::Splash);
        l.alchemy.payloads.insert(shot, dose);
        l.alchemy.bottle_hits.insert(shot, (age, owner));
        l.impacts.push(Impact {
            projectile: shot,
            item: 373,
            at: AIM.feet,
            owner: None,
        });
    }
    l.impacts.reverse();
    l.release_bottles(&mut w);
    assert!(l.alchemy.bottle_hits.is_empty());
    let sprays = &l.alchemy.sprays;
    assert_eq!(sprays.len(), 2);
    assert_eq!((sprays[0].margin, sprays[0].witch), (0., None));
    assert_eq!((sprays[1].margin, sprays[1].witch), (0.3, Some(5)));
}

fn tipped_hit(
    w: &mut World,
    bow: bool,
    target: Creature,
    tip: Option<Kind>,
    debt: u8,
) -> (u16, u8) {
    let mut l = Life::default();
    l.rules.spawn_monsters = false;
    l.rules.spawn_animals = false;
    l.set_world_time(17_999);
    l.entity([4.5, 112., 0.5], Body::Creature(target), target.max_hp());
    let id = l.next_id;
    if debt > 0 {
        l.alchemy.witch_damage.insert(id, debt);
    }
    let arrow = tip.map_or(Stack::one(262), |kind| {
        Formula::find(kind, Grade::Strong)
            .unwrap()
            .stack(Delivery::Tipped)
    });
    let mut a = Explorer {
        owner: 1,
        ..Default::default()
    };
    let aim = Aim {
        direction: [1., -0.09, 0.],
        ..AIM
    };
    if bow {
        a.pack.items.belt[0] = Some(Stack::one(261));
        a.pack.items.belt[1] = Some(arrow);
        l.act(w, &mut a, aim, false, Some(Command::Use));
        l.time += 20;
        l.act(w, &mut a, aim, false, Some(Command::ReleaseWeapon));
        assert!(a.pack.items.belt[1].is_none());
    } else {
        let mut tool = Stack::one(532);
        tool.load_arrow(arrow);
        a.pack.items.belt[0] = Some(tool);
        l.act(w, &mut a, aim, false, Some(Command::Use));
        assert_eq!(a.pack.items.belt[0].unwrap().loaded_arrow(), None);
    }
    assert_eq!(l.entities.len(), 2);
    for _ in 0..4 {
        l = reload(&l);
        l.tick(w, &[AIM.feet]);
    }
    assert!(l.alchemy.payloads.is_empty());
    l = reload(&l);
    let hp = l.entities.iter().find(|e| e.id == id).unwrap().health;
    (
        target.max_hp() - hp,
        l.alchemy.witch_damage.get(&id).copied().unwrap_or(0),
    )
}

#[test]
fn a_witch_resists_only_the_excess_of_a_tipped_arrow() {
    let mut w = tipped_arena();
    for (bow, physical) in [(true, 10), (false, 7)] {
        for kind in [Creature::Witch, Creature::Pillager] {
            assert_eq!(tipped_hit(&mut w, bow, kind, None, 0), (physical, 0));
            let expected = if kind == Creature::Witch {
                (physical, (12 - physical as u8) * 15)
            } else {
                (12, 0)
            };
            assert_eq!(
                tipped_hit(&mut w, bow, kind, Some(Kind::Harming), 0),
                expected
            );
        }
        let debt = if bow { 20 } else { 65 };
        assert_eq!(
            tipped_hit(&mut w, bow, Creature::Witch, Some(Kind::Harming), 90),
            (physical + 1, debt)
        );
    }
}

fn tipped_arena() -> World {
    let mut w = arena();
    for x in 4..=7 {
        for z in -1..=1 {
            w.set(x, 111, z, Block::Stone);
            for y in 112..=115 {
                w.set(x, y, z, Block::Air);
            }
        }
    }
    w
}

#[test]
fn tipped_healing_settles_witch_damage_only_when_it_covers_the_fraction() {
    let mut w = tipped_arena();
    for (bow, expected) in [(true, (2, 90)), (false, (0, 0))] {
        assert_eq!(
            tipped_hit(&mut w, bow, Creature::Witch, Some(Kind::Healing), 90),
            expected
        );
    }
    // Healing II pays eight points. Exactly eight missing whole points
    // leave a remaining fraction, while seven leave room to heal it.
    for (hp, debt) in [(18, 90), (19, 0), (26, 0)] {
        let mut l = Life::default();
        l.entity(AIM.feet, Body::Creature(Creature::Witch), hp);
        let id = l.next_id;
        l.alchemy.witch_damage.insert(id, 90);
        let arrow = Formula::find(Kind::Healing, Grade::Strong)
            .unwrap()
            .stack(Delivery::Tipped);
        l.alchemy.payloads.insert(id + 1, arrow);
        assert_eq!(l.alchemy.tip_creature(id + 1, &mut l.entities[0], 26), 0);
        assert_eq!(l.entities[0].health, 26);
        assert_eq!(l.alchemy.witch_damage.get(&id).copied().unwrap_or(0), debt);
    }
}

#[test]
fn a_new_witch_cannot_inherit_another_witchs_saved_damage() {
    let mut l = Life::default();
    let mut w = arena();
    l.entity(AIM.feet, Body::Creature(Creature::Witch), 26);
    splash(&mut l, &mut w, Kind::Harming);
    let mut saved = serde_json::to_value(&l).unwrap();
    // Even a valid fraction can be assigned to an unallocated ID by a save editor.
    saved["alchemy"][1]["witch_damage"]["2"] = json!(90);
    let mut l: Life = serde_json::from_value(saved).unwrap();
    l.entity(AIM.feet, Body::Creature(Creature::Witch), 26);
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(
        Formula::find(Kind::Harming, Grade::Base)
            .unwrap()
            .stack(Delivery::Splash),
    );
    l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    assert!(a.pack.items.belt[0].is_none());
    l = reload(&l);
    for _ in 0..5 {
        l.tick(&mut w, &[AIM.feet]);
        if !l.impacts.is_empty() {
            break;
        }
    }
    assert_eq!((l.entities[0].health, l.entities[1].health), (25, 26));
    assert_eq!(l.alchemy.witch_damage[&1], 80);
    assert_eq!(l.alchemy.witch_damage[&2], 90);
}

#[test]
fn a_lightning_conversion_ignores_saved_witch_damage_on_a_villager_id() {
    let mut l = Life::default();
    let mut w = arena();
    l.entity(AIM.feet, Body::Creature(Creature::Villager), 20);
    let id = l.next_id;
    l.alchemy.witch_damage.insert(id, 90);
    let mut l = reload(&l);
    l.strike_creatures(
        &mut w,
        crate::environment::Lightning {
            at: [0, 112, 0],
            tick: l.time,
        },
    );
    assert!(matches!(
        l.entities[0].body,
        Body::Creature(Creature::Witch)
    ));
    splash(&mut l, &mut w, Kind::Harming);
    assert_eq!(l.entities[0].health, 26);
    assert_eq!(l.alchemy.witch_damage[&id], 90);
}

#[test]
fn fractional_magic_clears_fire_history_except_when_completely_resisted() {
    let mut w = arena();
    for immune in [false, true] {
        let mut l = Life::default();
        l.entity(AIM.feet, Body::Creature(Creature::Witch), 26);
        let id = l.next_id;
        l.alchemy.record_injury(&l.entities[0], Some(1));
        l.time = 1;
        if immune {
            l.alchemy.absorb(
                id,
                Dose {
                    effect: Effect::Resistance,
                    amplifier: 4,
                    ticks: 60,
                    splash: false,
                },
                true,
            );
        }
        l = reload(&l);
        splash(&mut l, &mut w, Kind::Harming);
        assert_eq!(l.entities[0].health, 26);
        assert_eq!(l.alchemy.recent_fire(id, l.time), immune);
    }
}

#[test]
fn fire_history_discards_future_clocks_expiry_and_removed_bodies() {
    let mut l = Life::default();
    l.entity(AIM.feet, Body::Creature(Creature::Witch), 26);
    let id = l.next_id;
    for (hit, now) in [(u64::MAX, 1), (11, 52)] {
        l.alchemy.record_injury(&l.entities[0], Some(hit));
        l = reload(&l);
        assert!(!l.alchemy.recent_fire(id, now));
        l.alchemy.begin_step(now);
        l.alchemy.finish_step(&l.entities, now);
        assert!(l.alchemy.last_fire.is_empty());
    }
    l.alchemy.record_injury(&l.entities[0], Some(59));
    l.alchemy.finish_step(&[], 60);
    assert!(l.alchemy.last_fire.is_empty());
}
