use super::*;

// Eight nearby Vexes rule out a summon at admission. Keep only the
// caster and the real line of 16 eruptions for the impact probes.
fn cast() -> (Life, World, u64, Point) {
    let (mut l, mut w) = arena();
    l.rules.difficulty = Difficulty::Normal;
    let caster = add(&mut l, Evoker, 0, 0);
    let (a, p) = player(72, 5);
    for _ in 0..8 {
        add(&mut l, Vex, -8, 0);
    }
    l.tick_players(&mut w, [(&a, &p)]);
    l.entities.retain(|e| e.id == caster);
    for _ in 2..=18 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    reload(&mut l);
    l.tick_players(&mut w, [(&a, &p)]);
    let at = l.entities.iter().find(|e| jaws(e)).unwrap().at;
    assert!((at[0] - 1.75).abs() < 0.001);
    (l, w, caster, at)
}

// Hold living test subjects still while advancing released teeth.
fn advance(l: &mut Life, observers: &[Observer]) {
    l.time += 1;
    for e in l.entities.iter_mut().filter(|e| jaws(e)) {
        e.age += 1;
    }
    l.waves(observers);
}

fn helper(l: &mut Life, at: Point, owner: u64) -> u64 {
    l.entity(at, Body::Creature(Vex), 14);
    let id = l.next_id;
    let mut brain = Brain::new(
        Mob {
            id,
            ..Mob::unowned(Vex, at, false)
        },
        l.time,
    );
    brain.bind_vex(owner, 600);
    l.brains.insert(id, brain);
    id
}

#[test]
fn a_fang_recognizes_illagers_and_their_helpers_only_while_the_owner_is_present() {
    for gone in [false, true] {
        let (mut l, _, caster, at) = cast();
        let other = add(&mut l, Evoker, -4, 0);
        let own = helper(&mut l, at, caster);
        let ally = helper(&mut l, at, other);
        let removed = add(&mut l, Evoker, -10, 0);
        let lost = helper(&mut l, at, removed);
        l.entities.retain(|e| e.id != removed);
        let mut targets = Vec::new();
        for kind in [
            Vex, Ravager, Witch, Cow, Zombie, Pillager, Evoker, Vindicator, Illusioner,
        ] {
            l.entity(at, Body::Creature(kind), 20);
            targets.push((kind, l.next_id));
        }
        for t in 1..=8 {
            if t == 3 && gone {
                l.entities.retain(|e| e.id != caster);
            }
            if t == 8 {
                reload(&mut l);
            }
            advance(&mut l, &[]);
            if t < 8 {
                assert!(targets.iter().all(|(_, id)| mob(&l, *id).health == 20));
            }
        }
        for (kind, id) in targets {
            let expected = match kind {
                Witch => 20, // The first bite costs 0.90 HP.
                Pillager | Evoker | Vindicator | Illusioner if !gone => 20,
                _ => 14,
            };
            assert_eq!(mob(&l, id).health, expected, "{kind:?} gone={gone}");
        }
        for id in [own, ally] {
            assert_eq!(mob(&l, id).health, if gone { 8 } else { 14 });
        }
        assert_eq!(mob(&l, lost).health, 8);
    }
}

#[test]
fn a_fang_needs_at_least_ten_prior_hundredths_to_finish_a_witch_at_one_hp() {
    for (owed, remaining) in [(9, 1), (10, 0)] {
        let (mut l, _, _, at) = cast();
        l.entity(at, Body::Creature(Witch), 1);
        let id = l.next_id;
        for _ in 0..7 {
            advance(&mut l, &[]);
        }
        let mut saved = serde_json::to_value(l).unwrap();
        saved["alchemy"]["witch_damage"][id.to_string()] = owed.into();
        saved["alchemy"] = serde_json::json!(["projectile_contents", saved["alchemy"]]);
        let mut l: Life = serde_json::from_value(saved).unwrap();
        advance(&mut l, &[]);
        assert_eq!(mob(&l, id).health, remaining);
    }
}

