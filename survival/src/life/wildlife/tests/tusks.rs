use super::*;
use Creature::{Hoglin, Piglin, PiglinBrute, Pigman, Zoglin};

fn reload(l: &mut Life) {
    *l = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
}

fn spawn(l: &mut Life, k: Creature, young: bool) -> u64 {
    l.entity(
        point(0, 0),
        if young {
            Body::Young(k)
        } else {
            Body::Creature(k)
        },
        k.max_hp(),
    );
    l.next_id
}

fn guide(l: &Life, calf: u64) -> Option<u64> {
    l.brains[&calf].herd.as_ref().and_then(|h| h.adult)
}

#[test]
fn a_calf_selects_the_nearest_visible_adult_before_testing_the_minimum_gap() {
    let (mut life, mut w) = arena();
    let calf = spawn(&mut life, Hoglin, true);
    let adult = add(&mut life, Hoglin, 8, 0);
    let observer = point(-22, 0);
    for (distance, follows) in [
        (4.99, false),
        (5., true),
        (16., true),
        (16.5, false),
        (17., false),
    ] {
        let mut l = life.clone();
        l.entities[1].at[0] = 0.5 + distance;
        ticks(&mut l, &mut w, observer, 1);
        assert_eq!(guide(&l, calf), follows.then_some(adult), "{distance}");
    }
    let other = add(&mut life, Hoglin, 0, 8);
    life.entities.swap(1, 2);
    let mut tied = life.clone();
    ticks(&mut tied, &mut w, observer, 1);
    assert_eq!(guide(&tied, calf), Some(adult));

    life.entities[2].at = point(4, 0);
    let mut near = life.clone();
    ticks(&mut near, &mut w, observer, 1);
    assert_eq!(guide(&near, calf), None);
    for y in Y..=Y + 2 {
        w.set(2, y, 0, Block::Stone);
    }
    ticks(&mut life, &mut w, observer, 1);
    assert_eq!(guide(&life, calf), Some(other));
}

#[test]
fn a_calf_keeps_its_guide_across_reload_and_stops_within_four_blocks() {
    let (mut l, mut w) = arena();
    let calf = spawn(&mut l, Hoglin, true);
    let adult = add(&mut l, Hoglin, 8, 0);
    let observer = point(-22, 0);
    ticks(&mut l, &mut w, observer, 1);
    let plan = l.brains[&calf].plan;
    assert_eq!(plan.goal, Goal::Follow);
    assert_eq!(plan.focus, None);
    assert!((plan.speed - 0.12).abs() < 0.00001);
    assert!(mob(&l, calf).at[0] > 0.5);
    assert!(l.brains[&calf].gaze(l.time).is_some());
    reload(&mut l);
    add(&mut l, Hoglin, 0, 3);
    for offset in [2, 3] {
        l.entities[1].at = point(8, offset);
        ticks(&mut l, &mut w, observer, 1);
        assert_eq!(guide(&l, calf), Some(adult));
        let target = if offset == 2 {
            point(8, 0)
        } else {
            point(8, 3)
        };
        assert_eq!(l.brains[&calf].plan.destination, target);
    }
    l.entities[0].at = point(4, 0);
    l.entities[1].at = [8.6, Y as f32, 0.5];
    ticks(&mut l, &mut w, observer, 1);
    assert_eq!(guide(&l, calf), Some(adult));
    l.entities[0].at = point(4, 0);
    l.entities[1].at = point(8, 0);
    ticks(&mut l, &mut w, observer, 1);
    assert_eq!(guide(&l, calf), None);
    assert_eq!(l.brains[&calf].plan.goal, Goal::Rest);
    assert_eq!(mob(&l, calf).at, point(4, 0));
}

#[test]
fn a_calf_can_finish_beside_a_step_without_restarting_the_walk() {
    let (mut l, mut w) = arena();
    let calf = spawn(&mut l, Hoglin, true);
    let adult = add(&mut l, Hoglin, 8, 0);
    let observer = point(-22, 0);
    let mut idle = l.clone();
    ticks(&mut l, &mut w, observer, 1);
    assert_eq!(guide(&l, calf), Some(adult));
    w.set(4, Y, 0, Block::Stone);
    l.entities[0].at = point(0, 0);
    l.entities[1].at = above(point(4, 0), 1.);
    ticks(&mut l, &mut w, observer, 1);
    assert_eq!(guide(&l, calf), None);
    assert_eq!(l.brains[&calf].plan.goal, Goal::Rest);

    // The closer adult is five blocks away in space, but the calf is
    // already within four on the ground. Do not walk to a farther adult.
    w.set(4, Y, 0, Block::Air);
    w.set(4, Y + 2, 0, Block::Stone);
    idle.entities[1].at = above(point(4, 0), 3.);
    add(&mut idle, Hoglin, 0, 8);
    ticks(&mut idle, &mut w, observer, 1);
    assert_eq!(guide(&idle, calf), None);
}

