#[test]
fn passive_only_a_vacant_pig_gives_up_its_saddle_once() {
    let mut g = Game::new(31);
    g.life
        .entity([8.5, 116., 6.5], Body::Creature(Creature::Pig), 10);
    let id = g.life.entities[0].id;
    g.actor.pack.items.belt[0] = stack(329, 1);
    let mut guest = Explorer::default();
    guest.owner = 71;
    guest.pack.items.belt[0] = stack(359, 1);
    let saddles = |g: &Game| {
        g.life
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Drop(s) if s==Stack::one(329)))
            .count()
    };
    let use_hand = |g: &mut Game| {
        face_mount(g, id, 0.45);
        g.press(0, Command::Use);
    };
    use_hand(&mut g);
    g.inventory(&[]);
    use_hand(&mut g);
    assert!(g.actor.mount.is_some());
    std::mem::swap(&mut g.actor, &mut guest);
    use_hand(&mut g);
    g.inventory(&[stack(359, 1)]);
    g.life.validate_ride(&mut guest);
    assert!(guest.mount.is_some());
    assert!(g.actor.mount.is_none());
    std::mem::swap(&mut g.actor, &mut guest);
    g.press(0, Command::Dismount);
    assert!(g.actor.mount.is_none());
    std::mem::swap(&mut g.actor, &mut guest);
    use_hand(&mut g);
    assert_eq!(saddles(&g), 1);
    g.reload();
    use_hand(&mut g);
    assert_eq!(saddles(&g), 1);
    assert_eq!(g.actor.pack.items.belt[0].unwrap().damage(), 1);
    assert_eq!(g.actor.journal.used[&359], 1);
}

#[test]
fn passive_pig_lightning_preserves_youth_and_an_occupied_seat() {
    use Creature::{Pig, Pigman};
    use rustcraft_survival::{Difficulty, environment::Lightning};
    for difficulty in [Difficulty::Normal, Difficulty::Peaceful] {
        let mut g = Game::new(35);
        g.life.rules.spawn_monsters = true;
        g.life.rules.difficulty = difficulty;
        g.life.entity([8.5, 116., 6.5], Body::Creature(Pig), 10);
        g.life.entity([10.5, 116., 6.5], Body::Young(Pig), 10);
        g.actor.pack.items.belt[0] = stack(329, 1);
        let id = g.life.entities[0].id;
        for _ in 0..2 {
            face_mount(&mut g, id, 0.45);
            g.press(0, Command::Use);
        }
        assert!(g.actor.mount.is_some());
        g.reload();
        g.life.environment.lightning = Some(Lightning {
            at: [8, 116, 6],
            tick: g.life.time + 1,
        });
        g.wait(1);
        g.life.validate_ride(&mut g.actor);
        assert!(g.actor.mount.is_some());
        let expected = if difficulty == Difficulty::Normal {
            Pigman
        } else {
            Pig
        };
        assert!(matches!(g.life.entities[0].body,Body::Creature(k) if k==expected));
        assert!(matches!(g.life.entities[1].body,Body::Young(k) if k==expected));
        assert_eq!(
            g.life.entities[0].health,
            if expected == Pigman { 20 } else { 5 }
        );
        g.inventory(&[]);
        g.press(0, Command::Dismount);
        assert!(g.actor.mount.is_none());
        g.reload();
        g.wait(1);
        assert!(
            !g.life
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Drop(s) if s.id==329))
        );
    }
}

