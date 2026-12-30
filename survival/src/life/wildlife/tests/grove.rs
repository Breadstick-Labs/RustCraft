use super::*;
use Creature::Creaking;
use std::f32::consts::FRAC_PI_2;

mod custody;

fn reload(l: &mut Life) {
    *l = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
}

fn observed(l: &Life, id: u64) -> ActorView {
    l.visible(point(0, 0))
        .into_iter()
        .find(|e| e.id == id)
        .unwrap()
}

#[test]
fn activation_tests_three_height_samples_cover_and_an_exclusive_twelve_block_limit() {
    for (range, angle, pitch, wall, alert) in [
        (11.99, 0., 0., 0, true),
        (12., 0., 0., 0, false),
        (6., 59.89, 0., 0, true),
        (6., 60., 0., 0, false),
        (6., 0., 65., 0, true),
        (6., 0., 70., 0, false),
        (6., 0., -70., 0, true),
        (6., 0., -75., 0, false),
        (6., 0., 0., 1, true),
        (6., 0., 0., 2, false),
        (11.999, 0., 0., 2, true),
        (6., 0., 0., 3, false),
    ] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Creaking, 0, 0);
        let (a, mut p) = player(7, 6);
        p.feet[0] = 0.5 + range;
        p.yaw = -FRAC_PI_2 + (angle as f32).to_radians();
        p.pitch = (pitch as f32).to_radians();
        for y in 0..wall {
            w.set(3, Y + y, 0, Block::Stone);
        }
        l.tick_players(&mut w, [(&a, &p)]);
        let view = observed(&l, id);
        assert_eq!(
            view.creaking_frozen(),
            alert,
            "{range} {angle} {pitch} wall={wall}"
        );
        assert_eq!(view.aim_yaw().is_some(), alert);
        assert_eq!(view.creaking_awake(), alert);
        assert_eq!(view.mob_signal(), MobSignal::Rest);
    }
}

#[test]
fn a_second_watcher_or_a_last_tick_turn_prevents_a_swipe_without_importing_their_identity() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Creaking, 0, 0);
    let (mut a, mut p) = player(7, 1);
    let (mut b, mut q) = player(8, -6);
    p.yaw = FRAC_PI_2;
    q.yaw = FRAC_PI_2;
    for t in 1..=52 {
        if t == 18 {
            reload(&mut l);
        }
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        l.tick_actor(&mut w, &mut a, p.feet, false);
        assert_eq!(a.vitals.health, 20);
        assert_eq!(mob(&l, id).at, point(0, 0));
        assert!(observed(&l, id).creaking_frozen());
    }
    b.mode = crate::progress::Mode::Creative;
    l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    assert_eq!(observed(&l, id).mob_signal(), MobSignal::Follow);
    p.yaw = -FRAC_PI_2;
    l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
    l.tick_actor(&mut w, &mut a, p.feet, false);
    assert_eq!(a.vitals.health, 20);
    a.mode = crate::progress::Mode::Creative;
    l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    assert!(observed(&l, id).aim_yaw().is_none());
}

#[test]
fn pumpkin_allows_the_first_stare_but_never_holds_an_awake_walker() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Creaking, 0, 0);
    let (mut a, mut p) = player(7, 1);
    p.yaw = -FRAC_PI_2;
    a.gear.armor[0] = Some(Stack::one(4256));
    for t in 1..=3 {
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(observed(&l, id).creaking_frozen(), t == 1);
        assert!(observed(&l, id).creaking_awake());
        l.tick_actor(&mut w, &mut a, p.feet, false);
        if t == 1 {
            reload(&mut l);
        }
    }
    assert_eq!(observed(&l, id).mob_signal(), MobSignal::Strike(0));
    assert_eq!(a.vitals.health, 17);
}

#[test]
fn first_and_repeat_sprints_resume_without_stale_contact_or_target_leaks() {
    for (range, first) in [(1., 22_i32), (6., 38), (11.99, 55)] {
        let (mut l, mut w) = arena();
        l.rules.difficulty = Difficulty::Normal;
        let id = add(&mut l, Creaking, 0, 0);
        let (mut a, mut p) = player(7, 6);
        p.feet[0] = range + 0.5;
        let mut hits = Vec::new();
        for t in 1..=101 {
            p.yaw = if t <= 20 { -FRAC_PI_2 } else { FRAC_PI_2 };
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_actor(&mut w, &mut a, p.feet, false);
            if t == 21 || t == 40 {
                reload(&mut l);
            }
            if a.vitals.health < 20 {
                assert_eq!(a.vitals.health, 17);
                assert_eq!(observed(&l, id).mob_signal(), MobSignal::Strike(0));
                hits.push(t);
                a.vitals = Default::default();
            }
        }
        eprintln!("d={range} hits={hits:?}");
        assert!(hits.len() >= 2 && (hits[0] - first).abs() <= 4);
        assert_eq!(hits[1] - hits[0], 41);
    }
}

