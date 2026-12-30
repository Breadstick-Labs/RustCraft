use super::*;

fn strike(l: &mut Life, w: &mut World, a: &mut Explorer, p: &Player) {
    let aim = Aim {
        feet: p.feet,
        direction: [-1., 0., 0.],
        slot: 0,
        hit: None,
        can_place: false,
    };
    l.act_from(w, a, aim, true, Some(Command::Attack), Some(p));
}

#[test]
fn only_an_exposed_large_fireball_turns_in_place_on_a_player_strike() {
    for (kind, block, turn) in [
        (ShotKind::SmallFireball, Block::Air, false),
        (ShotKind::Fireball, Block::IronBars, false),
        (ShotKind::Fireball, Block::Stone, false),
        (ShotKind::Fireball, Block::Air, true),
    ] {
        let (mut l, mut w) = arena();
        let (mut a, p) = player(42, 10);
        let at = above(point(8, 0), 1.4);
        let id = caster(
            &mut l,
            if kind == ShotKind::Fireball {
                Ghast
            } else {
                Blaze
            },
        );
        let v = [0.4, 0., 0.];
        l.resolve_actions(&mut w, vec![Action::Shot(at, v, kind, id)]);
        let shot = l.next_id;
        w.set(9, Y + 1, 0, block);
        strike(&mut l, &mut w, &mut a, &p);
        reload(&mut l);
        let e = mob(&l, shot);
        assert_eq!(e.at, at, "{block:?}");
        assert_eq!(l.arrow_flights[&shot].deflected, turn.then_some(42));
        assert_eq!(
            e.projectile_sample().unwrap().0,
            if turn { [-1., 0., 0.] } else { v }
        );
        assert!(!l.throwers.contains_key(&shot));
        if turn {
            l.tick_players(&mut w, [(&a, &p)]);
            assert!((mob(&l, shot).at[0] - (at[0] - 1.045)).abs() < 1e-4);
        }
    }
}

#[test]
fn returning_a_ghast_shot_redirects_the_survivors_alarm_to_the_player() {
    let (mut l, mut w) = arena();
    let (mut a, p) = player(42, 10);
    let id = caster(&mut l, Ghast);
    let victim = add(&mut l, Zombie, 5, 0);
    l.resolve_actions(
        &mut w,
        vec![Action::Shot(
            above(point(8, 0), 1.4),
            [0.4, 0., 0.],
            ShotKind::Fireball,
            id,
        )],
    );
    strike(&mut l, &mut w, &mut a, &p);
    reload(&mut l);
    for _ in 0..4 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert!(mob(&l, victim).health < 20);
    let brain = &l.brains[&victim];
    assert_eq!(brain.alarm.map(|a| a.owner), Some(a.owner));
    assert_eq!(brain.defend, None);
    assert!(l.ranged_kills.is_empty());
}

#[test]
fn returned_fireball_only_contacts_a_bystander_in_pvp() {
    for pvp in [false, true] {
        let (mut l, mut w) = arena();
        l.rules.pvp = pvp;
        let (mut a, mut p) = player(42, 10);
        let (mut b, mut q) = player(53, 6);
        let id = caster(&mut l, Ghast);
        l.resolve_actions(
            &mut w,
            vec![Action::Shot(
                above(point(8, 0), 1.4),
                [0.4, 0., 0.],
                ShotKind::Fireball,
                id,
            )],
        );
        strike(&mut l, &mut w, &mut a, &p);
        reload(&mut l);
        for _ in 0..3 {
            l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
            l.tick_avatar(&mut w, &mut b, &mut q, false);
            l.tick_avatar(&mut w, &mut a, &mut p, false);
        }
        assert_eq!(a.vitals.health, 20);
        assert_eq!(b.vitals.health < 20, pvp);
    }
}

