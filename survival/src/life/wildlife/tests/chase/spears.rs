use super::*;

mod piercing;

#[test]
fn juvenile_contact_uses_the_actual_seat_and_eye_height() {
    for (mount, first, damage) in [
        (None, 34, 7),
        (Some(ZombieHorse), 40, 7),
        (Some(CamelHusk), 30, 8),
    ] {
        let (mut l, mut w, mut a, p, rider) = charge(mount, 10.);
        l.entities.last_mut().unwrap().body = Body::Young(if mount == Some(CamelHusk) {
            Husk
        } else {
            Zombie
        });
        l.sync_jockeys();
        let mut hit = None;
        for t in 1u64..=46 {
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_actor(&mut w, &mut a, p.feet, false);
            if a.vitals.health < 20 {
                hit = Some((t, 20 - a.vitals.health));
                break;
            }
        }
        eprintln!("young {mount:?} hit {hit:?}");
        assert!(
            hit.is_some_and(|(t, hp)| t.abs_diff(first) <= 1 && damage == hp),
            "{mount:?} {hit:?}"
        );
        assert_eq!(l.jockeys.first().map(|j| j.rider), mount.map(|_| rider));
    }
}

#[test]
fn a_stationary_attacker_waits_out_its_window_without_stabbing() {
    let (mut l, mut w, mut a, p, id) = charge(None, 2.);
    let start = l.entities[0].at;
    for t in 1..=236 {
        l.entities[0].at = start;
        l.tick_players(&mut w, [(&a, &p)]);
        l.tick_actor(&mut w, &mut a, p.feet, false);
        if t == 70 || t == 235 {
            reload(&mut l);
            assert_eq!(view(&l, id).mob_signal(), MobSignal::Draw(20));
        }
    }
    assert_eq!(a.vitals.health, 20);
    assert_eq!(view(&l, id).mob_signal(), MobSignal::Follow);
}

#[test]
fn legacy_charges_resume_with_a_fresh_windup() {
    let (mut l, mut w, mut a, p, id) = charge(None, 2.5);
    for _ in 0..13 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    let mut save = serde_json::to_value(&l).unwrap();
    let pursuit = &mut save["brains"][id.to_string()]["pursuit"];
    assert!(pursuit.as_object_mut().unwrap().remove("spear").is_some());
    pursuit["retreat"] = 0.into();
    pursuit["second"] = true.into();
    let mut l: Life = serde_json::from_value(save).unwrap();
    l.tick_players(&mut w, [(&a, &p)]);
    l.tick_actor(&mut w, &mut a, p.feet, false);
    assert_eq!(a.vitals.health, 20);
    assert_eq!(view(&l, id).mob_signal(), MobSignal::Draw(0));
}

#[test]
fn infected_villager_charges_with_its_real_weapon_without_adding_a_second_melee_bonus() {
    let (mut l, mut w) = arena();
    l.rules.difficulty = Difficulty::Normal;
    let (mut a, p) = player(42, 0);
    a.vitals.food = 16;
    let seed = (0..100000)
        .find(|n| {
            mix(n ^ 0x1849).is_multiple_of(100)
                && mix(n ^ 0x097a) % 6 == 3
                && mix(n ^ 0xacbb) % 100 >= 12
        })
        .unwrap();
    let mut infected = crate::life::wildlife::recovery::infected(point(10, 0), seed);
    infected.young = false;
    l.infected_arrival(&w, infected, seed);
    let id = l.entities[0].id;
    assert_eq!(
        l.recovery.patient_kit(id, l.entities[0].kit).weapon(Zombie),
        Weapon::IronSpear
    );
    let mut hits = Vec::new();
    for t in 1..=84 {
        l.tick_players(&mut w, [(&a, &p)]);
        let hp = a.vitals.health;
        l.tick_actor(&mut w, &mut a, p.feet, false);
        if t == 30 {
            reload(&mut l);
            assert_eq!(view(&l, id).mob_signal(), MobSignal::Draw(20));
        }
        if hp > a.vitals.health {
            hits.push((t, hp - a.vitals.health));
        }
    }
    assert_eq!(hits, [(68, 5), (78, 5)]);
}

