use super::*;
use Creature::*;

mod beam_limits;
mod calls;
mod dart;
mod dye;
mod helpers;
mod impact;
mod phase;
mod ravage;
mod ravager;
mod snow;
mod teeth;
mod travel;
mod wither;

fn reload(l: &mut Life) {
    *l = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
}
fn pose(l: &Life, id: u64) -> MobSignal {
    l.visible(point(0, 0))
        .into_iter()
        .find(|e| e.id == id)
        .unwrap()
        .mob_signal()
}
fn cover(w: &mut World, b: Block) {
    for z in -7..=7 {
        for y in Y..=Y + 5 {
            w.set(2, y, z, b);
        }
    }
}
fn shield(l: &mut Life, w: &mut World, a: &mut Explorer, p: &Player) {
    a.pack.items.belt[0] = Some(Stack::one(combat::SHIELD));
    l.act(
        w,
        a,
        Aim {
            feet: p.feet,
            direction: [-1., 0., 0.],
            ..aim(0.)
        },
        false,
        Some(Command::Use),
    );
}
#[test]
fn steady_beams_lock_before_firing_and_never_change_defender_mid_cast() {
    for (kind, end, damage, guard) in [(Guardian, 90, 6, 1), (ElderGuardian, 70, 8, 3)] {
        for raised in [false, true] {
            let (mut l, mut w) = arena();
            l.rules.difficulty = Difficulty::Normal;
            let id = add(&mut l, kind, 0, 0);
            let (mut a, p) = player(71, 6);
            let (mut b, q) = player(72, 7);
            if raised {
                shield(&mut l, &mut w, &mut a, &p);
            }
            for t in 1..=end {
                l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
                if t == 10 {
                    assert_eq!(pose(&l, id), MobSignal::Draw(0));
                }
                if t == end - 1 {
                    reload(&mut l);
                }
                if t < end {
                    assert!(!matches!(pose(&l, id), MobSignal::Strike(_)));
                }
            }
            assert_eq!(pose(&l, id), MobSignal::Strike(0));
            l.tick_actor(&mut w, &mut b, q.feet, false);
            assert_eq!(b.vitals.health, 20);
            l.tick_actor(&mut w, &mut a, p.feet, false);
            assert_eq!(a.vitals.health, 20 - if raised { guard } else { damage });
            reload(&mut l);
            let (mut fresh, _) = player(71, 6);
            l.tick_actor(&mut w, &mut fresh, p.feet, false);
            assert_eq!(fresh.vitals.health, 20);
        }
    }
}
#[test]
fn a_glass_wall_near_target_substitution_or_a_lost_tick_cancels_the_lock() {
    for reason in 0..4 {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Guardian, 0, 0);
        let (mut a, mut p) = player(71, 6);
        for t in 1..90 {
            // The final range check for this guardian is one tick before impact.
            if reason == 3 && t == 89 {
                p.feet = point(3, 0);
            }
            l.tick_players(&mut w, [(&a, &p)]);
        }
        match reason {
            0 => cover(&mut w, Block::Glass),
            1 => a.owner += 1,
            2 => l.time += 1,
            _ => {}
        }
        l.tick_players(&mut w, [(&a, &p)]);
        assert!(!matches!(
            pose(&l, id),
            MobSignal::Strike(_) | MobSignal::Draw(_)
        ));
        l.tick_actor(&mut w, &mut a, p.feet, false);
        assert_eq!(a.vitals.health, 20);
    }
}
#[test]
fn a_second_hit_cannot_redirect_a_warden_or_restart_the_sonic_windup() {
    let (mut l, mut w) = arena();
    l.rules.difficulty = Difficulty::Normal;
    let id = add(&mut l, Warden, 0, 0);
    let (mut a, p) = player(7, 10);
    let (mut b, mut q) = player(8, -10);
    cover(&mut w, Block::Stone);
    l.alarm(id, a.owner, p.feet);
    for t in 1..=236 {
        l.entities.iter_mut().find(|e| e.id == id).unwrap().at = point(0, 0);
        if t == 211 {
            assert!(matches!(pose(&l, id), MobSignal::Draw(_)));
            q.feet = point(0, 2);
            let health = mob(&l, id).health;
            l.act(
                &mut w,
                &mut b,
                Aim {
                    feet: q.feet,
                    direction: [0., 0., -1.],
                    ..aim(0.)
                },
                true,
                Some(Command::Attack),
            );
            assert!(mob(&l, id).health < health);
        }
        if t == 212 {
            q.feet = point(-10, 0);
            reload(&mut l);
        }
        let mut players = [(&a, &p), (&b, &q)];
        if t % 2 == 0 {
            players.reverse();
        }
        l.tick_players(&mut w, players);
        assert_eq!(
            l.brains[&id].plan.focus,
            Some(brain::Focus::Player(a.owner))
        );
        if t >= 211 {
            assert_eq!(pose(&l, id) == MobSignal::Strike(0), t == 236);
        }
    }
    l.tick_actor(&mut w, &mut b, q.feet, false);
    l.tick_actor(&mut w, &mut a, p.feet, false);
    assert_eq!((a.vitals.health, b.vitals.health), (10, 20));

    l.tick_players(&mut w, [(&b, &q)]);
    assert_eq!(
        l.brains[&id].plan.focus,
        Some(brain::Focus::Player(b.owner))
    );
}

