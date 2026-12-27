use super::*;

fn dropped(l: &Life) -> usize {
    let rose = crate::placement::pick(Block::WitherRose).unwrap();
    l.entities
        .iter()
        .filter(|e| matches!(e.body, Body::Drop(s) if s==rose))
        .count()
}

fn shoot(l: &mut Life, w: &mut World, kind: ShotKind) -> u64 {
    l.rules.difficulty = Difficulty::Normal;
    l.rules.mob_griefing = false;
    let id = crown(l, 0);
    l.entities[0].health = 200;
    l.resolve_actions(
        w,
        vec![Action::Shot(above(point(0, 0), 1.), [5., 0., 0.], kind, id)],
    );
    id
}

#[test]
fn a_protected_floor_receives_one_drop_after_the_blast() {
    for kind in [ShotKind::Skull, ShotKind::BlueSkull] {
        for floor in [Block::Grass, Block::Stone] {
            let (mut l, mut w) = arena();
            let id = shoot(&mut l, &mut w, kind);
            w.set(3, Y - 1, 0, floor);
            l.entity(point(3, 0), Body::Creature(Cow), 1);
            reload(&mut l);
            let (a, p) = player(42, 9);
            l.tick_players(&mut w, [(&a, &p)]);
            assert_eq!(mob(&l, id).health, 205);
            assert_eq!(l.blasts().len(), 1);
            assert_eq!(w.get(3, Y - 1, 0), floor);
            assert_eq!(w.get(3, Y, 0), Block::Air);
            reload(&mut l);
            assert_eq!(dropped(&l), 1);
        }
    }
}

#[test]
fn the_first_pulse_obeys_recovery_and_the_second_credits_only_a_living_shooter() {
    for alive in [true, false] {
        let (mut l, mut w) = arena();
        let id = shoot(&mut l, &mut w, ShotKind::Skull);
        l.entity(point(3, 0), Body::Creature(Cow), 9);
        let target = l.next_id;
        let (a, p) = player(42, 9);
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(mob(&l, target).health, 1);
        if !alive {
            l.entities.retain(|e| e.id != id);
        }
        cover(&mut w, Block::Stone);
        for t in 1..=20 {
            if t == 1 || t == 20 {
                reload(&mut l);
            }
            l.tick_players(&mut w, [(&a, &p)]);
            assert!(
                l.entities.iter().any(|e| e.id == target && e.health == 1),
                "t={t}"
            );
            assert_eq!(dropped(&l), 0);
        }
        let hp = alive.then(|| mob(&l, id).health);
        l.tick_players(&mut w, [(&a, &p)]);
        assert!(!l.entities.iter().any(|e| e.id == target));
        if let Some(hp) = hp {
            assert_eq!(mob(&l, id).health, hp);
        }
        reload(&mut l);
        assert_eq!(dropped(&l), usize::from(alive));
    }
}

#[test]
fn one_birth_cannot_bypass_anothers_shield() {
    let (mut l, mut w) = arena();
    l.rules.mob_griefing = false;
    l.rules.difficulty = Difficulty::Normal;
    l.summon_wither(point(0, 0));
    l.entities[0].form = Form::Wither { spawn_ticks: 1 };
    l.summon_wither(point(2, 0));
    l.entity(point(1, 0), Body::Creature(Cow), 1);
    let (a, p) = player(42, 14);
    l.tick_players(&mut w, [(&a, &p)]);
    assert_eq!(l.blasts().len(), 1);
    assert_eq!(mob(&l, 1).health, 300);
    assert_eq!(mob(&l, 2).health, 100);
    assert_eq!(dropped(&l), 1);
}

#[test]
fn only_the_struck_player_can_leave_a_rose() {
    for guard in [false, true] {
        let (mut l, mut w) = arena();
        let id = shoot(&mut l, &mut w, ShotKind::Skull);
        let (mut a, p) = player(21, 3);
        let (mut b, q) = player(20, 8);
        a.vitals.health = 1;
        if guard {
            shield(&mut l, &mut w, &mut a, &p);
            l.time += 6;
        }
        reload(&mut l);
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        l.tick_actor(&mut w, &mut b, q.feet, false);
        l.tick_actor(&mut w, &mut a, p.feet, false);
        assert_eq!(b.vitals.health, 20);
        assert_eq!(a.vitals.health, u8::from(guard));
        assert_eq!(mob(&l, id).health, if guard { 200 } else { 205 });
        assert_eq!(dropped(&l), usize::from(!guard));
    }
}

