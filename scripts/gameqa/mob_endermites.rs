#[test]
fn endermite_pearl_leaves_one_passenger_at_the_departure_point() {
    use rustcraft_survival::{
        Difficulty,
        progress::{Goal, Mode},
    };
    // At contact on tick six, these seeds draw 0, 1 and 19 of 20.
    for (seed, enabled, peaceful, blocked, creative, admitted) in [
        (24, true, false, false, false, true),
        (24, true, false, false, true, true),
        (1, true, false, false, false, false),
        (6, true, false, false, false, false),
        (24, false, false, false, false, false),
        (24, true, true, false, false, false),
        (24, true, false, true, false, false),
    ] {
        let mut g = Game::new(seed);
        g.life.rules.spawn_monsters = enabled;
        if peaceful {
            g.life.rules.difficulty = Difficulty::Peaceful;
        }
        if creative {
            g.actor.mode = Mode::Creative;
        }
        for y in 116..119 {
            g.world.set(8, y, 1, Block::Stone);
        }
        if blocked {
            g.world.set(8, 118, 2, Block::Stone);
        }
        g.actor.pack.items.belt[0] = stack(368, 1);
        g.press(0, Command::Use);
        g.player.feet[0] += 2.;
        let departure = g.player.feet;
        g.reload();
        g.wait(4);
        let out = g.step(None);
        assert_eq!(g.life.time, 6);
        assert_eq!(out.teleport.is_some(), !blocked);
        if let Some(feet) = out.teleport {
            g.player.relocate(feet);
            assert_ne!(g.player.feet, departure);
        }
        let mites = |game: &Game| {
            game.life
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::Creature(Creature::Endermite)))
                .map(|e| (e.id, e.at, e.health))
                .collect::<Vec<_>>()
        };
        let found = mites(&g);
        assert_eq!(
            found.len(),
            usize::from(admitted),
            "seed {seed}, creative {creative}, blocked {blocked}"
        );
        if admitted {
            assert_eq!((found[0].1, found[0].2), (departure, 8));
        }
        g.reload();
        assert_eq!(mites(&g), found);
        assert!(g.step(None).teleport.is_none());
        assert_eq!(mites(&g).len(), found.len());
        assert!(!g.actor.journal.has(Goal::Enemy));
        assert_eq!(g.actor.journal.count(Goal::Monsters), 0);
    }
}

#[test]
fn endermite_escapes_the_hunter_behind_glass() {
    for blocked in [true, false] {
        let mut g = Game::new(89);
        g.life.set_world_time(18000);
        g.life
            .entity([10.5, 116., 8.5], Body::Creature(Creature::Enderman), 40);
        g.life.entity(
            [if blocked { 12.5 } else { 11.5 }, 116., 8.5],
            Body::Creature(Creature::Endermite),
            8,
        );
        if blocked {
            for y in 116..119 {
                g.world.set(11, y, 8, Block::Glass);
            }
        }
        g.reload();
        assert_eq!(g.world.get(8, 115, 6), Block::Stone);
        g.wait(1);
        g.reload();
        assert_eq!(g.life.entities[0].health, 40);
        assert_eq!(g.life.entities[1].health, if blocked { 8 } else { 1 });
        assert_eq!(g.world.get(8, 115, 6), Block::Stone);
        g.wait(1);
        assert_eq!(g.life.entities[0].health, if blocked { 40 } else { 38 });
    }
}

#[test]
fn endermite_name_tag_survives_the_last_tick() {
    use rustcraft_survival::stonecutting::Target;
    for named in [false, true] {
        let mut g = Game::new(52);
        g.actor.mode = rustcraft_survival::progress::Mode::Creative;
        if named {
            g.world.set(10, 116, 8, Block::Anvil);
            g.actor.pack.items.belt[0] = stack(421, 1);
            g.actor.gear.levels = 1;
            g.player.yaw = std::f32::consts::FRAC_PI_2;
            g.player.pitch = -0.5;
            g.press(0, Command::Use);
            g.press(0, Command::MoveStack(Slot::Belt(0), Slot::Grid(0)));
            let offer = g.actor.tag_offer("Echo").unwrap();
            g.press(0, offer.command(Target::Slot(Slot::Belt(0))));
            g.press(0, Command::Close);
        }
        g.life
            .entity([8.5, 116., 6.5], Body::Creature(Creature::Endermite), 8);
        let id = g.life.entities[0].id;
        let mut saved = serde_json::to_value(&g.life).unwrap();
        saved["entities"][0]["age"] = 2398.into();
        g.life = serde_json::from_value(saved).unwrap();
        g.player.yaw = 0.;
        g.player.pitch = -0.63;
        g.step(named.then_some(Command::Use));
        assert_eq!(g.life.entities[0].id, id);
        assert_eq!(g.life.name_for(id), named.then_some("Echo"));
        g.reload();
        assert_eq!(g.world.get(8, 115, 6), Block::Stone);
        g.wait(1);
        assert_eq!(g.life.entities.len(), usize::from(named));
        g.reload();
        g.wait(2);
        assert_eq!(g.life.name_for(id), named.then_some("Echo"));
        assert_eq!(g.life.entities.first().map(|e| e.id), named.then_some(id));
    }
}
