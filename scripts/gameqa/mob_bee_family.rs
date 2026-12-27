mod bee_family {
    use super::*;
    use rustcraft_survival::environment::Weather;
    const NEST: [i32; 3] = [-118, 102, 162];

    fn colony() -> Game {
        let mut g = Game::new(3905553);
        g.world = World::with_generator(3905553, rustcraft_voxel::Generator::CURRENT);
        let [x, y, z] = NEST;
        assert_eq!(g.world.get(x, y, z), Block::BeeNestSouth);
        for i in -2..=2 {
            for j in 1..=9 {
                g.world.set(x + i, y - 2, z + j, Block::Stone);
                for k in -1..=2 {
                    g.world.set(x + i, y + k, z + j, Block::Air);
                }
            }
        }
        assert_eq!(g.world.edited_block(NEST), None);
        g.player.feet = [x as f32 + 2.5, y as f32 - 1., z as f32 + 3.5];
        g.life.set_world_time(18000);
        g.wait(1);
        assert_eq!(g.life.bee_count(NEST), 3);
        g
    }

    #[test]
    fn rain_and_night_hold_the_colony_until_a_clear_exit() {
        let mut g = colony();
        let [x, y, z] = NEST;
        g.wait(602);
        assert_eq!(g.life.bee_count(NEST), 3);
        g.reload();
        g.world.get(x, y, z);
        g.life.set_world_time(1000);
        g.life.environment.weather = Weather::Rain;
        g.wait(20);
        assert_eq!(g.life.bee_count(NEST), 3);
        g.world.set(x, y, z + 1, Block::Stone);
        g.life.environment.weather = Weather::Clear;
        g.wait(20);
        assert_eq!(g.life.bee_count(NEST), 3);
        g.world.set(x, y, z + 1, Block::Air);
        g.wait(1);
        assert_eq!(g.life.bee_count(NEST), 0);
        assert_eq!(g.life.entities.iter().filter(|e| e.bee()).count(), 3);
        assert_eq!(g.world.get(x, y, z).honey(), Some(0));
    }

    #[test]
    fn nectar_feeds_a_crop_and_only_a_smoky_harvest_stays_peaceful() {
        for lit in [false, true] {
            let mut g = colony();
            let [x, y, z] = NEST;
            g.world.set(x, y - 1, z + 5, Block::Grass);
            g.world.set(x, y, z + 5, Block::Flower);
            for dx in [0, -2] {
                g.world.set(x + dx, y - 2, z + 4, Block::Farmland);
                g.world.set(x + dx, y - 1, z + 4, Block::wheat(0));
            }
            g.life.set_world_time(1000);
            g.wait(400);
            assert_eq!(
                g.life
                    .entities
                    .iter()
                    .filter(|e| e.bee() && e.form.bee().foraging)
                    .count(),
                3
            );
            assert_eq!(g.world.get(x, y - 1, z + 4), Block::wheat(0));
            g.wait(100);
            assert!(
                g.life
                    .entities
                    .iter()
                    .any(|e| e.bee() && e.form.bee().nectar)
            );
            assert_eq!(g.world.get(x, y - 1, z + 4), Block::wheat(1));
            assert_eq!(g.world.get(x - 2, y - 1, z + 4), Block::wheat(0));
            g.wait(400);
            assert_eq!(g.life.bee_count(NEST), 3);
            g.reload();
            assert_eq!(g.world.get(x, y, z).honey(), Some(0));
            assert_eq!(g.life.bee_count(NEST), 3);
            for _ in 0..8000 {
                g.wait(1);
                if g.world.get(x, y, z).honey() == Some(5) {
                    break;
                }
            }
            assert_eq!(g.world.get(x, y, z).honey(), Some(5));
            g.life.set_world_time(18000);
            g.wait(100);
            assert_eq!(g.life.bee_count(NEST), 3);
            g.world
                .set(x, y - 3, z, Block::Campfire.with_campfire_lit(lit));
            g.world.set(x, y - 2, z, Block::Stone);
            g.world.set(x, y - 1, z, Block::Air);
            g.player.feet = [x as f32 + 0.5, y as f32 - 1., z as f32 + 3.5];
            g.player.pitch = (y as f32 + 0.5 - g.player.eye().y).atan2(3.);
            g.actor.pack.items.belt[0] = stack(374, 1);
            g.reload();
            g.press(0, Command::Use);
            assert_eq!(g.actor.pack.items.belt[0], stack(620, 1));
            assert_eq!(g.world.get(x, y, z).honey(), Some(0));
            assert_eq!(g.life.bee_count(NEST), if lit { 3 } else { 0 });
            assert_eq!(
                g.life
                    .entities
                    .iter()
                    .any(|e| e.bee() && e.form.bee().angry),
                !lit
            );
            g.wait(80);
            assert_eq!(g.actor.vitals.health < 20, !lit);
            assert_eq!(
                g.life
                    .entities
                    .iter()
                    .any(|e| e.bee() && e.form.bee().spent),
                !lit
            );
        }
    }

    #[test]
    fn age_and_first_exit_survive_an_occupied_checkpoint() {
        for age in [0, 23700] {
            let mut g = Game::new(57);
            g.life.set_world_time(18000);
            g.life
                .entity([7.5, 119.2, 6.5], Body::Young(Creature::Bee), 10);
            let mut juvenile = serde_json::to_value(&g.life.entities[0]).unwrap();
            juvenile["age"] = age.into();
            g.life.entities[0] = serde_json::from_value(juvenile).unwrap();
            if age == 0 {
                g.player.feet[0] = 7.5;
                g.player.pitch = (119.325 - g.player.eye().y).atan2(2.);
                g.actor.pack.items.belt[0] = stack(37, 1);
                g.press(0, Command::Use);
                assert!(g.actor.pack.items.belt[0].is_none());
                assert_eq!(
                    serde_json::to_value(&g.life.entities[0]).unwrap()["age"],
                    2381
                );
            }
            let home = [8, 119, 6];
            assert!(g.life.change(&mut g.world, home, Block::Beehive));
            for _ in 0..240 {
                g.wait(1);
                if g.life.bee_count(home) == 1 {
                    break;
                }
            }
            assert_eq!(g.life.bee_count(home), 1);
            g.wait(300);
            g.reload();
            g.world.get(8, 119, 6);
            g.life.set_world_time(1000);
            g.wait(301);
            assert_eq!(g.life.bee_count(home), 1);
            g.wait(1);
            assert_eq!(g.life.bee_count(home), 0);
            g.reload();
            let mut bees = g.life.entities.iter().filter(|e| e.bee());
            let bee = bees.next().unwrap();
            if age == 0 {
                assert!(matches!(bee.body, Body::Young(Creature::Bee)));
                assert_eq!(
                    serde_json::to_value(bee).unwrap()["age"],
                    2380 + g.life.time
                );
            } else {
                assert!(matches!(bee.body, Body::Creature(Creature::Bee)));
            }
            assert!(bees.next().is_none());
        }
    }
}