#[test]
fn clipping_a_mob_spear_does_not_probe_the_next_column_behind_the_target() {
    let mut w = World::new(7);
    w.install(
        rustcraft_voxel::ChunkPos { x: 0, z: 0 },
        rustcraft_voxel::Column::empty_for(w.generator()),
    );
    assert!(crate::life::combat::spear::mob_reaches(
        &mut w,
        above(point(14, 5), 1.62),
        [1., 0., 0.],
        point(15, 5),
        0.3,
        1.8
    ));
    assert_eq!(w.loaded_count(), 1);
}

#[test]
fn held_spear_has_a_blind_spot_clips_at_the_wall_and_keeps_separate_windows() {
    use crate::life::combat::spear::{mob_reaches, profile};
    let (_, mut w) = arena();
    let eye = above(point(0, 0), 1.62);
    let dir = [1., 0., 0.];
    for (gap, hit) in [(0.69, false), (0.71, true), (2.674, true), (2.676, false)] {
        let mut feet = point(0, 0);
        feet[0] += gap;
        assert_eq!(mob_reaches(&mut w, eye, dir, feet, 0.3, 1.8), hit, "{gap}");
    }
    w.set(1, Y + 1, 0, Block::Stone);
    assert!(!mob_reaches(&mut w, eye, dir, point(2, 0), 0.3, 1.8));
    let iron = profile(536).unwrap();
    assert!(!iron.mob_active(12));
    assert!(iron.mob_active(13));
    assert!(iron.mob_hit(13, 3, 0., 0.91).is_none());
    assert!(iron.mob_hit(13, 3, -0.01, 3.).is_none());
    assert_eq!(iron.mob_hit(13, 3, 0., 0.93).unwrap().damage, 3);
    let push = iron.mob_hit(13, 3, 1.03, 0.).unwrap();
    assert!(push.push && !push.unseat && push.damage == 0);
    for (age, unseat, push) in [
        (63, true, true),
        (64, false, true),
        (148, false, true),
        (149, false, false),
    ] {
        let hit = iron.mob_hit(age, 3, 2.3, 2.3).unwrap();
        assert_eq!((hit.unseat, hit.push, hit.damage), (unseat, push, 5));
    }
    assert!(!profile(537).unwrap().mob_active(14));
}

#[test]
fn dismount_only_the_target_and_only_during_the_opening_part_of_a_charge() {
    for (contact, unseat) in [(14, true), (64, true), (74, false)] {
        let (mut l, mut w, mut a, mut p, _) = charge(Some(ZombieHorse), 2.);
        let pig = add(&mut l, Pig, 0, 5);
        a.mount = Some(Ride::Pig(pig));
        l.saddles.insert(pig, Some((a.owner, l.time)));
        let start = l.entities[0].at;
        for t in 1..=contact {
            // Hold both mounts in place until a controlled last step.
            l.entities[0].at = start;
            if t == contact {
                l.entities[0].at[2] += 0.21;
            }
            l.entities.last_mut().unwrap().at = point(0, 5);
            assert!(a.mount.is_some());
            p.feet = l.follow_ride(Ride::Pig(pig), &a).unwrap();
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_actor(&mut w, &mut a, p.feet, false);
        }
        assert!(a.vitals.health < 20, "{contact}");
        assert_eq!(a.mount.is_none(), unseat, "{contact}");
        assert_eq!(l.saddles[&pig].is_none(), unseat, "{contact}");
    }
}