#[test]
fn a_creative_hit_does_not_provoke_a_warden_after_a_mode_change() {
    use crate::progress::Mode;
    let (mut l, mut w) = arena();
    let id = add(&mut l, Warden, 0, 0);
    let (a, p) = player(3, 10);
    let (mut b, q) = player(4, -10);
    b.mode = Mode::Creative;
    l.alarm(id, a.owner, p.feet);
    l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    l.alarm(id, b.owner, q.feet);
    l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
    assert_eq!(
        l.brains[&id].plan.focus,
        Some(brain::Focus::Player(a.owner))
    );
    reload(&mut l);
    b.mode = Mode::Survival;
    l.tick_players(&mut w, [(&b, &q)]);
    assert_eq!(l.brains[&id].plan.focus, None);
}

#[test]
fn a_warden_sonic_release_bypasses_cover_guard_and_armor_only_in_range() {
    for x in [14.99, 15.] {
        let (mut l, mut w) = arena();
        l.rules.difficulty = Difficulty::Normal;
        let id = add(&mut l, Warden, 0, 0);
        let (mut a, mut p) = player(7, 15);
        p.feet[0] = 0.5 + x;
        shield(&mut l, &mut w, &mut a, &p);
        a.gear.armor[1] = Some(Stack::one(311));
        cover(&mut w, Block::Stone);
        l.alarm(id, a.owner, p.feet);
        let mut shots = Vec::new();
        for t in 1..=351 {
            l.entities.iter_mut().find(|e| e.id == id).unwrap().at = point(0, 0);
            l.tick_players(&mut w, [(&a, &p)]);
            if t == 211 {
                reload(&mut l);
            }
            if pose(&l, id) == MobSignal::Strike(0) {
                shots.push(t);
                if shots.len() == 2 {
                    a.gear.absorb(
                        crate::alchemy::Dose {
                            effect: crate::alchemy::Effect::Resistance,
                            ticks: 100,
                            amplifier: 1,
                            splash: false,
                        },
                        true,
                    );
                    let mut chest = Stack::one(311);
                    let mut spells = chest.spells();
                    spells.add(0, 4);
                    chest.enchant(spells);
                    a.gear.armor[1] = Some(chest);
                }
                l.tick_actor(&mut w, &mut a, p.feet, false);
                assert_eq!(
                    a.vitals.exact_health(),
                    if shots.len() == 2 { 14. } else { 10. }
                );
                assert_eq!(a.pack.items.belt[0], Some(Stack::one(combat::SHIELD)));
                a.vitals = Default::default();
            }
        }
        if x < 15. {
            assert_eq!(shots, [236, 338]);
        } else {
            assert!(shots.is_empty());
        }
    }
}
#[test]
fn auras_observe_owner_and_range_and_expire_after_disconnect() {
    for (kind, period, len) in [(Warden, 120, 260), (ElderGuardian, 1200, 6000)] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, kind, 0, 0);
        let (a, p) = player(3, 6);
        let (mut b, q) = player(4, 7);
        b.mode = crate::progress::Mode::Creative;
        let duration = |l: &Life, owner| {
            if kind == Warden {
                l.darkness(owner)
            } else {
                l.mining_fatigue(owner)
            }
        };
        l.time = period - 1 - id % period;
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        reload(&mut l);
        assert_eq!(duration(&l, a.owner), len);
        assert_eq!(duration(&l, b.owner), 0);
        l.time += u64::from(len) - 1;
        l.tick_players(&mut w, [(&b, &q)]);
        assert!(l.afflictions.empty());
    }
}
#[test]
fn movement_angers_one_suspect_without_sensing_a_sneaking_bystander() {
    for sneak in [false, true] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Warden, 0, 0);
        let (a, mut p) = player(6, 10);
        let (b, q) = player(7, -10);
        p.sneaking = sneak;
        cover(&mut w, Block::Stone);
        for n in 1..=95 {
            p.feet[2] = 0.5 + if n % 2 == 0 { 0.15 } else { 0. };
            l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
            if n == 60 {
                reload(&mut l);
            }
        }
        assert_eq!(
            l.brains[&id].plan.focus,
            (!sneak).then_some(brain::Focus::Player(6))
        );
    }
}
#[test]
fn fatigue_accumulates_fractional_swings_and_affects_only_the_cursed_miner() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, ElderGuardian, -6, 0);
    let (mut a, p) = player(1, 0);
    let (mut b, _) = player(2, 0);
    l.time = 1199 - id % 1200;
    l.tick_players(&mut w, [(&a, &p)]);
    let target = Aim {
        feet: p.feet,
        hit: Some(([0, Y - 1, 0], [0, Y, 0])),
        ..aim(0.)
    };
    for _ in 0..40 {
        for actor in [&mut a, &mut b] {
            l.mine(&mut w, actor, target, None, None, &mut Outcome::default());
        }
    }
    assert!(a.progress > 0. && a.progress < b.progress * 0.05);
    assert_eq!(l.mining_fatigue(b.owner), 0);
    l.afflictions.clear(a.owner);
    assert_eq!(l.mining_fatigue(a.owner), 0);
}
#[test]
fn contact_on_extended_spikes_hurts_the_attacker() {
    let (mut l, mut w) = arena();
    let (mut a, p) = player(42, 1);
    l.rules.difficulty = Difficulty::Normal;
    add(&mut l, Guardian, 0, 0);
    l.tick_players(&mut w, [(&a, &p)]);
    assert!(l.attack(
        &mut w,
        Aim {
            feet: p.feet,
            ..aim(0.)
        },
        0,
        &mut a,
        0
    ));
    assert_eq!(a.vitals.health, 18);
}

