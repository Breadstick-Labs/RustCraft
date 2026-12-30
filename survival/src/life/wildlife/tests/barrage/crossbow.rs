use super::*;

#[test]
fn charged_mob_drops_keep_a_bolt_only_while_ready() {
    for (kind, start) in [(Pillager, 5), (Piglin, 2)] {
        let (mut l, mut w) = arena();
        let id = caster(&mut l, kind);
        let (a, p) = player(17, 6);
        let mut fired = false;
        for t in 1..=75 {
            l.tick_players(&mut w, [(&a, &p)]);
            let signal = pose(&l, id);
            if t != start + 24 && t != start + 25 && signal != MobSignal::Strike(0) {
                continue;
            }
            reload(&mut l);
            let e = l.entities.iter().find(|e| e.id == id).unwrap();
            let hand = (0..1024)
                .find_map(|time| {
                    crate::life::loot::rewards(
                        e,
                        time,
                        0,
                        &l.burning,
                        l.brains.get(&id),
                        &l.recovery,
                        &l.jockeys,
                    )[2]
                })
                .unwrap()
                .1;
            assert_eq!(hand.id, 532);
            assert!(hand.valid() && hand.damage() > 0);
            assert_eq!(
                hand.loaded_arrow(),
                (t == start + 25).then_some(Stack::one(262))
            );
            if signal == MobSignal::Strike(0) {
                fired = true;
                break;
            }
        }
        assert!(fired);
    }
}

fn tick(l: &mut Life, w: &mut World, a: &Explorer, p: &Player, id: u64) -> MobSignal {
    l.entities.iter_mut().find(|e| e.id == id).unwrap().at = point(0, 0);
    l.tick_players(w, [(a, p)]);
    pose(l, id)
}

#[test]
fn five_clear_ticks_within_eight_gate_the_draw_but_not_an_arrow_already_loading() {
    for (distance, starts) in [(7.999, true), (8., true), (8.001, false)] {
        let (mut l, mut w) = arena();
        let id = caster(&mut l, Pillager);
        let (a, mut p) = player(23, 0);
        p.feet[0] += distance;
        for t in 1..=5 {
            let signal = tick(&mut l, &mut w, &a, &p, id);
            assert_eq!(matches!(signal, MobSignal::Draw(_)), starts && t == 5);
            assert_eq!(l.brains[&id].plan.speed > 0., t < 5 || !starts);
        }
        if !starts {
            continue;
        }
        p.feet = point(18, 0);
        for t in 6..=30 {
            assert_eq!(
                tick(&mut l, &mut w, &a, &p, id),
                MobSignal::Draw((t - 5) * 4 / 5)
            );
            assert_eq!(l.brains[&id].plan.speed, 0.0675);
        }
        for _ in 31..=50 {
            assert_eq!(tick(&mut l, &mut w, &a, &p, id), MobSignal::Draw(20));
            assert_eq!(l.brains[&id].plan.speed, 0.);
        }
        let shot = (51..=70).find(|_| tick(&mut l, &mut w, &a, &p, id) == MobSignal::Strike(0));
        assert!(shot.is_some());
    }
}

#[test]
fn the_shortest_and_longest_delays_both_require_one_ready_tick() {
    for delay in [20, 39] {
        let (mut l, mut w) = arena();
        let (a, p) = player(23, 6);
        let id = caster(&mut l, Pillager);
        l.time = (0u64..)
            .find(|start| mix(w.seed() ^ id.rotate_left(31) ^ (start + 30)) % 20 == delay - 20)
            .unwrap();
        let expected = 31 + delay;
        for t in 1..=expected {
            let signal = tick(&mut l, &mut w, &a, &p, id);
            assert_eq!(signal == MobSignal::Strike(0), t == expected);
            if t == expected - 1 {
                assert_eq!(signal, MobSignal::Draw(20));
                reload(&mut l);
            }
        }
    }
}

#[test]
fn only_the_same_threat_can_resume_a_completed_load_after_target_loss() {
    for (lost, new_owner) in [(12, false), (35, false), (35, true)] {
        let (mut l, mut w) = arena();
        let id = caster(&mut l, Pillager);
        let (mut a, p) = player(23, 6);
        for _ in 1..lost {
            tick(&mut l, &mut w, &a, &p, id);
        }
        let (mut bystander, q) = player(43, 20);
        bystander.mode = crate::progress::Mode::Creative;
        for t in lost..=73 {
            let cue = tick(&mut l, &mut w, &bystander, &q, id);
            assert!(!matches!(cue, MobSignal::Strike(_) | MobSignal::Draw(_)));
            if t == 52 {
                reload(&mut l);
            }
        }
        if new_owner {
            a.owner += 1;
        }
        let resume = lost == 35 && !new_owner;
        assert_eq!(
            tick(&mut l, &mut w, &a, &p, id) == MobSignal::Draw(20),
            resume
        );
        let first = (75..=145)
            .find(|_| tick(&mut l, &mut w, &a, &p, id) == MobSignal::Strike(0))
            .unwrap();
        assert!(
            if resume {
                (90..=109).contains(&first)
            } else {
                (124..=143).contains(&first)
            },
            "{lost}, {new_owner}, {first}"
        );
        assert_eq!(tick(&mut l, &mut w, &a, &p, id), MobSignal::Draw(0));
    }
}