#[test]
fn a_mounted_spear_can_strike_a_villager_even_if_the_player_is_ineligible() {
    for mount in [ZombieHorse, CamelHusk] {
        let (mut l, mut w, mut a, p, _) = charge(Some(mount), 7.);
        a.mode = crate::progress::Mode::Creative;
        let target = add(&mut l, Villager, 0, 5);
        for _ in 0..40 {
            l.entities.iter_mut().find(|e| e.id == target).unwrap().at = p.feet;
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_actor(&mut w, &mut a, p.feet, false);
            if mob(&l, target).health < 20 {
                break;
            }
        }
        assert!(mob(&l, target).health < 20, "{mount:?}");
        assert_eq!(a.vitals.health, 20);
    }
}

#[test]
fn golden_spears_use_their_own_species_pace_and_preserve_neutrality() {
    for (kind, angry, damage) in [(Pigman, false, 0), (Pigman, true, 7), (Piglin, false, 8)] {
        let (mut l, mut w, mut a, p, id) = charge(None, 10.);
        l.entities[0].body = Body::Creature(kind);
        l.entities[0].kit = l.entities[0].kit.with_weapon(Weapon::GoldenSpear);
        if angry {
            l.alarm(id, a.owner, p.feet);
        }
        let mut hits = Vec::new();
        for t in 1..=70 {
            l.tick_players(&mut w, [(&a, &p)]);
            let hp = a.vitals.health;
            l.tick_actor(&mut w, &mut a, p.feet, false);
            if hp > a.vitals.health {
                hits.push((t, hp - a.vitals.health));
            }
        }
        eprintln!("{kind:?} angry {angry} hits {hits:?}");
        assert_eq!(hits.first().map_or(0, |h| h.1), damage);
        if angry {
            assert!((46..=48).contains(&hits[0].0));
            assert_eq!(hits[1], (hits[0].0 + 10, 5));
        }
    }
}

#[test]
fn spear_relative_motion_uses_the_observed_target_and_the_last_whole_step() {
    for mount in [None, Some(ZombieHorse), Some(CamelHusk)] {
        for (step, approach, harm) in [
            (0., 0., false),
            (-0.1, -0.3, false),
            (0.12, 0.12, false),
            (0.12, 0., true),
            (0., -0.15, true),
        ] {
            let (mut l, mut w, mut a, p, _) = charge(mount, 2.);
            let start = l.entities[0].at;
            for t in 1..=14 {
                // Constrain the body through the windup and control just
                // the final step, independent of its navigation orders.
                l.entities[0].at = start;
                if t == 14 {
                    l.entities[0].at[2] += step;
                }
                let mut seen = Observer::new(&a, &p);
                seen.motion[2] = approach;
                l.time += 1;
                l.wildlife_step(&mut w, &[seen]);
                l.tick_actor(&mut w, &mut a, p.feet, false);
            }
            assert_eq!(a.vitals.health < 20, harm, "{mount:?} {step} {approach}");
        }
    }
}

#[test]
fn a_new_target_or_replaced_spear_needs_its_own_windup() {
    for swap in [false, true] {
        let (mut l, mut w, mut a, p, rider) = charge(None, 2.5);
        for _ in 0..13 {
            l.tick_players(&mut w, [(&a, &p)]);
        }
        if swap {
            l.entities[0].kit = l.entities[0].kit.with_weapon(Weapon::GoldenSpear);
        } else {
            a.owner += 1;
            l.alarm(rider, a.owner, p.feet);
        }
        l.tick_players(&mut w, [(&a, &p)]);
        l.tick_actor(&mut w, &mut a, p.feet, false);
        assert_eq!(a.vitals.health, 20);
        assert_eq!(view(&l, rider).mob_signal(), MobSignal::Draw(0));
    }
}

