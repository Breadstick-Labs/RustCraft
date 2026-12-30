use super::*;

fn blocked(stun: bool) -> (Life, World, u64, Explorer, Player) {
    let (mut l, mut w) = arena();
    l.rules.difficulty = Difficulty::Normal;
    let id = add(&mut l, Ravager, 0, 0);
    let (mut a, p) = player(42, 1);
    a.vitals.food = 16;
    shield(&mut l, &mut w, &mut a, &p);
    l.time += 6;
    while (mix(id ^ (l.time + 1)) & 1 == 0) != stun {
        l.time += 1;
    }
    l.tick_players(&mut w, [(&a, &p)]);
    l.tick_actor(&mut w, &mut a, p.feet, false);
    assert_eq!(a.vitals.health, 20);
    assert_eq!(a.pack.items.belt[0].unwrap().meta, 13);
    (l, w, id, a, p)
}

#[test]
fn a_failed_stun_allows_the_next_bite_after_29_ticks() {
    let (mut l, mut w, id, mut a, p) = blocked(false);
    a.weapon = None;
    for tick in 2..=30 {
        l.tick_players(&mut w, [(&a, &p)]);
        l.tick_actor(&mut w, &mut a, p.feet, false);
        assert_eq!(a.vitals.health, if tick == 30 { 8 } else { 20 }, "{tick}");
    }
    assert_eq!(pose(&l, id), MobSignal::Strike(0));
}

#[test]
fn a_bite_counts_only_active_steps_even_when_the_block_did_not_stun() {
    for gap in [2, 15, 29, 30] {
        let (mut l, mut w, id, mut a, p) = blocked(false);
        a.weapon = None;
        for tick in 2..=30 {
            if tick == gap {
                reload(&mut l);
                for _ in 0..86 {
                    l.tick(&mut w, &[point(108, 0)]);
                }
                reload(&mut l);
            }
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_actor(&mut w, &mut a, p.feet, false);
            assert_eq!(
                a.vitals.health,
                if tick == 30 { 8 } else { 20 },
                "gap {gap}, tick {tick}"
            );
        }
        assert_eq!(pose(&l, id), MobSignal::Strike(0));
    }
}

#[test]
fn a_pending_legacy_stun_resumes_without_loading_the_missing_outer_column() {
    use rustcraft_voxel::ChunkPos;
    let (mut l, mut w, id, mut a, p) = blocked(true);
    a.weapon = None;
    let brain = l.brains.get_mut(&id).unwrap();
    brain.ravager_recovery = None;
    brain.wake_at = Some(l.time + 40);
    reload(&mut l);
    l.tick_players(&mut w, [(&a, &p)]);
    let outer = ChunkPos::at(17, 1);
    let column = w.loaded(outer).unwrap().clone();
    w.unload(outer);
    for _ in 0..60 {
        // Step just the wildlife pass. Weather can load columns of its own.
        l.time += 1;
        l.wildlife_step(&mut w, &[Observer::at(point(72, 0))]);
    }
    assert!(w.loaded(outer).is_none());
    assert_eq!(l.brains[&id].ravager_recovery, Some(78));
    w.install(outer, column);
    for tick in 3..=50 {
        l.tick_players(&mut w, [(&a, &p)]);
        l.tick_actor(&mut w, &mut a, p.feet, false);
        assert_eq!(a.vitals.health, if tick == 50 { 14 } else { 20 }, "{tick}");
    }
}