#[test]
fn passive_colored_eggs_hatch_only_on_a_successful_throw_after_restart() {
    use rustcraft_survival::progress::Goal;
    for (seed, n) in [(1, 1), (2, 0)] {
        for (meta, coat) in [(0, 0), (1, 2), (2, 1)] {
            let mut g = Game::new(seed);
            // Keep the seeded hatch roll on the sixth tick.
            for y in 116..=119 {
                g.world.set(8, y, 1, Block::Stone);
            }
            g.actor.pack.items.belt[0] = Some(Stack {
                meta,
                ..Stack::one(344)
            });
            g.player.pitch = 0.;
            g.press(0, Command::Use);
            g.wait(2);
            g.reload();
            assert!(matches!(
                g.life.entities[0].body,
                Body::Thrown { item: 344, .. }
            ));
            assert_eq!(g.life.entities[0].form.egg_color(), meta as u8);
            g.wait(6);
            g.inventory(&[]);
            assert_eq!(g.life.entities.len(), n, "seed {seed} meta {meta}");
            assert!(!g.actor.journal.has(Goal::Breed));
            assert_eq!(g.actor.journal.count(Goal::BreedAll), 0);
            for e in &g.life.entities {
                assert!(matches!(e.body, Body::Young(Creature::Chicken)));
                assert_eq!(e.form.coat(), coat);
            }
        }
    }
}

#[test]
fn passive_one_flower_serves_only_the_first_mooshroom_bowl() {
    for (young, coat, strike) in [
        (false, 1, false),
        (false, 0, false),
        (true, 1, false),
        (false, 1, true),
        (false, 0, true),
    ] {
        let mut g = Game::new(37);
        let kind = Creature::Mooshroom;
        let body = if young {
            Body::Young(kind)
        } else {
            Body::Creature(kind)
        };
        g.life.entity([8.5, 116., 6.5], body, 10);
        g.life.entities[0].paint(coat);
        let id = g.life.entities[0].id;
        let flower = Stack {
            meta: 9,
            ..Stack::one(250)
        };
        g.actor.pack.items.belt[0] = Some(Stack { count: 2, ..flower });
        g.actor.pack.items.belt[1] = stack(281, 1);
        let mut guest = Explorer::default();
        guest.owner = 71;
        guest.pack.items.belt[0] = stack(281, 1);
        let serve = |g: &mut Game, slot| {
            face_mount(g, id, if young { 0.35 } else { 0.7 });
            g.press(slot, Command::Use);
        };
        if strike {
            g.life.environment.lightning = Some(rustcraft_survival::environment::Lightning {
                at: [8, 116, 6],
                tick: g.life.time + 1,
            });
            g.wait(1);
            g.reload();
        }
        assert_eq!(g.life.entities[0].health, 10);
        let actual = coat ^ u8::from(strike);
        assert_eq!(g.life.entities[0].form.coat(), actual);
        let fed = !young && actual == 1;
        for _ in 0..2 {
            serve(&mut g, 0);
            assert_eq!(
                g.actor.pack.items.belt[0].unwrap().count,
                if fed { 1 } else { 2 }
            );
        }
        g.reload();
        std::mem::swap(&mut g.actor, &mut guest);
        serve(&mut g, 0);
        let plain = stack(if young { 281 } else { 282 }, 1);
        let first = if fed {
            Some(Stack {
                meta: 5,
                ..Stack::one(682)
            })
        } else {
            plain
        };
        g.inventory(&[first]);
        g.reload();
        std::mem::swap(&mut g.actor, &mut guest);
        serve(&mut g, 1);
        assert_eq!(g.actor.pack.items.belt[1], plain);
        assert_eq!(guest.pack.items.belt[0], first);
    }
}

