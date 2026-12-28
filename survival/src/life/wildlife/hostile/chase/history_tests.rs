use super::*;
use crate::migration::{self, Layers, Schema, Source};
use crate::travel::Dimension::Overworld;
use serde_json::{Value, json};
use std::io;

fn original(weapon: Weapon, retreat: u64, second: bool) -> Value {
    let body = Creature::Zombie;
    let mut life = Life::default();
    life.entity([3.25, 116., 0.5], Body::Creature(body), 20);
    life.entities[0].kit = life.entities[0].kit.with_weapon(weapon);
    life.time = 65;
    let mut brain = Brain::new(Mob::unowned(body, life.entities[0].at, false), 0);
    // The old writer recorded the visible release with either strike.
    brain.next_attack = if second {
        brain.release = Some((65, [0.5, 116., 0.5]));
        75
    } else if retreat == 115 {
        brain.release = Some((65, [0.5, 116., 0.5]));
        85
    } else {
        1
    };
    life.brains.insert(1, brain);
    let mut v = json!(life);
    v["brains"]["1"]["pursuit"] = json!({
        "focus":{"Player":11}, "last":[0.5,116.,0.5], "eye":[0.5,117.62_f32,0.5],
        "seen":65, "updated":65, "age":65, "locked":65, "style":Style::from(weapon),
        "throw":null, "retreat":retreat, "second":second, "frozen":false
    });
    v
}

fn reopen(raw: &Value, legacy: bool) -> io::Result<Value> {
    reopen_in(raw, legacy, &World::new(7))
}

fn reopen_in(raw: &Value, legacy: bool, world: &World) -> io::Result<Value> {
    let mut life: Life = migration::read_json(&serde_json::to_vec(raw)?)?;
    let layers = Layers::from([(Overworld, [7; 32])]);
    let current = Schema::current(layers.clone())?;
    let source = if legacy {
        Source::ServerJsonV3
    } else {
        Source::Versioned(&current)
    };
    let plan = migration::Plan::prepare(source, layers, [(Overworld, world, &mut life)])?;
    assert_eq!(plan.applied.is_empty(), !legacy);
    Ok(json!(life))
}

#[test]
fn old_melee_and_spear_pursuits_resume_once() {
    for (weapon, retreat, second) in [
        (Weapon::Bare, 0, false),
        (Weapon::IronSpear, 0, true),
        (Weapon::IronSpear, 115, false),
    ] {
        let before = original(weapon, retreat, second);
        let expected = &before["brains"]["1"]["pursuit"];
        let after = reopen(&before, true).unwrap();
        let pursuit = &after["brains"]["1"]["pursuit"];
        for key in [
            "focus", "last", "eye", "seen", "age", "style", "locked", "updated",
        ] {
            assert_eq!(pursuit[key], expected[key]);
        }
        assert!(pursuit.get("retreat").is_none() && pursuit.get("second").is_none());
        if second {
            let contact = &pursuit["spear"]["contacts"][0];
            assert_eq!(contact["next"], 75);
            assert_eq!(contact["victim"], json!({"Player":11}));
        } else if retreat != 0 {
            assert_eq!(pursuit["spear"]["away"][1], retreat);
            assert_eq!(pursuit["spear"]["since"], Value::Null);
        } else {
            assert!(pursuit.get("spear").is_none());
        }
        assert_eq!(reopen(&after, false).unwrap(), after);
    }
}

#[test]
fn a_frozen_gaze_resets_pursuit_age_without_losing_sight() {
    let mut v = original(Weapon::Bare, 0, false);
    v["brains"]["1"]["kind"] = json!(Creature::Enderman);
    v["entities"][0]["body"] = json!(Body::Creature(Creature::Enderman));
    for (frozen, age, locked) in [(true, 0, 8), (false, 1, 9)] {
        let h = &mut v["brains"]["1"]["pursuit"];
        h["age"] = json!(age);
        h["frozen"] = json!(frozen);
        h["locked"] = json!(locked);
        let after = reopen(&v, true).unwrap();
        assert_eq!(after["brains"]["1"]["pursuit"]["locked"], locked);
        assert_eq!(reopen(&after, false).unwrap(), after);
    }
}

