#[test]
fn spear_recharge_restarts_on_load_and_on_a_hand_change() {
    for (id, period) in [
        (533, 13),
        (534, 15),
        (535, 18),
        (536, 19),
        (537, 19),
        (538, 21),
        (539, 23),
    ] {
        for switch in [false, true] {
            for reload in [false, true] {
                let mut g = Game::new(73);
                g.actor.pack.items.belt[0] = stack(id, 1);
                g.actor.pack.items.belt[1] = stack(267, 1);
                if switch {
                    g.player.slot = 1;
                    g.wait(1);
                } else {
                    assert!(g.press(0, Command::Attack).thrust.is_some());
                }
                if reload {
                    g.wait(5);
                    g.reload();
                }
                let start = g.life.time + u64::from(switch || reload);
                while g.life.time < start + period - 1 {
                    assert!(
                        g.press(0, Command::Attack).thrust.is_none(),
                        "{id} switch {switch} reload {reload} at {}",
                        g.life.time - start
                    );
                }
                assert!(g.press(0, Command::Attack).thrust.is_some());
                assert_eq!(g.life.time, start + period);
            }
        }
    }
}

#[test]
fn spear_recharge_follows_the_player_between_parked_worlds() {
    use rustcraft_survival::travel::{Dimension, Travel};

    for (source, destination) in [(50_000, 100), (100, 50_000), (100, 0)] {
        let mut g = Game::new(73);
        g.life.time = source;
        g.actor.pack.items.belt[0] = stack(536, 1);
        assert!(g.press(0, Command::Attack).thrust.is_some());
        g.wait(6);
        g.life
            .depart_world(&mut g.world, &mut g.actor, g.player.feet);
        g.world = World::with_generator(73, Dimension::End.generator());
        g.life = Life::default();
        g.life.time = destination;
        g.actor.journey.dimension = Dimension::End;
        let trip = Travel {
            dest: Dimension::End,
            from: [0, 70, 0],
            return_home: false,
        };
        let landing = g.life.arrive(&mut g.world, &mut g.actor, trip);
        g.player.relocate(landing);
        for elapsed in 7..=19 {
            assert_eq!(
                g.press(0, Command::Attack).thrust.is_some(),
                elapsed == 19,
                "{source} to {destination}, elapsed {elapsed}"
            );
        }
    }
}