#[test]
fn passive_chicken_jockey_requires_an_open_lane_after_restart() {
    use rustcraft_survival::life::Jockey;
    use serde_json::json;
    for blocked in [true, false] {
        let mut g = Game::new(25);
        g.life.set_world_time(18000);
        g.actor.owner = 39;
        g.player.feet = [6.5, 109., 8.5];
        for x in 0..16 {
            for z in 0..16 {
                g.world.set(x, 108, z, Block::Stone);
            }
            if blocked {
                for y in 109..114 {
                    g.world.set(x, y, 7, Block::Stone);
                }
            }
        }
        // Begin with a chicken one tick from adulthood and its existing rider.
        g.life
            .entity([6.5, 109., 5.5], Body::Young(Creature::Chicken), 4);
        g.life
            .entity([6.5, 109.1875, 5.5], Body::Young(Creature::Zombie), 20);
        let mut saved = serde_json::to_value(&g.life).unwrap();
        saved["entities"][0]["age"] = 23999.into();
        saved["jockeys"] = json!([Jockey { mount: 1, rider: 2 }]);
        saved["wild_since"] = json!({"1":0,"2":0});
        saved["recovery"] =
            json!({"patients":{},"grateful":{},"dizzy":{},"cages":[],"jockey_chickens":[1]});
        g.life = serde_json::from_value(saved).unwrap();
        assert!(g.life.valid_horses());
        g.wait(42);
        assert_eq!(g.life.entities[0].at[2], 5.5);
        g.reload();
        assert!(g.life.valid_horses());
        assert_eq!(g.world.get(6, 108, 5), Block::Stone);
        for t in 43..=51 {
            g.wait(1);
            let hen = &g.life.entities[0];
            let rider = &g.life.entities[1];
            assert!(matches!(hen.body, Body::Creature(Creature::Chicken)));
            assert!(matches!(rider.body, Body::Young(Creature::Zombie)));
            assert_eq!(rider.at, [hen.at[0], hen.at[1] + 0.5125, hen.at[2]]);
            assert_eq!(hen.at[2] > 5.5, !blocked, "t{t}");
            assert_eq!(
                g.actor.vitals.health,
                if !blocked && t == 51 { 17 } else { 20 },
                "t{t}"
            );
        }
    }
}

#[test]
fn passive_golden_dandelion_pauses_one_calf_until_unlocked() {
    let mut g = Game::new(46);
    for x in [8, 11] {
        g.life
            .entity([x as f32 + 0.5, 116., 6.5], Body::Young(Creature::Cow), 10);
    }
    let mut saved = serde_json::to_value(&g.life).unwrap();
    for calf in saved["entities"].as_array_mut().unwrap() {
        calf["age"] = 23998.into();
    }
    g.life = serde_json::from_value(saved).unwrap();
    let flower = Stack {
        meta: 4,
        ..Stack::one(250)
    };
    g.actor.pack.items.belt[0] = Some(Stack { count: 2, ..flower });
    g.actor.pack.items.belt[1] = stack(296, 50);
    let use_hand = |g: &mut Game, slot| {
        face_mount(g, 1, 0.35);
        g.press(slot, Command::Use);
    };
    use_hand(&mut g, 0);
    g.inventory(&[Some(flower), stack(296, 50)]);
    g.reload();
    use_hand(&mut g, 1);
    assert!(matches!(
        g.life.entities[0].body,
        Body::Young(Creature::Cow)
    ));
    assert!(matches!(
        g.life.entities[1].body,
        Body::Creature(Creature::Cow)
    ));
    g.inventory(&[Some(flower), stack(296, 50)]);
    g.wait(37);
    use_hand(&mut g, 0);
    g.inventory(&[Some(flower), stack(296, 50)]);
    g.reload();
    use_hand(&mut g, 0);
    g.inventory(&[None, stack(296, 50)]);
    for _ in 0..50 {
        use_hand(&mut g, 1);
        assert_eq!(g.notice(), Some(Feedback::Grew));
    }
    g.inventory(&[]);
    // Fifty meals leave 210 ticks of natural growth.
    g.wait(209);
    g.reload();
    assert!(matches!(
        g.life.entities[0].body,
        Body::Young(Creature::Cow)
    ));
    assert_eq!(g.world.get(8, 115, 6), Block::Stone);
    g.wait(1);
    assert!(matches!(
        g.life.entities[0].body,
        Body::Creature(Creature::Cow)
    ));
}

