// Each berry belongs to a different visitor. Play the same ambush
// against each of them and then a stranger, with and without a save.
#[test]
fn fox_guards_the_feeder_who_was_hit() {
    for owner in [42, 47, 91] {
        for restart in [false, true] {
            let mut g = Game::new(123);
            g.life.set_world_time(15000);
            g.player.sneaking = true;
            g.player.pitch = -0.49;
            for x in [7.5, 8.5] {
                g.life
                    .entity([x, 116., 6.5], Body::Creature(Creature::Fox), 10);
            }
            for (feeder, x) in [(42, 7.5), (47, 8.5)] {
                g.actor.owner = feeder;
                g.player.feet[0] = x;
                g.actor.pack.items.belt[0] = Some(Stack::one(199));
                g.press(0, Command::Use);
                assert!(g.actor.pack.items.belt[0].is_none());
            }
            g.wait(51);
            let kit = g
                .life
                .visible(g.player.feet)
                .into_iter()
                .find(|e| matches!(e.body, Body::Young(Creature::Fox)))
                .expect("both parents were fed");
            assert!(kit.bonded() && !kit.seated());
            g.actor.owner = owner;
            let [x, y, z] = kit.at;
            g.player.feet = [x + 2., y, z];
            g.life
                .entity([x + 1.2, y, z], Body::Creature(Creature::Zombie), 20);
            for _ in 0..24 {
                g.wait(1);
                if g.actor.vitals.health < 20 {
                    break;
                }
            }
            assert!(g.actor.vitals.health < 20);
            if restart {
                resume_watch(&mut g);
            }
            g.wait(8);
            let zombie = g
                .life
                .entities
                .iter()
                .find(|e| matches!(e.body, Body::Creature(Creature::Zombie)))
                .unwrap();
            assert_eq!(
                zombie.health,
                if owner == 91 { 20 } else { 19 },
                "visitor={owner} reload={restart}"
            );
        }
    }
}

#[test]
fn fox_den_needs_shade_and_quiet() {
    use rustcraft_survival::{environment::Weather, life::MobSignal};
    for body in [Body::Creature(Creature::Fox), Body::Young(Creature::Fox)] {
        for (roof, night, storm) in [
            (true, false, false),
            (true, true, false),
            (true, false, true),
            (false, false, false),
        ] {
            let mut g = Game::new(122);
            // Initialize the world weather clock before setting up a storm.
            g.wait(1);
            g.player.sneaking = true;
            g.life.entity([8.5, 116., 6.5], body, 10);
            g.life.entities[0].fleece = u8::from(matches!(body, Body::Young(_)));
            if roof {
                g.world.set(8, 118, 6, Block::Stone);
            }
            assert_eq!(
                g.world.light_at([8, 116, 6], 15),
                if roof { 14 } else { 15 }
            );
            if night {
                g.life.set_world_time(15000);
            }
            if storm {
                g.life.environment.weather = Weather::Thunder;
            }
            let sleeps = roof && !night && !storm;
            for _ in 0..139 {
                g.wait(1);
                if g.life.visible(g.player.feet)[0].fox_sleeping() {
                    break;
                }
            }
            assert_eq!(
                g.life.visible(g.player.feet)[0].fox_sleeping(),
                sleeps,
                "{body:?} roof={roof} night={night} storm={storm}"
            );
            resume_watch(&mut g);
            g.player.feet[2] = 7.5;
            g.wait(3);
            let fox = &g.life.visible(g.player.feet)[0];
            assert_eq!(fox.fox_sleeping(), sleeps);
            assert!(!fox.seated());
            g.player.sneaking = false;
            // Sleeping foxes wake immediately. An idle fox may finish its thought.
            g.wait(if sleeps { 1 } else { 7 });
            let fox = &g.life.visible(g.player.feet)[0];
            assert_eq!(
                fox.mob_signal(),
                MobSignal::Flee,
                "{body:?} roof={roof} night={night} storm={storm}"
            );
            assert!(!fox.fox_sleeping());
        }
    }
}