#[test]
fn a_calf_keeps_a_detour_but_leaves_an_adult_behind_a_sealed_wall() {
    for sealed in [false, true] {
        let (mut l, mut w) = arena();
        let calf = spawn(&mut l, Hoglin, true);
        let adult = add(&mut l, Hoglin, 8, 0);
        let observer = point(-22, 0);
        ticks(&mut l, &mut w, observer, 1);
        assert_eq!(guide(&l, calf), Some(adult));
        let width = if sealed { 10 } else { 0 };
        for z in -width..=width {
            for y in Y..=Y + 2 {
                w.set(2, y, z, Block::Stone);
            }
        }
        ticks(&mut l, &mut w, observer, 1);
        assert_eq!(guide(&l, calf), Some(adult));
        for _ in 0..20 {
            l.entities[1].at = point(8, 0);
            ticks(&mut l, &mut w, observer, 1);
        }
        assert_eq!(guide(&l, calf), (!sealed).then_some(adult));
        if sealed {
            assert_eq!(l.brains[&calf].plan.goal, Goal::Roam);
        } else {
            assert!((mob(&l, calf).at[2] - 0.5).abs() > 0.5);
        }
    }
}

#[test]
fn a_calf_leaves_the_herd_walk_to_fight_flee_or_grow_up() {
    let (mut life, mut w) = arena();
    let calf = spawn(&mut life, Hoglin, true);
    let adult = add(&mut life, Hoglin, 8, 0);
    let observer = point(-22, 0);
    let mut deterred = life.clone();
    ticks(&mut life, &mut w, observer, 1);
    assert_eq!(guide(&life, calf), Some(adult));
    let (a, p) = player(7, 5);
    let mut fighting = life.clone();
    fighting.tick_players(&mut w, [(&a, &p)]);
    assert_eq!(guide(&fighting, calf), None);
    assert_eq!(
        fighting.brains[&calf].plan.focus,
        Some(brain::Focus::Player(7))
    );

    let mut scared = life.clone();
    scared.alarm(calf, a.owner, p.feet);
    ticks(&mut scared, &mut w, observer, 1);
    assert_eq!(guide(&scared, calf), None);
    assert_eq!(scared.brains[&calf].plan.goal, Goal::Flee);

    life.entities[0].age = DAY as u32;
    ticks(&mut life, &mut w, observer, 1);
    assert_eq!(guide(&life, calf), None);
    assert!(matches!(mob(&life, calf).body, Body::Creature(Hoglin)));
    w.set(2, Y, 1, Block::WarpedFungus);
    ticks(&mut deterred, &mut w, observer, 1);
    assert_eq!(guide(&deterred, calf), None);
    assert_eq!(deterred.brains[&calf].plan.goal, Goal::Flee);
}

#[test]
fn a_saved_calf_cannot_select_a_future_adult_as_its_guide() {
    use crate::travel::Dimension::Overworld;
    let (mut l, mut w) = arena();
    let calf = spawn(&mut l, Hoglin, true);
    let adult = add(&mut l, Hoglin, 8, 0);
    ticks(&mut l, &mut w, point(-22, 0), 1);
    reload(&mut l);
    assert_eq!(guide(&l, calf), Some(adult));
    Life::check_actors([(Overworld, &l)].into_iter()).unwrap();
    for id in [0, l.next_id + 1, u64::MAX] {
        let mut bad = l.clone();
        bad.brains
            .get_mut(&calf)
            .unwrap()
            .herd
            .as_mut()
            .unwrap()
            .adult = Some(id);
        reload(&mut bad);
        assert!(Life::check_actors([(Overworld, &bad)].into_iter()).is_err());
    }
    l.entities.retain(|e| e.id != adult);
    ticks(&mut l, &mut w, point(-22, 0), 1);
    assert_eq!(guide(&l, calf), None);
    let saved = serde_json::to_value(&l.brains[&calf].herd).unwrap();
    assert!(saved.get("adult").is_none());
    reload(&mut l);
    assert_eq!(guide(&l, calf), None);
}