#[test]
fn fireball_rebounds_an_arrow_even_without_a_live_archer_but_only_players_redirect() {
    for (kind, owner, covered, recoil, redirect) in [
        (ShotKind::SmallFireball, Some(42), false, false, false),
        (ShotKind::Fireball, Some(42), true, false, false),
        (ShotKind::Fireball, None, false, true, false),
        (ShotKind::Fireball, Some(53), false, true, false),
        (ShotKind::Fireball, Some(42), false, true, true),
    ] {
        let (mut l, mut w) = arena();
        let (a, mut p) = player(42, 10);
        p.yaw = 0.;
        let ghast = caster(&mut l, Ghast);
        l.resolve_actions(
            &mut w,
            vec![Action::Shot(
                above(point(6, 0), 1.4),
                [0.1, 0., 0.],
                kind,
                ghast,
            )],
        );
        let shot = l.next_id;
        let arrow = l.launch_projectile(above(point(8, 0), 1.55), [-2.1, 0., 0.], 262, owner);
        if covered {
            w.set(7, Y + 1, 0, Block::Stone);
        }
        reload(&mut l);
        l.tick_players(&mut w, [(&a, &p)]);
        reload(&mut l);
        let bounced = l.entities.iter().find_map(|e| match e.body {
            Body::Thrown {
                item: 262,
                velocity,
            } if e.id == arrow => Some(velocity[0]),
            _ => None,
        });
        if recoil {
            assert!((bounced.unwrap() - 0.2079).abs() < 0.001);
        } else {
            assert!(bounced.is_none_or(|vx| vx <= 0.));
        }
        if !covered {
            assert_eq!(
                l.arrow_flights[&shot].deflected,
                redirect.then_some(a.owner)
            );
            let v = mob(&l, shot).projectile_sample().unwrap().0;
            assert_eq!(v[2] < -1., redirect);
            assert_eq!(v[0] > 0., !redirect);
        }
    }
}

#[test]
fn blaze_waits_for_a_clear_transition_after_shooting_and_before_recharging() {
    for (cover, releases, cooled, charged) in [
        (0..0, [61, 67, 73, 239], 79, 179),
        (61..75, [75, 81, 87, 253], 93, 193),
        (64..78, [61, 78, 84, 250], 90, 190),
        (68..82, [61, 67, 82, 248], 88, 188),
        (74..88, [61, 67, 73, 248], 88, 188),
        (79..93, [61, 67, 73, 253], 93, 193),
        (80..94, [61, 67, 73, 239], 79, 179),
        (178..192, [61, 67, 73, 252], 79, 192),
        (179..193, [61, 67, 73, 253], 79, 193),
        (180..194, [61, 67, 73, 239], 79, 179),
    ] {
        let (mut l, mut w) = arena();
        let id = caster(&mut l, Blaze);
        let (a, p) = player(13, 16);
        let mut shots = Vec::new();
        let mut signals = Vec::new();
        for t in 1..=releases[3] {
            if t == cover.start || t == cover.end {
                for y in Y..Y + 4 {
                    w.set(
                        8,
                        y,
                        0,
                        if cover.contains(&t) {
                            Block::Stone
                        } else {
                            Block::Air
                        },
                    );
                }
            }
            l.entities.iter_mut().find(|e| e.id == id).unwrap().at = point(0, 0);
            l.tick_players(&mut w, [(&a, &p)]);
            if matches!(t, 72 | 74 | 78 | 79 | 178 | 179) {
                reload(&mut l);
            }
            if l.entities.iter().any(|e| {
                e.age == 0
                    && matches!(
                        e.body,
                        Body::Shot {
                            kind: ShotKind::SmallFireball,
                            ..
                        }
                    )
            }) {
                shots.push(t);
            }
            let clock = l.brains[&id].barrage.as_ref().unwrap();
            if [cooled - 1, cooled, charged - 1, charged].contains(&t) {
                signals.push(clock.signal(l.time).unwrap().0);
            }
        }
        assert_eq!(shots, releases, "{cover:?}");
        use MobSignal::{Draw, Follow};
        assert_eq!(signals, [Draw(20), Follow, Follow, Draw(0)], "{cover:?}");
    }
}

fn launch(l: &mut Life, w: &mut World, kind: ShotKind, x: f32, vx: f32) -> u64 {
    let id = caster(
        l,
        if kind == ShotKind::Fireball {
            Ghast
        } else {
            Blaze
        },
    );
    l.resolve_actions(
        w,
        vec![Action::Shot(
            [x, Y as f32 + 0.5, 7.5],
            [vx, 0., 0.],
            kind,
            id,
        )],
    );
    l.next_id
}