const ROOT: Cell = [0, Y + 1, 0];

fn garden(natural: bool) -> (Life, World) {
    let (mut l, mut w) = arena();
    l.rules.spawn_monsters = true;
    l.rules.advance_time = false;
    l.set_world_time(13000);
    l.change(&mut w, ROOT, Block::creaking_heart(1, 0, natural));
    for y in [Y, Y + 2] {
        l.change(&mut w, [0, y, 0], Block::PaleOakLog);
    }
    (l, w)
}

fn roots(l: &Life) -> Vec<u64> {
    l.entities
        .iter()
        .filter(|e| e.linked_creaking())
        .map(|e| e.id)
        .collect()
}

#[test]
fn only_mining_a_heart_with_a_living_protector_counts_as_a_kill() {
    use crate::progress::Goal as Award;
    for bound in [false, true] {
        let (mut l, mut w) = garden(true);
        if bound {
            ticks(&mut l, &mut w, point(6, 0), 27);
            reload(&mut l);
        }
        let mut miner = player(41, 3).0;
        miner.pack.items.belt[0] = Some(Stack::one(279));
        let hit = Aim {
            feet: point(3, 0),
            direction: [-1., 0., 0.],
            hit: Some((ROOT, [1, Y + 1, 0])),
            ..aim(3.)
        };
        for _ in 0..160 {
            assert!(!miner.journal.has(Award::Enemy));
            l.time += 1;
            if l.act(&mut w, &mut miner, hit, true, None).mined.is_some() {
                break;
            }
        }
        assert_eq!(w.loaded_block(ROOT), Some(Block::Air));
        assert_eq!(miner.journal.has(Award::Enemy), bound);
        assert_eq!(miner.journal.count(Award::Monsters), u32::from(bound));
        assert_eq!(miner.journal.kills, u32::from(bound));
    }
}

#[test]
fn an_aligned_heart_produces_one_bound_walker_until_dawn_or_an_axe() {
    for natural in [false, true] {
        let (mut l, mut w) = garden(natural);
        ticks(&mut l, &mut w, point(6, 0), 12);
        assert_eq!(w.get(0, Y + 1, 0).heart(), Some((1, 2, natural)));
        reload(&mut l);
        ticks(&mut l, &mut w, point(6, 0), 11);
        assert!(roots(&l).is_empty());
        ticks(&mut l, &mut w, point(6, 0), 4);
        let ids = roots(&l);
        assert_eq!(ids.len(), 1);
        reload(&mut l);
        l.change(&mut w, [0, Y, 0], Block::Air);
        ticks(&mut l, &mut w, point(6, 0), 30);
        assert_eq!(roots(&l), ids);
        assert_eq!(w.get(0, Y + 1, 0).heart(), Some((1, 2, natural)));
        if natural {
            l.change(&mut w, ROOT, Block::Air);
        } else {
            l.set_world_time(23401);
        }
        ticks(&mut l, &mut w, point(6, 0), 1);
        assert!(roots(&l).is_empty());
    }
}

fn clumps(w: &mut World) -> u32 {
    let mut n = 0;
    for x in -1..=1 {
        for y in Y - 1..=Y + 3 {
            for z in -1..=1 {
                n += w.get(x, y, z).resin_faces().count_ones();
            }
        }
    }
    n
}

#[test]
fn only_player_attacks_arrows_and_tame_wolves_wake_resin_and_never_harm_the_bound_walker() {
    for case in ["melee", "arrow", "dispenser", "wolf", "stray"] {
        let (mut l, mut w) = garden(true);
        ticks(&mut l, &mut w, point(6, 0), 27);
        let id = roots(&l)[0];
        let i = l.entities.iter().position(|e| e.id == id).unwrap();
        l.entities[i].at = point(4, 0);
        let mut a = player(7, 6).0;
        assert_eq!(clumps(&mut w), 0);
        match case {
            "melee" => assert!(l.attack(&mut w, aim(6.), 258, &mut a, i)),
            "arrow" | "dispenser" => {
                l.launch_projectile(
                    [2.5, Y as f32 + 1., 0.5],
                    [3., 0., 0.],
                    262,
                    (case == "arrow").then_some(7),
                );
                ticks(&mut l, &mut w, point(6, 0), 1);
            }
            _ => {
                let mut wolf = Mob::unowned(Creature::Wolf, point(3, 0), false);
                wolf.owner = (case == "wolf").then_some(7);
                l.resolve_actions(&mut w, vec![Action::Strike(id, wolf)]);
            }
        }
        let n = clumps(&mut w);
        eprintln!("{case} resin={n}");
        assert_eq!(mob(&l, id).health, Creaking.max_hp());
        if matches!(case, "dispenser" | "stray") {
            assert_eq!(n, 0);
        } else {
            assert!((2..=3).contains(&n));
            reload(&mut l);
            let i = l.entities.iter().position(|e| e.id == id).unwrap();
            l.attack(&mut w, aim(6.), 258, &mut a, i);
            assert_eq!(clumps(&mut w), n);
        }
    }
}