#[test]
fn crossing_dimensions_restarts_conversion_and_preserves_age_identity_and_equipment() {
    for (source, dest) in [(Hoglin, Zoglin), (Piglin, Pigman), (PiglinBrute, Pigman)] {
        for young in [false, true] {
            if source == PiglinBrute && young {
                continue;
            }
            let (mut l, mut w) = arena();
            let (_, mut n) = arena_in(w.generator().nether());
            let id = spawn(&mut l, source, young);
            l.entities.iter_mut().find(|e| e.id == id).unwrap().health = 7;
            let weapon = mob(&l, id).weapon();
            ticks(&mut l, &mut w, point(20, 0), 80);
            assert_eq!(mob(&l, id).form, Form::Transforming);
            ticks(&mut l, &mut n, point(20, 0), 2);
            assert_eq!(mob(&l, id).form, Form::Natural);
            ticks(&mut l, &mut w, point(20, 0), 289);
            reload(&mut l);
            ticks(&mut l, &mut w, point(20, 0), 11);
            assert_eq!(mob(&l, id).form, Form::Transforming);
            assert!(matches!(mob(&l,id).body,Body::Creature(k)|Body::Young(k) if k==source));
            assert_eq!(mob(&l, id).health, 7);
            ticks(&mut l, &mut w, point(20, 0), 1);
            let e = mob(&l, id);
            assert_eq!(e.form, Form::Natural);
            assert!(matches!(e.body,Body::Creature(k)|Body::Young(k) if k==dest));
            assert_eq!(matches!(e.body, Body::Young(_)), young);
            assert_eq!(e.weapon(), weapon);
            assert_eq!(e.health, dest.max_hp());
            assert!(
                l.alchemy
                    .active(id, crate::alchemy::Effect::Nausea)
                    .is_some()
            );
            if young {
                l.entities.iter_mut().find(|e| e.id == id).unwrap().age = 24001;
                ticks(&mut l, &mut w, point(20, 0), 1);
                assert!(matches!(mob(&l, id).body, Body::Young(_)));
            }
            l.rules.difficulty = Difficulty::Peaceful;
            ticks(&mut l, &mut w, point(20, 0), 1);
            assert!(!l.entities.iter().any(|e| e.id == id));
        }
    }
}

#[test]
fn adult_throw_and_calf_nip_have_different_intervals_and_reach() {
    for kind in [Hoglin, Zoglin] {
        for young in [false, true] {
            for range in [1., 6., 10., 16., 16.1] {
                let (mut l, mut w) = arena();
                l.rules.difficulty = Difficulty::Normal;
                let id = spawn(&mut l, kind, young);
                let (mut a, mut p) = player(7, 1);
                p.feet[0] = range + 0.5;
                let mut hits = Vec::new();
                for t in 1..=130 {
                    l.tick_players(&mut w, [(&a, &p)]);
                    l.tick_avatar(&mut w, &mut a, &mut p, false);
                    if range > 16. && t == 1 {
                        assert!(l.brains[&id].plan.focus.is_none());
                        break;
                    }
                    if a.vitals.health < 20 {
                        let damage = 20 - a.vitals.health;
                        assert!(
                            if young {
                                damage == 1
                            } else {
                                (3..=8).contains(&damage)
                            },
                            "{kind:?} {damage}"
                        );
                        assert_eq!(p.launch_velocity().is_some(), !young);
                        p.reconcile_launch(None);
                        a.vitals = Default::default();
                        hits.push(t);
                        if hits.len() == 2 {
                            break;
                        }
                        reload(&mut l);
                    }
                }
                if range <= 16. {
                    eprintln!("{kind:?} young={young} d={range} contacts={hits:?}");
                    assert_eq!(hits.len(), 2);
                    assert_eq!(hits[1] - hits[0], if young { 16 } else { 41 });
                    if range >= 6. {
                        let target = (range * 5.) as i32 - 3;
                        assert!((hits[0] - target).abs() <= 2);
                    }
                }
            }
        }
    }
}

#[test]
fn only_the_living_herd_fears_warped_fungi_portals_and_anchors() {
    for b in [
        Block::WarpedFungus,
        Block::PottedWarpedFungus,
        Block::RespawnAnchor4,
        Block::NetherPortal,
    ] {
        for kind in [Hoglin, Zoglin] {
            let (mut l, mut w) = arena();
            let id = spawn(&mut l, kind, false);
            w.set(2, Y, 1, b);
            let (a, p) = player(7, 4);
            l.tick_players(&mut w, [(&a, &p)]);
            assert_eq!(
                l.brains[&id].plan.goal,
                if kind == Hoglin {
                    Goal::Flee
                } else {
                    Goal::Follow
                }
            );
            w.set(2, Y, 1, Block::Air);
            reload(&mut l);
            l.tick_players(&mut w, [(&a, &p)]);
            assert_eq!(l.brains[&id].plan.focus.is_none(), kind == Hoglin);
        }
    }
}

