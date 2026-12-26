use super::*;
use crate::progress::Mode;
use brain::Focus;

fn summon(l: &mut Life) -> u64 {
    l.rules.difficulty = Difficulty::Normal;
    l.spawn_creature(point(0, 0), Vex);
    l.next_id
}

fn defend(l: &mut Life, id: u64, target: u64) {
    let mut brain = Brain::new(
        Mob {
            id,
            ..Mob::unowned(Vex, point(0, 0), false)
        },
        l.time,
    );
    brain.defend = Some((target, 150));
    l.brains.insert(id, brain);
}

fn move_to(l: &mut Life, id: u64, at: Point) {
    l.entities.iter_mut().find(|e| e.id == id).unwrap().at = at;
}

#[test]
fn idle_swords_never_hit_on_passive_overlap_and_charge_only_beyond_two() {
    let (base, mut w) = arena();
    for d in [0.25, 1., 1.999, 2., 2.001] {
        let mut l = base.clone();
        let id = summon(&mut l);
        let (mut a, mut p) = player(88, 0);
        p.feet[0] += d;
        for _ in 0..32 {
            move_to(&mut l, id, point(0, 0));
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_actor(&mut w, &mut a, p.feet, false);
            assert_eq!(l.brains[&id].plan.focus, Some(Focus::Player(88)));
            assert_eq!(a.vitals.health, 20, "d={d}");
            assert_eq!(l.brains[&id].plan.goal == Goal::Pursue, d > 2., "d={d}");
        }
    }
}

#[test]
fn one_committed_charge_only_intersects_a_body_at_start_of_step() {
    let (base, mut w) = arena();
    for creature in [true, false] {
        for d in [0.25, 0.499, 0.5, 0.50001, 0.501, 1.] {
            let mut l = base.clone();
            let id = summon(&mut l);
            let (mut a, mut p) = player(88, 6);
            let target = if creature {
                a.mode = Mode::Creative;
                let target = add(&mut l, Villager, 6, 0);
                defend(&mut l, id, target);
                Some(target)
            } else {
                None
            };
            l.tick_players(&mut w, [(&a, &p)]);
            assert_eq!(l.brains[&id].plan.goal, Goal::Pursue);
            reload(&mut l);
            move_to(&mut l, id, point(0, 0));
            let mut next = point(0, 0);
            next[0] += d;
            if let Some(target) = target {
                move_to(&mut l, target, next);
            } else {
                p.feet = next;
            }
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_actor(&mut w, &mut a, p.feet, false);
            let health = target.map_or(u16::from(a.vitals.health), |t| mob(&l, t).health);
            assert_eq!(
                health,
                if d <= 0.5 { 11 } else { 20 },
                "creature={creature} d={d}"
            );
        }
    }
}

#[test]
fn a_vex_dives_through_cover_and_strikes_on_arrival_after_reload() {
    for creature in [false, true] {
        let (mut l, mut w) = arena();
        let id = summon(&mut l);
        let (mut a, p) = player(79, 6);
        let target = if creature {
            a.mode = Mode::Creative;
            let t = add(&mut l, Villager, 6, 0);
            defend(&mut l, id, t);
            Some(t)
        } else {
            None
        };
        for t in 1..=20 {
            if t == 2 {
                cover(&mut w, Block::Bedrock);
            }
            if t == 8 || t == 20 {
                reload(&mut l);
            }
            if let Some(target) = target {
                move_to(&mut l, target, p.feet);
            }
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_actor(&mut w, &mut a, p.feet, false);
            let at = mob(&l, id).at;
            if let Some((x, y)) = match t {
                1 => Some((0.048271, 0.013033)),
                2 => Some((0.140470, -0.039561)),
                16 => Some((4.282606, 0.873974)),
                19 => Some((5.551114, 1.487344)),
                _ => None,
            } {
                assert!(
                    (at[0] - 0.5 - x).abs() < 0.001 && (at[1] - Y as f32 - y).abs() < 0.001,
                    "t={t} {at:?}"
                );
            }
            let health = target.map_or(u16::from(a.vitals.health), |t| mob(&l, t).health);
            assert_eq!(
                health,
                if t == 20 { 11 } else { 20 },
                "t={t} creature={creature}"
            );
        }
        assert_eq!(pose(&l, id), MobSignal::Strike(0));
    }
}

