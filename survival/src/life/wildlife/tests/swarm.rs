use super::*;
use Creature::Silverfish;

#[test]
fn approach_damage_repeats_and_reload_include_the_range_edge() {
    for (range, first) in [(1, 1), (6, 37), (10, 66), (16, 111)] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Silverfish, 0, 0);
        let (mut a, mut p) = player(7, range);
        let mut hits = vec![];
        for tick in 1i32..=155 {
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            if a.vitals.health < 20 {
                assert_eq!(a.vitals.health, 19);
                a.vitals = Default::default();
                hits.push(tick);
                if hits.len() == 2 {
                    break;
                }
                l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            }
            let mut view = mob(&l, id).as_view();
            l.signal_view(&mut view, mob(&l, id).age, None);
            let expected = hits.first().map_or(MobSignal::Follow, |t| {
                if tick - t < 8 {
                    MobSignal::Strike((tick - t) as u8)
                } else {
                    MobSignal::Follow
                }
            });
            assert_eq!(view.mob_signal(), expected);
        }
        println!("silverfish d{range} hits {hits:?}");
        assert_eq!(hits.len(), 2);
        assert!((hits[0] - first).abs() <= 3);
        assert_eq!(hits[1] - hits[0], 20);
    }
}

#[test]
fn idle_silverfish_can_burrow_behind_cover() {
    let (mut l, mut w, id, a, p) = behind_cover();
    for _ in 0..20 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert_eq!(w.get(0, Y - 1, 0), Block::InfestedStone);
    assert!(l.entities.iter().all(|e| e.id != id));
}

fn behind_cover() -> (Life, World, u64, Explorer, Player) {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Silverfish, 0, 0);
    let (a, mut p) = player(7, 16);
    p.feet[0] += 0.1;
    l.tick_players(&mut w, [(&a, &p)]);
    assert!(l.brains[&id].plan.focus.is_none());
    p.feet = point(6, 0);
    for x in -12..=12 {
        for y in Y..=Y + 3 {
            w.set(3, y, x, Block::Stone);
        }
    }
    (l, w, id, a, p)
}

#[test]
fn no_hidden_target_and_no_contact_through_thin_cover() {
    let (mut l, mut w, id, mut a, mut p) = behind_cover();
    // Keep the idle mob above ground until the player steps into view.
    l.rules.mob_griefing = false;
    for _ in 0..20 {
        l.tick_players(&mut w, [(&a, &p)]);
        assert!(l.brains[&id].plan.focus.is_none());
    }
    p.feet = point(2, 0);
    l.tick_players(&mut w, [(&a, &p)]);
    assert!(l.brains[&id].plan.focus.is_some());
    p.feet = point(4, 0);
    for _ in 0..25 {
        l.tick_players(&mut w, [(&a, &p)]);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        assert!(l.brains[&id].plan.focus.is_none());
        assert_eq!(a.vitals.health, 20);
    }
}
