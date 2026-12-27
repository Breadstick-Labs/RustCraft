use super::*;

#[test]
fn retained_sharpness_adds_once_before_scaling_the_charge() {
    for (mount, normal) in [(None, 6), (Some(ZombieHorse), 7)] {
        for difficulty in [Difficulty::Normal, Difficulty::Hard, Difficulty::Easy] {
            let (mut l, mut w, mut a, p, id) = charge(mount, 7.);
            l.rules.difficulty = Difficulty::Hard;
            l.time = 3_600_000;
            l.equip_raider(805, Zombie);
            let hand = l.recovery.worn_hand(id).unwrap();
            assert_eq!((hand.id, hand.spells().level(16)), (536, 1));
            l.time = 0;
            l.rules.difficulty = difficulty;
            for t in 1..=60 {
                l.tick_players(&mut w, [(&a, &p)]);
                l.tick_actor(&mut w, &mut a, p.feet, false);
                if t == 14 {
                    reload(&mut l);
                }
                if a.vitals.health < 20 {
                    break;
                }
            }
            assert_eq!(
                20 - a.vitals.health,
                arrows::flight::scaled(normal, difficulty),
                "{mount:?} {difficulty:?}"
            );
        }
    }
}

#[test]
fn the_last_two_coasting_steps_can_still_drive_a_horse_riders_spear() {
    let (mut l, mut w, mut a, p, _) = charge(Some(ZombieHorse), 3.);
    for t in 1..=14 {
        l.tick_players(&mut w, [(&a, &p)]);
        l.tick_actor(&mut w, &mut a, p.feet, false);
        eprintln!(
            "horse t{t} d={:.5} hp={}",
            p.feet[2] - l.entities[0].at[2],
            a.vitals.health
        );
    }
    assert_eq!(a.vitals.health, 16);
    assert_eq!(impacts(Some(ZombieHorse), 3., true), [(14, 4)]);
}

fn effect(l: &mut Life, id: u64, name: &str) {
    let mut save = serde_json::to_value(&*l).unwrap();
    save["alchemy"]["affected"][id.to_string()] =
        serde_json::json!([{"effect":name,"ticks":500,"amplifier":0,"splash":true}]);
    *l = serde_json::from_value(save).unwrap();
}

#[test]
fn a_charge_uses_base_power_even_with_strength_or_weakness() {
    for mount in [None, Some(ZombieHorse)] {
        for kind in ["Strength", "Weakness"] {
            let (mut l, mut w, mut a, p, id) = charge(mount, 7.);
            effect(&mut l, id, kind);
            for _ in 0..43 {
                l.tick_players(&mut w, [(&a, &p)]);
                l.tick_actor(&mut w, &mut a, p.feet, false);
            }
            assert_eq!(
                a.vitals.health,
                if mount.is_some() { 14 } else { 15 },
                "{kind} {mount:?}"
            );
        }
    }
}

#[test]
fn the_ray_stops_at_the_wall_after_the_first_body_and_skips_creative_observers() {
    for (wall, creative) in [(false, false), (true, false), (false, true)] {
        let (mut l, mut w, mut a, mut p, _) = charge(None, 2.5);
        let (mut b, mut q) = player(97, 0);
        if creative {
            b.mode = crate::progress::Mode::Creative;
        }
        b.vitals.food = 16;
        // On contact the tip can reach both players. A single face
        // between their front edges must stop only the rearward hit.
        p.feet[2] = 5.5;
        q.feet = p.feet;
        q.feet[2] += 1.;
        if wall {
            w.set(0, Y + 1, 6, Block::Stone);
        }
        for _ in 0..14 {
            l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
            l.tick_actor(&mut w, &mut a, p.feet, false);
            l.tick_actor(&mut w, &mut b, q.feet, false);
        }
        assert_eq!(a.vitals.health, 15);
        assert_eq!(
            b.vitals.health,
            if wall || creative { 20 } else { 15 },
            "{wall} {creative}"
        );
    }
}