#[test]
fn the_last_tick_of_player_priority_excludes_both_rewards() {
    for age in [-1_i64, 99, 100, 101] {
        let (mut l, mut w) = arena();
        l.time = 400;
        shoot(&mut l, &mut w, ShotKind::Skull);
        l.entity(point(3, 0), Body::Creature(Cow), 1);
        let target = l.next_id;
        l.recent_hits.remember(target, (401 - age) as u64);
        reload(&mut l);
        let (a, p) = player(42, 9);
        l.tick_players(&mut w, [(&a, &p)]);
        reload(&mut l);
        assert_eq!(
            dropped(&l),
            usize::from(!(0..=100).contains(&age)),
            "player age {age}"
        );
        assert_eq!(
            l.encounter.consume_creature_reward(target).is_some(),
            age == 99,
            "player age {age}"
        );
        assert_eq!(l.encounter.consume_creature_reward(target), None);
        assert!(l.recent_hits.is_empty());
    }
}

#[test]
fn credit_expires_even_if_the_dose_remains_and_old_doses_have_no_shooter() {
    for age in [None, Some(-1_i64), Some(99), Some(100), Some(101)] {
        let (mut l, mut w) = arena();
        l.time = 400;
        l.rules.mob_griefing = false;
        l.rules.difficulty = Difficulty::Normal;
        let id = crown(&mut l, 0);
        l.entity(point(3, 0), Body::Creature(Cow), 1);
        let target = l.next_id;
        l.flowers
            .skull_mobs
            .skull(target, l.time, l.rules.difficulty);
        if let Some(age) = age {
            l.flowers.rose_mobs.insert(target, (id, (401 - age) as u64));
        } else {
            assert!(!serde_json::to_string(&l).unwrap().contains("rose_mobs"));
        }
        reload(&mut l);
        let (a, p) = player(42, 9);
        l.tick_players(&mut w, [(&a, &p)]);
        reload(&mut l);
        assert!(!l.entities.iter().any(|e| e.id == target));
        assert_eq!(
            dropped(&l),
            usize::from(matches!(age, Some(99 | 100))),
            "shooter age {age:?}"
        );
        assert!(l.flowers.rose_mobs.is_empty());
    }
}

fn finishing_arrow(l: &mut Life, w: &mut World, owner: Option<u64>, skeleton: bool) {
    let shot = above(point(5, 0), 0.5);
    let velocity = [-2.4, 0., 0.];
    if skeleton {
        let archer = add(l, Skeleton, 6, 0);
        l.resolve_actions(w, vec![Action::Missile(shot, velocity, true, archer)]);
    } else {
        l.launch_projectile(shot, velocity, 262, owner);
    }
}

#[test]
fn only_an_owned_arrow_replaces_the_wither_that_struck_a_player() {
    for (owner, skeleton) in [(None, true), (Some(42), false), (None, false)] {
        let (mut l, mut w) = arena();
        l.rules.pvp = true;
        let id = shoot(&mut l, &mut w, ShotKind::Skull);
        let (mut victim, p) = player(21, 3);
        let (other, q) = player(42, 9);
        victim.vitals.health = 9;
        victim.vitals.food = 15;
        l.tick_players(&mut w, [(&victim, &p), (&other, &q)]);
        l.tick_actor(&mut w, &mut victim, p.feet, false);
        assert_eq!(victim.vitals.health, 1);
        assert_eq!(l.flowers.rose_players[&victim.owner], (id, l.time));
        for _ in 0..12 {
            l.tick_players(&mut w, [(&victim, &p), (&other, &q)]);
            l.tick_actor(&mut w, &mut victim, p.feet, false);
        }
        assert_eq!(victim.vitals.health, 1);
        finishing_arrow(&mut l, &mut w, owner, skeleton);
        reload(&mut l);
        l.tick_players(&mut w, [(&victim, &p), (&other, &q)]);
        l.tick_actor(&mut w, &mut victim, p.feet, false);
        assert_eq!(victim.vitals.health, 0);
        reload(&mut l);
        assert_eq!(dropped(&l), usize::from(owner.is_none() && !skeleton));
        assert!(l.flowers.rose_players.is_empty());
    }
}

