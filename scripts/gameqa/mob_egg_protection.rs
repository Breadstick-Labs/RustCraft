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

fn use_egg_mount(g: &mut Game, item: Option<Stack>) -> Option<[f32; 3]> {
    g.actor.pack.items.belt[0] = item;
    g.player.feet = [8.5, 116., 9.5];
    g.player.pitch = -0.25;
    let aim = Aim {
        feet: g.player.feet,
        slot: 0,
        direction: g.player.forward().into(),
        hit: None,
        can_place: false,
    };
    g.life
        .act(&mut g.world, &mut g.actor, aim, false, Some(Command::Use))
        .teleport
}

fn egg_mount_step(g: &mut Game, forward: f32, pitch: f32) {
    g.player.pitch = pitch;
    g.actor.select_hand(0);
    g.life
        .control_mount(&g.actor, &g.player, Some(([0., forward], false)), false);
    g.life.tick_players(&mut g.world, [(&g.actor, &g.player)]);
    g.life
        .tick_avatar(&mut g.world, &mut g.actor, &mut g.player, false);
}

#[test]
fn egg_protection_follows_the_driven_mount_after_reload() {
    use Creature::{CamelHusk, HappyGhast, Horse, Nautilus, Parched, Strider};
    use rustcraft_survival::life::{Jockey, Weapon};

    // On tick two, 66 selects the player, 73 the passenger and 74 the mount.
    for kind in [Horse, CamelHusk, Strider, Nautilus, HappyGhast] {
        for (seed, griefing) in [(66, true), (73, true), (74, false), (74, true)] {
            for moving in [false, true] {
                let mut g = egg_on_sand(seed, !griefing);
                assert!(
                    g.life
                        .change(&mut g.world, [8, 116, 6], Block::TurtleEgg2Quartet)
                );
                g.life
                    .entity([8.5, 116.4375, 6.5], Body::Creature(kind), 10);
                if kind == Horse {
                    let mut data = serde_json::to_value(&g.life).unwrap();
                    data["horses"]["1"]["tamer"] = g.actor.owner.into();
                    g.life = serde_json::from_value(data).unwrap();
                } else if kind == CamelHusk {
                    g.life
                        .entity([8.5, 117.7375, 7.], Body::Creature(Parched), 10);
                    g.life.entities[1].kit = g.life.entities[1].kit.with_weapon(Weapon::Bow);
                    let mut data = serde_json::to_value(&g.life).unwrap();
                    data["jockeys"] = serde_json::json!([Jockey { mount: 1, rider: 2 }]);
                    g.life = serde_json::from_value(data).unwrap();
                } else if kind == Nautilus {
                    use_egg_mount(&mut g, stack(518, 1));
                    g.inventory(&[None]);
                }
                let tack = if kind == HappyGhast { 708 } else { 329 };
                use_egg_mount(&mut g, stack(tack, 1));
                g.inventory(&[None]);
                let seat = use_egg_mount(&mut g, None).unwrap();
                g.player.relocate(seat);
                let ride = g.actor.mount.unwrap();
                if moving && kind == Strider {
                    g.actor.pack.items.belt[0] = stack(707, 1);
                }
                g.life.rules.mob_griefing = griefing;
                g.reload();
                assert_eq!(g.life.rules.mob_griefing, griefing);
                assert_eq!(g.world.get(8, 116, 6), Block::TurtleEgg2Quartet);
                // Floating at the exact height of a clutch is not a landing.
                let pitch = if kind == HappyGhast { -0.5 } else { 0. };
                egg_mount_step(&mut g, if moving { 0.5 } else { 0. }, pitch);
                g.reload();
                assert_eq!(g.actor.mount, Some(ride));
                assert!(g.life.valid_horses());
                assert_eq!(g.life.jockey_on(1), (kind == CamelHusk).then_some(2));
                let at = g.life.entities[0].at;
                assert_eq!(at[1], 116.4375);
                if moving {
                    assert!((6.0..6.5).contains(&at[2]), "{kind:?} {at:?}");
                } else if kind != Strider {
                    assert_eq!(at[2], 6.5, "{kind:?}");
                }
                let contact = kind != HappyGhast || moving;
                let expected = if griefing && contact && seed == 74 {
                    Block::TurtleEgg2Trio
                } else {
                    Block::TurtleEgg2Quartet
                };
                assert_eq!(
                    g.world.get(8, 116, 6),
                    expected,
                    "{kind:?} {moving} {seed} {griefing}"
                );
            }
        }
    }

    // Ground the flyer while eggs are protected. The third tick selects the
    // mount: only a supported, still-grounded hover should retain contact.
    for (descend, lift, remove) in [
        (true, false, false),
        (false, false, false),
        (true, true, false),
        (true, false, true),
    ] {
        let mut g = egg_on_sand(74 ^ 2u64.rotate_left(27) ^ 3u64.rotate_left(27), false);
        g.life
            .entity([8.5, 116.4375, 6.5], Body::Creature(HappyGhast), 10);
        use_egg_mount(&mut g, stack(708, 1));
        let seat = use_egg_mount(&mut g, None).unwrap();
        g.player.relocate(seat);
        egg_mount_step(&mut g, 0.5, if descend { -0.5 } else { 0. });
        g.reload();
        assert_eq!(g.world.get(8, 116, 6), Block::TurtleEgg);
        if remove {
            assert!(g.life.change(&mut g.world, [8, 116, 6], Block::Air));
        }
        g.life.rules.mob_griefing = true;
        egg_mount_step(&mut g, if lift { 0.5 } else { 0. }, 0.5);
        g.reload();
        assert_eq!(g.life.entities[0].at[1] > 116.4375, lift);
        let broken = descend && !lift && !remove;
        let expected = if broken || remove {
            Block::Air
        } else {
            Block::TurtleEgg
        };
        assert_eq!(g.world.get(8, 116, 6), expected);
        if remove {
            let saved = serde_json::to_value(&g.life).unwrap();
            assert!(
                saved["horses"]["1"]["motion"]["flight"]
                    .get("on_eggs")
                    .is_none()
            );
        }
    }
}

