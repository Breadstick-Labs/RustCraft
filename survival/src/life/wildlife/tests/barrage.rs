use super::*;
use crate::alchemy::{Delivery, Effect, Formula, Grade, Kind};
use Creature::*;

mod breeze;
mod crossbow;
mod fireballs;
mod witch;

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
        let delay = if kind == Pillager { 46 } else { 45 };
        assert!((start + delay..=start + delay + 19).contains(&releases[0]));
        assert!((delay + 1..=delay + 20).contains(&(releases[1] - releases[0])));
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
fn a_blaze_shot_spares_only_the_fire_resistant_armor_pieces() {
    let (mut l, mut w) = arena();
    l.rules.difficulty = Difficulty::Normal;
    let (mut a, mut p) = player(20, 2);
    a.gear.armor = [668, 311, 670, 313].map(|id| Some(Stack::one(id)));
    let id = caster(&mut l, Blaze);
    l.resolve_actions(
        &mut w,
        vec![Action::Shot(
            above(point(0, 0), 1.2),
            [5., 0., 0.],
            ShotKind::SmallFireball,
            id,
        )],
    );
    reload(&mut l);
    l.tick_players(&mut w, [(&a, &p)]);
    l.tick_avatar(&mut w, &mut a, &mut p, false);
    assert_eq!(a.vitals.health, 19);
    assert!(a.vitals.fire_ticks > 0);
    assert_eq!(a.gear.armor.map(|s| s.unwrap().damage()), [0, 1, 0, 1]);
}

