#[test]
fn snow_golem_trails_obey_the_saved_mob_griefing_rule() {
    for enabled in [false, true] {
        let mut g = Game::new(37);
        g.life.rules.mob_griefing = enabled;
        g.life
            .entity([6., 116., 6.], Body::Creature(Creature::SnowGolem), 4);
        g.reload();
        g.wait(1);
        g.reload();
        assert_eq!(g.life.rules.mob_griefing, enabled);
        for x in 5..=6 {
            for z in 5..=6 {
                let expected = if enabled {
                    Block::SnowLayer
                } else {
                    Block::Air
                };
                assert_eq!(g.world.get(x, 116, z), expected, "rule {enabled} x{x} z{z}");
            }
        }
    }
}

#[test]
fn snow_golem_rain_hurts_on_schedule_only_without_shelter() {
    use rustcraft_survival::environment::{Precipitation, Weather};

    for sheltered in [true, false] {
        let mut g = Game::new(79);
        g.life.rules.mob_griefing = false;
        g.wait(1);
        g.life.environment.weather = Weather::Rain;
        let feet = [6.5, 116., 6.5];
        if sheltered {
            for x in 3..=13 {
                for z in 2..=12 {
                    g.world.set(x, 119, z, Block::Stone);
                }
            }
        }
        assert_eq!(
            Weather::Rain.precipitation(&mut g.world, feet),
            (!sheltered).then_some(Precipitation::Rain)
        );
        g.life.entity(feet, Body::Creature(Creature::SnowGolem), 4);
        let id = g.life.entities.last().unwrap().id;
        for tick in 1..=31 {
            g.wait(1);
            if tick == 6 || tick == 21 {
                g.reload();
            }
            let hp = g
                .life
                .entities
                .iter()
                .find(|e| e.id == id)
                .map(|e| e.health);
            let remaining = if sheltered { 4 } else { 3 - (tick - 1) / 10 };
            assert_eq!(
                hp,
                (remaining > 0).then_some(remaining),
                "shelter={sheltered} tick={tick}"
            );
        }
        assert_eq!(g.world.get(6, 116, 6), Block::Air);
    }
}