#[test]
fn egg_protection_applies_to_the_trap_horse_after_activation() {
    for (seed, griefing) in [(73, true), (74, false), (74, true)] {
        // Offset the successful step to tick three, after the trap springs.
        let mut g = egg_on_sand(
            seed ^ 2u64.rotate_left(27) ^ 3u64.rotate_left(27),
            !griefing,
        );
        assert!(
            g.life
                .change(&mut g.world, [8, 116, 6], Block::TurtleEgg2Quartet)
        );
        g.life.entity(
            [8.5, 116.4375, 6.5],
            Body::Creature(Creature::SkeletonHorse),
            15,
        );
        use_egg_mount(&mut g, stack(329, 1));
        let mut data = serde_json::to_value(&g.life).unwrap();
        data["horses"]["1"]["trap_age"] = 0.into();
        g.life = serde_json::from_value(data).unwrap();
        g.player.feet = [8.5, 116., 11.5];
        g.wait(1);
        g.life.rules.mob_griefing = griefing;
        g.reload();
        assert_eq!(g.world.get(8, 116, 6), Block::TurtleEgg2Quartet);
        g.wait(1);
        g.reload();
        let shown = g.life.visible(g.player.feet);
        let view = g
            .life
            .horse_view(g.player.feet, &shown, &g.actor, std::iter::empty());
        assert!(view.valid(&shown, &g.actor, 0));
        assert_eq!(
            view.animals.iter().find(|s| s.id == 1).unwrap().jockey,
            Some(2)
        );
        let expected = if griefing && seed == 74 {
            Block::TurtleEgg2Trio
        } else {
            Block::TurtleEgg2Quartet
        };
        assert_eq!(g.world.get(8, 116, 6), expected);
    }
}

#[test]
fn egg_protection_waits_for_the_diving_mount_to_land() {
    // Seed 3 wins the fall roll on tick three only. Seed 6 wins on ticks
    // three and four. Neither wins a standing step on either tick.
    for kind in [
        Creature::Nautilus,
        Creature::ZombieNautilus,
        Creature::Strider,
    ] {
        let strider = kind == Creature::Strider;
        let forward = if strider { 0.5 } else { 0. };
        for (seed, griefing) in [(3, true), (6, true), (6, false)] {
            for clearance in [-0.005, 0., 0.005, 0.015] {
                let mut g = egg_on_sand(seed, !griefing);
                assert!(
                    g.life
                        .change(&mut g.world, [8, 116, 6], Block::TurtleEgg2Quartet)
                );
                let shell = 116.4375;
                // Reverse two Strider descent steps individually so the zero
                // clearance case lands exactly on the shell after f32 rounding.
                let start = if strider {
                    shell + 0.24 + 0.24 + clearance
                } else {
                    shell + (0.0784 + clearance)
                };
                g.life.entity([8.5, start, 6.5], Body::Creature(kind), 10);
                if !strider {
                    use_egg_mount(&mut g, stack(518, 1));
                }
                use_egg_mount(&mut g, stack(329, 1));
                let seat = use_egg_mount(&mut g, None).unwrap();
                g.player.relocate(seat);
                let ride = g.actor.mount.unwrap();
                if strider {
                    g.actor.pack.items.belt[0] = stack(707, 1);
                }
                egg_mount_step(&mut g, forward, 0.);
                assert_eq!(
                    g.life.entities[0].at[1],
                    if strider { start - 0.24 } else { start }
                );
                g.life.rules.mob_griefing = griefing;
                g.reload();
                assert_eq!(g.world.get(8, 116, 6), Block::TurtleEgg2Quartet);
                for tick in [3, 4] {
                    egg_mount_step(&mut g, forward, 0.);
                    g.reload();
                    assert_eq!(g.life.time, tick);
                    assert_eq!(g.actor.mount, Some(ride));
                    assert!(g.life.valid_horses());
                    let landed = clearance <= 0. || tick == 4;
                    let y = g.life.entities[0].at[1];
                    if landed {
                        assert_eq!(y, shell);
                    } else {
                        assert!(y > shell && (y - shell - clearance).abs() < 0.00001);
                    }
                    let expected = if griefing && landed && (clearance <= 0. || seed == 6) {
                        Block::TurtleEgg2Trio
                    } else {
                        Block::TurtleEgg2Quartet
                    };
                    assert_eq!(
                        g.world.get(8, 116, 6),
                        expected,
                        "{kind:?} at {y} on t{tick} seed {seed} griefing={griefing}"
                    );
                }
            }
        }
    }
}