#[test]
fn shielding_blocks_damage_but_never_a_second_toss_for_one_swing() {
    for kind in [Hoglin, Zoglin] {
        let (mut l, mut w) = arena();
        l.rules.difficulty = Difficulty::Normal;
        let id = spawn(&mut l, kind, false);
        let (mut a, mut p) = player(7, 1);
        p.yaw = -std::f32::consts::FRAC_PI_2;
        a.pack.items.belt[0] = Some(Stack::one(combat::SHIELD));
        l.act(
            &mut w,
            &mut a,
            Aim {
                feet: p.feet,
                direction: [-1., 0., 0.],
                can_place: true,
                ..aim(1.)
            },
            false,
            Some(Command::Use),
        );
        for _ in 1..=20 {
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            if p.launch_velocity().is_some() {
                break;
            }
        }
        let [x, y, z] = p.launch_velocity().unwrap();
        assert!(x > 0. && y > 0. && z.abs() < 0.01);
        assert_eq!(a.vitals.health, 20);
        let wear = a.pack.items.belt[0].unwrap().meta;
        assert!((4..=9).contains(&wear));
        assert_eq!(
            l.brains[&id].signal(l.time).unwrap().0,
            MobSignal::Strike(0)
        );
        reload(&mut l);
        p.reconcile_launch(None);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        assert!(p.launch_velocity().is_none());
        assert_eq!(a.pack.items.belt[0].unwrap().meta, wear);
    }
}

#[test]
fn sight_is_required_and_only_zoglins_seek_non_exempt_creatures() {
    use Creature::*;
    for kind in [Hoglin, Zoglin] {
        let (mut l, mut w) = arena();
        let id = spawn(&mut l, kind, false);
        let (a, p) = player(7, 6);
        for y in Y..Y + 3 {
            w.set(3, y, 0, Block::Stone);
        }
        l.tick_players(&mut w, [(&a, &p)]);
        assert!(l.brains[&id].plan.focus.is_none());
        for c in [Ghast, Creeper, Zoglin] {
            add(&mut l, c, -5, 0);
        }
        l.tick_players(&mut w, [(&a, &p)]);
        assert!(l.brains[&id].plan.focus.is_none());
        let cow = add(&mut l, Cow, 0, 4);
        l.tick_players(&mut w, [(&a, &p)]);
        if kind == Zoglin {
            assert_eq!(l.brains[&id].plan.focus, Some(brain::Focus::Creature(cow)));
        } else {
            assert!(l.brains[&id].plan.focus.is_none());
        }
    }
}

#[test]
fn calves_retreat_alone_and_an_attacked_adult_warns_its_herd() {
    for young in [true, false] {
        let (mut l, mut w) = arena();
        let id = spawn(&mut l, Hoglin, young);
        let neighbor = add(&mut l, Hoglin, 0, 4);
        let (a, p) = player(7, 4);
        let (b, q) = player(8, -2);
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        l.alarm(id, a.owner, p.feet);
        reload(&mut l);
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        assert_eq!(
            l.brains[&id].plan.goal,
            if young { Goal::Flee } else { Goal::Follow }
        );
        assert_eq!(
            l.brains[&neighbor].plan.focus,
            Some(brain::Focus::Player(if young { 8 } else { 7 }))
        );
    }
}

#[test]
fn crimson_fungus_pairs_living_hogs_unless_warded() {
    for repelled in [true, false] {
        let (mut l, mut w) = arena();
        let (mut a, p) = player(5, 10);
        let id = spawn(&mut l, Hoglin, false);
        add(&mut l, Hoglin, 3, 0);
        for i in 0..2 {
            a.pack.items.belt[0] = Some(Stack::one(158));
            assert!(l.pet_use(&mut a, 0, i, 158));
        }
        if repelled {
            w.set(2, Y, 1, Block::WarpedFungus);
        }
        for tick in 0..50 {
            if tick == 25 {
                reload(&mut l);
            }
            l.tick_players(&mut w, [(&a, &p)]);
            if tick == 0 {
                assert_eq!(
                    l.brains[&id].plan.goal,
                    if repelled { Goal::Flee } else { Goal::Court }
                );
            }
        }
        assert_eq!(
            l.entities
                .iter()
                .any(|e| matches!(e.body, Body::Young(Hoglin))),
            !repelled
        );
    }
}

mod crossing;
