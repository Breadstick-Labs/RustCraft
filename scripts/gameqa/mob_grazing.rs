fn check_grazing_after_restart(mob_griefing: bool) {
    for (ground, plant) in [
        (Block::Dirt, Block::GrassTuft),
        (Block::Dirt, Block::Fern),
        (Block::Sand, Block::ShortDryGrass),
        (Block::Sand, Block::TallDryGrass),
        (Block::Grass, Block::Air),
        (Block::Dirt, Block::Air),
    ] {
        for young in [false, true] {
            let mut g = Game::new(31);
            g.life.rules.mob_griefing = mob_griefing;
            g.world.set(8, 114, 6, Block::Stone);
            g.world.set(8, 115, 6, ground);
            g.world.set(8, 116, 6, plant);
            let body = if young {
                Body::Young(Creature::Sheep)
            } else {
                Body::Creature(Creature::Sheep)
            };
            g.life.entity([8.5, 116., 6.5], body, 8);
            let id = g.life.entities[0].id;
            g.life.entities[0].paint(11);
            if !young {
                g.actor.pack.items.belt[0] = stack(359, 1);
                g.player.pitch = -0.4;
                g.press(0, Command::Use);
                assert_eq!(g.notice(), Some(Feedback::Sheared));
            }

            // This sheep finishes its first meal on tick 47. Restart before
            // the bite, then save and restore the resulting terrain and animal.
            g.wait(46 - g.life.time);
            g.reload();
            let edible = ground == Block::Grass || plant != Block::Air;
            let check = |g: &mut Game, ate: bool| {
                assert_eq!(g.life.rules.mob_griefing, mob_griefing);
                assert_eq!(g.world.get(8, 115, 6), ground);
                let expected = if ate && mob_griefing {
                    Block::Air
                } else {
                    plant
                };
                assert_eq!(g.world.get(8, 116, 6), expected, "{plant:?} young={young}");
                let sheep = g.life.entities.iter().find(|e| e.id == id).unwrap();
                assert_eq!(
                    sheep.form,
                    Form::Wool {
                        dye: 11,
                        shorn: !(young || ate)
                    }
                );
                let age = serde_json::to_value(sheep).unwrap()["age"]
                    .as_u64()
                    .unwrap();
                assert_eq!(age, g.life.time + if young && ate { 1_200 } else { 0 });
            };
            check(&mut g, false);
            g.wait(1);
            check(&mut g, edible);
            g.reload();
            g.wait(28);
            check(&mut g, edible);
        }
    }
}

#[test]
fn grazing_protected_plants_still_feed_sheep_after_restart() {
    check_grazing_after_restart(false);
}

#[test]
fn grazing_consumes_edible_plants_only_with_permission() {
    check_grazing_after_restart(true);
}