#[test]
fn a_new_observer_cannot_inherit_an_incoming_charge() {
    let (mut l, mut w) = arena();
    let id = summon(&mut l);
    let (mut a, p) = player(88, 6);
    for _ in 0..19 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    reload(&mut l);
    a.mode = Mode::Creative;
    let (mut b, mut q) = player(89, 6);
    q.feet = mob(&l, id).at;
    l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    l.tick_actor(&mut w, &mut b, q.feet, false);
    assert_eq!(b.vitals.health, 20);
    assert_eq!(l.brains[&id].plan.focus, Some(Focus::Player(89)));
    assert_ne!(l.brains[&id].plan.goal, Goal::Pursue);
}

#[test]
fn a_staggered_group_has_direct_dives_and_misses_at_six_blocks() {
    let (base, mut w) = arena();
    let mut hits = Vec::new();
    for n in 0..64 {
        let mut l = base.clone();
        l.next_id = n;
        let id = summon(&mut l);
        let (mut a, p) = player(88, 6);
        let mut start = 0;
        for t in 1..=125 {
            l.tick_players(&mut w, [(&a, &p)]);
            if start == 0 && l.brains[&id].plan.goal == Goal::Pursue {
                start = t;
            }
            l.tick_actor(&mut w, &mut a, p.feet, false);
            if a.vitals.health < 20 {
                assert_eq!(a.vitals.health, 11);
                if (1..=4).contains(&start) {
                    assert_eq!(t, start + 19);
                }
                hits.push(t);
                break;
            }
            // With four steps of drift this pass brakes just short.
            if start == 5 && t == 24 {
                assert!(!l.brains[&id].navigation.vex_moving());
            }
        }
    }
    assert_eq!(hits.iter().min(), Some(&20));
    assert!(hits.contains(&22));
    assert!((1..64).contains(&hits.len()));
}

#[test]
fn the_attack_side_is_the_same_for_a_block_or_a_push_even_when_the_sword_passes_through() {
    for guard in [true, false] {
        let (mut l, mut w) = arena();
        let (mut a, mut p) = player(79, 6);
        p.yaw = -std::f32::consts::FRAC_PI_2;
        if guard {
            shield(&mut l, &mut w, &mut a, &p);
        }
        l.time = 10; // A ready guard and an immediate launch.
        let id = summon(&mut l);
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(l.brains[&id].plan.goal, Goal::Pursue);
        reload(&mut l);
        p.feet[0] = mob(&l, id).at[0] + 0.01;
        let x = p.feet[0];
        l.tick_players(&mut w, [(&a, &p)]);
        assert!(mob(&l, id).at[0] > x);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        if guard {
            assert_eq!(a.vitals.health, 20);
            assert_eq!(a.pack.items.belt[0].unwrap().meta, 10);
            assert_eq!(p.feet[0], x);
        } else {
            assert_eq!(a.vitals.health, 11);
            assert!(p.feet[0] > x);
        }
    }
}

#[test]
fn velocity_survives_reload_without_granting_a_saved_hit() {
    let (mut l, mut w) = arena();
    let id = summon(&mut l);
    let (a, p) = player(88, 6);
    l.tick_players(&mut w, [(&a, &p)]);
    let mut value = serde_json::to_value(&l.brains[&id]).unwrap();
    let flight = &value["navigation"]["vex"];
    assert_eq!(flight["wanted"], true);
    assert!(flight.get("origin").is_none());
    assert!(flight["velocity"][0].as_f64().unwrap() > 0.);
    for bad in [-3.1, 500.] {
        value["navigation"]["vex"]["velocity"][1] = serde_json::json!(bad);
        assert!(serde_json::from_value::<Brain>(value.clone()).is_err());
    }
    value["navigation"].as_object_mut().unwrap().remove("vex");
    let old: Brain = serde_json::from_value(value).unwrap();
    assert!(!old.navigation.vex_moving());
    assert_eq!(old.navigation.vex_origin(l.time), None);
    let mut restored = l.clone();
    reload(&mut restored);
    assert_eq!(restored.brains[&id].navigation.vex_origin(l.time), None);
    for _ in 0..24 {
        l.tick_players(&mut w, [(&a, &p)]);
        restored.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(mob(&l, id).at, mob(&restored, id).at);
    }
}