#[test]
fn a_roar_respects_each_defenders_own_shield_and_never_restuns() {
    let (mut l, mut w, id, mut a, p) = blocked(true);
    let (mut b, q) = player(43, 3);
    b.vitals.food = 16;
    shield(&mut l, &mut w, &mut b, &q);
    b.guard_facing = [1., 0.];
    for tick in 2..=80 {
        if tick == 51 {
            a.weapon = None;
        }
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        l.tick_actor(&mut w, &mut b, q.feet, false);
        l.tick_actor(&mut w, &mut a, p.feet, false);
        assert_eq!(a.vitals.health, if tick == 80 { 8 } else { 20 }, "{tick}");
        let wear = if tick >= 50 { 20 } else { 13 };
        assert_eq!(a.pack.items.belt[0].unwrap().meta, wear, "{tick}");
        assert_eq!(b.vitals.health, if tick >= 50 { 14 } else { 20 }, "{tick}");
        assert_eq!(b.pack.items.belt[0].unwrap().meta, 0);
        if tick == 50 || tick == 80 {
            assert_eq!(pose(&l, id), MobSignal::Strike(0));
        }
    }
}

#[test]
fn the_roar_waits_for_active_ticks_and_survives_reload_on_both_sides_of_impact() {
    let (mut l, mut w, id, mut a, p) = blocked(true);
    a.weapon = None;
    for tick in 2..=79 {
        if matches!(tick, 20 | 49 | 50 | 51 | 66) {
            reload(&mut l);
            for _ in 0..80 {
                l.tick(&mut w, &[]);
            }
            reload(&mut l);
        }
        l.tick_players(&mut w, [(&a, &p)]);
        l.tick_actor(&mut w, &mut a, p.feet, false);
        if tick == 50 {
            assert_eq!(pose(&l, id), MobSignal::Strike(0));
        }
        assert_eq!(a.vitals.health, if tick >= 50 { 14 } else { 20 }, "{tick}");
    }
}

#[test]
fn roar_reaches_the_inflated_body_even_across_a_wall_but_not_beyond_it() {
    for (x, y, z, hit) in [
        (5.274, 0., 0., true),
        (5.276, 0., 0., false),
        (5.274, 0., 5.274, true),
        (5.274, 0., 5.276, false),
        (1.5, 6.19, 0., true),
        (1.5, 6.21, 0., false),
        (1.5, -5.79, 0., true),
        (1.5, -5.8, 0., false),
    ] {
        let (mut l, mut w) = arena();
        l.rules.difficulty = Difficulty::Normal;
        cover(&mut w, Block::Stone);
        let (mut a, mut p) = player(42, 0);
        p.feet = [x + 0.5, Y as f32 + y, z + 0.5];
        let at = p.feet;
        l.waves.roar(point(0, 0), 99);
        l.waves(&[Observer::new(&a, &p)]);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        assert_eq!(a.vitals.health, if hit { 14 } else { 20 }, "{x} {y} {z}");
        assert_eq!(p.feet, at, "no teleport");
        assert_eq!(p.launch_velocity().is_some(), hit);
        if hit {
            p.reconcile_launch(None);
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            assert_eq!(p.launch_velocity(), None);
        }
    }
}

#[test]
fn ravagers_ignore_a_roar_illagers_only_move_and_other_living_bodies_also_take_damage() {
    for (kind, damage, x) in [
        (Ravager, 0, None),
        (Vindicator, 0, Some(1.)),
        (Pillager, 0, Some(1.)),
        (Illusioner, 0, Some(1.)),
        (Evoker, 0, Some(1.)),
        (IronGolem, 6, Some(1.)),
        (Cow, 6, Some(1.4)),
        (Witch, 6, Some(1.4)),
        (Vex, 6, Some(1.4)),
    ] {
        let (mut l, _) = arena();
        let id = add(&mut l, kind, 4, 0);
        l.recent_hits.credit(id, l.time, 19, true, false);
        l.waves.roar(point(0, 0), 99);
        l.waves(&[]);
        assert_eq!(mob(&l, id).health, 20 - damage, "{kind:?}");
        let credit = l.recent_hits.claim(id, l.time).unwrap();
        assert_eq!(credit.owner(), Some(19));
        assert_eq!(credit.direct(), (damage == 0).then_some(19), "{kind:?}");
        reload(&mut l);
        let motion = l.brains.get(&id).and_then(|b| b.navigation.recoil);
        assert_eq!(motion, x.map(|vx| [vx, 0.2, 0.]), "{kind:?}");
    }
}