fn jaws(e: &Entity) -> bool {
    matches!(
        e.body,
        Body::Shot {
            kind: ShotKind::Fangs,
            ..
        }
    )
}
#[test]
fn a_line_of_teeth_grows_from_the_locked_floor_without_homing_or_replaying() {
    let (mut l, mut w) = arena();
    l.rules.difficulty = Difficulty::Normal;
    let origin = point(0, 0);
    let (mut a, mut p) = player(77, 5);
    let (mut b, q) = player(78, 5);
    b.vitals.food = 15;
    l.waves.fangs(&w, l.time, origin, p.feet, None);
    l.waves(&[]);
    assert_eq!(l.entities.iter().filter(|e| jaws(e)).count(), 1);
    assert_eq!(
        l.entities.iter().find(|e| jaws(e)).unwrap().form,
        Form::Fangs { yaw: 64 }
    );
    p.feet[2] += 1.1;
    for t in 1..=40 {
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        if t == 4 || t == 10 {
            reload(&mut l);
        }
        if t == 15 {
            assert_eq!(l.entities.iter().filter(|e| jaws(e)).count(), 16);
        }
        l.tick_actor(&mut w, &mut b, q.feet, false);
        l.tick_actor(&mut w, &mut a, p.feet, false);
        assert_eq!(a.vitals.health, 20);
        assert_eq!(b.vitals.health, if t < 11 { 20 } else { 14 }, "t={t}");
        if t == 11 {
            let (mut c, _) = player(78, 5);
            l.tick_actor(&mut w, &mut c, q.feet, false);
            assert_eq!(c.vitals.health, 20);
        }
    }
    assert!(l.entities.iter().all(|e| !jaws(e)));
}
#[test]
fn close_rings_have_two_origins_in_time_and_require_a_floor() {
    let (mut l, w) = arena();
    l.waves.fangs(&w, l.time, point(0, 0), point(2, 0), None);
    l.waves(&[]);
    assert_eq!(l.entities.len(), 5);
    l.time += 3;
    l.waves(&[]);
    assert_eq!(l.entities.len(), 13);
    for e in &l.entities {
        let r = dist(e.at, point(0, 0)).sqrt();
        assert!((r - 1.5).abs() < 0.01 || (r - 2.5).abs() < 0.01);
    }
    let mut empty = Life::default();
    empty
        .waves
        .fangs(&w, 0, above(point(0, 0), 3.), above(point(2, 0), 3.), None);
    assert!(empty.waves.empty());
}
#[test]
fn an_evoker_calls_three_limited_helpers_then_casts_teeth_without_a_second_summon() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Evoker, 0, 0);
    let (a, p) = player(3, 6);
    let mut releases = Vec::new();
    for t in 1..=119 {
        l.entities.iter_mut().find(|e| e.id == id).unwrap().at = point(0, 0);
        l.tick_players(&mut w, [(&a, &p)]);
        if t == 17 || t == 112 {
            reload(&mut l);
        }
        if pose(&l, id) == MobSignal::Strike(0) {
            releases.push(t);
        }
        assert_eq!(
            l.entities
                .iter()
                .filter(|e| matches!(e.body, Body::Creature(Vex)))
                .count(),
            if t < 19 { 0 } else { 3 }
        );
    }
    assert_eq!(releases, [19, 119]);
    assert!(l.entities.iter().any(jaws));
    assert!(
        l.entities
            .iter()
            .filter(|e| matches!(e.body, Body::Creature(Vex)))
            .all(|e| l.brains[&e.id].summoned.is_some())
    );
}
#[test]
fn mirror_visibility_and_hard_blindness_precede_an_illusioners_first_arrow() {
    use crate::alchemy::Effect;
    for (difficulty, first) in [(Difficulty::Normal, 41), (Difficulty::Hard, 61)] {
        let (mut l, mut w) = arena();
        l.rules.difficulty = difficulty;
        let id = add(&mut l, Illusioner, 0, 0);
        let (a, p) = player(7, 6);
        let mut shots = Vec::new();
        for t in 1..=first + 40 {
            l.tick_players(&mut w, [(&a, &p)]);
            if t == 18 || t == first - 1 {
                reload(&mut l);
            }
            if t == 20 {
                assert!(l.alchemy.active(id, Effect::Invisibility).is_some());
            }
            if l.entities
                .iter()
                .any(|e| e.age == 0 && matches!(e.body, Body::Missile { arrow: true, .. }))
            {
                shots.push(t);
            }
        }
        assert_eq!(shots, [first, first + 40]);
        assert_eq!(l.blindness(7) > 0, difficulty == Difficulty::Hard);
        assert_eq!(l.blindness(8), 0);
        let (mut a, mut p) = (a, p);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        assert_eq!(a.sprinting(true, 1., false), difficulty != Difficulty::Hard);
        let aim = Aim {
            feet: p.feet,
            ..aim(0.)
        };
        a.pack.items.belt[0] = Some(Stack::one(335));
        l.act(&mut w, &mut a, aim, false, Some(Command::Eat));
        l.time += 31;
        l.act(&mut w, &mut a, aim, false, None);
        assert_eq!(l.blindness(7) > 0, difficulty == Difficulty::Hard);
        l.time += 1;
        l.act(&mut w, &mut a, aim, false, None);
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(325)));
        assert_eq!(l.blindness(7), 0);
        assert!(a.sprinting(true, 1., false));
    }
}
#[test]
fn pursuing_raiders_melee_and_flying_swords_obey_measured_reach() {
    for (kind, damage, first) in [(Vindicator, 13, 20_i32), (Ravager, 12, 20), (Vex, 9, 20)] {
        let (mut l, mut w) = arena();
        l.rules.difficulty = Difficulty::Normal;
        let id = add(&mut l, kind, 0, 0);
        let (mut a, p) = player(7, 6);
        let mut hits = Vec::new();
        for t in 1..=85 {
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_actor(&mut w, &mut a, p.feet, false);
            if t == 8 {
                reload(&mut l);
            }
            if a.vitals.health < 20 {
                hits.push(t);
                assert_eq!(20 - a.vitals.health, damage);
                assert_eq!(pose(&l, id), MobSignal::Strike(0));
                a.vitals = Default::default();
            }
        }
        assert!(
            !hits.is_empty() && (hits[0] - first).abs() <= 6,
            "{kind:?}: {hits:?}"
        );
        if kind == Ravager {
            assert_eq!(hits[1] - hits[0], 29);
        }
    }
}
#[test]
fn losing_a_caster_target_cancels_the_pending_release_even_on_the_last_tick() {
    for kind in [Evoker, Illusioner] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, kind, 0, 0);
        let (a, p) = player(42, 6);
        for _ in 1..19 {
            l.tick_players(&mut w, [(&a, &p)]);
        }
        cover(&mut w, Block::Stone);
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(l.entities.len(), 1);
        assert!(!matches!(
            pose(&l, id),
            MobSignal::Draw(_) | MobSignal::Strike(_)
        ));
        cover(&mut w, Block::Air);
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(pose(&l, id), MobSignal::Draw(0));
    }
}
#[test]
fn a_blocked_axe_disables_only_the_owner_and_a_stunned_beast_roars_once() {
    for kind in [Vindicator, Ravager] {
        let (mut l, mut w) = arena();
        l.rules.difficulty = Difficulty::Normal;
        let id = add(&mut l, kind, 0, 0);
        let (mut a, p) = player(42, 1);
        shield(&mut l, &mut w, &mut a, &p);
        l.time += 6;
        while mix(id ^ (l.time + 1)) & 1 == 1 {
            l.time += 1;
        }
        l.tick_players(&mut w, [(&a, &p)]);
        l.tick_actor(&mut w, &mut a, p.feet, false);
        assert!(a.pack.items.belt[0].unwrap().meta != 0);
        assert_eq!(a.vitals.health, 20);
        if kind == Vindicator {
            assert!(l.afflictions.disabled(42, l.time + 99));
            assert!(!l.afflictions.disabled(42, l.time + 100));
            assert!(!l.afflictions.disabled(43, l.time));
        } else {
            assert_eq!(l.brains[&id].ravager_recovery, Some(79));
            a.weapon = None;
            for t in 1..=49 {
                if t == 23 {
                    reload(&mut l);
                }
                l.tick_players(&mut w, [(&a, &p)]);
                l.tick_actor(&mut w, &mut a, p.feet, false);
                assert_eq!(a.vitals.health, if t == 49 { 14 } else { 20 });
            }
        }
    }
}

