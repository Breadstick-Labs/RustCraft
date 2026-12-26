// The pen starts without any links. Compare naturally occupied seats on the
// last exposed tick with those restored after the species change.
#[test]
fn nursery_exposure_preserves_only_the_existing_passengers() {
    use Creature::{Hoglin, Piglin, Pigman, Zoglin};
    for (seed, riders) in [(5, &[][..]), (1, &[5]), (18, &[2, 5]), (12, &[4, 3, 2])] {
        let mut g = hoglin_nursery(Body::Young(Hoglin), seed, false);
        g.wait(300);
        let seats = g.life.jockeys().to_vec();
        assert_eq!(seats.iter().map(|j| j.rider).collect::<Vec<_>>(), riders);
        for (mount, passenger) in [(Hoglin, Piglin), (Zoglin, Pigman)] {
            for save in [false, true] {
                if save {
                    g.reload();
                }
                assert!(g.life.valid_horses());
                assert_eq!(g.life.jockeys(), seats, "seed {seed}");
                let at = |id, kind| {
                    let e = g.life.entities.iter().find(|e| e.id == id).unwrap();
                    assert!(matches!(e.body, Body::Young(k) if k == kind));
                    e.at
                };
                let [x, y, z] = at(1, mount);
                for id in 2..=6 {
                    at(id, passenger);
                }
                for (i, seat) in seats.iter().enumerate() {
                    assert_eq!(seat.mount, 1);
                    assert_eq!(
                        at(seat.rider, passenger),
                        [x, y + [0.6875, 1.48, 2.2725][i], z]
                    );
                }
            }
            g.step(None);
        }
        assert_eq!(g.life.jockeys(), seats);
    }
}

#[test]
fn nursery_nether_residency_interrupts_the_exposure_clock() {
    let mut g = hoglin_nursery(Body::Young(Creature::Hoglin), 12, false);
    g.wait(300);
    let seats = g.life.jockeys().to_vec();
    assert_eq!(seats.len(), 3);
    // Keep the same herd and its world-clock history in matching pens.
    g.world = hoglin_nursery(Body::Young(Creature::Hoglin), 12, true).world;
    g.step(None);
    g.reload();
    assert_eq!(g.life.jockeys(), seats);
    g.world = hoglin_nursery(Body::Young(Creature::Hoglin), 12, false).world;
    g.wait(300);
    let calf = |g: &Game| g.life.entities.iter().find(|e| e.id == 1).unwrap().body;
    assert!(matches!(calf(&g), Body::Young(Creature::Hoglin)));
    g.step(None);
    assert!(matches!(calf(&g), Body::Young(Creature::Zoglin)));
}

#[test]
fn nursery_striking_the_middle_rider_releases_only_unsupported_seats() {
    for converted in [false, true] {
        let mut g = hoglin_nursery(Body::Young(Creature::Hoglin), 12, false);
        g.wait(if converted { 301 } else { 299 });
        g.reload();
        let links = g.life.jockeys().to_vec();
        assert_eq!(links.len(), 3);
        let middle = links[1].rider;
        let e = g.life.entities.iter_mut().find(|e| e.id == middle).unwrap();
        // Only the living Piglin dismounts on a nonlethal blow.
        if converted {
            e.health = 1;
        }
        let [x, _, z] = e.at;
        g.player.feet = [x, 109., z + 1.5];
        g.player.pitch = 0.15;
        g.press(0, Command::Attack);
        let hit = g.life.entities.iter().find(|e| e.id == middle);
        if converted {
            assert!(hit.is_none());
        } else {
            assert!(hit.is_some_and(|e| (1..16).contains(&e.health)));
        }
        assert_eq!(g.life.jockeys(), &links[..1]);
        g.reload();
        g.step(None);
        assert_eq!(g.life.jockeys(), &links[..1]);
        assert!(g.life.valid_horses());
    }
}