#[test]
fn a_fireball_uses_both_enchantments_while_arrows_and_lava_use_one() {
    // The equipment first reduces the incoming hit to 8 HP. Each relevant
    // level-IV enchantment then discounts 32% of that amount.
    for (source, expected) in [
        (None, 17.12_f32),
        (Some(4), 14.56),
        (Some(1), 14.56),
        (Some(0), 12.),
    ] {
        let (mut a, _) = player(20, 2);
        a.gear.armor = [310, 311, 312, 313].map(|id| Some(Stack::one(id)));
        for (slot, spell) in [(0, 1), (1, 4)] {
            let piece = a.gear.armor[slot].as_mut().unwrap();
            let mut spells = piece.spells();
            spells.add(spell, 4);
            piece.enchant(spells);
            assert!(piece.valid());
        }
        if let Some(source) = source {
            a.hurt(20, source, true);
        } else {
            a.fireball_hit(20);
        }
        assert!(
            (a.vitals.exact_health() - expected).abs() < 1e-5,
            "{source:?}"
        );
        assert_eq!(a.vitals.health, expected.ceil() as u8, "{source:?}");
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

#[test]
fn a_breeze_returns_arrows_to_the_archer_but_does_not_enable_pvp() {
    for pvp in [false, true] {
        let (mut l, mut w) = arena();
        l.rules.pvp = pvp;
        let id = add(&mut l, Breeze, 4, 0);
        let (mut a, mut p) = player(17, 0);
        let (mut b, mut q) = player(21, 2);
        let arrow = l.launch_projectile(above(point(0, 0), 1.5), [5., 0., 0.], 262, Some(a.owner));
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(mob(&l, id).health, 20);
        assert_eq!(l.arrow_flights[&arrow].bounced, Some(id));
        assert!((mob(&l, arrow).projectile_sample().unwrap().0[0] + 2.475).abs() < 1e-4);
        reload(&mut l);
        for _ in 0..2 {
            l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            l.tick_avatar(&mut w, &mut b, &mut q, false);
        }
        assert_eq!(a.vitals.health < 20, !pvp);
        assert_eq!(b.vitals.health < 20, pvp);
    }
}

#[test]
fn reflected_bolts_retain_their_payload_and_can_hit_the_original_creature() {
    for potion in [false, true] {
        let (mut l, mut w) = arena();
        let source = caster(&mut l, if potion { Witch } else { Bogged });
        let breeze = add(&mut l, Breeze, 4, 0);
        let at = above(point(0, 0), 1.2);
        let v = [5., 0., 0.];
        let action = if potion {
            let s = Formula::find(Kind::Slowness, Grade::Base)
                .unwrap()
                .stack(Delivery::Splash);
            Action::Potion(at, v, s, source)
        } else {
            Action::Missile(at, v, true, source)
        };
        l.resolve_actions(&mut w, vec![action]);
        let id = l.next_id;
        ticks(&mut l, &mut w, point(-6, 0), 1);
        assert_eq!(l.arrow_flights[&id].bounced, Some(breeze));
        assert_eq!(l.alchemy.payloads.contains_key(&id), potion);
        assert!(l.impacts.is_empty());
        assert!((mob(&l, id).projectile_sample().unwrap().0[0] + 2.475).abs() < 1e-4);
        reload(&mut l);
        ticks(&mut l, &mut w, point(-6, 0), 2);
        assert_eq!(mob(&l, breeze).health, 20);
        assert!(!l.arrow_flights.contains_key(&id));
        assert!(!l.alchemy.payloads.contains_key(&id));
        if potion {
            assert_eq!(l.impacts.iter().filter(|i| i.item == 373).count(), 1);
        } else {
            assert!(mob(&l, source).health < Bogged.max_hp());
        }
    }
}

#[test]
fn cover_reverses_ghast_charging_but_keeps_blaze_heat_without_firing_blind() {
    for (kind, until, expected) in [(Ghast, 49, 69), (Blaze, 49, 61), (Blaze, 65, 66)] {
        let (mut l, mut w) = arena();
        let id = caster(&mut l, kind);
        let (a, p) = player(10, 6);
        for t in 1..=expected {
            if t == 17 || t == until + 1 {
                for y in Y..Y + 6 {
                    w.set(3, y, 0, if t == 17 { Block::Stone } else { Block::Air });
                }
            }
            l.entities.iter_mut().find(|e| e.id == id).unwrap().at = point(0, 0);
            l.tick_players(&mut w, [(&a, &p)]);
            if t == 45 {
                reload(&mut l);
            }
            assert_eq!(
                pose(&l, id) == MobSignal::Strike(0),
                t == expected,
                "{kind:?} at {t}"
            );
        }
    }
}

#[test]
fn a_breeze_needs_a_safe_landing_and_counts_grounded_ticks_before_casting() {
    for blocked in [false, true] {
        let (mut l, mut w) = arena();
        let id = caster(&mut l, Breeze);
        let (a, p) = player(17, 6);
        if blocked {
            for x in -3..=16 {
                for z in -10..=10 {
                    w.set(x, Y + 2, z, Block::Stone);
                }
            }
        }
        let mut peak = 0.0_f32;
        let mut release = None;
        for t in 1..=52 {
            l.tick_players(&mut w, [(&a, &p)]);
            peak = peak.max(mob(&l, id).at[1] - Y as f32);
            if t == 19 {
                reload(&mut l);
            }
            if pose(&l, id) == MobSignal::Strike(0) {
                release = Some(t);
                break;
            }
        }
        if blocked {
            assert_eq!(peak, 0.);
        } else {
            assert!((2.5..2.7).contains(&peak));
        }
        assert_eq!(release, Some(if blocked { 31 } else { 47 }));
    }
}

#[test]
fn a_guided_hit_belongs_to_the_first_body_for_one_live_defender_turn_only() {
    for stale in [false, true] {
        let (mut l, mut w) = arena();
        l.rules.difficulty = Difficulty::Normal;
        let (mut a, mut p) = player(11, 3);
        let (mut b, mut q) = player(21, 6);
        l.launch_bullet(above(point(3, 0), 0.9), Observer::new(&b, &q));
        let id = l.next_id;
        l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
        assert_eq!(l.arrow_flights[&id].pending, Some((l.time, a.owner)));
        if stale {
            reload(&mut l);
        }
        l.tick_avatar(&mut w, &mut b, &mut q, false);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        assert_eq!(b.vitals.health, 20);
        assert_eq!(a.vitals.health, if stale { 20 } else { 16 });
        assert_eq!(a.gear.active(Effect::Levitation).is_some(), !stale);
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        assert!(!l.arrow_flights.contains_key(&id));
        assert!(!l.entities.iter().any(|e| e.id == id));
    }
}
