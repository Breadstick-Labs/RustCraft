use super::*;
use Creature::Panda;

fn panda(l: &mut Life, x: i32, z: i32, coat: u8, cub: bool) -> u64 {
    l.entity(
        point(x, z),
        if cub {
            Body::Young(Panda)
        } else {
            Body::Creature(Panda)
        },
        if coat == 5 { 10 } else { 20 },
    );
    let e = l.entities.last_mut().unwrap();
    e.paint(coat);
    e.id
}

#[test]
fn panda_a_warning_bite_stops_unless_aggressive_even_for_a_cub() {
    for cub in [false, true] {
        for (coat, difficulty, damage) in [
            (0, Difficulty::Normal, 6),
            (6, Difficulty::Peaceful, 0),
            (6, Difficulty::Easy, 4),
            (6, Difficulty::Normal, 6),
            (6, Difficulty::Hard, 9),
        ] {
            let (mut l, mut w) = arena();
            l.rules.difficulty = difficulty;
            let id = panda(&mut l, 0, 0, coat, cub);
            let (mut a, mut p) = player(45, -1);
            let (mut b, mut q) = player(48, 1);
            l.alarm(id, a.owner, p.feet);
            let mut hits = vec![];
            for t in 1..=65 {
                p.feet = point(-1, 0);
                a.vitals.health = 20;
                l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
                l.tick_avatar(&mut w, &mut b, &mut q, false);
                l.tick_avatar(&mut w, &mut a, &mut p, false);
                assert_eq!(b.vitals.health, 20);
                if a.vitals.health < 20 {
                    assert_eq!(a.vitals.health, 20 - damage);
                    hits.push(t);
                }
                if [13, 21, 22, 40].contains(&t) {
                    l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
                }
            }
            let expected = if damage == 0 {
                vec![]
            } else if coat == 6 {
                vec![21, 41, 61]
            } else {
                vec![21]
            };
            assert_eq!(hits, expected, "{cub} {difficulty:?} {coat}");
        }
    }
}

#[test]
fn panda_receives_help_only_from_aggressive_neighbors() {
    let (mut l, w) = arena();
    let hit = panda(&mut l, 0, 0, 0, true);
    let nearby = panda(&mut l, 0, 3, 0, false);
    let helper = panda(&mut l, 17, 0, 6, false);
    let distant = panda(&mut l, 18, 0, 6, false);
    l.entity(point(-1, 0), Body::Creature(Creature::Husk), 20);
    let attacker =
        Mob::snapshot(l.entities.last().unwrap(), &l.environment, false, l.time).unwrap();
    l.creature_strike(&w, hit, attacker);
    let saved = serde_json::to_vec(&l).unwrap();
    l = serde_json::from_slice(&saved).unwrap();
    for id in [hit, helper] {
        assert_eq!(l.brains[&id].defend, Some((attacker.id, 100)));
    }
    for id in [nearby, distant] {
        assert!(l.brains.get(&id).is_none_or(|b| b.defend.is_none()));
    }
}

#[test]
fn panda_retaliation_against_a_creature_uses_the_same_warning_rule() {
    for (coat, bites) in [(0, 1), (6, 2)] {
        let (mut l, mut w) = arena();
        let hit = panda(&mut l, 0, 0, coat, false);
        l.entity(point(-1, 0), Body::Creature(Creature::Husk), 20);
        let attacker =
            Mob::snapshot(l.entities.last().unwrap(), &l.environment, false, l.time).unwrap();
        l.creature_strike(&w, hit, attacker);
        for n in 1..=41 {
            l.entities
                .iter_mut()
                .find(|e| e.id == attacker.id)
                .unwrap()
                .at = point(-1, 0);
            l.entities.iter_mut().find(|e| e.id == hit).unwrap().at = point(0, 0);
            ticks(&mut l, &mut w, point(23, 0), 1);
            if n == 21 {
                l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
                assert_eq!(mob(&l, attacker.id).health, 15);
            }
        }
        assert_eq!(mob(&l, attacker.id).health, 21 - 6 * bites);
    }
}

#[test]
fn panda_creation_retires_an_unallocated_sneeze() {
    let (mut l, mut w) = arena();
    let first = panda(&mut l, 0, 0, 0, false);
    ticks(&mut l, &mut w, point(6, 0), 1);
    let mut state = serde_json::to_value(&l).unwrap();
    let brains = &mut state["brains"];
    let mut pending = brains[first.to_string()].clone();
    assert!(pending.is_object());
    assert!(pending.get("panda").is_none());
    pending["panda"] = serde_json::json!({"Sneeze":20});
    brains[(first + 1).to_string()] = pending;
    l = serde_json::from_value(state).unwrap();
    let birth = panda(&mut l, 3, 0, 5, true);
    assert_eq!(birth, first + 1);
    assert!(!l.brains.contains_key(&birth));
    assert!(l.brains.contains_key(&first));
}

mod meals;
