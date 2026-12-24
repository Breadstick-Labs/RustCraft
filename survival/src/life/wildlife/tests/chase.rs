use super::*;
use crate::alchemy::Effect;
use Creature::*;

fn reload(life: &mut Life) {
    *life = serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap();
}

fn view(life: &Life, id: u64) -> Entity {
    life.visible(point(0, 0))
        .into_iter()
        .find(|e| e.id == id)
        .unwrap()
}

fn equip(life: &mut Life, kind: Creature, weapon: Weapon, distance: i32) -> u64 {
    let id = add(life, kind, distance, 0);
    let e = life.entities.last_mut().unwrap();
    e.kit = e.kit.with_weapon(weapon);
    id
}

#[test]
fn pursuit_closes_distance_at_species_and_age_pace_with_one_strike_per_recovery() {
    for (kind, young, expected, damage) in [
        (Zombie, false, 77_i32, 3),
        (Husk, false, 77, 3),
        (Drowned, false, 77, 3),
        (Frostbite, false, 92, 3),
        (Zombie, true, 36, 3),
        (Endermite, false, 66, 2),
        (Spider, false, 48, 2),
        (CaveSpider, false, 48, 2),
        (Skeleton, false, 77, 2),
        (WitherSkeleton, false, 46, 6),
    ] {
        let (mut l, mut w) = arena();
        l.rules.difficulty = Difficulty::Normal;
        let id = if kind == WitherSkeleton {
            add(&mut l, kind, 10, 0)
        } else {
            equip(&mut l, kind, Weapon::Bare, 10)
        };
        if young {
            l.entities[0].body = Body::Young(kind);
        }
        let (mut a, p) = player(11, 0);
        a.vitals.food = 16;
        let mut strikes = Vec::new();
        let mut peak = 0_f32;
        for n in 1..=expected + 25 {
            l.tick_players(&mut w, [(&a, &p)]);
            let before = a.vitals.health;
            l.tick_actor(&mut w, &mut a, p.feet, false);
            if n == 10 || before > a.vitals.health {
                reload(&mut l);
            }
            let e = view(&l, id);
            peak = peak.max(e.at[1] - Y as f32);
            if n == 1 {
                assert_eq!(e.mob_signal(), MobSignal::Follow);
                assert!(e.aim_yaw().is_some_and(|yaw| yaw.sin() < -0.99));
            }
            if e.mob_signal() == MobSignal::Strike(0) {
                // Poison landed five ticks before a repeat bite. Hurt
                // recovery admits only the excess over that one point.
                let expected_damage = if kind == CaveSpider && !strikes.is_empty() {
                    damage - 1
                } else {
                    damage
                };
                assert_eq!(before - a.vitals.health, expected_damage, "{kind:?} at {n}");
                strikes.push(n);
            } else if before > a.vitals.health {
                assert_eq!(kind, CaveSpider);
                assert_eq!(before - a.vitals.health, 1);
                assert!(a.poison > 0);
            }
        }
        assert_eq!(strikes.len(), 2, "{kind:?} {young} {strikes:?}");
        assert!(
            (strikes[0] - expected).abs() <= 4,
            "{kind:?} {young} {strikes:?}"
        );
        assert_eq!(strikes[1] - strikes[0], 20);
        if matches!(kind, Spider | CaveSpider) {
            assert!((1.0..=1.3).contains(&peak));
        }
    }
}

#[test]
fn gaze_requires_continuity_and_freezes_before_an_approach() {
    for angle in [4_f32, 5.] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Enderman, 0, -9);
        // Stand ten blocks back, with no horizontal tracking after acquisition.
        let (a, mut p) = player(10, 0);
        p.feet = point(0, 1);
        p.yaw = angle.to_radians();
        p.pitch = (0.93_f32 / 10.).atan();
        for _ in 0..3 {
            l.tick_players(&mut w, [(&a, &p)]);
        }
        let (b, _) = player(11, 0);
        for _ in 0..4 {
            l.tick_players(&mut w, [(&b, &p)]);
        }
        assert!(l.brains[&id].alarm.is_none());
        if angle == 5. {
            assert!(l.brains[&id].stare.is_none());
            continue;
        }
        assert!(view(&l, id).aim_yaw().is_some());
        reload(&mut l);
        l.tick_players(&mut w, [(&b, &p)]);
        assert_eq!(l.brains[&id].plan.focus, Some(brain::Focus::Player(11)));
        let before = mob(&l, id).at;
        for _ in 0..6 {
            l.tick_players(&mut w, [(&b, &p)]);
        }
        assert_eq!(mob(&l, id).at, before);
        p.yaw = std::f32::consts::PI;
        l.tick_players(&mut w, [(&b, &p)]);
        assert!(mob(&l, id).at[2] > before[2]);
        l.tick_players(&mut w, [(&a, &p)]);
        assert!(l.brains[&id].plan.focus.is_none());
    }
}