#[test]
fn bodies_on_the_ray_share_neither_owner_nor_damage_modifiers() {
    for mount in [None, Some(ZombieHorse)] {
        for effect_name in ["Strength", "Weakness"] {
            let (mut l, mut w, mut a, p, id) = charge(mount, 7.);
            let victim = add(&mut l, Villager, 0, 5);
            let safe = add(&mut l, Villager, 2, 5);
            effect(&mut l, id, effect_name);
            for _ in 0..43 {
                for e in &mut l.entities {
                    if e.id == victim {
                        e.at = p.feet;
                    }
                    if e.id == safe {
                        e.at = point(2, 5);
                    }
                }
                l.tick_players(&mut w, [(&a, &p)]);
                l.tick_actor(&mut w, &mut a, p.feet, false);
                if a.vitals.health < 20 {
                    break;
                }
            }
            let loss = if mount.is_some() { 6 } else { 5 };
            assert_eq!(
                u16::from(a.vitals.health),
                20 - loss,
                "{mount:?} {effect_name}"
            );
            assert_eq!(mob(&l, victim).health, 20 - loss);
            assert_eq!(mob(&l, safe).health, 20);
            if let Some(kind) = mount {
                assert_eq!(mob(&l, l.jockeys[0].mount).health, kind.max_hp());
            }
        }
    }
}

#[test]
fn each_contact_projects_the_victims_own_motion_onto_the_spear() {
    for mount in [None, Some(ZombieHorse), Some(CamelHusk)] {
        let (mut l, mut w, mut a, p, _) = charge(mount, 2.);
        let (mut b, mut q) = player(97, 0);
        b.vitals.food = 16;
        q.feet = p.feet;
        let start = l.entities[0].at;
        for t in 1..=14 {
            l.entities[0].at = start;
            if t == 14 {
                l.entities[0].at[2] += 0.12;
            }
            let first = Observer::new(&a, &p);
            let mut second = Observer::new(&b, &q);
            second.motion[2] = 0.12;
            l.time += 1;
            l.wildlife_step(&mut w, &[first, second]);
            l.tick_actor(&mut w, &mut b, q.feet, false);
            l.tick_actor(&mut w, &mut a, p.feet, false);
        }
        assert!(a.vitals.health < 20, "{mount:?}");
        assert_eq!(b.vitals.health, 20, "{mount:?}");
    }
}

#[test]
fn each_victim_has_its_own_contact_window_along_the_same_ray() {
    for mount in [None, Some(ZombieHorse)] {
        for (behind, side) in [(0., 0.), (0.8, 0.), (0., 1.1), (6., 0.)] {
            for reversed in [false, true] {
                let (mut l, mut w, mut a, p, _) = charge(mount, 7.);
                let (mut b, mut q) = player(97, 0);
                b.vitals.food = 16;
                q.feet = [p.feet[0] + side, p.feet[1], p.feet[2] + behind];
                let mut hits = [Vec::new(), Vec::new()];
                if reversed {
                    l.entities.reverse();
                }
                for t in 1..=56 {
                    let before = [a.vitals.health, b.vitals.health];
                    let mut pair = [(&a, &p), (&b, &q)];
                    if reversed {
                        pair.reverse();
                    }
                    l.tick_players(&mut w, pair);
                    let mut actors = [(&mut a, &p), (&mut b, &q)];
                    if reversed {
                        actors.reverse();
                    }
                    for (actor, body) in actors {
                        l.tick_actor(&mut w, actor, body.feet, false);
                        l.tick_actor(&mut w, actor, body.feet, false);
                    }
                    for (i, hp) in [a.vitals.health, b.vitals.health].into_iter().enumerate() {
                        if hp < before[i] {
                            hits[i].push((t, before[i] - hp));
                        }
                    }
                    if reversed && matches!(t, 13 | 26 | 39 | 42 | 45 | 50) {
                        reload(&mut l);
                    }
                }
                let first = if mount.is_some() {
                    vec![(26, 6)]
                } else {
                    vec![(42, 5), (52, 5)]
                };
                assert_eq!(hits[0], first);
                let second = if side > 0. || behind > 5. {
                    vec![]
                } else if behind == 0. {
                    first
                } else if mount.is_some() {
                    vec![(30, 6)]
                } else {
                    vec![(49, 5)]
                };
                assert_eq!(
                    hits[1], second,
                    "{mount:?} {behind} {side} reversed={reversed}"
                );
            }
        }
    }
}
