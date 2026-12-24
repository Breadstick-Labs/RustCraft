use super::*;
use crate::alchemy::{Delivery, Effect, Formula, Grade, Kind};
use Creature::*;

fn reload(l: &mut Life) {
    *l = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
}
fn caster(l: &mut Life, kind: Creature) -> u64 {
    l.entity(point(0, 0), Body::Creature(kind), kind.max_hp());
    l.next_id
}
fn pose(l: &Life, id: u64) -> MobSignal {
    l.visible(point(0, 0))
        .into_iter()
        .find(|e| e.id == id)
        .unwrap()
        .mob_signal()
}

#[test]
fn a_crossbow_needs_a_lock_load_and_hold_before_a_single_live_release() {
    for (kind, start) in [(Pillager, 5), (Piglin, 2)] {
        let (mut l, mut w) = arena();
        let id = caster(&mut l, kind);
        let (a, p) = player(17, 6);
        let mut releases = Vec::new();
        for t in 1..=135 {
            l.tick_players(&mut w, [(&a, &p)]);
            let signal = pose(&l, id);
            if t == start {
                assert_eq!(signal, MobSignal::Draw(0));
            }
            if t == start + 25 {
                assert_eq!(signal, MobSignal::Draw(20));
            }
            if matches!(t, 19 | 36) {
                reload(&mut l);
            }
            if signal == MobSignal::Strike(0) {
                releases.push(t);
                assert_eq!(
                    l.entities
                        .iter()
                        .filter(
                            |e| e.age == 0 && matches!(e.body, Body::Missile { arrow: true, .. })
                        )
                        .count(),
                    1
                );
            }
        }
        assert_eq!(releases.len(), 2, "{kind:?}: {releases:?}");
        assert!((start + 45..=start + 64).contains(&releases[0]));
        assert!((46..=65).contains(&(releases[1] - releases[0])));
    }
}

#[test]
fn cover_preserves_only_a_pillagers_loaded_crossbow_and_never_transfers_it() {
    for (kind, reassign) in [(Pillager, false), (Pillager, true), (Piglin, false)] {
        let (mut l, mut w) = arena();
        let id = caster(&mut l, kind);
        let (mut a, p) = player(17, 6);
        for _ in 0..35 {
            l.tick_players(&mut w, [(&a, &p)]);
        }
        assert_eq!(pose(&l, id), MobSignal::Draw(20));
        for y in Y..=Y + 4 {
            for z in -6..=6 {
                w.set(2, y, z, Block::Stone);
            }
        }
        for _ in 0..36 {
            l.tick_players(&mut w, [(&a, &p)]);
            assert!(!matches!(pose(&l, id), MobSignal::Strike(_)));
        }
        reload(&mut l);
        if reassign {
            a.owner += 1;
        }
        for y in Y..=Y + 4 {
            for z in -6..=6 {
                w.set(2, y, z, Block::Air);
            }
        }
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(
            pose(&l, id) == MobSignal::Strike(0),
            kind == Pillager && !reassign
        );
    }
}

#[test]
fn gold_and_disguise_affect_initial_piglin_attention_but_not_brutes_or_retaliation() {
    for (kind, item, d, provoked, alert) in [
        (Piglin, 314, 6, false, false),
        (Piglin, 314, 6, true, true),
        (Piglin, 4322, 8, false, true),
        (Piglin, 4322, 9, false, false),
        (PiglinBrute, 314, 12, false, true),
        (PiglinBrute, 4322, 6, false, true),
        (PiglinBrute, 4322, 7, false, false),
        (PiglinBrute, 314, 13, false, false),
    ] {
        let (mut l, mut w) = arena();
        let id = caster(&mut l, kind);
        let (mut a, p) = player(1, d);
        a.gear.armor[0] = Some(Stack::one(item));
        if provoked {
            let mut b = Brain::new(mob(&l, id).collision_body().unwrap(), 0);
            b.alarm = Some(brain::Alarm {
                owner: a.owner,
                origin: p.feet,
                until: 120,
            });
            l.brains.insert(id, b);
        }
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(
            l.brains[&id].plan.focus.is_some(),
            alert,
            "{kind:?} {d} {item}"
        );
    }
}