#[test]
fn witches_carry_fang_damage_between_casts_after_resistance() {
    use crate::alchemy::{Dose, Effect};

    for (amplifier, spent) in [(None, 90), (Some(0), 72), (Some(2), 36), (Some(4), 0)] {
        let (mut l, _, _, at) = cast();
        l.entity(at, Body::Creature(Witch), 20);
        let id = l.next_id;
        if let Some(amplifier) = amplifier {
            l.alchemy.absorb(
                id,
                Dose {
                    effect: Effect::Resistance,
                    ticks: 200,
                    amplifier,
                    splash: false,
                },
                true,
            );
        }
        l.alchemy
            .record_injury(l.entities.last().unwrap(), Some(l.time));
        for count in 1..=2 {
            if count == 2 {
                // A second eruption at the same spot, outside hit recovery.
                for _ in 0..4 {
                    advance(&mut l, &[]);
                }
                l.entity(
                    at,
                    Body::Shot {
                        kind: ShotKind::Fangs,
                        velocity: [0.; 3],
                    },
                    1,
                );
            }
            for _ in 0..7 {
                advance(&mut l, &[]);
            }
            reload(&mut l);
            advance(&mut l, &[]);
            let total = spent * count;
            assert_eq!(mob(&l, id).health, 20 - total / 100);
            let saved = serde_json::to_value(&l).unwrap();
            let fraction = &saved["alchemy"][1]["witch_damage"][id.to_string()];
            assert_eq!(fraction.as_u64().unwrap_or(0), u64::from(total % 100));
            assert_eq!(l.alchemy.recent_fire(id, l.time), spent == 0);
        }
    }
}

#[test]
fn two_players_share_one_eruption_without_sharing_armor_guard_or_invulnerability() {
    for (difficulty, damage) in [
        (Difficulty::Easy, 4),
        (Difficulty::Normal, 6),
        (Difficulty::Hard, 9),
    ] {
        for gone in [false, true] {
            let (mut l, mut w, caster, _) = cast();
            l.rules.difficulty = difficulty;
            let (mut a, p) = player(72, 5);
            let (mut b, q) = player(73, 5);
            a.gear.armor[1] = Some(Stack::one(311));
            shield(&mut l, &mut w, &mut a, &p);
            a.vitals.food = 15;
            b.vitals.food = 15;
            for t in 1..=12 {
                if t == 2 && gone {
                    l.entities.retain(|e| e.id != caster);
                }
                if matches!(t, 3 | 11) {
                    reload(&mut l);
                }
                l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
                if t == 11 {
                    b.hurt(10, 0, false);
                }
                l.tick_actor(&mut w, &mut b, q.feet, false);
                l.tick_actor(&mut w, &mut a, p.feet, false);
                let hit = if gone { 6 } else { damage };
                assert_eq!(
                    a.vitals.health,
                    if t < 11 { 20 } else { 20 - hit },
                    "{difficulty:?} gone={gone} at {t}"
                );
                assert_eq!(b.vitals.health, if t < 11 { 20 } else { 10 });
                assert_eq!(a.gear.armor[1], Some(Stack::one(311)));
                assert_eq!(a.pack.items.belt[0], Some(Stack::one(combat::SHIELD)));
            }
        }
    }
}

#[test]
fn a_simultaneous_roar_keeps_its_shove_but_cannot_shield_a_fang() {
    for (difficulty, roar) in [
        (Difficulty::Easy, 4),
        (Difficulty::Normal, 6),
        (Difficulty::Hard, 9),
    ] {
        for gone in [false, true] {
            let (mut l, mut w, caster, at) = cast();
            l.rules.difficulty = difficulty;
            if gone {
                l.entities.retain(|e| e.id != caster);
            }
            let (mut a, mut p) = player(73, 1);
            let (mut b, mut q) = player(74, 1);
            p.feet = at;
            q.feet = at;
            p.yaw = -std::f32::consts::FRAC_PI_2;
            shield(&mut l, &mut w, &mut a, &p);
            for t in 1..=8 {
                if t == 7 {
                    l.entity([at[0] - 4., at[1], at[2]], Body::Creature(Ravager), 100);
                }
                if t == 8 {
                    let beast = l
                        .entities
                        .iter_mut()
                        .find(|e| matches!(e.body, Body::Creature(Ravager)))
                        .unwrap();
                    beast.at[0] = at[0] - 4.;
                    l.brains.get_mut(&beast.id).unwrap().ravager_recovery = Some(31);
                    reload(&mut l);
                }
                l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
                l.tick_avatar(&mut w, &mut b, &mut q, false);
                l.tick_avatar(&mut w, &mut a, &mut p, false);
                if t < 8 {
                    assert_eq!((a.vitals.health, b.vitals.health), (20, 20));
                }
            }
            let fang = if gone { 6 } else { roar };
            assert_eq!(
                (a.vitals.health, b.vitals.health),
                (20 - fang, 20 - roar.max(fang)),
                "{difficulty:?} gone={gone}"
            );
            assert_eq!(a.pack.items.belt[0].unwrap().meta, u64::from(roar + 1));
            for player in [&p, &q] {
                assert_eq!(player.launch_velocity(), Some([20., 4., 0.]));
            }
            p.reconcile_launch(None);
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            assert_eq!(p.launch_velocity(), None);
            assert_eq!(a.pack.items.belt[0].unwrap().meta, u64::from(roar + 1));
        }
    }
}