#[test]
fn alignment_cancels_before_birth_and_unloaded_timber_is_not_an_axe() {
    let (mut l, mut w) = garden(false);
    ticks(&mut l, &mut w, point(6, 0), 12);
    l.change(&mut w, [0, Y, 0], Block::Air);
    ticks(&mut l, &mut w, point(6, 0), 25);
    assert!(roots(&l).is_empty());
    l.change(&mut w, [0, Y, 0], Block::PaleOakLog);
    ticks(&mut l, &mut w, point(6, 0), 30);
    let id = roots(&l)[0];
    w.unload(rustcraft_voxel::ChunkPos::at(0, 0));
    assert!(w.loaded_block(ROOT).is_none());
    l.awaken_hearts(&mut w, &[]);
    assert!(w.loaded_block(ROOT).is_none());
    assert_eq!(mob(&l, id).health, Creaking.max_hp());
    let i = l.entities.iter().position(|e| e.id == id).unwrap();
    l.entities[i].at = point(34, 0);
    ticks(&mut l, &mut w, point(6, 0), 1);
    assert!(roots(&l).is_empty());
    ticks(&mut l, &mut w, point(6, 0), 50);
    assert_eq!(roots(&l).len(), 1);
    assert_ne!(roots(&l)[0], id);
}

#[test]
fn replacement_even_on_the_same_tick_has_no_claim_to_the_old_resident() {
    for blast in [false, true] {
        let (mut l, mut w) = garden(true);
        ticks(&mut l, &mut w, point(6, 0), 27);
        let id = roots(&l)[0];
        if blast {
            let explosion = l.machines.detonate(&mut w, ROOT, 5, l.time);
            assert!(explosion.broken.contains_key(&ROOT));
            l.apply_blast(&mut w, explosion);
        } else {
            l.change(&mut w, ROOT, Block::Air);
        }
        l.change(&mut w, ROOT, Block::creaking_heart(1, 2, true));
        assert!(roots(&l).is_empty());
        assert!(!l.brains.contains_key(&id));
        assert_eq!(mob(&l, id).health, 0);
        reload(&mut l);
        ticks(&mut l, &mut w, point(6, 0), 1);
        assert!(roots(&l).is_empty());
    }
}

#[test]
fn an_older_or_scripted_walker_can_never_claim_a_nearby_heart_by_staring() {
    for case in ["legacy", "projectile", "blast"] {
        let (mut l, mut w) = garden(false);
        let (mut a, mut p) = player(7, 6);
        p.yaw = -FRAC_PI_2;
        l.entity(point(4, 0), Body::Creature(Creaking), 1);
        let id = l.next_id;
        if case == "legacy" {
            l.tick_players(&mut w, [(&a, &p)]);
            assert!(mob(&l, id).creaking_frozen());
            let mut old = serde_json::to_value(&l).unwrap();
            old["brains"][id.to_string()]
                .as_object_mut()
                .unwrap()
                .remove("grove")
                .unwrap();
            old["environment"]
                .as_object_mut()
                .unwrap()
                .remove("heart_due")
                .unwrap();
            l = serde_json::from_slice(&serde_json::to_vec(&old).unwrap()).unwrap();
            l.tick_players(&mut w, [(&a, &p)]);
            let i = l.entities.iter().position(|e| e.id == id).unwrap();
            assert!(l.attack(&mut w, aim(6.), 258, &mut a, i));
        } else if case == "projectile" {
            l.launch_projectile([2.5, Y as f32 + 1., 0.5], [3., 0., 0.], 262, Some(7));
            l.tick_players(&mut w, [(&a, &p)]);
        } else {
            let explosion = l.machines.detonate(&mut w, [4, Y, 0], 3, l.time);
            l.apply_blast(&mut w, explosion);
        }
        assert!(
            !l.entities.iter().any(|e| e.id == id && e.health > 0),
            "{case}"
        );
        assert_eq!(clumps(&mut w), 0);
    }
}