#[test]
fn a_live_crossbow_arrow_keeps_its_owner_and_checks_shield_direction_once() {
    for guarding in [true, false] {
        let (mut l, mut w) = arena();
        l.rules.difficulty = Difficulty::Hard;
        let id = add(&mut l, Pillager, 0, -6);
        let (mut a, mut p) = player(11, 0);
        a.vitals.food = 15; // Keep natural regeneration out of the impact check.
        let (mut b, q) = player(22, 16);
        b.mode = crate::progress::Mode::Creative;
        p.yaw = if guarding { 0. } else { std::f32::consts::PI };
        a.pack.items.belt[0] = Some(Stack::one(combat::SHIELD));
        l.act(
            &mut w,
            &mut a,
            Aim {
                feet: p.feet,
                direction: [0., 0., if guarding { -1. } else { 1. }],
                can_place: true,
                ..aim(0.)
            },
            false,
            Some(Command::Use),
        );
        let mut shot = None;
        let mut contact = None;
        for t in 1..=82 {
            l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
            if pose(&l, id) == MobSignal::Strike(0) {
                assert!(shot.is_none());
                shot = Some(t);
                let arrow = l.next_id;
                reload(&mut l);
                assert_eq!(l.arrow_flights[&arrow].source, Some((id, Pillager)));
                for pos in [p.feet, q.feet] {
                    let view = l.visible(pos);
                    assert_eq!(
                        view.iter().find(|e| e.id == id).unwrap().mob_signal(),
                        MobSignal::Strike(0)
                    );
                    let (v, age) = view
                        .iter()
                        .find(|e| e.id == arrow)
                        .unwrap()
                        .projectile_sample()
                        .unwrap();
                    assert_eq!(age, 0);
                    assert!((1.49..1.71).contains(&dist(v, [0.; 3]).sqrt()));
                }
            }
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            let impact = (a.vitals.health, a.pack.items.belt[0].unwrap().damage());
            if let Some(first) = contact {
                assert_eq!(impact, first);
            } else if impact != (20, 0) {
                assert!(shot.is_some_and(|start| t > start));
                contact = Some(impact);
                reload(&mut l);
            }
        }
        let (hp, wear) = contact.unwrap();
        assert_eq!(hp == 20, guarding);
        assert_eq!(wear > 0, guarding);
        // The shooter, not the removed projectile or an absent mob, must
        // still be available to resolve the killing entity at death.
        let mut absent = l.clone();
        absent.entities.retain(|e| e.id != id);
        let mut other = a.clone();
        assert!(absent.hit_player(&mut other, p.feet, 100, false));
        assert!(!other.journal.has(crate::progress::Goal::Adventure));
        assert!(l.hit_player(&mut a, p.feet, 100, false));
        assert!(a.journal.has(crate::progress::Goal::Adventure));
    }
}

#[test]
fn crossfire_still_hurts_and_only_opponents_retaliate() {
    for (source, target, defend) in [
        (Pillager, Pillager, false),
        (Pillager, Vindicator, false),
        (Pillager, Witch, false),
        (Pillager, Ravager, false),
        (Pillager, Evoker, false),
        (Pillager, Illusioner, false),
        (Illusioner, Pillager, false),
        (Illusioner, Witch, false),
        (Illusioner, Ravager, false),
        (Illusioner, Vindicator, false),
        (Illusioner, Skeleton, true),
        (Pillager, Skeleton, true),
        (Skeleton, Pillager, true),
    ] {
        let (mut l, mut w) = arena();
        let shooter = add(&mut l, source, -4, 0);
        let victim = add(&mut l, target, 0, 0);
        let (a, p) = player(55, 6);
        l.resolve_actions(
            &mut w,
            vec![Action::Missile(
                above(point(-1, 0), 1.),
                [1.6, 0., 0.],
                true,
                shooter,
            )],
        );
        reload(&mut l);
        l.tick_players(&mut w, [(&a, &p)]);
        assert!(mob(&l, victim).health < 20, "{source:?} -> {target:?}");
        assert_eq!(
            l.brains[&victim].defend.map(|(id, _)| id),
            defend.then_some(shooter),
            "{source:?} -> {target:?}"
        );
    }
}