#[test]
fn attack_payloads_require_an_actual_hit_and_a_free_hand_for_hunger() {
    for (kind, weapon, difficulty, effect, ticks) in [
        (
            Frostbite,
            Weapon::IceBall,
            Difficulty::Normal,
            Effect::Freezing,
            60,
        ),
        (Husk, Weapon::Bare, Difficulty::Easy, Effect::Hunger, 0),
        (Husk, Weapon::Bare, Difficulty::Normal, Effect::Hunger, 140),
        (Husk, Weapon::Bare, Difficulty::Hard, Effect::Hunger, 280),
        (Husk, Weapon::IronSword, Difficulty::Hard, Effect::Hunger, 0),
    ] {
        for raised in [false, true] {
            let (mut l, mut w) = arena();
            l.rules.difficulty = difficulty;
            let (mut a, mut p) = player(31, 0);
            p.yaw = std::f32::consts::FRAC_PI_2;
            if raised {
                a.pack.items.belt[0] = Some(Stack::one(combat::SHIELD));
                l.act(
                    &mut w,
                    &mut a,
                    Aim {
                        feet: p.feet,
                        can_place: true,
                        ..aim(0.)
                    },
                    false,
                    Some(Command::Use),
                );
                for _ in 0..6 {
                    l.tick_players(&mut w, [(&a, &p)]);
                    l.tick_avatar(&mut w, &mut a, &mut p, false);
                }
            }
            equip(&mut l, kind, weapon, 1);
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            assert_eq!(a.vitals.health == 20, raised);
            let duration = a
                .gear
                .effects
                .iter()
                .find(|d| d.effect == effect)
                .map_or(0, |d| d.ticks);
            assert_eq!(
                duration,
                if raised { 0 } else { ticks },
                "{kind:?} {weapon:?} {difficulty:?}"
            );
        }
    }
}

#[test]
fn throws_keep_their_own_windup_over_reload_and_cancel_on_lost_sight() {
    for (kind, weapon, shot, difficulty, release) in [
        (
            Drowned,
            Weapon::Trident,
            ShotKind::Trident,
            Difficulty::Normal,
            41,
        ),
        (
            Frostbite,
            Weapon::IceBall,
            ShotKind::IceBall,
            Difficulty::Normal,
            33,
        ),
        (
            Frostbite,
            Weapon::IceBall,
            ShotKind::IceBall,
            Difficulty::Hard,
            25,
        ),
        (
            Frostbite,
            Weapon::IceBall,
            ShotKind::IceBall,
            Difficulty::Easy,
            61,
        ),
    ] {
        for interrupt in 0..3 {
            let (mut l, mut w) = arena();
            l.rules.difficulty = difficulty;
            let id = equip(&mut l, kind, weapon, 10);
            let (a, p) = player(2, 0);
            let (b, q) = player(3, 0);
            for n in 1..=release {
                if n == release - 1 {
                    reload(&mut l);
                }
                if n == release && interrupt == 1 {
                    for y in Y..=Y + 4 {
                        w.set(2, y, 0, Block::Stone);
                    }
                }
                let observer = if n == release && interrupt == 2 {
                    (&b, &q)
                } else {
                    (&a, &p)
                };
                l.tick_players(&mut w, [observer]);
                let launched = l
                    .entities
                    .iter()
                    .any(|e| matches!(e.body,Body::Shot{kind,..} if kind==shot) && e.age == 0);
                assert_eq!(
                    launched,
                    n == release && interrupt == 0,
                    "{kind:?} {difficulty:?} tick {n}"
                );
                if n >= release - 20 && n < release {
                    assert_eq!(
                        view(&l, id).mob_signal(),
                        MobSignal::Draw((n + 20 - release) as u8)
                    );
                }
            }
            assert_eq!(
                view(&l, id).mob_signal() == MobSignal::Strike(0),
                interrupt == 0
            );
        }
    }
}