#[test]
fn roar_impulse_decays_with_horizontal_range_and_a_guard_only_stops_the_damage() {
    for (x, z, vx, vz) in [(4., 0., 20., 0.), (5., 0., 16., 0.), (4., 4., 10., 10.)] {
        let (mut l, mut w) = arena();
        l.rules.difficulty = Difficulty::Normal;
        let (mut a, mut p) = player(42, 0);
        p.yaw = -std::f32::consts::FRAC_PI_2;
        p.feet = [x + 0.5, Y as f32, z + 0.5];
        shield(&mut l, &mut w, &mut a, &p);
        l.time += 6;
        l.waves.roar(point(0, 0), 99);
        l.waves(&[Observer::new(&a, &p)]);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        assert_eq!(a.vitals.health, 20);
        assert_eq!(a.pack.items.belt[0].unwrap().meta, 7);
        let push = p.launch_velocity().unwrap();
        assert!((push[0] - vx).abs() < 0.00001 && (push[2] - vz).abs() < 0.00001);
        assert_eq!(push[1], 4.);
    }
}

#[test]
fn peaceful_and_creative_defenders_take_neither_a_roar_hit_nor_an_impulse() {
    for peaceful in [true, false] {
        let (mut l, mut w) = arena();
        let (mut a, mut p) = player(42, 2);
        if peaceful {
            l.rules.difficulty = Difficulty::Peaceful;
        } else {
            a.mode = crate::progress::Mode::Creative;
        }
        let id = add(&mut l, Cow, 4, 0);
        l.waves.roar(point(0, 0), 99);
        l.waves(&[Observer::new(&a, &p)]);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        assert_eq!(a.vitals.health, 20);
        assert_eq!(p.launch_velocity(), None);
        assert_eq!(mob(&l, id).health, if peaceful { 20 } else { 14 });
    }
}

#[test]
fn recoil_cannot_move_a_stunned_ravager_through_a_wall() {
    let (mut l, mut w, id, a, p) = blocked(true);
    let m = l.entities.iter_mut().find(|e| e.id == id).unwrap();
    m.at[0] = 1.;
    w.set(-1, Y, 0, Block::Stone);
    for _ in 2..=10 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert!(mob(&l, id).at[0] >= 0.975);
}

#[test]
fn a_guarded_bite_separates_the_pair_only_once_and_stun_prevents_the_strong_launch() {
    for stun in [false, true] {
        let (mut l, mut w) = arena();
        l.rules.difficulty = Difficulty::Normal;
        let id = add(&mut l, Ravager, 0, 0);
        let (mut a, mut p) = player(42, 1);
        p.yaw = -std::f32::consts::FRAC_PI_2;
        p.feet[0] += 0.5;
        shield(&mut l, &mut w, &mut a, &p);
        l.time += 6;
        while (mix(id ^ (l.time + 1)) & 1 == 0) != stun {
            l.time += 1;
        }
        l.tick_players(&mut w, [(&a, &p)]);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        assert_eq!(a.vitals.health, 20);
        assert_eq!(a.pack.items.belt[0].unwrap().meta, 13);
        let expected = if stun { [1., 0., 0.] } else { [20., 4., 0.] };
        assert_eq!(p.launch_velocity(), Some(expected));
        p.reconcile_launch(None);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        assert_eq!(p.launch_velocity(), None);
        if stun {
            let origin = mob(&l, id).at[0];
            for tick in 2..=10 {
                if tick == 4 {
                    reload(&mut l);
                }
                l.tick_players(&mut w, [(&a, &p)]);
            }
            let travel = origin - mob(&l, id).at[0];
            assert!((travel - 0.1823).abs() < 0.001, "{travel}");
        }
    }
}