#[test]
fn a_pillagers_last_bolt_fires_before_the_crossbow_breaks() {
    use crate::life::ArmorMaterial;
    let (mut l, mut w) = arena();
    let id = caster(&mut l, Pillager);
    let captain = &mut l.entities[0];
    captain.lead_patrol();
    let kit = captain
        .kit
        .with_armor(1, ArmorMaterial::Iron)
        .with_left_handed(true);
    captain.kit = kit;
    let (mut a, mut p) = player(23, 6);
    tick(&mut l, &mut w, &a, &p, id);
    let mut save = serde_json::to_value(&l).unwrap();
    let state = &mut save["brains"][id.to_string()];
    assert!(state.get("crossbow_wear").is_none());
    for invalid in [0, 465, u16::MAX] {
        save["brains"][id.to_string()]["crossbow_wear"] = serde_json::json!(invalid);
        assert!(serde_json::from_value::<Life>(save.clone()).is_err());
    }
    save["brains"][id.to_string()]["crossbow_wear"] = serde_json::json!(463);
    l = serde_json::from_value(save).unwrap();
    let mut shots = 0;
    for t in 2..=219 {
        if t >= 150 {
            p.feet = point(1, 0);
        }
        let cue = tick(&mut l, &mut w, &a, &p, id);
        if cue == MobSignal::Strike(0) {
            shots += 1;
            let arrow = l.next_id;
            assert_eq!(l.arrow_flights[&arrow].source, Some((id, Pillager)));
            reload(&mut l);
            assert!(shots <= 2);
        }
        let e = mob(&l, id);
        assert!(e.patrol_captain());
        if shots < 2 {
            assert_eq!(e.kit, kit);
            assert_eq!(l.brains[&id].crossbow_wear, Some(463 + shots));
        } else {
            assert_eq!(e.kit, kit.with_weapon(Weapon::Bare));
            assert!(l.brains[&id].crossbow_wear.is_none());
            assert!(l.brains[&id].barrage.is_none());
            assert!(!matches!(cue, MobSignal::Draw(_)));
        }
        if t >= 150 {
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            assert_eq!(a.vitals.health, 20);
        }
    }
    assert_eq!(shots, 2);
    l.entities.iter_mut().find(|e| e.id == id).unwrap().kit = kit.with_weapon(Weapon::Crossbow);
    p.feet = point(6, 0);
    for t in 220..=289 {
        let cue = tick(&mut l, &mut w, &a, &p, id);
        if t <= 224 {
            assert_eq!(cue == MobSignal::Draw(0), t == 224);
        }
        if cue == MobSignal::Strike(0) {
            assert!(t >= 270);
            shots += 1;
        }
    }
    assert_eq!(shots, 3);
    assert_eq!(l.brains[&id].crossbow_wear, Some(1));
}

#[test]
fn replacing_an_equipped_crossbow_discards_charge_and_wear() {
    for lost in [12, 35] {
        let (mut l, mut w) = arena();
        let id = caster(&mut l, Pillager);
        let (a, p) = player(23, 6);
        for t in 1..=147 {
            if t == 2 {
                l.brains.get_mut(&id).unwrap().crossbow_wear = Some(100);
            }
            if t == lost || t == 78 {
                let e = l.entities.iter_mut().find(|e| e.id == id).unwrap();
                e.kit = e.kit.with_weapon(if t == lost {
                    Weapon::Bare
                } else {
                    Weapon::Crossbow
                });
            }
            let cue = tick(&mut l, &mut w, &a, &p, id);
            if t == lost {
                reload(&mut l);
            }
            if t == 82 {
                assert_eq!(cue, MobSignal::Draw(0));
            }
            if (lost..128).contains(&t) {
                assert!(l.brains[&id].crossbow_wear.is_none());
                assert!(!matches!(cue, MobSignal::Strike(_)));
            }
        }
        assert_eq!(l.brains[&id].crossbow_wear, Some(1));
    }
}

#[test]
fn a_hidden_target_cannot_trigger_release_until_reacquired() {
    for lost in [35, 12] {
        let (mut l, mut w) = arena();
        let id = caster(&mut l, Pillager);
        let (a, p) = player(11, 6);
        for t in 1..=95 {
            if t == lost || t == 95 {
                for y in Y..=Y + 3 {
                    w.set(2, y, 0, if t == lost { Block::Stone } else { Block::Air });
                }
            }
            let signal = tick(&mut l, &mut w, &a, &p, id);
            assert_eq!(signal == MobSignal::Strike(0), t == 95, "{lost}, {t}");
            if t == 90 {
                reload(&mut l);
            }
        }
    }
}