fn charge(mount: Option<Creature>, distance: f32) -> (Life, World, Explorer, Player, u64) {
    let (mut l, w) = arena();
    l.rules.difficulty = Difficulty::Normal;
    let (mut a, mut p) = player(42, 0);
    a.vitals.food = 16;
    p.feet = point(0, 5);
    let at = [p.feet[0], p.feet[1], p.feet[2] - distance];
    if let Some(kind) = mount {
        l.entity(at, Body::Creature(kind), kind.max_hp());
    }
    let kind = if mount == Some(CamelHusk) {
        Husk
    } else {
        Zombie
    };
    l.entity(at, Body::Creature(kind), 20);
    let e = l.entities.last_mut().unwrap();
    e.kit = e.kit.with_weapon(Weapon::IronSpear);
    let rider = e.id;
    if mount.is_some() {
        let mount = l.entities[0].id;
        l.jockeys.push(Jockey { mount, rider });
        assert_eq!(l.sync_jockeys().get(&rider), Some(&mount));
    }
    (l, w, a, p, rider)
}

fn impacts(mount: Option<Creature>, distance: f32, reverse: bool) -> Vec<(u64, u8)> {
    let (mut l, mut w, mut a, p, rider) = charge(mount, distance);
    let mut hits = Vec::new();
    if reverse {
        l.entities.reverse();
    }
    for tick in 1..=84 {
        l.tick_players(&mut w, [(&a, &p)]);
        let hp = a.vitals.health;
        l.tick_actor(&mut w, &mut a, p.feet, false);
        if a.vitals.health < hp {
            hits.push((tick, hp - a.vitals.health));
        }
        if reverse && (tick == 12 || tick == 30 || tick == 70) {
            reload(&mut l);
        }
        if let Some(j) = l.jockeys.first() {
            assert_eq!(j.rider, rider);
            assert!(j.linked(&l.entities));
        }
    }
    eprintln!("mount={mount:?} d={distance} reverse={reverse} hits={hits:?}");
    hits
}

#[test]
fn close_spear_approach_charges_instead_of_fleeing_or_jabbing() {
    assert_eq!(impacts(None, 2.5, false), [(14, 5)]);
    for mount in [None, Some(ZombieHorse), Some(CamelHusk)] {
        assert!(impacts(mount, 1.5, false).is_empty());
    }
    for mount in [ZombieHorse, CamelHusk] {
        assert!(impacts(Some(mount), 2.5, false).is_empty());
    }
}

#[test]
fn approaching_spears_use_the_vehicles_pace_and_velocity() {
    let mut rows = Vec::new();
    for (mount, d, first, damage, count) in [
        (None, 7., 42, 5, 2),
        (None, 10., 67, 5, 2),
        (Some(ZombieHorse), 7., 25, 6, 1),
        (Some(ZombieHorse), 10., 39, 6, 1),
        (Some(CamelHusk), 7., 20, 7, 1),
        (Some(CamelHusk), 10., 31, 7, 1),
    ] {
        let hits = impacts(mount, d, false);
        assert_eq!(hits, impacts(mount, d, true));
        rows.push((mount, d, first, damage, count, hits));
    }
    for (mount, d, first, damage, count, hits) in &rows {
        assert_eq!(hits.len(), *count, "{rows:?}");
        for (index, &(time, loss)) in hits.iter().enumerate() {
            assert_eq!(loss, *damage, "{mount:?} d={d} {rows:?}");
            assert!(
                time.abs_diff(*first + index as u64 * 10) <= 1,
                "{mount:?} d={d} {rows:?}"
            );
        }
    }
}

#[test]
fn spear_draw_uses_rider_distance_and_waits_for_ten_blocks() {
    for (mount, d, ready) in [
        (None, 10., true),
        (None, 10.01, false),
        (Some(ZombieHorse), 10., false),
        (Some(CamelHusk), 10., true),
        (Some(CamelHusk), 11., false),
    ] {
        let (mut l, mut w, a, p, rider) = charge(mount, d);
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(
            view(&l, rider).mob_signal(),
            if ready {
                MobSignal::Draw(0)
            } else {
                MobSignal::Follow
            },
            "{mount:?} d={d}"
        );
    }
}