#[test]
fn a_fallen_caster_remains_until_the_last_defeat_frame_even_across_reload() {
    let (mut l, mut w, caster, first) = cast();
    l.rules.difficulty = Difficulty::Hard;
    let i = l.entities.iter().position(|e| e.id == caster).unwrap();
    let mut e = l.entities.swap_remove(i);
    e.health = 0;
    l.finish_creature(&mut w, e, 0);
    for t in 1..=23 {
        if matches!(t, 1 | 19 | 20 | 23) {
            reload(&mut l);
        }
        let (mut a, mut p) = player(t, 1);
        p.feet = [first[0] + 1.25 * (t as f32 - 8.), first[1], first[2]];
        l.entity(p.feet, Body::Creature(Vindicator), 20);
        let id = l.next_id;
        advance(&mut l, &[Observer::new(&a, &p)]);
        l.waves.touch(&mut a, p.feet, l.time, l.rules.difficulty);
        let damage = match t {
            1..=7 => 0,
            8..=19 => 9,
            _ => 6,
        };
        assert_eq!(a.vitals.health, 20 - damage, "player t{t}");
        assert_eq!(
            mob(&l, id).health,
            if t < 20 { 20 } else { 14 },
            "Vindicator t{t}"
        );
    }
    assert!(l.waves.empty());
}

#[test]
fn only_overlapping_active_bodies_can_be_hit_on_the_eighth_step() {
    let (mut l, _, _, at) = cast();
    for _ in 1..8 {
        advance(&mut l, &[]);
    }
    let mut visitors = Vec::new();
    for (dx, dy, hit) in [
        (0.749, 0., true),
        (0.75, 0., true),
        (0.751, 0., false),
        (0., -1.801, false),
        (0., -1.8, false),
        (0., -1.799, true),
        (0., 0.799, true),
        (0., 0.8, true),
        (0., 0.801, false),
    ] {
        let (a, mut p) = player(visitors.len() as u64 + 1, 0);
        p.feet = [at[0] + dx, at[1] + dy, at[2] + dx];
        visitors.push((a, p, hit));
    }
    let mut observers: Vec<_> = visitors
        .iter()
        .map(|(a, p, _)| Observer::new(a, p))
        .collect();
    for id in 100..=102 {
        let (mut a, mut p) = player(id, 0);
        p.feet = at;
        if id == 100 {
            a.mode = crate::progress::Mode::Creative;
        }
        let mut view = Observer::new(&a, &p);
        if id == 101 {
            view.active = false;
        }
        if id == 102 {
            view.vulnerable = false;
        }
        observers.push(view);
        visitors.push((a, p, false));
    }
    advance(&mut l, &observers);
    for (mut a, p, hit) in visitors {
        l.waves.touch(&mut a, p.feet, l.time, l.rules.difficulty);
        assert_eq!(
            a.vitals.health,
            if hit { 14 } else { 20 },
            "position {:?} owner {}",
            p.feet,
            a.owner
        );
    }
}

#[test]
fn void_losses_and_replaced_bodies_cannot_keep_a_cast_alive() {
    for void in [false, true] {
        let (mut l, mut w, caster, _) = cast();
        l.rules.difficulty = Difficulty::Hard;
        let e = l.entities.iter_mut().find(|e| e.id == caster).unwrap();
        if void {
            e.at[1] = w.min_y() as f32 - 65.;
            e.health = 0;
        } else {
            e.body = Body::Creature(Cow);
        }
        let (mut a, p) = player(72, 5);
        for t in 1..=11 {
            l.tick_players(&mut w, [(&a, &p)]);
            if t == 1 {
                assert!(!l.defeated.iter().any(|d| d.resident.id == caster));
                assert_eq!(l.entities.iter().any(|e| e.id == caster), !void);
                reload(&mut l);
            }
        }
        l.tick_actor(&mut w, &mut a, p.feet, false);
        assert_eq!(a.vitals.health, 14);
    }
}