#[test]
fn spear_charges_then_hits_twice_and_repositions_without_jabbing_a_bystander() {
    let (mut l, mut w) = arena();
    let id = equip(&mut l, Zombie, Weapon::IronSpear, 10);
    let (mut a, p) = player(11, 0);
    let (mut b, q) = player(12, -1);
    a.vitals.food = 16;
    l.rules.difficulty = Difficulty::Normal;
    let mut hits = Vec::new();
    for n in 1..=90 {
        l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
        let hp = a.vitals.health;
        l.tick_actor(&mut w, &mut b, q.feet, false);
        l.tick_actor(&mut w, &mut a, p.feet, false);
        if hp > a.vitals.health {
            assert_eq!(hp - a.vitals.health, 5);
            hits.push(n);
            reload(&mut l);
        }
        if n == 30 {
            assert_eq!(view(&l, id).mob_signal(), MobSignal::Draw(20));
        }
    }
    assert_eq!(b.vitals.health, 20);
    assert_eq!(hits.len(), 2);
    assert!((63..=69).contains(&hits[0]));
    assert_eq!(hits[1] - hits[0], 10);
    assert_eq!(view(&l, id).mob_signal(), MobSignal::Follow);
    assert!(dist(mob(&l, id).at, p.feet) > 4.);
}

fn shot(l: &mut Life, w: &mut World, kind: ShotKind) -> u64 {
    let shooter = add(
        l,
        if kind == ShotKind::IceBall {
            Frostbite
        } else {
            Drowned
        },
        -3,
        0,
    );
    l.resolve_actions(
        w,
        vec![Action::Shot(
            above(point(-3, 0), 1.),
            [6., 0., 0.],
            kind,
            shooter,
        )],
    );
    l.entities.last().unwrap().id
}

#[test]
fn fast_throws_stop_at_the_first_body_or_solid_and_never_replay_a_claim() {
    for kind in [ShotKind::Trident, ShotKind::IceBall] {
        for scenario in ["wall", "body", "reload", "change", "hit"] {
            let (mut l, mut w) = arena();
            l.rules.difficulty = Difficulty::Normal;
            let (mut a, p) = player(8, 0);
            let (mut b, q) = player(9, 1);
            let id = shot(&mut l, &mut w, kind);
            if scenario == "wall" {
                for y in Y..=Y + 2 {
                    w.set(-1, y, 0, Block::Stone);
                }
            }
            if scenario == "body" {
                add(&mut l, Cow, -1, 0);
            }
            reload(&mut l);
            l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
            assert_eq!(l.entities[0].health, 20);
            if scenario == "body" {
                assert!(
                    l.entities
                        .iter()
                        .any(|e| e.health < 20 && matches!(e.body, Body::Creature(Cow)))
                );
            } else if scenario == "wall" {
                assert_eq!(!l.lodged_arrows.is_empty(), kind == ShotKind::Trident);
                assert!(l.lodged_arrows.iter().all(|x| matches!(
                    x.arrow.body,
                    Body::Shot {
                        kind: ShotKind::Trident,
                        ..
                    }
                )));
            } else {
                assert_eq!(l.arrow_flights[&id].pending, Some((l.time, a.owner)));
                if scenario == "reload" {
                    reload(&mut l);
                }
                if scenario == "change" {
                    a.owner = 42;
                }
            }
            l.tick_actor(&mut w, &mut b, q.feet, false);
            l.tick_actor(&mut w, &mut a, p.feet, false);
            assert_eq!(
                a.vitals.health,
                if scenario == "hit" { 12 } else { 20 },
                "{kind:?} {scenario}"
            );
            assert_eq!(a.gear.active(Effect::Freezing), None);
            assert_eq!(b.vitals.health, 20);
            a.owner = 8;
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_actor(&mut w, &mut a, p.feet, false);
            assert!(l.entities.iter().all(|e| e.id != id));
            assert_eq!(a.vitals.health, if scenario == "hit" { 12 } else { 20 });
        }
    }
}