#[test]
fn passive_rainbow_wool_wraps_and_shears_the_original_dye() {
    for text in ["jeb_", "Jeb_"] {
        let mut g = Game::new(31);
        g.life
            .entity([8.5, 116., 6.5], Body::Creature(Creature::Sheep), 8);
        g.life.entities[0].paint(14);
        let mut saved = serde_json::to_value(&g.life).unwrap();
        saved["entities"][0]["age"] = 394.into();
        g.life = serde_json::from_value(saved).unwrap();
        g.actor.pack.items.belt[1] = stack(359, 1);
        let id = raid_tag(&mut g, text);
        let wool = |g: &Game, phase| {
            let visible = g.life.visible(g.player.feet);
            let ewe = visible.iter().find(|e| e.id == id).unwrap();
            assert_eq!(ewe.form.coat(), 14);
            assert_eq!(ewe.rainbow_wool_tick(), (text == "jeb_").then_some(phase));
        };
        wool(&g, 399);
        g.reload();
        wool(&g, 399);
        g.wait(1);
        wool(&g, 0);
        for _ in 0..2 {
            face_mount(&mut g, id, 0.65);
            g.press(1, Command::Use);
            g.reload();
            let mut drops = g.life.entities.iter().filter_map(|e| match e.body {
                Body::Drop(s) if s.id == 35 => Some(s),
                _ => None,
            });
            assert!(matches!(
                drops.next(),
                Some(Stack {
                    meta: 14,
                    count: 1..=3,
                    ..
                })
            ));
            assert!(drops.next().is_none());
            assert_eq!(g.actor.pack.items.belt[1].unwrap().damage(), 1);
            assert_eq!(g.life.name_for(id), Some(text));
            assert_eq!(
                g.life
                    .visible(g.player.feet)
                    .iter()
                    .find(|e| e.id == id)
                    .unwrap()
                    .form,
                Form::Wool {
                    dye: 14,
                    shorn: true
                }
            );
        }
    }
}

#[test]
fn passive_toast_keeps_its_underlying_coat_and_distinguishes_both_players() {
    use rustcraft_survival::Difficulty;
    for blocked in [false, true] {
        for coat in [2, 7] {
            for reversed in [true, false] {
                let mut g = Game::new(7);
                g.player.feet = [8.5, 116., 10.5];
                g.actor.pack.items.belt[0] = stack(585, 1);
                g.actor.select_hand(0);
                let mut guest = Explorer::default();
                guest.owner = 77;
                let mut p = Player::new(7);
                p.feet = [6., 116., 6.5];
                if blocked {
                    for x in 6..=10 {
                        for y in 116..118 {
                            g.world.set(x, y, 8, Block::Stone);
                        }
                    }
                }
                g.life
                    .entity([8.5, 116., 6.5], Body::Creature(Creature::Rabbit), 3);
                g.life.entities[0].paint(coat);
                let mut saved = serde_json::to_value(&g.life).unwrap();
                saved["names"] = serde_json::json!({"1":"Toast"});
                g.life = serde_json::from_value(saved).unwrap();
                for difficulty in [
                    Difficulty::Normal,
                    Difficulty::Normal,
                    Difficulty::Peaceful,
                    Difficulty::Normal,
                ] {
                    g.life.rules.difficulty = difficulty;
                    let pair = [(&g.actor, &g.player), (&guest, &p)];
                    if reversed {
                        g.life.tick_players(&mut g.world, pair.into_iter().rev());
                    } else {
                        g.life.tick_players(&mut g.world, pair);
                    }
                    g.life.tick_actor(&mut g.world, &mut guest, p.feet, false);
                    g.life
                        .tick_actor(&mut g.world, &mut g.actor, g.player.feet, false);
                    let live = serde_json::to_value(&g.life).unwrap();
                    let plan = &live["brains"]["1"]["plan"];
                    let pursue = coat == 7 && difficulty != Difficulty::Peaceful;
                    assert_eq!(plan["goal"] == "Pursue", pursue, "{plan}");
                    assert_eq!(plan["goal"] == "Follow", !blocked && !pursue, "{plan}");
                    if pursue {
                        assert_eq!(plan["focus"]["Player"], 77);
                    } else if !blocked {
                        assert_eq!(plan["destination"], serde_json::json!(g.player.feet));
                    }
                    for feet in [p.feet, g.player.feet] {
                        assert_eq!(g.life.visible(feet)[0].form.coat(), 6);
                    }
                    assert_eq!(g.life.entities[0].form.coat(), coat);
                    g.reload();
                    assert_eq!(g.world.get(8, 115, 6), Block::Stone);
                }
            }
        }
    }
}