#[test]
fn only_fangs_with_a_caster_replace_the_last_attacker() {
    use crate::progress::Goal;
    for present in [false, true] {
        let (mut l, _, caster, at) = cast();
        if !present {
            l.entities.retain(|e| e.id != caster);
        }
        l.entity(at, Body::Creature(Cow), 6);
        let cow = l.next_id;
        l.recent_hits.credit(cow, l.time, 19, true, false);
        let (mut actor, mut p) = player(72, 0);
        p.feet = at;
        actor.vitals.health = 1;
        for _ in 0..8 {
            advance(&mut l, &[Observer::new(&actor, &p)]);
        }
        assert_eq!(mob(&l, cow).health, 0);
        let credit = l.recent_hits.claim(cow, l.time).unwrap();
        assert_eq!(credit.owner(), Some(19));
        assert_eq!(credit.direct(), (!present).then_some(19));
        l.waves.touch(&mut actor, at, l.time, l.rules.difficulty);
        assert_eq!(actor.vitals.health, 0);
        l.drop_on_death(&mut actor, at);
        assert_eq!(actor.journal.has(Goal::Adventure), present);
    }
}

#[test]
fn simultaneous_spells_keep_separate_allegiances_and_one_hurt_interval() {
    for (difficulty, damage) in [(Difficulty::Easy, 6), (Difficulty::Hard, 9)] {
        for reverse in [false, true] {
            let (mut l, w) = arena();
            l.rules.difficulty = difficulty;
            let (mut a, p) = player(15, 5);
            let first = add(&mut l, Evoker, 0, 0);
            let second = add(&mut l, Evoker, 0, 0);
            for id in [first, second] {
                l.waves.fangs(&w, l.time, point(0, 0), p.feet, Some(id));
            }
            l.waves(&[]);
            l.entities
                .retain(|e| e.id != if reverse { first } else { second });
            let bystander = add(&mut l, Pillager, 5, 0);
            let cow = add(&mut l, Cow, 5, 0);
            for _ in 1..=10 {
                advance(&mut l, &[]);
            }
            reload(&mut l);
            advance(&mut l, &[Observer::new(&a, &p)]);
            l.waves.touch(&mut a, p.feet, l.time, difficulty);
            assert_eq!(a.vitals.health, 20 - damage);
            assert_eq!(mob(&l, cow).health, 14);
            assert_eq!(mob(&l, bystander).health, 14);
            // The result of this tick is consumed only once.
            let (mut fresh, _) = player(15, 5);
            l.waves.touch(&mut fresh, p.feet, l.time, difficulty);
            assert_eq!(fresh.vitals.health, 20);
        }
    }
}

#[test]
fn old_spells_without_caster_metadata_still_scale_and_peaceful_cancels_all_teeth() {
    let (mut l, _, caster, at) = cast();
    l.entities.retain(|e| e.id != caster);
    let mut save = serde_json::to_value(&l).unwrap();
    let waves = save["waves"].as_object_mut().unwrap();
    assert!(waves.remove("casters").is_some());
    for tooth in waves["queued"].as_array_mut().unwrap() {
        assert!(tooth.as_object_mut().unwrap().remove("caster").is_some());
    }
    let mut old: Life = serde_json::from_value(save).unwrap();
    old.rules.difficulty = Difficulty::Hard;
    for t in 1..=9 {
        let (mut a, mut p) = player(t, 0);
        p.feet = at;
        if t == 9 {
            p.feet[0] += 1.25;
        }
        advance(&mut old, &[Observer::new(&a, &p)]);
        old.waves
            .touch(&mut a, p.feet, old.time, old.rules.difficulty);
        assert_eq!(a.vitals.health, if t < 8 { 20 } else { 11 });
    }
    l.rules.difficulty = Difficulty::Peaceful;
    advance(&mut l, &[]);
    assert!(l.waves.empty());
    assert!(l.entities.iter().all(|e| !jaws(e) || e.health == 0));
    l.rules.difficulty = Difficulty::Hard;
    reload(&mut l);
    advance(&mut l, &[]);
    assert!(l.waves.empty());
    assert!(l.entities.iter().all(|e| !jaws(e) || e.health == 0));
}