#[test]
fn equipment_is_stable_and_armor_reduces_physical_damage() {
    let (mut l, _) = arena();
    l.rules.difficulty = Difficulty::Hard;
    let id = add(&mut l, Zombie, 0, 0);
    let e = &mut l.entities[0];
    assert_eq!(e.physical_damage(10), 10);
    for i in 0..4 {
        e.kit = e.kit.with_armor(i, ArmorMaterial::Diamond);
    }
    assert_eq!(e.physical_damage(10), 3);
    let kit = e.kit;
    reload(&mut l);
    assert_eq!(mob(&l, id).kit, kit);
    l.equip_raider(64, Husk);
    assert_eq!(mob(&l, id).kit, kit);
    for (kind, weapon, expected) in [
        (Drowned, Weapon::Trident, 625),
        (Drowned, Weapon::FishingRod, 375),
        (Frostbite, Weapon::IceBall, 2500),
        (Pigman, Weapon::GoldenSpear, 500),
        (Husk, Weapon::IronSpear, 1075),
    ] {
        let id = add(&mut l, kind, 0, 0);
        let (mut chosen, mut left, mut children) = (0, 0, 0);
        for seed in 0..10000 {
            l.entities.last_mut().unwrap().body = Body::Creature(kind);
            l.equip_raider(seed, kind);
            let e = mob(&l, id);
            chosen += i32::from(e.weapon() == weapon);
            left += i32::from(e.kit.left_handed());
            children += i32::from(matches!(e.body, Body::Young(_)));
        }
        assert!((chosen - expected).abs() < 125, "{weapon:?} {chosen}");
        assert!((400..600).contains(&left));
        assert!((400..600).contains(&children));
    }
}

#[test]
fn a_guard_breaks_ice_and_turns_a_trident_without_a_second_contact() {
    for kind in [ShotKind::Trident, ShotKind::IceBall] {
        let (mut l, mut w) = arena();
        let (mut a, mut p) = player(11, 0);
        p.yaw = -std::f32::consts::FRAC_PI_2;
        a.pack.items.belt[0] = Some(Stack::one(combat::SHIELD));
        l.act(
            &mut w,
            &mut a,
            Aim {
                feet: p.feet,
                direction: [-1., 0., 0.],
                ..aim(0.)
            },
            false,
            Some(Command::Use),
        );
        l.time += 5;
        let id = shot(&mut l, &mut w, kind);
        // The owner can leave the active set during flight.
        l.entities.remove(0);
        l.tick_players(&mut w, [(&a, &p)]);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        let worn = a.pack.items.belt[0];
        assert_ne!(worn, Some(Stack::one(combat::SHIELD)));
        assert_eq!(l.arrow_flights.contains_key(&id), kind == ShotKind::Trident);
        if kind == ShotKind::Trident {
            assert!(matches!(mob(&l,id).body,Body::Shot{velocity, ..} if velocity[0]<0.));
        }
        reload(&mut l);
        for _ in 0..10 {
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            assert_eq!(a.pack.items.belt[0], worn);
            assert_eq!(a.vitals.health, 20);
            assert_eq!(a.gear.active(Effect::Freezing), None);
        }
    }
}

#[test]
fn ranged_recovery_advances_once_per_world_step_even_after_deserialization() {
    for (kind, weapon, first, second) in [
        (Drowned, Weapon::Trident, 41, 81),
        (Frostbite, Weapon::IceBall, 33, 61),
    ] {
        let (mut l, mut w) = arena();
        l.rules.difficulty = Difficulty::Normal;
        let id = equip(&mut l, kind, weapon, 10);
        let (a, p) = player(11, 0);
        let mut shots = Vec::new();
        for n in 1..=second + 2 {
            l.tick_players(&mut w, [(&a, &p)]);
            if n == first + 3 || n == second - 1 {
                reload(&mut l);
            }
            if l.entities
                .iter()
                .any(|e| matches!(e.body, Body::Shot { .. }) && e.age == 0)
            {
                assert_eq!(view(&l, id).mob_signal(), MobSignal::Strike(0));
                shots.push(n);
            }
        }
        assert_eq!(shots, [first, second], "{kind:?}");
    }
}

#[test]
fn undead_and_arthropod_immunity_does_not_remove_unrelated_doses() {
    for (kind, excluded, valid) in [
        (Frostbite, Effect::Freezing, Effect::Weakness),
        (Parched, Effect::Weakness, Effect::Slowness),
        (Zombie, Effect::Poison, Effect::Weakness),
        (Husk, Effect::Regeneration, Effect::Slowness),
        (CaveSpider, Effect::Poison, Effect::Freezing),
        (Spider, Effect::Weaving, Effect::Slowness),
    ] {
        let mut l = Life::default();
        let id = add(&mut l, kind, 0, 0);
        for effect in [valid, excluded] {
            l.alchemy.apply_coating(
                id,
                kind,
                crate::alchemy::Dose {
                    effect,
                    ticks: 200,
                    amplifier: 0,
                    splash: false,
                },
            );
        }
        reload(&mut l);
        assert!(l.alchemy.active(id, excluded).is_none());
        assert_eq!(l.alchemy.active(id, valid).unwrap().ticks, 200);
    }
}