#[test]
fn devices_do_not_replace_a_living_attacker_but_thrown_charges_and_ice_do() {
    for item in [590, 723] {
        for owner in [None, Some(42)] {
            for target_player in [true, false] {
                let (mut l, mut w) = arena();
                l.rules.pvp = true;
                let wither = shoot(&mut l, &mut w, ShotKind::Skull);
                let (mut victim, p) = player(21, if target_player { 3 } else { 10 });
                let (other, q) = player(42, 9);
                victim.vitals.health = 9;
                victim.vitals.food = 15;
                if !target_player {
                    l.entity(point(3, 0), Body::Creature(Cow), 9);
                }
                let cow = l.next_id;
                l.tick_players(&mut w, [(&victim, &p), (&other, &q)]);
                l.tick_actor(&mut w, &mut victim, p.feet, false);
                for _ in 0..12 {
                    l.tick_players(&mut w, [(&victim, &p), (&other, &q)]);
                    l.tick_actor(&mut w, &mut victim, p.feet, false);
                }
                let at = if target_player {
                    assert_eq!(victim.vitals.health, 1);
                    assert_eq!(l.flowers.rose_players[&victim.owner], (wither, l.time - 12));
                    p.feet
                } else {
                    assert_eq!(mob(&l, cow).health, 1);
                    assert_eq!(l.flowers.rose_mobs[&cow], (wither, l.time - 12));
                    mob(&l, cow).at
                };
                let [x, y, z] = at;
                l.throw_item([x, y + 0.7, z + 0.8], [0., 0., -1.], item, owner);
                reload(&mut l);
                l.tick_players(&mut w, [(&victim, &p), (&other, &q)]);
                l.tick_actor(&mut w, &mut victim, p.feet, false);
                if target_player {
                    assert_eq!(victim.vitals.health, 0, "{owner:?} item {item}");
                    assert_eq!(victim.journal.deaths, 1);
                    assert!(l.flowers.rose_players.is_empty());
                } else {
                    assert!(l.entities.iter().all(|e| e.id != cow));
                }
                reload(&mut l);
                assert_eq!(
                    dropped(&l),
                    usize::from(owner.is_none()),
                    "{owner:?} item {item} player {target_player}"
                );
            }
        }
    }
}

#[test]
fn a_later_lethal_arrow_replaces_the_source_of_an_active_dose() {
    for (owner, skeleton) in [(None, true), (Some(42), false), (None, false)] {
        let (mut l, mut w) = arena();
        shoot(&mut l, &mut w, ShotKind::Skull);
        l.entity(point(3, 0), Body::Creature(Cow), 9);
        let target = l.next_id;
        let (a, p) = player(42, 9);
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(mob(&l, target).health, 1);
        l.time += 11;
        finishing_arrow(&mut l, &mut w, owner, skeleton);
        reload(&mut l);
        l.tick_players(&mut w, [(&a, &p)]);
        assert!(!l.entities.iter().any(|e| e.id == target));
        assert_eq!(
            l.encounter.consume_creature_reward(target).is_some(),
            owner.is_some()
        );
        // A dispenser has no living attacker to replace the Wither.
        assert_eq!(dropped(&l), usize::from(owner.is_none() && !skeleton));
    }
}

#[test]
fn only_a_living_attacker_replaces_the_last_wither_during_an_explosion() {
    use crate::life::mechanisms::BlastSource;
    for (source, expected) in [
        (BlastSource::Tnt, 1),
        (BlastSource::OtherMob, 0),
        (BlastSource::Charged(128), 0),
    ] {
        let (mut l, mut w) = arena();
        let id = crown(&mut l, -8);
        l.rules.difficulty = Difficulty::Normal;
        l.rules.mob_griefing = false;
        l.entity(point(0, 0), Body::Creature(Cow), 1);
        l.flowers.rose_mobs.insert(l.next_id, (id, l.time));
        let (mut a, p) = player(42, 1);
        a.vitals.health = 1;
        l.flowers.rose_players.insert(a.owner, (id, l.time));
        reload(&mut l);
        let blast = rustcraft_voxel::machines::Blast {
            at: cell(point(0, 0)),
            center: above(point(0, 0), 0.5),
            power: 2.,
            ..Default::default()
        };
        l.apply_blast_from(&mut w, blast, source);
        l.tick_actor(&mut w, &mut a, p.feet, false);
        assert_eq!(a.vitals.health, 0);
        assert_eq!(dropped(&l), expected);
        l.tick_players(&mut w, [(&a, &p)]);
        assert!(
            !l.entities
                .iter()
                .any(|e| matches!(e.body, Body::Creature(Cow)))
        );
        assert_eq!(dropped(&l), 2 * expected);
    }
}
