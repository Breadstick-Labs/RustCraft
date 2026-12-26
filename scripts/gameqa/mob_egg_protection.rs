fn egg_on_sand(seed: u64, griefing: bool) -> Game {
    let mut g = Game::new(seed);
    g.life.rules.mob_griefing = griefing;
    g.life.set_world_time(17_000);
    g.world.set(8, 114, 6, Block::Stone);
    g.world.set(8, 115, 6, Block::Sand);
    g.actor.pack.items.belt[0] = stack(4376, 1);
    g.player.pitch = -0.64;
    g.press(0, Command::Use);
    g.inventory(&[None]);
    assert_eq!(g.world.get(8, 116, 6), Block::TurtleEgg);
    g
}

#[test]
fn egg_protection_applies_to_mobs_but_not_players_after_reload() {
    use Creature::{Cow, Drowned, Frostbite, Husk, Pigman, Turtle, Zombie};
    // These seeds give the first mob or owner 42 a successful step roll on tick two.
    for griefing in [true, false] {
        for kind in [Cow, Zombie, Husk, Pigman, Drowned, Frostbite, Turtle] {
            let mut g = egg_on_sand(74, griefing);
            g.actor.mode = rustcraft_survival::progress::Mode::Creative;
            g.life
                .entity([8.5, 116.4375, 6.5], Body::Creature(kind), 10);
            g.reload();
            assert_eq!(g.life.rules.mob_griefing, griefing);
            g.wait(1);
            let expected = if griefing && kind != Turtle {
                Block::Air
            } else {
                Block::TurtleEgg
            };
            assert_eq!(
                g.world.get(8, 116, 6),
                expected,
                "{kind:?} griefing={griefing}"
            );
            assert_eq!(g.world.get(8, 115, 6), Block::Sand);
        }

        let mut g = egg_on_sand(66, griefing);
        g.player.feet = [8.5, 116.4375, 6.5];
        g.reload();
        g.wait(1);
        assert_eq!(g.world.get(8, 116, 6), Block::Air);
    }
}

#[test]
fn egg_protection_keeps_undead_from_seeking_the_clutch() {
    use Creature::{Drowned, Frostbite, Husk, Pigman, Zombie};
    use rustcraft_survival::life::villagers::{Origin, Outfit, Profession};

    for (kind, infected) in [
        (Zombie, false),
        (Zombie, true),
        (Husk, false),
        (Pigman, false),
        (Drowned, false),
        (Frostbite, false),
    ] {
        for young in [false, true] {
            let approach = |griefing, covered| {
                let mut g = egg_on_sand(141, griefing);
                g.actor.mode = rustcraft_survival::progress::Mode::Creative;
                if covered {
                    g.world.set(8, 118, 6, Block::Stone);
                }
                let body = if young {
                    Body::Young(kind)
                } else {
                    Body::Creature(kind)
                };
                g.life.entity([8.5, 116., 11.5], body, 20);
                if infected {
                    g.life.entities[0].fleece = Outfit {
                        origin: Origin::Desert,
                        profession: Profession::Unemployed,
                    }
                    .code();
                }
                g.reload();
                assert_eq!(g.life.entities[0].zombie_villager().is_some(), infected);
                g.wait(15);
                g.reload();
                g.wait(25);
                assert_eq!(g.world.get(8, 116, 6), Block::TurtleEgg);
                let position = g.life.entities[0].at;
                // Include the successful step roll at tick 153.
                g.wait(120);
                let expected = if griefing && !covered {
                    Block::Air
                } else {
                    Block::TurtleEgg
                };
                assert_eq!(g.world.get(8, 115, 6), Block::Sand);
                assert_eq!(
                    g.world.get(8, 116, 6),
                    expected,
                    "{kind:?} young={young} infected={infected} griefing={griefing} covered={covered}"
                );
                position
            };
            let idle = approach(true, true);
            let walking = approach(true, false);
            assert!(walking[2] < 9. && walking[0] == 8.5, "{kind:?} {walking:?}");
            assert_ne!(walking, idle);
            assert_eq!(approach(false, false), idle, "{kind:?}");
        }
    }
}
