use super::*;
use Creature::*;

const HEAD: Cell = [0, 70, 0];

#[test]
fn rest_threats_follow_species_and_age_not_the_spawn_population() {
    let visitor = Explorer::default();
    for (body, safe) in [
        (Body::Creature(Giant), false),
        (Body::Creature(Blaze), false),
        (Body::Young(Zombie), false),
        (Body::Young(Piglin), false),
        (Body::Young(Zoglin), false),
        (Body::Creature(Shulker), true),
        (Body::Creature(Hoglin), true),
        (Body::Creature(Phantom), true),
        (Body::Creature(Pigman), true),
        (Body::Young(Hoglin), true),
        (Body::Creature(SulfurCube), true),
    ] {
        let mut life = Life::default();
        life.entity([2.5, 70., 0.5], body, 1);
        assert_eq!(life.safe_to_rest(HEAD, &visitor), safe, "{body:?}");
        let builder = Explorer {
            mode: Mode::Creative,
            ..Default::default()
        };
        assert!(life.safe_to_rest(HEAD, &builder), "{body:?}");
        life.entities[0].health = 0;
        assert!(life.safe_to_rest(HEAD, &visitor), "{body:?}");
    }
}

#[test]
fn rest_threats_use_the_actual_body_at_the_edges_of_the_bed_search() {
    let mut life = Life::default();
    let visitor = Explorer::default();
    life.entity(center(HEAD), Body::Creature(Zombie), 20);
    for (at, adult, young) in [
        ([8.75, 70., 0.5], false, true),
        ([-7.75, 70., 0.5], false, true),
        ([0.5, 70., 8.75], false, true),
        ([0.5, 70., -7.75], false, true),
        ([9., 70., 0.5], true, true),
        ([0.5, 63.5, 0.5], false, true),
        ([0.5, 63., 0.5], true, true),
        ([0.5, 75., 0.5], false, false),
        ([0.5, 75.25, 0.5], true, true),
    ] {
        life.entities[0].at = at;
        for (body, safe) in [
            (Body::Creature(Zombie), adult),
            (Body::Young(Zombie), young),
        ] {
            life.entities[0].body = body;
            assert_eq!(
                life.safe_to_rest(HEAD, &visitor),
                safe,
                "{body:?} at {at:?}"
            );
        }
    }
}

#[test]
fn rest_threats_check_the_pigman_alarm_owner_even_after_reload() {
    let mut life = Life::default();
    let attacker = Explorer {
        owner: 9,
        ..Default::default()
    };
    let friend = Explorer {
        owner: 3,
        ..Default::default()
    };
    life.entity([2.5, 70., 0.5], Body::Young(Pigman), 20);
    let id = life.entities[0].id;
    life.alarm(id, attacker.owner, center(HEAD));
    let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    assert!(!life.safe_to_rest(HEAD, &attacker));
    assert!(life.safe_to_rest(HEAD, &friend));
    // Ownerless legacy anger still reaches either visitor until it expires.
    life.brains.remove(&id);
    assert!(!life.safe_to_rest(HEAD, &friend));
    life.time = life.environment.angry[&id];
    assert!(life.safe_to_rest(HEAD, &attacker));
    assert!(life.safe_to_rest(HEAD, &friend));
}