#[test]
fn large_and_small_fireballs_use_the_impacted_face_and_distinct_fire_rules() {
    use ShotKind::{Fireball, SmallFireball};
    let (baseline, mut w) = arena();
    for kind in [SmallFireball, Fireball] {
        for wall in [Block::Glass, Block::Dirt, Block::Stone] {
            for sign in [1, -1] {
                let mut lit = 0;
                for trial in 0..12 {
                    for x in 11..=17 {
                        for z in 5..=9 {
                            for y in Y..=Y + 2 {
                                w.set(x, y, z, if x == 14 && z == 7 { wall } else { Block::Air });
                            }
                        }
                    }
                    let mut l = baseline.clone();
                    l.time = 20 * trial;
                    let shot = launch(
                        &mut l,
                        &mut w,
                        kind,
                        14.5 - 4. * sign as f32,
                        sign as f32 * 0.6,
                    );
                    for t in 1..=5 {
                        l.time += 1;
                        l.step_spells(&mut w, &[Observer::at(point(6, 7))]);
                        assert_eq!(mob(&l, shot).health > 0, t < 5);
                        if t == 4 && trial == 0 {
                            reload(&mut l);
                        }
                    }
                    assert_eq!(
                        w.get(14, Y, 7) == wall,
                        kind == SmallFireball || wall == Block::Stone
                    );
                    let mut fires = Vec::new();
                    for x in 11..=17 {
                        for z in 5..=9 {
                            if w.get(x, Y, z) == Block::Fire {
                                fires.push([x, z]);
                            }
                        }
                    }
                    if kind == SmallFireball {
                        assert_eq!(fires, [[14 - sign, 7]]);
                        assert!(l.recent_blasts.is_empty());
                    } else {
                        assert_eq!(l.recent_blasts.len(), 1);
                        lit += usize::from(!fires.is_empty());
                    }
                }
                if kind == Fireball {
                    assert_eq!(
                        lit > 0,
                        wall != Block::Stone || sign < 0,
                        "{wall:?} sign={sign}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_fireball_does_not_stream_the_far_side_of_the_wall() {
    use rustcraft_voxel::ChunkPos;
    let outer = ChunkPos::at(16, 7);
    for material in [Block::Glass, Block::Stone] {
        let (mut l, mut w) = arena();
        w.unload(outer);
        w.set(15, Y, 7, material);
        launch(&mut l, &mut w, ShotKind::Fireball, 14.5, 0.6);
        l.step_spells(&mut w, &[Observer::at(point(8, 7))]);
        assert_eq!(w.get(15, Y, 7) == material, material == Block::Stone);
        assert!(w.loaded(outer).is_none(), "{material:?} impact");
        l.environment.tick(&mut w, l.time + 1, &[]);
        assert!(w.loaded(outer).is_none(), "{material:?} wake");
    }
}

#[test]
fn fireball_sparks_need_an_opaque_floor_after_the_blast() {
    let (baseline, mut w) = arena();
    for support in [Block::Glass, Block::Air, Block::Water, Block::Obsidian] {
        let mut lit = 0;
        for trial in 0..12 {
            for x in 5..=11 {
                for z in 5..=9 {
                    w.set(x, Y - 1, z, support);
                    w.set(x, Y, z, Block::Air);
                }
            }
            w.set(8, Y, 7, Block::Glass);
            let mut l = baseline.clone();
            l.time = 20 * trial;
            launch(&mut l, &mut w, ShotKind::Fireball, 7.5, 0.6);
            l.step_spells(&mut w, &[Observer::at(point(6, 7))]);
            assert_ne!(w.get(8, Y, 7), Block::Glass);
            if (5..=11).any(|x| (5..=9).any(|z| w.get(x, Y, z) == Block::Fire)) {
                lit += 1;
            }
        }
        assert_eq!(lit > 0, support == Block::Obsidian, "{support:?}");
    }
}

#[test]
fn fast_fireballs_stop_at_the_first_loaded_face_without_reading_past_it() {
    use rustcraft_voxel::ChunkPos;
    let outer = ChunkPos::at(16, 7);
    for kind in [ShotKind::Fireball, ShotKind::SmallFireball] {
        let (mut l, mut w) = arena();
        w.unload(outer);
        w.set(15, Y, 7, Block::Stone);
        // The first face is at x15 and the projected end is beyond x16.
        let shot = launch(&mut l, &mut w, kind, 14.98, 1.);
        l.step_spells(&mut w, &[Observer::at(point(8, 7))]);
        assert_eq!(mob(&l, shot).health, 0);
        assert_eq!(w.get(15, Y, 7), Block::Stone);
        assert!(w.loaded(outer).is_none(), "{kind:?} impact");
        l.environment.tick(&mut w, l.time + 1, &[]);
        assert!(w.loaded(outer).is_none(), "{kind:?} wake");
    }
}

#[test]
fn fireballs_only_burst_on_an_actual_loaded_surface() {
    use rustcraft_voxel::ChunkPos;
    let outer = ChunkPos::at(16, 7);
    for kind in [ShotKind::Fireball, ShotKind::SmallFireball] {
        for loaded in [false, true] {
            let (mut l, mut w) = arena();
            w.set(16, Y, 7, Block::Glass);
            if !loaded {
                w.unload(outer);
            }
            let shot = launch(&mut l, &mut w, kind, 15.5, 0.6);
            reload(&mut l);
            l.step_spells(&mut w, &[Observer::at(point(8, 7))]);
            assert_eq!(mob(&l, shot).health, 0);
            assert_eq!(w.loaded(outer).is_some(), loaded);
            assert_eq!(
                !l.recent_blasts.is_empty(),
                loaded && kind == ShotKind::Fireball
            );
            if !loaded {
                assert_eq!(w.get(15, Y, 7), Block::Air);
            } else if kind == ShotKind::SmallFireball {
                assert_eq!(w.get(16, Y, 7), Block::Glass);
                assert_eq!(w.get(15, Y, 7), Block::Fire);
            } else {
                assert_ne!(w.get(16, Y, 7), Block::Glass);
            }
        }
    }
}

#[test]
fn rounded_fireball_endpoints_never_load_the_next_column() {
    use rustcraft_voxel::ChunkPos;
    for kind in [ShotKind::Fireball, ShotKind::SmallFireball] {
        for edge in [-16, 16] {
            for vx in [-1., 1.] {
                let far = ChunkPos::at(if vx > 0. { edge } else { edge - 1 }, 7);
                let players = [Observer::at(point(edge - 8, 7))];
                for loaded in [false, true] {
                    let (mut l, mut w) = arena();
                    if !loaded {
                        w.unload(far);
                    }
                    // Adding the step rounds to the exact edge, but dividing
                    // the distance by the step gives a fraction just over 1.
                    let x = edge as f32 - vx * 1.045;
                    let id = launch(&mut l, &mut w, kind, x, vx);
                    reload(&mut l);
                    l.step_spells(&mut w, &players);
                    assert_eq!(w.loaded(far).is_some(), loaded);
                    // The block at the edge belongs to the positive side.
                    let live = loaded || vx < 0.;
                    assert_eq!(mob(&l, id).health > 0, live, "{kind:?} {edge} {vx}");
                    if live {
                        assert_eq!(mob(&l, id).at[0], edge as f32);
                    }
                    l.step_spells(&mut w, &players);
                    assert_eq!(w.loaded(far).is_some(), loaded);
                    assert_eq!(mob(&l, id).health > 0, loaded);
                    assert_eq!(l.arrow_flights.contains_key(&id), loaded);
                    assert!(l.recent_blasts.is_empty());
                }
            }
        }
    }
}

#[test]
fn an_unreturned_ghast_shot_cannot_earn_tears_even_with_recent_credit() {
    for returned in [false, true] {
        let (mut l, mut w) = arena();
        let (mut a, p) = player(42, 10);
        let source = caster(&mut l, Ghast);
        let target = add(&mut l, Ghast, 5, 0);
        l.recent_hits.remember(target, l.time);
        l.resolve_actions(
            &mut w,
            vec![Action::Shot(
                above(point(8, 0), 1.4),
                [-1., 0., 0.],
                ShotKind::Fireball,
                source,
            )],
        );
        let fireball = l.next_id;
        if returned {
            strike(&mut l, &mut w, &mut a, &p);
        }
        reload(&mut l);
        for _ in 0..3 {
            l.tick_players(&mut w, [(&a, &p)]);
        }
        assert!(!l.entities.iter().any(|e| e.id == fireball));
        let discs = l
            .entities
            .iter()
            .filter(|e| matches!(e.body,Body::Drop(s) if s==Stack::one(2268)))
            .count();
        assert_eq!(discs, usize::from(returned));
        l.record_progress(&mut a, p.feet);
        assert_eq!(a.journal.has(crate::progress::Goal::ReturnFire), returned);
        assert_eq!(
            a.journal.has(crate::progress::Goal::UneasyAlliance),
            returned
        );
        assert_eq!(
            a.journal.count(crate::progress::Goal::Monsters),
            u32::from(returned)
        );
        assert_eq!(l.entities.iter().any(|e| e.id == target), !returned);
    }
}
