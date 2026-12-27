fn hoglin_nursery(calf: Body, seed: u64, nether: bool) -> Game {
    let mut g = Game::new(seed);
    if nether {
        g.world = World::with_generator(seed, rustcraft_voxel::Generator::RegionalNether);
    }
    g.player.feet = [6.5, 109., 29.5];
    for x in 3..=10 {
        for z in (3..=10).chain(28..=30) {
            for y in 108..=113 {
                let wall = x == 3 || x == 10 || z == 3 || z == 10;
                g.world.set(
                    x,
                    y,
                    z,
                    if wall || y == 108 {
                        Block::Stone
                    } else {
                        Block::Air
                    },
                );
            }
        }
    }
    g.life.entity([6.5, 109., 6.5], calf, 40);
    for [dx, dz] in [[1., 0.], [-1., 0.], [0., 1.], [0., -1.], [1., 1.]] {
        g.life.entity(
            [6.5 + dx, 109., 6.5 + dz],
            Body::Young(Creature::Piglin),
            16,
        );
    }
    g
}

#[test]
fn hoglin_play_keeps_three_seats_across_a_save_then_dismounts() {
    let mut g = hoglin_nursery(Body::Young(Creature::Hoglin), 25, true);
    let mut saved = None;
    for tick in 1..=2200 {
        g.step(None);
        assert!(g.life.valid_horses());
        let seats = g.life.jockeys();
        assert!(seats.len() <= 3);
        let position = |id| g.life.entities.iter().find(|e| e.id == id).unwrap().at;
        let [x, y, z] = position(1);
        for (i, j) in seats.iter().enumerate() {
            assert_eq!(j.mount, 1);
            assert_eq!(position(j.rider), [x, y + [0.6875, 1.48, 2.2725][i], z]);
        }
        if let Some((id, when)) = saved {
            if seats.iter().all(|j| j.rider != id) {
                assert!(tick - when <= 600);
                return;
            }
        } else if seats.len() == 3 {
            let before = seats.to_vec();
            saved = Some((before[0].rider, tick));
            g.reload();
            assert_eq!(g.life.jockeys(), before);
        }
    }
    panic!("expected a full stack and a later dismount");
}

#[test]
fn hoglin_adults_never_offer_a_piglin_seat() {
    let mut g = hoglin_nursery(Body::Creature(Creature::Hoglin), 25, true);
    for turn in 0..1200 {
        if turn == 500 {
            g.reload();
        }
        g.step(None);
        assert!(g.life.jockeys().is_empty());
    }
    assert!(
        g.life
            .entities
            .iter()
            .any(|e| matches!(e.body, Body::Creature(Creature::Hoglin)))
    );
    assert!(
        g.life
            .entities
            .iter()
            .any(|e| matches!(e.body, Body::Young(Creature::Piglin)))
    );
}
