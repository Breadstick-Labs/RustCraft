use super::*;
use crate::alchemy::Effect;
use Creature::*;

mod cadence;
mod crowd;
mod johnny;
mod spears;

fn reload(life: &mut Life) {
    *life = serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap();
}

fn view(life: &Life, id: u64) -> ActorView {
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
fn pursuit_closes_distance_at_species_and_age_pace_and_recovers_after_contact() {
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
        (WitherSkeleton, false, 46, 8),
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
        let interval = if kind == Frostbite { 30 } else { 20 };
        let duration = if kind == Zombie { 35 } else { interval + 5 };
        for n in 1..=expected + duration {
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
                } else if kind == Zombie && young && strikes.len() == 1 {
                    // The fast approach ends while the target is still immune.
                    0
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
        let count = if kind == Zombie { 3 } else { 2 };
        assert_eq!(strikes.len(), count, "{kind:?} {young} {strikes:?}");
        assert!(
            (strikes[0] - expected).abs() <= 4,
            "{kind:?} {young} {strikes:?}"
        );
        if kind == Zombie {
            let delay = strikes[1] - strikes[0];
            let expected = if young { 4..=7 } else { 10..=11 };
            assert!(expected.contains(&delay), "{young} {strikes:?}");
        }
        assert_eq!(
            strikes[count - 1] - strikes[count - 2],
            interval,
            "{kind:?}"
        );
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
    let (mut b, mut q) = player(12, -1);
    // The charge pierces bodies in line. Keep this bystander off its ray.
    q.feet[2] += 1.;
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
    // The weapon stays drawn between runs while its charge window lasts.
    assert_eq!(view(&l, id).mob_signal(), MobSignal::Draw(20));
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
    assert_eq!(e.physical_damage(10), 9);
    for i in 0..4 {
        e.kit = e.kit.with_armor(i, ArmorMaterial::Diamond);
    }
    assert_eq!(e.physical_damage(10), 2);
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
        (Husk, Weapon::IronSpear, 83),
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
        let tolerance = if kind == Husk { 35 } else { 125 };
        assert!((chosen - expected).abs() < tolerance, "{weapon:?} {chosen}");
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
fn a_frostbite_can_throw_at_a_retreating_player_during_melee_recovery() {
    let (mut l, mut w) = arena();
    l.rules.difficulty = Difficulty::Hard;
    let id = equip(&mut l, Frostbite, Weapon::IceBall, 1);
    let (mut a, mut p) = player(11, 0);
    l.tick_players(&mut w, [(&a, &p)]);
    l.tick_actor(&mut w, &mut a, p.feet, false);
    assert_eq!(view(&l, id).mob_signal(), MobSignal::Strike(0));
    assert_eq!(l.brains[&id].next_attack, l.time + 30);

    // On Hard, 10.75 blocks gives 25 ticks of windup after acquisition.
    p.feet = mob(&l, id).at;
    p.feet[0] -= 10.75;
    for tick in 1..=26 {
        if tick == 26 {
            reload(&mut l);
        }
        l.tick_players(&mut w, [(&a, &p)]);
        let thrown = l.entities.iter().any(|e| {
            matches!(
                e.body,
                Body::Shot {
                    kind: ShotKind::IceBall,
                    ..
                }
            ) && e.age == 0
        });
        assert_eq!(thrown, tick == 26, "tick {tick}");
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
        reload(&mut l);
        let interval = if kind == Frostbite { 30 } else { 20 };
        assert_eq!(l.brains[&id].next_attack, l.time + interval, "{kind:?}");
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
fn drowned_prioritize_a_player_and_daytime_refuge_over_an_exposed_egg() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Drowned, 10, 0);
    assert!(l.change(&mut w, [12, Y, 0], Block::TurtleEgg));
    let (mut a, p) = player(3, 0);
    a.mode = crate::progress::Mode::Creative;
    l.tick_players(&mut w, [(&a, &p)]);
    assert_eq!(l.brains[&id].plan.goal, brain::Goal::Forage);
    reload(&mut l);
    a.mode = crate::progress::Mode::Survival;
    l.tick_players(&mut w, [(&a, &p)]);
    assert_eq!(l.brains[&id].plan.focus, Some(brain::Focus::Player(3)));
    l.set_world_time(6_000);
    w.set(10, Y, 0, Block::Water);
    l.tick_players(&mut w, [(&a, &p)]);
    assert_eq!(l.brains[&id].plan.goal, brain::Goal::Shelter);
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
fn wither_blades_apply_the_weapon_before_difficulty() {
    for (difficulty, armed, bare) in [
        (Difficulty::Easy, 15, 17),
        (Difficulty::Normal, 12, 16),
        (Difficulty::Hard, 8, 14),
    ] {
        for (weapon, remaining) in [(Weapon::Bare, bare), (Weapon::StoneSword, armed)] {
            let (mut l, mut w) = arena();
            l.rules.difficulty = difficulty;
            equip(&mut l, WitherSkeleton, weapon, 1);
            let (mut a, p) = player(7, 0);
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_actor(&mut w, &mut a, p.feet, false);
            assert_eq!(a.vitals.health, remaining);
            assert!(!l.flowers.struck_players.empty());
        }
    }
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
        assert_eq!(a.vitals.health, if blocked { 20 } else { 12 });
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

#[test]
fn zombie_melee_checks_body_edges_and_height_before_a_player_hit() {
    for (young, inside, outside) in [(false, 1.42828, 1.42829), (true, 1.37328, 1.37329)] {
        let (mut l, mut w) = arena();
        let id = equip(&mut l, Zombie, Weapon::Bare, 3);
        if young {
            l.entities[0].body = Body::Young(Zombie);
        }
        let (a, p) = player(1, 0);
        l.alarm(id, a.owner, p.feet);
        l.tick_players(&mut w, [(&a, &p)]);
        l.entities[0].at = point(0, 0);
        let body = mob(&l, id);
        let reaches = |dx: f32, dy: f32, dz: f32| {
            let [x, y, z] = body.at;
            l.brains[&id].contact_range(body, [x + dx, y + dy, z + dz], l.time)
        };
        for diagonal in [false, true] {
            let z = if diagonal { -inside } else { 0. };
            assert!(reaches(inside, 0., z), "young={young}");
            assert!(!reaches(outside, 0., z));
            assert!(!reaches(z, 0., -outside));
        }
        assert_eq!(reaches(0., 1., 0.), !young);
        assert!(!reaches(0., 2., 0.));
        assert!(!reaches(0., -2., 0.));
    }
}

#[test]
fn zombie_pack_investigates_a_surviving_hit_without_tracking_through_cover() {
    for (kind, mode) in [Zombie, Husk, Drowned, Frostbite]
        .into_iter()
        .flat_map(|kind| {
            ["quiet", "hurt", "protected", "lethal", "ignored"].map(|mode| (kind, mode))
        })
    {
        let (mut l, mut w) = arena();
        let (mut a, mut p) = player(7, 0);
        let struck = add(&mut l, kind, 0, -2);
        let helper = add(&mut l, kind, 0, -8);
        if kind == Zombie {
            l.entities[1].body = Body::Young(Zombie);
        }
        for x in -6..=6 {
            for y in Y..=Y + 3 {
                w.set(x, y, -4, Block::Stone);
            }
        }
        match mode {
            "lethal" => {
                l.entities[0].health = 1;
                a.pack.items.belt[0] = Some(Stack::one(272));
            }
            "protected" => {
                l.alchemy.apply_coating(
                    struck,
                    kind,
                    crate::alchemy::Dose {
                        effect: Effect::Resistance,
                        amplifier: 4,
                        ticks: 100,
                        splash: false,
                    },
                );
            }
            "ignored" => {
                combat::creature_impact(&mut l.creature_recovery, struck, l.time, 5);
            }
            _ => {}
        }
        let origin = p.feet;
        if mode != "quiet" {
            l.act(
                &mut w,
                &mut a,
                Aim {
                    feet: origin,
                    ..aim(0.)
                },
                false,
                Some(Command::Attack),
            );
        }
        if mode == "lethal" {
            assert!(!l.entities.iter().any(|e| e.id == struck));
        } else {
            assert_eq!(
                l.alchemy.potion_wounded(mob(&l, struck), 20),
                mode == "hurt"
            );
        }
        reload(&mut l);
        p.feet = point(3, 0);
        l.tick_players(&mut w, [(&a, &p)]);
        let b = &l.brains[&helper];
        assert!(b.plan.focus.is_none());
        assert_eq!(b.alarm.is_some(), mode == "hurt", "{mode}");
        if mode != "hurt" {
            assert_ne!(b.plan.goal, brain::Goal::Investigate);
            continue;
        }
        assert_eq!(b.plan.goal, brain::Goal::Investigate);
        assert_eq!(b.plan.destination, origin);
        assert!(mob(&l, helper).at[2] > point(0, -8)[2]);
        for x in -6..=6 {
            for y in Y..=Y + 3 {
                w.set(x, y, -4, Block::Air);
            }
        }
        reload(&mut l);
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(l.brains[&helper].plan.focus, Some(brain::Focus::Player(7)));
    }
}

#[test]
fn zombie_pack_alerts_only_idle_neighbors_inside_the_struck_area() {
    for (x, dy, z, hears) in [
        (-35.299, 0., 0., true),
        (-35.300, 0., 0., true),
        (-35.30001, 0., 0., false),
        (-35.301, 0., 0., false),
        (36.299, 0., 0., true),
        (36.300, 0., 0., true),
        (36.30001, 0., 0., false),
        (36.301, 0., 0., false),
        (0., 10.999, 0., true),
        (0., 11., 0., false),
        (0., -11.949, 0., true),
        (0., -11.95, 0., true),
        (0., -11.95001, 0., false),
        (0., -11.951, 0., false),
        (0., 0., -35.299, true),
        (0., 0., 36.301, false),
    ] {
        let (mut l, _) = arena();
        let source = add(&mut l, Zombie, 0, 0);
        let helper = add(&mut l, Zombie, 0, 0);
        l.entities[1].at = [0.5 + x, Y as f32 + dy, 0.5 + z];
        let other = add(&mut l, Skeleton, 0, 1);
        let beyond = add(&mut l, Zombie, 39, 0);
        let origin = point(x.signum() as i32 * 2, z.signum() as i32 * 2);
        l.alarm(source, 1, origin);
        let heard = |id| l.brains.get(&id).and_then(|b| b.alarm).map(|a| a.owner);
        assert_eq!(heard(helper), hears.then_some(1), "{x} {dy} {z}");
        assert_eq!(heard(source), Some(1));
        assert_eq!(heard(other), None);
        assert_eq!(heard(beyond), None);
    }
    for (z, dy, hears) in [
        (-35.245, 0., true),
        (-35.24501, 0., false),
        (36.245, 0., true),
        (36.24501, 0., false),
        (0., -10.97999, true),
        (0., -10.98, true),
        (0., -10.98001, false),
        (0., 10.99999, true),
        (0., 11., false),
    ] {
        let (mut l, _) = arena();
        let source = add(&mut l, Zombie, 0, 0);
        let helper = add(&mut l, Zombie, 0, 0);
        l.entities[1].body = Body::Young(Zombie);
        l.entities[1].at = [0.5, Y as f32 + dy, 0.5 + z];
        l.alarm(source, 1, point(2, 0));
        assert_eq!(
            l.brains.get(&helper).and_then(|b| b.alarm).is_some(),
            hears,
            "{z} {dy}"
        );
    }
}

#[test]
fn zombie_retains_a_hidden_villager_but_yields_to_a_visible_player() {
    let (mut l, mut w) = arena();
    let hunter = add(&mut l, Zombie, 0, -8);
    let village = add(&mut l, Villager, 0, 0);
    let (a, mut p) = player(9, 36);
    let screen = |w: &mut World, block| {
        for x in -10..=10 {
            for y in Y..=Y + 3 {
                w.set(x, y, -4, block);
            }
        }
    };
    // Keep the pen active with the player outside the detection radius.
    let pin = |l: &mut Life, x| {
        l.entities[0].at = point(0, -8);
        l.entities[1].at = point(x, 0);
    };
    screen(&mut w, Block::Stone);
    for _ in 0..20 {
        pin(&mut l, 0);
        l.tick_players(&mut w, [(&a, &p)]);
        assert!(l.brains[&hunter].pursuit.is_none());
    }
    screen(&mut w, Block::Air);
    for _ in 0..60 {
        pin(&mut l, 0);
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert_eq!(
        l.brains[&hunter].plan.focus,
        Some(brain::Focus::Creature(village))
    );
    let caller = add(&mut l, Zombie, 0, -7);
    l.alarm(caller, 9, point(0, -6));
    assert!(l.brains[&hunter].alarm.is_none());
    screen(&mut w, Block::Stone);
    reload(&mut l);
    for _ in 0..120 {
        pin(&mut l, 2);
        l.tick_players(&mut w, [(&a, &p)]);
        let b = &l.brains[&hunter];
        assert_eq!(b.plan.goal, brain::Goal::Investigate);
        assert_eq!(b.plan.destination, point(0, 0));
        assert!(b.plan.focus.is_none());
    }
    p.feet = point(8, -8);
    for _ in 0..60 {
        pin(&mut l, 2);
        l.tick_players(&mut w, [(&a, &p)]);
        if l.brains[&hunter].plan.focus == Some(brain::Focus::Player(9)) {
            return;
        }
    }
    panic!("new player never displaced ordinary quarry");
}

#[test]
fn zombie_report_drops_missing_attackers_and_expires_behind_cover() {
    for (kind, mode) in [Zombie, Husk, Drowned, Frostbite]
        .into_iter()
        .flat_map(|kind| ["dead", "gone", "range", "peace", "hidden"].map(|mode| (kind, mode)))
    {
        let (mut l, mut w) = arena();
        let source = add(&mut l, kind, 0, -2);
        let helper = add(&mut l, kind, 0, -8);
        for x in -6..=6 {
            for y in Y..=Y + 3 {
                w.set(x, y, -4, Block::Stone);
            }
        }
        let (mut a, mut p) = player(3, 0);
        if mode == "dead" {
            l.entities[0].health = 0;
        }
        l.alarm(source, a.owner, p.feet);
        match mode {
            "gone" => a.owner = 1,
            "range" => p.feet[2] += f32::from(kind.species().follow_range) - 8. + 0.001,
            "peace" => a.mode = crate::progress::Mode::Creative,
            _ => {}
        }
        reload(&mut l);
        for t in 1..=61 {
            l.entities.iter_mut().find(|e| e.id == helper).unwrap().at = point(0, -8);
            l.tick_players(&mut w, [(&a, &p)]);
            let b = &l.brains[&helper];
            assert_eq!(
                b.plan.goal == brain::Goal::Investigate,
                mode == "hidden" && t <= 60,
                "{mode} {t}"
            );
            assert!(b.plan.focus.is_none());
            if mode != "hidden" {
                assert!(b.alarm.is_none() && b.pursuit.is_none(), "{mode}");
                break;
            }
        }
    }
}

#[test]
fn zombie_player_search_and_melee_start_have_separate_schedules() {
    for (id, arrival, found, first_hit) in
        [(1, 1, 1, 1), (1, 2, 3, 21), (1, 14, 47, 61), (2, 2, 34, 42)]
    {
        for restored in [false, true] {
            let (mut l, mut w) = arena();
            l.rules.difficulty = Difficulty::Normal;
            if id == 2 {
                add(&mut l, Cow, -15, 0);
            }
            assert_eq!(equip(&mut l, Zombie, Weapon::Bare, 1), id);
            let (mut a, mut p) = player(11, 37);
            a.vitals.food = 16;
            let (other, distant) = player(22, -37);
            let mut hits = Vec::new();
            for t in 1..=first_hit + 20 {
                if restored && matches!(t, 2 | 4 | 20 | 21 | 39 | 42 | 50 | 60 | 61) {
                    reload(&mut l);
                }
                l.entities.iter_mut().find(|e| e.id == id).unwrap().at = point(1, 0);
                if t == arrival {
                    p.feet = point(0, 0);
                }
                if restored {
                    l.tick_players(&mut w, [(&other, &distant), (&a, &p)]);
                } else {
                    l.tick_players(&mut w, [(&a, &p), (&other, &distant)]);
                }
                assert_eq!(
                    l.brains[&id].plan.focus,
                    (t >= found).then_some(brain::Focus::Player(11)),
                    "{id} {arrival} {t}"
                );
                let before = a.vitals.health;
                l.tick_actor(&mut w, &mut a, p.feet, false);
                if a.vitals.health < before {
                    assert_eq!(before - a.vitals.health, 3);
                    hits.push(t);
                }
            }
            assert_eq!(hits, [first_hit, first_hit + 20]);
        }
    }
}

#[test]
fn zombie_unprompted_search_respects_concealment_and_forgets_the_last_sighting() {
    for (sneaking, head, limit) in [(false, false, 35.), (false, true, 17.5), (true, false, 28.)] {
        let (mut l, mut w) = arena();
        let id = equip(&mut l, Zombie, Weapon::Bare, -17);
        let start = point(-17, 0);
        let (mut a, mut p) = player(11, 18);
        p.sneaking = sneaking;
        if head {
            a.gear.armor[0] = Some(Stack::one(Block::ZombieHead.launch_id()));
        }
        p.feet[0] = start[0] + limit + 0.001;
        let mut outside = l.clone();
        for _ in 0..52 {
            outside.entities[0].at = start;
            outside.tick_players(&mut w, [(&a, &p)]);
            assert!(outside.brains[&id].pursuit.is_none());
        }
        p.feet[0] = start[0] + limit;
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(l.brains[&id].plan.focus, Some(brain::Focus::Player(11)));
        let observed = p.feet;
        for y in Y..=Y + 3 {
            w.set(-12, y, 0, Block::Stone);
        }
        p.feet[0] -= 2.;
        for hidden in 1..=61 {
            if hidden == 60 {
                reload(&mut l);
            }
            l.entities[0].at = start;
            l.tick_players(&mut w, [(&a, &p)]);
            let b = &l.brains[&id];
            assert!(b.plan.focus.is_none());
            assert_eq!(b.pursuit.is_some(), hidden <= 60);
            if hidden <= 60 {
                assert_eq!(b.plan.goal, brain::Goal::Investigate);
                assert_eq!(b.plan.destination, observed);
            }
        }
    }
}

#[test]
fn zombie_strolling_waits_for_a_start_but_keeps_active_routes_and_pack_plans() {
    let (mut l, mut w) = arena();
    let (mut a, p) = player(11, 9);
    a.mode = crate::progress::Mode::Creative;
    add(&mut l, Cow, -16, 0);
    add(&mut l, Cow, -15, 0);
    let id = add(&mut l, Zombie, 0, 0);
    for t in 1..=10 {
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(l.brains[&id].plan.goal, brain::Goal::Rest, "tick {t}");
        assert_eq!(mob(&l, id).at, point(0, 0));
    }
    reload(&mut l);
    l.tick_players(&mut w, [(&a, &p)]);
    let walk = l.brains[&id].plan;
    assert_eq!(walk.goal, brain::Goal::Roam);
    assert_eq!(walk.speed, 0.052);
    reload(&mut l);
    l.tick_players(&mut w, [(&a, &p)]);
    assert_eq!(l.brains[&id].plan.destination, walk.destination);
    assert_eq!(l.brains[&id].plan.until, walk.until);
    let companion = add(&mut l, Zombie, 8, 0);
    l.tick_players(&mut w, [(&a, &p)]);
    for member in [id, companion] {
        assert_eq!(l.brains[&member].plan.goal, brain::Goal::Gather);
        assert_eq!(l.brains[&member].plan.speed, 0.065);
    }
}

#[test]
fn zombie_alerts_follow_the_callers_family_and_spare_busy_or_owned_helpers() {
    let kinds = [
        (Zombie, false),
        (Zombie, true),
        (Husk, false),
        (Drowned, false),
        (Frostbite, false),
    ];
    for (kind, infected) in kinds {
        let (mut l, _) = arena();
        let caller = add(&mut l, kind, 0, 0);
        if infected {
            l.entities[0].form = Form::Infected(villagers::Outfit::from_code(45, false));
            assert!(l.entities[0].zombie_villager().is_some());
        }
        let mut helpers = Vec::new();
        for (other, patient) in kinds {
            let id = add(&mut l, other, 0, 2);
            if patient {
                l.entities.last_mut().unwrap().form =
                    Form::Infected(villagers::Outfit::from_code(45, false));
            }
            let responds = match (kind, infected) {
                (Zombie, false) => true,
                (Zombie, true) => patient,
                _ => other == kind,
            };
            helpers.push((id, responds));
        }
        let pigman = add(&mut l, Pigman, 1, 0);
        let owned = add(&mut l, kind, 2, 0);
        if infected {
            l.entities.last_mut().unwrap().form =
                Form::Infected(villagers::Outfit::from_code(45, false));
        }
        l.environment.owner.insert(owned, 7);
        let busy = add(&mut l, kind, 3, 0);
        if infected {
            l.entities.last_mut().unwrap().form =
                Form::Infected(villagers::Outfit::from_code(45, false));
        }
        let me = Mob::snapshot(mob(&l, busy), &l.environment, true, l.time).unwrap();
        let mut brain = Brain::new(me, l.time);
        brain.defend = Some((pigman, l.time + 12));
        l.brains.insert(busy, brain);
        l.alarm(caller, 1, point(0, -1));
        reload(&mut l);
        let hears = |id| {
            l.brains
                .get(&id)
                .and_then(|b| b.alarm)
                .is_some_and(|a| a.owner == 1)
        };
        assert!(hears(caller));
        for (id, responds) in helpers {
            assert_eq!(hears(id), responds, "{kind:?} {infected} {id}");
        }
        assert!(!hears(pigman) && !hears(owned) && !hears(busy));
    }
}

#[test]
fn a_drowned_helper_cannot_pursue_a_dry_player_in_daylight() {
    for night in [false, true] {
        let (mut l, mut w) = arena();
        l.set_world_time(if night { 15_000 } else { 6_000 });
        let caller = add(&mut l, Zombie, 0, -2);
        let helper = add(&mut l, Drowned, 0, -8);
        let (a, p) = player(9, 0);
        l.alarm(caller, 9, p.feet);
        assert!(l.brains[&helper].alarm.is_some());
        reload(&mut l);
        l.tick_players(&mut w, [(&a, &p)]);
        let b = &l.brains[&helper];
        assert_eq!(b.plan.focus, night.then_some(brain::Focus::Player(9)));
        assert_eq!(b.pursuit.is_some(), night);
    }
}

#[test]
fn zombie_helpers_hear_a_real_arrow_impact_before_their_own_turn() {
    for (kind, mode) in [Zombie, Husk, Drowned, Frostbite, Pigman]
        .into_iter()
        .flat_map(|kind| {
            ["hidden", "reveal", "absent", "creative", "lethal"].map(|mode| (kind, mode))
        })
    {
        let (mut l, mut w) = arena();
        l.rules.difficulty = Difficulty::Normal;
        let (mut a, mut p) = player(7, 0);
        let (mut b, q) = player(8, 6);
        b.mode = crate::progress::Mode::Creative;
        let shot = Aim {
            feet: p.feet,
            direction: [0., -0.2, -0.9797959],
            ..aim(0.)
        };
        a.pack.items.belt[0] = Some(Stack::one(261));
        a.pack.items.bag[0] = Some(Stack::one(262));
        l.act(&mut w, &mut a, shot, false, Some(Command::Use));
        for _ in 0..20 {
            l.tick_players(&mut w, [(&a, &p)]);
        }
        let caller = add(&mut l, kind, 0, -2);
        let helper = add(&mut l, kind, 0, -8);
        if mode == "lethal" {
            l.entities[0].health = 1;
        }
        let wall = |w: &mut World, material| {
            for x in -6..=6 {
                for y in Y..=Y + 4 {
                    w.set(x, y, -4, material);
                }
            }
        };
        wall(&mut w, Block::Stone);
        let loaded = w.loaded_count();
        let origin = above(p.feet, 1.62);
        l.act(&mut w, &mut a, shot, false, Some(Command::ReleaseWeapon));
        if mode == "creative" {
            a.mode = crate::progress::Mode::Creative;
        }
        p.feet = point(3, 0);
        for t in 1..=61 {
            if t == 3 && mode == "reveal" {
                wall(&mut w, Block::Air);
            }
            if matches!(t, 1 | 2 | 3 | 60 | 61) {
                reload(&mut l);
            }
            l.entities.iter_mut().find(|e| e.id == helper).unwrap().at = point(0, -8);
            if mode == "absent" {
                l.tick_players(&mut w, [(&b, &q)]);
            } else {
                l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
            }
            if t == 1 {
                if mode == "lethal" {
                    assert!(!l.entities.iter().any(|e| e.id == caller));
                } else {
                    assert!(mob(&l, caller).health < 20);
                }
            }
            let h = &l.brains[&helper];
            if t == 3 && mode == "reveal" {
                assert_eq!(h.plan.focus, Some(brain::Focus::Player(7)));
                assert_eq!(h.plan.destination, p.feet);
                break;
            }
            assert!(h.plan.focus.is_none());
            if !matches!(mode, "hidden" | "reveal") || t > 60 {
                assert!(h.pursuit.is_none(), "{kind:?} {mode} {t}");
                // Pigmen can remember the attacker after a search ends,
                // but a lethal hit should never have recruited them.
                if kind != Pigman || mode == "lethal" {
                    assert!(h.alarm.is_none(), "{kind:?} {mode} {t}");
                }
                break;
            }
            assert_eq!(h.plan.goal, brain::Goal::Investigate, "{kind:?} {mode} {t}");
            assert_eq!(h.plan.destination, origin);
            assert!(!h.contact_range(mob(&l, helper), point(0, -8), l.time));
        }
        assert_eq!(w.loaded_count(), loaded);
    }
}

#[test]
fn zombie_releases_an_infected_villager_without_waiting_for_the_identity_to_change() {
    for (kind, difficulty) in [Zombie, Husk, Drowned, Frostbite]
        .into_iter()
        .flat_map(|kind| [Difficulty::Easy, Difficulty::Hard].map(|difficulty| (kind, difficulty)))
    {
        let (mut l, mut w) = arena();
        l.rules.difficulty = difficulty;
        let hunter = add(&mut l, kind, 0, 0);
        let victim = add(&mut l, Villager, 0, -1);
        l.entities[1].health = 1;
        let survivor = add(&mut l, Villager, 0, -8);
        let (a, p) = player(1, 39);
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(
            l.brains[&hunter].plan.focus,
            Some(brain::Focus::Creature(victim))
        );
        if difficulty == Difficulty::Hard {
            assert!(mob(&l, victim).zombie_villager().is_some());
        } else {
            assert!(!l.entities.iter().any(|e| e.id == victim));
        }
        reload(&mut l);
        let mut found = false;
        for _ in 0..60 {
            l.entities.iter_mut().find(|e| e.id == survivor).unwrap().at = point(0, -8);
            l.tick_players(&mut w, [(&a, &p)]);
            let focus = l.brains[&hunter].plan.focus;
            assert_ne!(focus, Some(brain::Focus::Creature(victim)));
            if focus == Some(brain::Focus::Creature(survivor)) {
                found = true;
                break;
            }
        }
        assert!(found);
    }
}

#[test]
fn zombie_releases_a_turtle_that_grows_up_or_reaches_water() {
    for (kind, swims) in [Zombie, Husk, Drowned, Frostbite]
        .into_iter()
        .flat_map(|kind| [true, false].map(|swims| (kind, swims)))
    {
        let (mut l, mut w) = arena();
        let hunter = add(&mut l, kind, 0, 0);
        let prey = add(&mut l, Turtle, 0, -5);
        l.entities[1].body = Body::Young(Turtle);
        let (a, p) = player(1, 39);
        for _ in 0..60 {
            l.entities[1].at = point(0, -5);
            l.tick_players(&mut w, [(&a, &p)]);
            if l.brains[&hunter].plan.focus.is_some() {
                break;
            }
        }
        assert_eq!(
            l.brains[&hunter].plan.focus,
            Some(brain::Focus::Creature(prey))
        );
        l.entities[1].at = point(0, -1);
        if swims {
            w.set(0, Y, -1, Block::Water);
        } else {
            l.entities[1].body = Body::Creature(Turtle);
        }
        reload(&mut l);
        l.tick_players(&mut w, [(&a, &p)]);
        assert!(l.brains[&hunter].pursuit.is_none());
        assert_eq!(mob(&l, prey).health, 20);
    }
}

#[test]
fn pigman_calls_reach_only_unoccupied_kin_inside_the_box() {
    for (body, v, r) in [
        (Body::Creature(Pigman), -11.95, 0.3),
        (Body::Young(Pigman), -10.98, 0.245),
    ] {
        let (mut l, _) = arena();
        let source = add(&mut l, Pigman, 0, 0);
        let mut witnesses = Vec::new();
        for (x, y, z, hears) in [
            (29., 0., 29., true),
            (-35. - r + 0.001, 0., 0., true),
            (-35. - r - 0.001, 0., 0., false),
            (0., 0., 36. + r - 0.001, true),
            (0., 0., 36. + r + 0.001, false),
            (4., v + 0.001, 0., true),
            (4., v - 0.001, 0., false),
            (4., 10.999, 0., true),
            (4., 11., 0., false),
        ] {
            l.entity([0.5 + x, Y as f32 + y, 0.5 + z], body, 20);
            witnesses.push((l.entities.last().unwrap().id, hears));
        }
        let zombie = add(&mut l, Zombie, 1, 0);
        l.alarm(source, 11, point(2, 0));
        let owner = |l: &Life, id| l.brains.get(&id).and_then(|b| b.alarm).map(|a| a.owner);
        assert_eq!(owner(&l, zombie), None);
        for (id, hears) in witnesses {
            assert_eq!(owner(&l, id), hears.then_some(11), "{body:?} {id}");
        }
        reload(&mut l);
        let second = add(&mut l, Pigman, 1, 2);
        l.alarm(second, 22, point(2, 0));
        assert_eq!(owner(&l, second), Some(22));
        assert_eq!(owner(&l, source), Some(11));
        let bystander = add(&mut l, Pigman, 1, 3);
        l.alarm(zombie, 33, point(2, 0));
        assert_eq!(owner(&l, bystander), None);
    }
}

#[test]
fn pigman_forgiveness_starts_when_it_loses_the_attacker() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Pigman, 0, 0);
    let (a, mut p) = player(7, 4);
    let (other, q) = player(8, -4);
    l.alarm(id, a.owner, p.feet);
    reload(&mut l);
    l.tick_players(&mut w, [(&a, &p), (&other, &q)]);
    let paused = l.brains[&id].alarm.unwrap().until;
    assert!((400..=780).contains(&(paused - l.time)));
    assert_eq!(l.environment.angry[&id], paused);
    p.feet = point(40, 0);
    l.tick_players(&mut w, [(&a, &p), (&other, &q)]);
    assert_eq!(l.brains[&id].alarm.unwrap().until, paused);
    p.feet = point(4, 0);
    for y in Y..=Y + 3 {
        w.set(2, y, 0, Block::Stone);
    }
    reload(&mut l);
    l.tick_players(&mut w, [(&a, &p), (&other, &q)]);
    assert_eq!(l.brains[&id].alarm.unwrap().until, paused);
    l.time = paused - 1;
    reload(&mut l);
    for y in Y..=Y + 3 {
        w.set(2, y, 0, Block::Air);
    }
    l.tick_players(&mut w, [(&a, &p), (&other, &q)]);
    assert!(l.brains[&id].alarm.is_none());
    assert!(l.brains[&id].plan.focus.is_none());
}

#[test]
fn pigman_anger_varies_and_old_saves_keep_their_unattended_deadlines() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Pigman, 0, 0);
    let mut durations = std::collections::BTreeSet::new();
    for _ in 0..64 {
        l.time += 1;
        l.alarm(id, 7, point(3, 0));
        let left = l.brains[&id].alarm.unwrap().until - l.time;
        assert!((400..=780).contains(&left));
        durations.insert(left);
    }
    assert!(durations.len() > 32);
    let until = l.brains[&id].alarm.unwrap().until;
    let mut old = serde_json::to_value(&l).unwrap();
    old["brains"][id.to_string()]
        .as_object_mut()
        .unwrap()
        .remove("pigman_call");
    l = serde_json::from_value(old).unwrap();
    let (a, p) = player(8, 4);
    l.tick_players(&mut w, [(&a, &p)]);
    assert_eq!(l.brains[&id].alarm.unwrap().until, until);
    assert!(l.brains[&id].pursuit.is_none());
}

#[test]
fn pigman_repeats_a_visible_call_without_stealing_a_rivals_attacker() {
    for younger in [false, true] {
        let (mut l, mut w) = arena();
        let (a, p) = player(7, 8);
        let (b, q) = player(8, -8);
        let id = add(&mut l, Pigman, 0, 0);
        if younger {
            l.entities[0].body = Body::Young(Pigman);
        }
        l.alarm(id, a.owner, p.feet);
        let busy = add(&mut l, Pigman, 0, 3);
        l.alarm(busy, b.owner, q.feet);
        for y in Y..=Y + 2 {
            for z in -2..=6 {
                w.set(-2, y, z, Block::Stone);
            }
        }
        let witness = add(&mut l, Pigman, -4, -2);
        let zombie = add(&mut l, Zombie, 2, -2);
        let mut called = None;
        for tick in 1..=121 {
            l.entities[0].at = point(0, 0);
            if tick % 19 == 0 {
                reload(&mut l);
            }
            l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
            assert_eq!(l.brains[&busy].alarm.unwrap().owner, b.owner);
            assert!(l.brains[&zombie].alarm.is_none());
            if let Some(alarm) = l.brains[&witness].alarm {
                assert_eq!(alarm.owner, a.owner);
                called = Some(tick);
                break;
            }
        }
        assert!(matches!(called, Some(80..=121)), "{younger} {called:?}");
        reload(&mut l);
        let mut moved = p;
        moved.feet = point(8, 2);
        l.tick_players(&mut w, [(&b, &q), (&a, &moved)]);
        let plan = l.brains[&witness].plan;
        assert_eq!(plan.goal, brain::Goal::Investigate);
        assert_eq!(plan.destination, p.feet);
        assert_eq!(plan.focus, None);
    }
}

#[test]
fn pigman_witness_needs_a_fresh_sighting_to_resume_a_search() {
    for visible in [false, true] {
        let (mut l, mut w) = arena();
        let (a, mut p) = player(7, 8);
        let victim = add(&mut l, Pigman, 0, 0);
        let witness = add(&mut l, Pigman, -4, 0);
        l.alarm(victim, a.owner, p.feet);
        l.tick_players(&mut w, [(&a, &p)]);
        for y in Y..=Y + 2 {
            for z in -4..=4 {
                w.set(if visible { -2 } else { 3 }, y, z, Block::Stone);
            }
        }
        let mut resumed = false;
        for tick in 1..=122 {
            l.entities[0].at = point(0, 0);
            l.entities[1].at = point(-4, 0);
            if tick == 62 {
                reload(&mut l);
                p.feet = point(8, 2);
            }
            l.tick_players(&mut w, [(&a, &p)]);
            let brain = &l.brains[&witness];
            assert_eq!(brain.alarm.unwrap().owner, a.owner);
            if tick == 61 {
                assert!(brain.pursuit.is_none());
            } else if tick > 61 && brain.plan.goal == brain::Goal::Investigate {
                assert!(tick >= 79);
                assert_eq!(brain.plan.destination, p.feet);
                assert_eq!(brain.plan.focus, None);
                resumed = true;
                break;
            }
        }
        assert_eq!(resumed, visible);
    }
}

#[test]
fn pigman_direct_and_heard_pursuits_lose_sight_at_different_times() {
    let (mut l, mut w) = arena();
    let (a, p) = player(7, 8);
    let victim = add(&mut l, Pigman, 0, 0);
    let witness = add(&mut l, Pigman, 0, 2);
    l.alarm(victim, a.owner, p.feet);
    l.tick_players(&mut w, [(&a, &p)]);
    for y in Y..=Y + 2 {
        for z in -2..=4 {
            w.set(3, y, z, Block::Stone);
        }
    }
    for tick in 1..=302 {
        l.entities[0].at = point(0, 0);
        l.entities[1].at = point(0, 2);
        if matches!(tick, 60 | 61 | 300 | 301) {
            reload(&mut l);
        }
        l.tick_players(&mut w, [(&a, &p)]);
        for (id, memory) in [(victim, 300), (witness, 60)] {
            assert_eq!(
                l.brains[&id].pursuit.is_some(),
                tick <= memory,
                "{id} tick {tick}"
            );
        }
    }
}