#[test]
fn an_old_cast_keeps_its_own_countdown_on_an_inactive_layer() {
    for (weapon, shot, interval) in [
        (Weapon::Trident, ShotKind::Trident, 40),
        (Weapon::IceBall, ShotKind::IceBall, 60),
    ] {
        for left in [0, 1, interval, interval + 1] {
            let mut v = original(weapon, 0, false);
            v["time"] = json!(90);
            let h = &mut v["brains"]["1"]["pursuit"];
            h["throw"] = json!([shot, left]);
            h["seen"] = json!(63);
            h["locked"] = json!(0);
            if !(1..=interval).contains(&left) {
                assert!(reopen(&v, true).is_err());
                continue;
            }
            let after = reopen(&v, true).unwrap();
            assert_eq!(
                after["brains"]["1"]["pursuit"]["throw"],
                json!([shot, left])
            );
            assert_eq!(reopen(&after, false).unwrap(), after);
        }
    }
}

#[test]
fn a_second_strike_belongs_to_its_recorded_release() {
    let original = original(Weapon::IronSpear, 0, true);
    for now in 65..=79 {
        let mut v = original.clone();
        v["time"] = json!(now + 100);
        let brain = &mut v["brains"]["1"];
        for field in ["updated", "seen", "age", "locked"] {
            brain["pursuit"][field] = json!(now);
        }
        if now >= 73 {
            brain.as_object_mut().unwrap().remove("release");
        }
        let after = reopen(&v, true).unwrap();
        assert_eq!(reopen(&after, false).unwrap(), after);
        for deadline in [65, 95, 50_000, u64::MAX] {
            let mut changed = v.clone();
            changed["brains"]["1"]["next_attack"] = json!(deadline);
            assert_eq!(reopen(&changed, true).is_ok(), now >= 73 && deadline == 65);
        }
        v["brains"]["1"]["release"] = json!([64, [0.5, 116., 0.5]]);
        assert!(reopen(&v, true).is_err());
    }
}

#[test]
fn a_missing_second_strike_is_still_detectable_after_the_release_fades() {
    for (first, retreat) in [(65, 0), (65_676, 56)] {
        for now in first + 8..=first + 9 {
            let mut save = original(Weapon::IronSpear, retreat, true);
            save["time"] = json!(now);
            let brain = &mut save["brains"]["1"];
            brain.as_object_mut().unwrap().remove("release");
            brain["next_attack"] = json!(first + 10);
            for name in ["updated", "seen"] {
                brain["pursuit"][name] = json!(now);
            }
            for name in ["age", "locked"] {
                brain["pursuit"][name] = json!(now.min(65_535));
            }
            let reopened = reopen(&save, true).unwrap();
            let spear = &reopened["brains"]["1"]["pursuit"]["spear"];
            assert_eq!(spear["contacts"][0]["next"], first + 10);
            save["brains"]["1"]["pursuit"]["second"] = json!(false);
            assert!(reopen(&save, true).is_err(), "lost hit at {now}");
        }
    }
}

#[test]
fn changing_targets_can_carry_over_an_attack_cooldown() {
    // The player left on tick 65. The same fighter began chasing the
    // replacement on 66. The old release expires before either cooldown.
    for retreat in [0, 121] {
        for now in 66..=85 {
            let mut save = original(Weapon::IronSpear, retreat, false);
            save["time"] = json!(now);
            let brain = &mut save["brains"]["1"];
            if now < 73 {
                brain["release"] = json!([65, [0.5, 116.0, 0.5]]);
            }
            for name in ["updated", "seen"] {
                brain["pursuit"][name] = json!(now);
            }
            for name in ["age", "locked"] {
                brain["pursuit"][name] = json!(now - 65);
            }
            for next in [75, 85, 86, 1_000_000] {
                save["brains"]["1"]["next_attack"] = json!(next);
                assert_eq!(reopen(&save, true).is_ok(), next <= 85, "{now} {next}");
            }
        }
    }
}