fn crown(l: &mut Life, x: i32) -> u64 {
    l.entity(point(x, 0), Body::Creature(Wither), Wither.max_hp());
    l.next_id
}

#[test]
fn a_crown_stays_invulnerable_until_a_single_seven_power_blast() {
    let (mut l, mut w) = arena();
    l.rules.difficulty = Difficulty::Normal;
    l.summon_wither(point(0, 0));
    let id = l.next_id;
    let (mut a, p) = player(41, 1);
    for t in 1..=221 {
        if matches!(t, 1 | 85 | 219) {
            let hp = mob(&l, id).health;
            assert!(l.attack(
                &mut w,
                Aim {
                    feet: p.feet,
                    ..aim(0.)
                },
                0,
                &mut a,
                0
            ));
            assert_eq!(mob(&l, id).health, hp);
            reload(&mut l);
        }
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(mob(&l, id).form.spawn_ticks(), 220_u8.saturating_sub(t));
        assert_eq!(
            l.blasts().iter().filter(|b| b.power == 7.).count(),
            usize::from(t == 220)
        );
        if t <= 220 {
            assert_eq!(mob(&l, id).at, point(0, 0));
            assert!(
                !l.entities
                    .iter()
                    .any(|e| matches!(e.body, Body::Shot { .. }))
            );
        }
    }
    assert_eq!(mob(&l, id).health, 300);
}
#[test]
fn each_head_reloads_on_its_own_clock_and_lost_sight_restarts_the_center() {
    for cancel in [false, true] {
        let (mut l, mut w) = arena();
        let id = crown(&mut l, 0);
        let (a, p) = player(43, 10);
        let mut launches = [vec![], vec![], vec![]];
        for t in 1..=101 {
            if cancel && t == 41 {
                cover(&mut w, Block::Stone);
            }
            if cancel && t == 42 {
                cover(&mut w, Block::Air);
            }
            if t == 36 || t == 75 {
                reload(&mut l);
            }
            l.entities.iter_mut().find(|e| e.id == id).unwrap().at = point(0, 0);
            l.tick_players(&mut w, [(&a, &p)]);
            for e in &l.entities {
                if let Body::Shot {
                    kind: ShotKind::Skull | ShotKind::BlueSkull,
                    velocity,
                } = e.body
                {
                    assert!((dist(velocity, [0.; 3]) - 0.01).abs() < 0.0001);
                    let side = if e.at[2] < -0.5 {
                        0
                    } else if e.at[2] > 1.5 {
                        2
                    } else {
                        1
                    };
                    assert!(
                        (e.at[1] - point(0, 0)[1] - if side == 1 { 3. } else { 2.2 }).abs() < 0.01
                    );
                    launches[side].push(t);
                }
            }
            l.entities.retain(|e| e.id == id);
        }
        assert_eq!(launches[1], if cancel { vec![82] } else { vec![41, 81] });
        for side in [0, 2] {
            let times = &launches[side];
            assert!(
                (11..=20).contains(&times[0]) && (40..=59).contains(&(times[1] - times[0])),
                "{launches:?}"
            );
        }
    }
}
#[test]
fn outside_forty_or_a_hidden_undead_or_creative_target_never_charges_the_center() {
    for case in 0..5 {
        let (mut l, mut w) = arena();
        let id = crown(&mut l, 0);
        let (mut a, mut p) = player(42, 40);
        for x in 25..=41 {
            for y in Y..=Y + 5 {
                w.set(x, y, 0, Block::Air);
            }
        }
        match case {
            1 => p.feet[0] += 0.05,
            2 => cover(&mut w, Block::Glass),
            3 => a.mode = crate::progress::Mode::Creative,
            4 => {
                a.mode = crate::progress::Mode::Creative;
                add(&mut l, WitherSkeleton, 4, 0);
            }
            _ => {}
        }
        for _ in 1..=41 {
            l.entities.iter_mut().find(|e| e.id == id).unwrap().at = point(0, 0);
            l.tick_players(&mut w, [(&a, &p)]);
        }
        assert_eq!(
            l.entities
                .iter()
                .any(|e| matches!(e.body, Body::Shot { .. })),
            case == 0,
            "case={case}"
        );
    }
}
#[test]
fn a_skull_cannot_hit_its_direct_defender_twice_through_its_own_blast() {
    for (diff, hp, duration) in [
        (Difficulty::Easy, 15, 0),
        (Difficulty::Normal, 12, 200),
        (Difficulty::Hard, 8, 800),
    ] {
        for guard in [false, true] {
            let (mut l, mut w) = arena();
            l.rules.difficulty = diff;
            let id = crown(&mut l, 0);
            let (mut a, p) = player(20, 3);
            let (mut b, q) = player(21, 7);
            if guard {
                shield(&mut l, &mut w, &mut a, &p);
                l.time += 6;
            }
            l.resolve_actions(
                &mut w,
                vec![Action::Shot(
                    above(point(0, 0), 1.2),
                    [5., 0., 0.],
                    ShotKind::Skull,
                    id,
                )],
            );
            reload(&mut l);
            l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
            assert_eq!(l.blasts().len(), 1);
            l.tick_actor(&mut w, &mut b, q.feet, false);
            l.tick_actor(&mut w, &mut a, p.feet, false);
            assert_eq!(a.vitals.health, if guard { 20 } else { hp });
            assert_eq!(b.vitals.health, 20);
            reload(&mut l);
            let pulses = (1..=801)
                .filter(|&t| l.flowers.tick_player(20, l.time + t, false, true))
                .collect::<Vec<_>>();
            assert_eq!(
                pulses,
                if guard {
                    vec![]
                } else {
                    (1..duration).step_by(20).collect::<Vec<_>>()
                }
            );
        }
    }
}
#[test]
fn mounted_armor_sheds_arrows_until_health_recovers_above_half() {
    for hp in [150, 151] {
        let (mut l, mut w) = arena();
        let id = crown(&mut l, 3);
        l.entities[0].health = hp;
        let shooter = add(&mut l, IronGolem, 0, 0);
        l.resolve_actions(
            &mut w,
            vec![Action::Missile(
                above(point(0, 0), 1.),
                [5., 0., 0.],
                true,
                shooter,
            )],
        );
        let (a, p) = player(42, 8);
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(mob(&l, id).health < hp, hp > 150);
    }
}

