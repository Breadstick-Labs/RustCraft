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
fn scan_includes_high_corners_and_a_dive_keeps_its_visible_owner_outside_the_box() {
    let (mut base, mut w) = arena();
    let mut at = point(0, 0);
    at[1] += 2.;
    base.entity(at, Body::Creature(Phantom), 20);
    let id = base.next_id;
    // Keep the airspace active independently of the target's range.
    let (mut a, p) = player(9, 0);
    a.mode = Mode::Creative;
    let (b, mut q) = player(3, 0);
    let [x, y, z] = at;
    for (dx, dy, dz, sneaking, can_see) in [
        (16.89, 64., -16., false, true),
        (16.91, 2., 0., false, false),
        (0., 2., 16.91, false, false),
        (0., 64.01, 0., false, false),
        (16.89, 64., -16., true, false),
    ] {
        let mut l = base.clone();
        q.feet = [x + dx, y + dy, z + dz];
        q.sneaking = sneaking;
        for _ in 0..10 {
            l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        }
        assert_eq!(
            pose(&l, id) == MobSignal::Follow,
            can_see,
            "{dx} {dy} {dz} {sneaking}"
        );
        if can_see {
            q.feet = [x + 22., y + 4., z];
            let (c, mut r) = player(1, 1);
            r.feet[1] = y + 5.;
            l.tick_players(&mut w, [(&c, &r), (&b, &q)]);
            assert_eq!(
                l.brains[&id].plan.focus,
                Some(brain::Focus::Player(b.owner))
            );
            q.feet[0] = x + ACTIVE_RADIUS + 1.;
            l.tick_players(&mut w, [(&c, &r), (&b, &q)]);
            assert_ne!(pose(&l, id), MobSignal::Follow);
        }
    }
}

#[test]
fn a_phantom_rechecks_the_eyes_at_contact_and_breaks_off_behind_a_pane() {
    for (layers, sneak, hits) in [(1, false, true), (1, true, false), (3, false, false)] {
        let (mut l, mut w) = arena();
        l.rules.difficulty = Difficulty::Normal;
        let (mut a, mut p) = player(7, 2);
        p.feet[0] = 2.8625;
        l.entity([1.9875, Y as f32 + 0.2, 0.5], Body::Creature(Phantom), 20);
        let id = l.next_id;
        for _ in 0..10 {
            l.tick_players(&mut w, [(&a, &p)]);
        }
        assert_eq!(pose(&l, id), MobSignal::Follow);
        assert!(l.brains[&id].contact_range(mob(&l, id), p.feet, l.time));
        l.brains.get_mut(&id).unwrap().next_attack = l.time;

        // Put the pane between the two bodies after target selection.
        // The standing eye ray just clears its near edge. Crouching lowers it.
        for y in Y..Y + layers {
            for z in -1..=1 {
                w.set(2, y, z, Block::GlassPane);
            }
        }
        p.sneaking = sneak;
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        let health = if hits { 18 } else { 20 };
        assert_eq!(a.vitals.health, health, "layers={layers} sneak={sneak}");
        assert_eq!(pose(&l, id) == MobSignal::Strike(0), hits);

        // Reopening the gap cannot resume the same dive, even after a save.
        for y in Y..Y + layers {
            for z in -1..=1 {
                w.set(2, y, z, Block::Air);
            }
        }
        p.sneaking = false;
        l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        l.tick_players(&mut w, [(&a, &p)]);
        assert!(l.brains[&id].plan.focus.is_none());
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        assert_eq!(a.vitals.health, health);
    }
}

#[test]
fn a_phantom_can_see_a_seated_player_under_a_low_overhang() {
    let (mut l, mut w) = arena();
    l.rules.difficulty = Difficulty::Normal;
    let (mut a, mut p) = player(7, 2);
    let seat = [2, Y, 0];
    let cushion = crate::furnishings::Cushion {
        color: 0,
        height: 16,
        rider: Some(a.owner),
    };
    l.furnishings.cushions.insert(seat, cushion);
    a.mount = Some(Ride::Cushion(seat));
    p.feet = cushion.seated(seat);
    l.entity([1.65, Y as f32 + 0.47, 0.5], Body::Creature(Phantom), 20);
    let id = l.next_id;
    for _ in 0..10 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert_eq!(pose(&l, id), MobSignal::Follow);
    assert!(l.brains[&id].contact_range(mob(&l, id), p.feet, l.time));
    l.brains.get_mut(&id).unwrap().next_attack = l.time;

    // Only the lower eye can still see under the overhang. The scan
    // and the last check before the bite must agree on the rider's eyes.
    w.set(1, Y + 1, 0, Block::Stone);
    let e = mob(&l, id);
    let start = above(e.at, e.gaze_height());
    assert!(!terrain::archer_sight(&mut w, start, p.eye().to_array()));
    assert!(terrain::archer_sight(
        &mut w,
        start,
        Observer::new(&a, &p).eye
    ));
    l.tick_avatar(&mut w, &mut a, &mut p, false);
    assert_eq!(a.vitals.health, 18);
    assert_eq!(pose(&l, id), MobSignal::Strike(0));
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
