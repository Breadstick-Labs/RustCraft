use super::*;

#[test]
fn a_nearby_attacker_does_not_push_or_steer_the_lead_zombie() {
    let mut baseline = Vec::new();
    for paired in [false, true] {
        let (mut l, mut w) = arena();
        let loaded = w.loaded_count();
        let (mut a, p) = player(11, 0);
        let (b, q) = player(22, -12);
        let id = add(&mut l, Zombie, -1, 0);
        if paired {
            add(&mut l, Zombie, 1, 0);
        }
        l.alarm(id, a.owner, p.feet);
        for t in 1..=22 {
            if paired {
                if t == 7 || t == 11 {
                    reload(&mut l);
                }
                l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
            } else {
                l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
            }
            l.tick_actor(&mut w, &mut a, p.feet, false);
            let frame = (mob(&l, id).at, a.vitals.health);
            if paired {
                assert_eq!(frame, baseline[t - 1], "tick {t}");
            } else {
                baseline.push(frame);
            }
        }
        assert_eq!(w.loaded_count(), loaded);
    }
    for (step, gap) in [(1, 0.9471), (6, 0.4373), (7, 0.37537), (12, 0.30450)] {
        assert!((0.5 - baseline[step - 1].0[0] - gap).abs() < 0.0001);
    }
    assert_eq!(baseline[11].0, baseline[21].0);
    assert!(baseline[20].1 < baseline[0].1);
}

#[test]
fn a_cold_pursuit_cannot_coast_on_a_previous_stride() {
    let (mut l, mut w) = arena();
    let loaded = w.loaded_count();
    let (a, p) = player(11, 0);
    let (b, q) = player(22, 200);
    let id = add(&mut l, Zombie, -1, 0);
    l.alarm(id, a.owner, p.feet);
    for _ in 0..6 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    let before = mob(&l, id).at;
    assert!((0.5 - before[0] - 0.4373).abs() < 0.0001);
    l.tick_players(&mut w, [(&b, &q)]);
    reload(&mut l);
    for _ in 0..25 {
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(mob(&l, id).at, before);
    }
    assert_eq!(w.loaded_count(), loaded);
}

#[test]
fn a_close_step_never_requires_a_cold_column_at_the_players_far_edge() {
    let (mut l, mut w) = arena();
    let loaded = w.loaded_count();
    let (a, mut p) = player(11, 31);
    p.feet[0] = 31.9;
    for x in 29..=31 {
        w.set(x, Y - 1, 0, Block::Stone);
    }
    let id = add(&mut l, Zombie, 30, 0);
    let before = mob(&l, id).at;
    l.alarm(id, a.owner, p.feet);
    for _ in 0..15 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert_eq!(w.loaded_count(), loaded);
    assert_eq!(mob(&l, id).at, before);
    w.set(32, Y - 1, 0, Block::Stone);
    l.tick_players(&mut w, [(&a, &p)]);
    assert!(mob(&l, id).at[0] > before[0]);
}