#[test]
fn a_lethal_direct_skull_heals_the_shooter_and_only_blue_skulls_crack_obsidian() {
    for (kind, victim) in [
        (ShotKind::Skull, true),
        (ShotKind::Skull, false),
        (ShotKind::BlueSkull, false),
    ] {
        let (mut l, mut w) = arena();
        let id = crown(&mut l, 0);
        l.entities[0].health = 200;
        if victim {
            l.entity(point(3, 0), Body::Creature(Cow), 1);
        } else {
            w.set(3, Y + 1, 0, Block::Obsidian);
            w.set(3, Y + 2, 0, Block::Bedrock);
        }
        l.resolve_actions(
            &mut w,
            vec![Action::Shot(above(point(0, 0), 1.), [5., 0., 0.], kind, id)],
        );
        let (a, p) = player(53, 9);
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(mob(&l, id).health, if victim { 205 } else { 200 });
        assert_eq!(l.blasts().len(), 1);
        if victim {
            assert!(
                !l.entities
                    .iter()
                    .any(|e| matches!(e.body, Body::Creature(Cow)))
            );
        } else {
            assert_eq!(
                at(&mut w, [3, Y + 1, 0]) == Block::Air,
                kind == ShotKind::BlueSkull
            );
            assert_eq!(at(&mut w, [3, Y + 2, 0]), Block::Bedrock);
        }
    }
}