#[test]
fn an_equipment_change_can_leave_a_longer_attack_clock() {
    // The previous attack was on tick 56. Its release is no longer
    // visible, but the new pursuit is only nine ticks old.
    for (kind, deadline) in [
        (Creature::Zombie, 76),
        (Creature::Ravager, 85),
        (Creature::Skeleton, 96),
        (Creature::Stray, 96),
        (Creature::Bogged, 126),
        (Creature::Parched, 126),
    ] {
        let mut save = original(Weapon::IronSpear, 0, false);
        save["entities"][0]["body"] = json!(Body::Creature(kind));
        let brain = &mut save["brains"]["1"];
        brain["kind"] = json!(kind);
        brain["pursuit"]["age"] = json!(9);
        brain["pursuit"]["locked"] = json!(9);
        brain["next_attack"] = json!(deadline);
        let current = reopen(&save, true).unwrap();
        assert_eq!(reopen(&current, false).unwrap(), current);
        save["brains"]["1"]["next_attack"] = json!(deadline + 1);
        assert!(reopen(&save, true).is_err(), "{kind:?}");
    }
}

#[test]
fn a_long_approach_does_not_exhaust_the_pending_strike() {
    use crate::life::Explorer;
    use rustcraft_voxel::{Block, player::Player};

    let mut before = original(Weapon::IronSpear, 0, true);
    before["time"] = json!(280);
    let brain = &mut before["brains"]["1"];
    for key in ["updated", "seen", "age", "locked"] {
        brain["pursuit"][key] = json!(280);
    }
    brain["release"][0] = json!(280);
    brain["next_attack"] = json!(290);

    let saved = reopen(&before, true).unwrap();
    let charge = &saved["brains"]["1"]["pursuit"]["spear"];
    assert_eq!(charge["started"], 1);
    assert_eq!(charge["since"], 260);
    let mut life: Life = serde_json::from_value(reopen(&saved, false).unwrap()).unwrap();
    let mut world = World::new(7);
    for x in -8..=10 {
        for z in -4..=4 {
            world.set(x, 115, z, Block::Stone);
            world.set(x, 121, z, Block::Stone);
        }
    }
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    life.set_world_time(15000);
    let mut actor = Explorer {
        owner: 11,
        ..Default::default()
    };
    let mut player = Player::new(7);
    player.feet = [0.5, 116., 0.5];
    for tick in 281..=291 {
        life.tick_players(&mut world, [(&actor, &player)]);
        life.tick_actor(&mut world, &mut actor, player.feet, false);
        assert_eq!(
            actor.vitals.health,
            if tick < 290 { 20 } else { 15 },
            "tick {tick}"
        );
    }
}

#[test]
fn the_last_step_before_a_hit_requires_an_open_direct_walk() {
    use rustcraft_voxel::Block;
    let mut world = World::new(7);
    for x in -1..=5 {
        world.set(x, 115, 0, Block::Stone);
    }
    let mut v = original(Weapon::IronSpear, 0, true);
    let at = json!([2.15_f32, 116., 0.5]);
    v["entities"][0]["at"] = at.clone();
    v["time"] = json!(74);
    let brain = &mut v["brains"]["1"];
    brain.as_object_mut().unwrap().remove("release");
    for key in ["updated", "seen", "age", "locked"] {
        brain["pursuit"][key] = json!(74);
    }
    let speed = Pursuit::WALK_SPEED * (1. - 0.65_f32.powi(20));
    brain["plan"] = json!(
        Plan::go(Goal::Pursue, [0.5, 116., 0.5], speed)
            .target(Focus::Player(11))
            .within(0.3)
    );
    let previous = |v: &Value, w: &World| {
        let saved = reopen_in(v, true, w).unwrap();
        let charge = &saved["brains"]["1"]["pursuit"]["spear"];
        assert_eq!(charge["contacts"][0]["next"], 75);
        assert_eq!(saved, reopen_in(&saved, false, w).unwrap());
        charge["at"].clone()
    };
    assert_eq!(previous(&v, &world), json!([2.15_f32 + speed, 116., 0.5]));
    for (path, value) in [
        ("/time", json!(75)),
        ("/brains/1/plan/focus/Player", json!(12)),
        ("/brains/1/plan/speed", json!(0.25)),
        ("/brains/1/navigation/vertical", json!(0.1)),
        ("/brains/1/navigation/route", json!([[2., 116., 1.]])),
    ] {
        let mut changed = v.clone();
        *changed.pointer_mut(path).unwrap() = value;
        assert_eq!(previous(&changed, &world), at, "{path}");
    }
    world.set(1, 116, 0, Block::Stone);
    assert_eq!(previous(&v, &world), at);
}