#[test]
fn climbers_keep_the_last_known_goal_over_a_wall_without_striking_through_it() {
    for kind in [Spider, CaveSpider, Zombie] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, kind, 0, -10);
        let (mut a, p) = player(11, 0);
        let mut height = 0.;
        let mut hit = None;
        for n in 1..=110 {
            if n == 10 {
                for x in -6..=6 {
                    for y in Y..Y + 4 {
                        w.set(x, y, -2, Block::Stone);
                    }
                }
            }
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_actor(&mut w, &mut a, p.feet, false);
            if n == 44 || n == 74 {
                reload(&mut l);
            }
            let at = mob(&l, id).at;
            height = f32::max(height, at[1] - Y as f32);
            if a.vitals.health < 20 {
                assert!(at[2] > -1.);
                hit = Some(n);
                break;
            }
        }
        if kind == Zombie {
            assert_eq!(height, 0.);
            assert_eq!(hit, None);
        } else {
            assert!((4.0..=4.2).contains(&height));
            assert!(matches!(hit, Some(82..=99)), "{kind:?}: {hit:?}");
        }
    }
}

#[test]
fn a_vindicator_remembers_the_exact_tag_across_renaming_and_reload() {
    for (name, other, wall, attacks) in [
        ("Johnny", Cow, false, true),
        ("johnny", Cow, false, false),
        ("Johnny", Cow, true, false),
        ("Johnny", Ravager, false, true),
        ("Johnny", Ghast, false, false),
        ("Johnny", Vindicator, false, false),
        ("Johnny", Evoker, false, false),
        ("Johnny", Pillager, false, false),
        ("Johnny", Illusioner, false, false),
    ] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Vindicator, 1, 0);
        let target = add(&mut l, other, if wall { -1 } else { 0 }, 0);
        if wall {
            for y in Y..=Y + 3 {
                w.set(0, y, 0, Block::Stone);
            }
        }
        let health = mob(&l, target).health;
        let (mut a, p) = player(1, 21);
        for label in [name, "Renamed"] {
            let tag = l
                .library
                .engrave(&w, Stack::one(421), TagName::new(label).unwrap())
                .unwrap();
            a.pack.items.belt[0] = Some(tag);
            assert!(l.use_tag(&mut a, 0, 0));
            assert!(a.pack.items.belt[0].is_none());
            assert_eq!(l.name_for(id), Some(label));
            reload(&mut l);
        }
        a.mode = crate::progress::Mode::Creative;
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(
            l.brains[&id].pursuit.is_some(),
            attacks,
            "{other:?} {name} wall={wall}"
        );
        assert_eq!(
            mob(&l, target).health < health,
            attacks,
            "{other:?} {name} wall={wall}"
        );
    }
}

#[test]
fn a_hunter_retaliating_against_another_creature_uses_the_same_weapon_and_status() {
    for (kind, weapon, damage, effect) in [
        (Zombie, Weapon::IronSword, 8, None),
        (Frostbite, Weapon::Bare, 3, Some(Effect::Freezing)),
        (CaveSpider, Weapon::Bare, 2, Some(Effect::Poison)),
    ] {
        let (mut l, mut w) = arena();
        let id = equip(&mut l, kind, weapon, 1);
        let target = add(&mut l, Cow, 0, 0);
        let (a, p) = player(1, 17);
        l.rules.difficulty = Difficulty::Normal;
        l.tick_players(&mut w, [(&a, &p)]);
        l.brains.get_mut(&id).unwrap().defend = Some((target, l.time + 200));
        reload(&mut l);
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(view(&l, id).mob_signal(), MobSignal::Strike(0));
        assert_eq!(mob(&l, target).health, 20 - damage);
        if let Some(effect) = effect {
            assert!(l.alchemy.active(target, effect).is_some());
        }
    }
}

