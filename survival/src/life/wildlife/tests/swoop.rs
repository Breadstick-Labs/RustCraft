use super::*;
use crate::progress::Mode;
use Creature::Phantom;

const GROUND: i32 = Y - 24;

fn flight() -> (Life, World, Explorer, Player, u64) {
    let (mut l, mut w) = arena();
    for x in -9..=9 {
        for z in -10..=9 {
            w.set(x, GROUND - 1, z, Block::Stone);
            for y in GROUND..Y {
                w.set(x, y, z, Block::Air);
            }
        }
    }
    let (a, mut p) = player(7, 0);
    p.feet[1] = GROUND as f32;
    l.entity([0.5, p.feet[1] + 20., -5.5], Body::Creature(Phantom), 20);
    let id = l.next_id;
    (l, w, a, p, id)
}

fn pose(l: &Life, id: u64) -> MobSignal {
    let mut view = mob(l, id).as_view();
    l.signal_view(&mut view, mob(l, id).age, None);
    if matches!(
        view.mob_signal(),
        MobSignal::Follow | MobSignal::Flee | MobSignal::Strike(_)
    ) {
        assert!(view.aim_pitch().is_some());
    }
    view.mob_signal()
}

#[test]
fn dive_hits_once_and_recovers_altitude_before_a_second_pass() {
    for (difficulty, damage) in [
        (Difficulty::Easy, 2),
        (Difficulty::Normal, 2),
        (Difficulty::Hard, 3),
    ] {
        let (mut l, mut w, mut a, mut p, id) = flight();
        l.rules.difficulty = difficulty;
        let mut hit = None;
        let mut peak = 0f32;
        let mut lowest = 20f32;
        for t in 1..=285 {
            let prev = mob(&l, id).at;
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            let pos = mob(&l, id).at;
            peak = peak.max(dist(prev, pos).sqrt());
            lowest = lowest.min(pos[1] - p.feet[1]);
            if a.vitals.health < 20 && hit.is_none() {
                hit = Some(t);
                assert_eq!(a.vitals.health, 20 - damage);
                assert!((125..=139).contains(&t), "{t}");
            }
            let action = pose(&l, id);
            if let Some(first) = hit {
                match t - first {
                    n @ 0..=7 => assert_eq!(action, MobSignal::Strike(n as u8)),
                    8..=50 => assert_eq!(action, MobSignal::Flee),
                    90 => assert!(pos[1] > p.feet[1] + 17.),
                    _ => {}
                }
                assert!(a.vitals.health >= 20 - damage);
            } else if t > 12 {
                assert_eq!(action, MobSignal::Follow, "tick {t} at {pos:?}");
            }
            if matches!(t, 65 | 132 | 150) {
                l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            }
        }
        println!("phantom {difficulty:?} d6 y20 first={hit:?} peak={peak} minimum={lowest}");
        assert!(hit.is_some() && (0.28..=0.55).contains(&peak));
    }
}

#[test]
fn eyes_cover_cats_wounds_and_lost_players_cancel_pending_sweeps() {
    for reason in ["roof", "wall", "cat", "injury", "creative", "disconnect"] {
        let (mut l, mut w, mut a, mut p, id) = flight();
        for t in 1..=158 {
            match (t, reason) {
                (1, "roof") | (113, "wall") => {
                    for x in -2..=2 {
                        for z in -3..=1 {
                            w.set(x, GROUND + 3, z, Block::Stone);
                        }
                    }
                }
                (38, "cat") => l.entity([3.5, p.feet[1], 0.5], Body::Creature(Creature::Cat), 10),
                (38, "injury") => l.entities[0].health -= 1,
                (120, "creative") => a.mode = Mode::Creative,
                (120, "disconnect") => a.owner += 1,
                _ => {}
            }
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            assert_eq!(a.vitals.health, 20, "{reason} t{t}");
            if reason != "roof" && t == 30 {
                assert_eq!(pose(&l, id), MobSignal::Follow);
            }
            if t == 125 {
                assert_ne!(pose(&l, id), MobSignal::Follow, "{reason}");
            }
        }
    }
}

#[test]
fn chooses_highest_visible_player_independent_of_order_and_burns_in_the_day() {
    for reverse in [true, false] {
        let (mut l, mut w, a, p, id) = flight();
        let (b, mut q) = player(1, 3);
        q.feet[1] = p.feet[1] + 1.;
        for _ in 0..12 {
            let mut players = [(&a, &p), (&b, &q)];
            if reverse {
                players.reverse();
            }
            l.tick_players(&mut w, players);
        }
        assert!(matches!(
            l.brains[&id].plan.focus,
            Some(brain::Focus::Player(1))
        ));
        assert!(!l.burning.contains_key(&id));
        l.set_world_time(6000);
        for _ in 0..30 {
            l.tick_players(&mut w, [(&a, &p)]);
        }
        assert!(l.burning.contains_key(&id));
    }
}

#[test]
fn phantom_search_overlaps_feline_bodies_even_behind_cover() {
    let (mut base, mut w, a, p, id) = flight();
    for _ in 1..13 {
        base.tick_players(&mut w, [(&a, &p)]);
    }
    let [x, y, z] = mob(&base, id).at;
    w.set(3, y.floor() as i32, -6, Block::Stone);
    for (young, dx, dy, dz, breaks_off) in [
        (false, 16.74, 0., 0., true),
        (false, 16.75, 0., 0., false),
        (false, 15., 15., 15., true),
        (false, 0., 16.49, 0., true),
        (false, 0., 16.51, 0., false),
        (false, 0., -16.69, 0., true),
        (false, 0., -16.71, 0., false),
        (true, -16.59, 0., 0., true),
        (true, -16.61, 0., 0., false),
        (true, 0., -16.34, 0., true),
        (true, 0., -16.36, 0., false),
    ] {
        let mut l = base.clone();
        let body = if young {
            Body::Young(Creature::Cat)
        } else {
            Body::Creature(Creature::Cat)
        };
        l.entity([x + dx, y + dy, z + dz], body, 10);
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(
            pose(&l, id) != MobSignal::Follow,
            breaks_off,
            "{body:?} {dx} {dy} {dz}"
        );
    }
    base.entity([x + 6., y, z], Body::Creature(Creature::Cat), 0);
    base.tick_players(&mut w, [(&a, &p)]);
    assert_eq!(pose(&base, id), MobSignal::Follow);
}