#[test]
fn a_visible_strike_needs_one_matching_contact_among_the_samples() {
    let saved = reopen(&original(Weapon::IronSpear, 0, true), true).unwrap();
    for legacy in [true, false] {
        for delay in [0, 3, 7] {
            let mut v = saved.clone();
            v["time"] = json!(65 + delay);
            let h = &mut v["brains"]["1"]["pursuit"];
            for field in ["updated", "seen", "age", "locked"] {
                h[field] = json!(65 + delay);
            }
            let contacts = &mut h["spear"]["contacts"];
            contacts[0]["sampled"] = json!(65 + delay);
            let mut extra = contacts[0].clone();
            extra["victim"] = json!({"Player":12});
            extra["next"] = json!(0);
            contacts.as_array_mut().unwrap().push(extra);
            assert_eq!(reopen(&v, legacy).unwrap(), v);
            for deadline in [0, 1, 10, 65, 74, 76] {
                let mut changed = v.clone();
                changed["brains"]["1"]["pursuit"]["spear"]["contacts"][0]["next"] = json!(deadline);
                assert!(reopen(&changed, legacy).is_err());
            }
            for deadline in [1, 10, 63] {
                v["brains"]["1"]["pursuit"]["spear"]["contacts"][1]["next"] = json!(deadline);
                assert_eq!(reopen(&v, legacy).is_ok(), deadline == 63);
            }
        }
    }
}

#[test]
fn only_the_near_start_or_completed_pair_can_begin_retreat() {
    let mut near = original(Weapon::IronSpear, 118, false);
    near["brains"]["1"]["pursuit"]["age"] = json!(3);
    near["brains"]["1"]["pursuit"]["locked"] = json!(3);
    let after = reopen(&near, true).unwrap();
    assert_eq!(after["brains"]["1"]["pursuit"]["spear"]["away"][1], 118);
    for (mut v, bad) in [
        (near, 117),
        (original(Weapon::IronSpear, 115, false), 114),
        (original(Weapon::IronSpear, 0, true), 115),
    ] {
        v["brains"]["1"]["pursuit"]["retreat"] = json!(bad);
        assert!(reopen(&v, true).is_err());
    }
}

#[test]
fn an_initial_retreat_survives_a_full_pursuit_counter_and_the_first_strike() {
    // A close start on tick 1 writes 56 once, even if the target circles
    // out of reach for an hour. The second hit replaces that deadline.
    let mut before = original(Weapon::IronSpear, 56, false);
    let first = 65_676_u64;
    let last = first + 10;
    for now in (65_534..=65_591).chain(first - 1..=last) {
        let age = now.min(u64::from(u16::MAX));
        before["time"] = json!(now);
        let brain = &mut before["brains"]["1"];
        for key in ["updated", "seen"] {
            brain["pursuit"][key] = json!(now);
        }
        for key in ["age", "locked"] {
            brain["pursuit"][key] = json!(age);
        }
        if now == first || now == last {
            brain["release"] = json!([now, [0.5, 116., 0.5]]);
            brain["pursuit"]["second"] = json!(now == first);
            brain["next_attack"] = json!(if now == first { last } else { last + 20 });
        }
        if now == first + 8 {
            brain.as_object_mut().unwrap().remove("release");
        }
        if now == last {
            brain["pursuit"]["retreat"] = json!(last + 50);
        }
        let saved = reopen(&before, true).unwrap();
        assert_eq!(reopen(&saved, false).unwrap(), saved);
        let charge = &saved["brains"]["1"]["pursuit"]["spear"];
        if (first..last).contains(&now) {
            assert_eq!(charge["contacts"][0]["next"], last);
        } else if now == last {
            assert_eq!(charge["away"][1], last + 50);
        }
        // Neither an initial escape nor a completed pair can end this early.
        let mut bad = before.clone();
        bad["brains"]["1"]["pursuit"]["retreat"] = json!(55);
        assert!(reopen(&bad, true).is_err());
    }
}