#[test]
fn a_style_change_behind_cover_cannot_seed_a_new_pursuit_with_a_hidden_location() {
    let (mut l, mut w) = arena();
    let id = equip(&mut l, Drowned, Weapon::Trident, 10);
    let (a, mut p) = player(31, 0);
    for _ in 0..29 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert!(matches!(view(&l, id).mob_signal(), MobSignal::Draw(_)));
    let before = l.brains[&id].last_seen;
    for z in -5..=5 {
        for y in Y..=Y + 2 {
            w.set(4, y, z, Block::Stone);
        }
    }
    p.feet = point(0, 3);
    l.entities[0].kit = l.entities[0].kit.with_weapon(Weapon::Bare);
    reload(&mut l);
    l.tick_players(&mut w, [(&a, &p)]);
    assert!(l.brains[&id].pursuit.is_none());
    assert_eq!(l.brains[&id].last_seen, before);
    assert!(view(&l, id).aim_yaw().is_none());
}

#[test]
fn daytime_drowned_acquire_a_swimmer_but_let_them_exit_to_land() {
    let (mut l, mut w) = arena();
    l.set_world_time(6000);
    let id = equip(&mut l, Drowned, Weapon::Trident, 10);
    let (a, mut p) = player(3, 0);
    w.set(10, Y, 0, Block::Water);
    for _ in 0..4 {
        l.tick_players(&mut w, [(&a, &p)]);
        assert!(l.brains[&id].plan.focus.is_none());
    }
    w.set(0, Y, 0, Block::Water);
    l.tick_players(&mut w, [(&a, &p)]);
    assert_eq!(l.brains[&id].plan.focus, Some(brain::Focus::Player(3)));
    reload(&mut l);
    p.feet = point(-1, 0);
    l.tick_players(&mut w, [(&a, &p)]);
    assert!(l.brains[&id].plan.focus.is_none());
}

#[test]
fn wither_blades_require_a_landed_hit_then_pulse_only_on_the_victim() {
    for blocked in [false, true] {
        let (mut l, mut w) = arena();
        l.rules.difficulty = Difficulty::Normal;
        add(&mut l, WitherSkeleton, 1, 0);
        let (mut a, p) = player(7, 0);
        let (mut b, q) = player(17, -5);
        a.vitals.food = 16;
        if blocked {
            a.pack.items.belt[0] = Some(Stack::one(combat::SHIELD));
            l.act(
                &mut w,
                &mut a,
                Aim {
                    feet: p.feet,
                    direction: [1., 0., 0.],
                    ..aim(0.)
                },
                false,
                Some(Command::Use),
            );
            l.time += 5;
        }
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        l.tick_actor(&mut w, &mut a, p.feet, false);
        assert_eq!(a.vitals.health, if blocked { 20 } else { 14 });
        assert_eq!(l.flowers.struck_players.empty(), blocked);
        l.entities.clear();
        let mut pulses = vec![];
        for t in 1..=205 {
            if t == 41 || t == 42 || t == 159 {
                reload(&mut l);
            }
            let health = a.vitals.health;
            l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
            l.tick_actor(&mut w, &mut b, q.feet, false);
            l.tick_actor(&mut w, &mut a, p.feet, false);
            if a.vitals.health < health {
                pulses.push(t);
            }
        }
        assert_eq!(b.vitals.health, 20);
        assert_eq!(
            pulses,
            if blocked {
                vec![]
            } else {
                vec![41, 81, 121, 161]
            }
        );
        assert!(l.flowers.struck_players.empty());
    }
}

#[test]
fn a_wither_skeleton_flees_a_visible_wolf_and_can_wither_a_piglin() {
    let (mut l, mut w) = arena();
    l.rules.difficulty = Difficulty::Normal;
    let id = add(&mut l, WitherSkeleton, 0, 0);
    let prey = add(&mut l, Piglin, 1, 0);
    let wolf = add(&mut l, Wolf, -3, 0);
    ticks(&mut l, &mut w, point(-18, 0), 1);
    assert_eq!(view(&l, id).mob_signal(), MobSignal::Flee);
    assert!(l.flowers.struck_mobs.empty());
    l.entities.retain(|e| e.id != wolf);
    ticks(&mut l, &mut w, point(-18, 0), 2);
    assert_eq!(l.brains[&id].plan.focus, Some(brain::Focus::Creature(prey)));
    assert!(!l.flowers.struck_mobs.empty());
    let health = mob(&l, prey).health;
    l.entities.retain(|e| e.id != id);
    reload(&mut l);
    ticks(&mut l, &mut w, point(-18, 0), 41);
    assert!(mob(&l, prey).health < health);
}
