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

fn seat_egg_jockey(g: &mut Game, chick: bool, mut at: [f32; 3]) {
    use rustcraft_survival::life::Jockey;
    let mount = if chick {
        Body::Young(Creature::Chicken)
    } else {
        Body::Creature(Creature::Chicken)
    };
    g.life.entity(at, mount, 4);
    at[1] += if chick { 0.1875 } else { 0.5125 };
    g.life.entity(at, Body::Young(Creature::Frostbite), 20);
    let link = Jockey { mount: 1, rider: 2 };
    let mut save = serde_json::to_value(&g.life).unwrap();
    save["jockeys"] = serde_json::json!([link]);
    save["recovery"] = serde_json::json!({"patients": {}, "grateful": {}, "dizzy": {}, "cages": [], "jockey_chickens": [1]});
    g.life = serde_json::from_value(save).unwrap();
    g.reload();
    assert!(g.life.valid_horses());
    assert_eq!(g.life.jockeys(), &[link]);
}

#[test]
fn egg_protection_keeps_chick_jockeys_moving_after_reload() {
    for chick in [true, false] {
        for (griefing, covered) in [(true, false), (true, true), (false, false)] {
            let mut g = egg_on_sand(141, griefing);
            g.actor.mode = rustcraft_survival::progress::Mode::Creative;
            g.player.feet = [11.75, 116., 11.5];
            if covered {
                g.world.set(8, 118, 6, Block::Stone);
            }
            seat_egg_jockey(&mut g, chick, [8.5, 116., 11.5]);
            g.wait(8);
            g.reload();
            g.wait(71);
            g.reload();
            assert_eq!(g.world.get(8, 116, 6), Block::TurtleEgg);
            let reached = griefing && !covered;
            assert_eq!(g.life.entities[0].at[1] == 116.4375, reached);
            g.wait(81);
            g.reload();
            assert!(g.life.valid_horses());
            assert_eq!(g.life.jockeys().len(), 1);
            assert_eq!(
                g.world.get(8, 116, 6),
                if reached {
                    Block::Air
                } else {
                    Block::TurtleEgg
                }
            );
        }
    }
}

#[test]
fn egg_protection_rolls_once_for_the_mount_without_foraging() {
    // Tick two has no prior steering order. Tick three uses the player's
    // pursuit order instead. These seeds select the mount or rider alone.
    for chase in [false, true] {
        let shift = if chase {
            2u64.rotate_left(27) ^ 3u64.rotate_left(27)
        } else {
            0
        };
        for (seed, griefing) in [(74, true), (73, true), (74, false)] {
            let mut g = egg_on_sand(seed ^ shift, griefing);
            assert!(
                g.life
                    .change(&mut g.world, [8, 116, 6], Block::TurtleEgg2Quartet)
            );
            seat_egg_jockey(&mut g, true, [8.5, 116.4375, 6.5]);
            if chase {
                g.wait(1);
                g.reload();
                assert_eq!(g.world.get(8, 116, 6), Block::TurtleEgg2Quartet);
            }
            g.wait(1);
            g.reload();
            assert!(g.life.valid_horses());
            assert_eq!(g.life.jockeys().len(), 1);
            let at = g.life.entities[0].at;
            assert_eq!(at[1], 116.4375);
            assert_eq!(at[2] > 6.5, chase);
            let expected = if seed == 74 && griefing {
                Block::TurtleEgg2Trio
            } else {
                Block::TurtleEgg2Quartet
            };
            assert_eq!(g.world.get(8, 116, 6), expected);
        }
    }
}