#[test]
fn completed_strikes_survive_a_full_counter_even_when_the_retreat_looks_initial() {
    // Land both hits on ticks 103 and 113, then circle out of reach.
    // Once the age saturates, 163 can also mean a close start on tick 108.
    let mut old = original(Weapon::IronSpear, 163, false);
    for now in 65_641..=65_650 {
        old["time"] = json!(now);
        let brain = &mut old["brains"]["1"];
        brain["next_attack"] = json!(133);
        for key in ["updated", "seen"] {
            brain["pursuit"][key] = json!(now);
        }
        for key in ["age", "locked"] {
            brain["pursuit"][key] = json!(u16::MAX);
        }
        let current = reopen(&old, true).unwrap();
        assert_eq!(current["brains"]["1"]["next_attack"], 133);
        assert_eq!(reopen(&current, false).unwrap(), current);

        old["brains"]["1"]["next_attack"] = json!(134);
        assert!(reopen(&old, true).is_err());
    }
}

#[test]
fn a_previous_retreat_must_come_from_the_same_charge() {
    let mut before = original(Weapon::IronSpear, 56, true);
    let after = reopen(&before, true).unwrap();
    assert_eq!(
        after["brains"]["1"]["pursuit"]["spear"]["contacts"][0]["next"],
        75
    );
    for t in [1, 55, 57, 65] {
        before["brains"]["1"]["pursuit"]["retreat"] = json!(t);
        assert!(reopen(&before, true).is_err());
    }
    before["brains"]["1"]["pursuit"]["retreat"] = json!(56);
    before["brains"]["1"]["pursuit"]["spear"] = Value::Null;
    assert!(reopen(&before, true).is_err());
}

#[test]
fn current_spear_records_keep_ordered_contacts_and_bounded_clocks() {
    let before = original(Weapon::IronSpear, 0, true);
    let saved = reopen(&before, true).unwrap();
    for legacy in [true, false] {
        let mut v = saved.clone();
        let spear = &mut v["brains"]["1"]["pursuit"]["spear"];
        let mut other = spear["contacts"][0].clone();
        other["victim"] = json!({"Player":12});
        spear["contacts"].as_array_mut().unwrap().push(other);
        assert_eq!(reopen(&v, legacy).unwrap(), v);
        for (field, n) in [("tier", 40), ("started", 66), ("since", 66)] {
            let mut x = v.clone();
            x["brains"]["1"]["pursuit"]["spear"][field] = json!(n);
            assert!(reopen(&x, legacy).is_err());
        }
        for (field, n) in [
            ("sampled", json!(66)),
            ("next", json!(76)),
            ("victim", json!({"Player":11})),
            ("victim", json!({"Player":9})),
        ] {
            let mut x = v.clone();
            x["brains"]["1"]["pursuit"]["spear"]["contacts"][1][field] = n;
            assert!(reopen(&x, legacy).is_err());
        }
    }
}

#[test]
fn damaged_or_mixed_pursuit_records_stop_at_the_boundary() {
    for (deadline, second) in [(121, false), (115, true)] {
        let impossible = original(Weapon::IronSpear, deadline, second);
        assert!(reopen(&impossible, true).is_err());
    }
    for (key, value) in [
        ("updated", json!(66)),
        ("seen", json!(66)),
        ("seen", json!(64)),
        ("age", json!(0)),
        ("age", json!(66)),
        ("locked", json!(66)),
        ("frozen", json!(true)),
        ("throw", json!(["Trident", 12])),
    ] {
        let mut v = original(Weapon::IronSpear, 0, true);
        v["brains"]["1"]["pursuit"][key] = value;
        assert!(reopen(&v, true).is_err(), "{key}");
    }
    let old = original(Weapon::Bare, 0, false);
    assert!(reopen(&old, false).is_err());
    for key in ["retreat", "second"] {
        let mut v = old.clone();
        let h = &mut v["brains"]["1"]["pursuit"];
        h.as_object_mut().unwrap().remove(key);
        assert!(reopen(&v, true).is_err());
        v["brains"]["1"]["pursuit"][key] = Value::Null;
        assert!(reopen(&v, true).is_err());
    }
    for (key, value) in [
        ("second", json!(true)),
        ("retreat", json!(1)),
        ("future", json!(false)),
        ("zombie_arrived", json!(true)),
    ] {
        let mut v = old.clone();
        v["brains"]["1"]["pursuit"][key] = value;
        assert!(reopen(&v, true).is_err());
    }
}