#[test]
fn casters_wind_up_and_release_with_cadence_and_server_owned_trajectories() {
    for (kind, expected, shot) in [
        (Ghast, &[20, 80][..], ShotKind::Fireball),
        (Blaze, &[61, 67, 73], ShotKind::SmallFireball),
        (Witch, &[61, 121], ShotKind::Potion),
        (Breeze, &[31, 67, 103], ShotKind::WindCharge),
    ] {
        let (mut l, mut w) = arena();
        let id = caster(&mut l, kind);
        let (a, p) = player(13, 6);
        let mut shots = Vec::new();
        for t in 1..=121 {
            let e = l.entities.iter_mut().find(|e| e.id == id).unwrap();
            e.at = point(0, 0);
            l.tick_players(&mut w, [(&a, &p)]);
            if t == 17 || t == 64 {
                reload(&mut l);
            }
            if let Some(e) = l
                .entities
                .iter()
                .find(|e| e.age == 0 && matches!(e.body,Body::Shot{kind,..}if kind==shot))
            {
                assert_eq!(pose(&l, id), MobSignal::Strike(0));
                let (v, _) = e.projectile_sample().unwrap();
                match kind {
                    Blaze => assert!(v[1].abs() < 0.001),
                    Ghast => {
                        assert!((e.at[0] - 4.5).abs() < 0.001 && (v[1] + 0.06247).abs() < 0.001)
                    }
                    Breeze => assert!((0.65..0.76).contains(&v[0])),
                    Witch => {
                        let view = l.visible(point(0, 0));
                        let elixirs = l.elixir_view(point(0, 0), &view, &a, []);
                        assert!(elixirs.valid(&view, 0, l.time));
                        let s = elixirs.projectile(e.id).unwrap();
                        assert_eq!(
                            Formula::read(s),
                            Some((
                                Formula::find(Kind::Poison, Grade::Base).unwrap(),
                                Delivery::Splash
                            ))
                        );
                    }
                    _ => unreachable!(),
                }
                shots.push(t);
            }
        }
        assert_eq!(shots, expected, "{kind:?}");
    }
}

#[test]
fn a_witch_finishes_her_own_drink_once_even_if_a_release_overlaps() {
    let (mut l, mut w) = arena();
    let id = caster(&mut l, Witch);
    ticks(&mut l, &mut w, point(6, 0), 61);
    assert_eq!(pose(&l, id), MobSignal::Strike(0));
    let start = l.time;
    l.brains.get_mut(&id).unwrap().drink = Some((
        0,
        Formula::find(Kind::Healing, Grade::Base).unwrap().index(),
    ));
    l.entities.iter_mut().find(|e| e.id == id).unwrap().health -= 4;
    ticks(&mut l, &mut w, point(6, 0), 7);
    assert_eq!(pose(&l, id), MobSignal::Strike(7));
    reload(&mut l);
    ticks(&mut l, &mut w, point(6, 0), 1);
    assert_eq!(pose(&l, id), MobSignal::Drink(8));
    ticks(&mut l, &mut w, point(6, 0), 24);
    assert_eq!(pose(&l, id), MobSignal::Drink(31));
    assert_eq!(mob(&l, id).health, Witch.max_hp() - 4);
    l.tick(&mut w, &[point(6, 0)]);
    assert_eq!(l.time, start + 33);
    assert_eq!(mob(&l, id).health, Witch.max_hp());
    assert_eq!(l.brains[&id].drink, None);
}

#[test]
fn a_magic_shot_hits_the_first_body_only_or_stops_at_cover() {
    for kind in [ShotKind::SmallFireball, ShotKind::WindCharge] {
        for wall in [false, true] {
            let (mut l, mut w) = arena();
            l.rules.difficulty = Difficulty::Normal;
            let (mut a, mut p) = player(20, 2);
            let (mut b, mut q) = player(10, 4);
            if wall {
                w.set(1, Y + 1, 0, Block::Stone);
            }
            let id = caster(
                &mut l,
                if kind == ShotKind::SmallFireball {
                    Blaze
                } else {
                    Breeze
                },
            );
            l.resolve_actions(
                &mut w,
                vec![Action::Shot(
                    above(point(0, 0), 1.2),
                    [5., 0., 0.],
                    kind,
                    id,
                )],
            );
            reload(&mut l);
            l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
            l.tick_avatar(&mut w, &mut b, &mut q, false);
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            assert_eq!(
                a.vitals.health,
                if wall {
                    20
                } else if kind == ShotKind::SmallFireball {
                    15
                } else {
                    19
                }
            );
            assert_eq!(
                a.vitals.fire_ticks > 0,
                !wall && kind == ShotKind::SmallFireball
            );
            assert_eq!(b.vitals.health, 20);
        }
    }
}

#[test]
fn a_saved_witch_bottle_splashes_neighbors_once_and_preserves_pvp_rules() {
    let (mut l, mut w) = arena();
    l.rules.pvp = false;
    let (mut a, mut p) = player(20, 4);
    let (mut b, mut q) = player(10, 5);
    let id = caster(&mut l, Witch);
    let stack = Formula::find(Kind::Slowness, Grade::Base)
        .unwrap()
        .stack(Delivery::Splash);
    l.resolve_actions(
        &mut w,
        vec![Action::Potion(
            above(point(0, 0), 1.2),
            [6., 0., 0.],
            stack,
            id,
        )],
    );
    reload(&mut l);
    l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
    l.tick_avatar(&mut w, &mut b, &mut q, false);
    l.tick_avatar(&mut w, &mut a, &mut p, false);
    assert!(l.alchemy.payloads.is_empty());
    assert_eq!(a.gear.active(Effect::Slowness), Some(0));
    assert_eq!(b.gear.active(Effect::Slowness), Some(0));
    assert_eq!(l.impacts.iter().filter(|hit| hit.item == 373).count(), 1);
    l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
    assert!(!l.impacts.iter().any(|hit| hit.item == 373));
}
