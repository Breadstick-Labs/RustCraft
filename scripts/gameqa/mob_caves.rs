#[test]
fn cave_spider_venom_follows_the_bite() {
    use Creature::{CaveSpider, Spider};
    use rustcraft_survival::Difficulty::{Easy, Hard, Normal};

    for (species, difficulty, health, damage, duration, first) in [
        (CaveSpider, Easy, 20, 2, 0u16, 0u16),
        (Spider, Hard, 20, 3, 0, 0),
        (CaveSpider, Normal, 20, 2, 140, 16),
        (CaveSpider, Hard, 20, 3, 300, 26),
        (CaveSpider, Hard, 5, 3, 300, 26),
    ] {
        let mut g = Game::new(73);
        g.life.rules.difficulty = difficulty;
        g.life.set_world_time(18_000);
        g.actor.vitals.health = health;
        g.actor.pack.items.belt[0] = stack(276, 1);
        g.life.entity([8.5, 116., 6.5], Body::Creature(species), 1);
        for _ in 0..60 {
            g.wait(1);
            if g.actor.vitals.health < health {
                break;
            }
        }
        let mut expected = health - damage;
        assert_eq!(
            g.actor.vitals.health, expected,
            "{species:?} {difficulty:?}"
        );
        assert_eq!(g.actor.poison, duration);

        // Kill the attacker before a second bite. Venom persists on the victim.
        let [x, y, z] = g
            .life
            .entities
            .iter()
            .find(|e| matches!(e.body, Body::Creature(_)))
            .unwrap()
            .at;
        let [a, b, c] = g.player.feet;
        g.player.yaw = (x - a).atan2(c - z);
        g.player.pitch = (y + 0.25 - b - 1.62).atan2((x - a).hypot(z - c));
        g.press(0, Command::Attack);
        assert!(
            !g.life
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Creature(_)))
        );
        for tick in 1..=duration.max(25) + 1 {
            if tick > 1 {
                g.wait(1);
            }
            if tick == first.saturating_sub(1) || tick == duration.saturating_sub(1) {
                g.reload();
            }
            // Hard's first possible pulse falls inside the initial hurt immunity.
            if tick >= first && tick < duration && (tick - first).is_multiple_of(25) {
                expected = (expected - 1).max(1);
            }
            assert_eq!(g.actor.poison, duration.saturating_sub(tick));
            assert_eq!(
                g.actor.vitals.health, expected,
                "{species:?} {difficulty:?} tick {tick}"
            );
        }
    }
}

#[test]
fn cave_spider_cages_choose_their_own_light() {
    for (site, cage) in [
        ([-182, 26, -9], Block::CaveSpiderSpawner),
        ([-488, -21, -482], Block::CaveSpiderTrialReady),
    ] {
        let [x, y, z] = site;
        for torch in [true, false] {
            let mut g = Game::new(3905553);
            g.life.rules.spawn_monsters = true;
            assert_eq!(g.world.get(x, y, z), cage);
            assert_eq!(g.world.edited_block(site), None);
            // Give each generated device the same sealed room and sightline.
            for dx in -5i32..=5 {
                for dz in -5i32..=5 {
                    for dy in -2..=4 {
                        if [dx, dy, dz] == [0; 3] {
                            continue;
                        }
                        let wall = dx.abs() == 5 || dz.abs() == 5 || matches!(dy, -2 | 4);
                        g.world.set(
                            x + dx,
                            y + dy,
                            z + dz,
                            if wall { Block::Stone } else { Block::Air },
                        );
                    }
                }
            }
            g.player.feet = [x as f32 + 0.5, y as f32 - 1., z as f32 + 3.5];
            g.player.pitch = -(1.62f32 / 2.).atan();
            g.actor.pack.items.belt[0] = stack(if torch { 50 } else { 1 }, 1);
            assert_eq!(g.press(0, Command::Use).changed, Some([x, y - 1, z + 1]));
            assert_eq!(g.actor.pack.items.belt[0], None);
            let spiders = |g: &Game| {
                g.life
                    .entities
                    .iter()
                    .filter(|e| matches!(e.body, Body::Creature(Creature::CaveSpider)))
                    .map(|e| e.id)
                    .collect::<Vec<_>>()
            };
            g.wait(18);
            assert!(spiders(&g).is_empty());
            g.reload();
            g.world.get(x, y, z);
            g.wait(5);
            let ids = spiders(&g);
            assert_eq!(
                !ids.is_empty(),
                !torch || cage == Block::CaveSpiderTrialReady,
                "{cage:?} torch={torch}"
            );
            g.reload();
            assert_eq!(spiders(&g), ids);
        }
    }
}
