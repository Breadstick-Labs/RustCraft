#[test]
fn guardian_finishes_on_the_last_visible_tick() {
    use Creature::{ElderGuardian, Guardian};
    use rustcraft_survival::{Difficulty, life::MobSignal};
    for (kind, hp, duration, damage) in [(Guardian, 30, 90, 6), (ElderGuardian, 80, 70, 8)] {
        // Start the beam on either side of the two-tick range check.
        for delay in [0, 1] {
            for (distance, glass) in [(3., false), (17., false), (4., true)] {
                let mut g = Game::new(73);
                g.life.rules.difficulty = Difficulty::Normal;
                g.world.set(8, 115, 21, Block::Stone);
                g.wait(delay);
                g.life.entity([8.5, 116., 4.5], Body::Creature(kind), hp);
                let id = g.life.entities[0].id;
                let signal = |g: &Game| {
                    g.life
                        .visible(g.player.feet)
                        .into_iter()
                        .find(|e| e.id == id)
                        .unwrap()
                        .mob_signal()
                };
                g.wait(duration - 1);
                assert_eq!(signal(&g), MobSignal::Draw(19));
                assert_eq!(g.actor.vitals.health, 20);
                g.player.feet[2] = 4.5 + distance;
                if glass {
                    for y in 116..=118 {
                        g.world.set(8, y, 6, Block::Glass);
                    }
                }
                g.reload();
                for z in 0..=1 {
                    g.world.column(rustcraft_voxel::ChunkPos { x: 0, z });
                }
                g.wait(1);
                let finish = !glass && (delay == 0 || (kind == ElderGuardian && distance == 3.));
                assert_eq!(
                    signal(&g) == MobSignal::Strike(0),
                    finish,
                    "{kind:?} delay={delay} d={distance}"
                );
                let health = if finish { 20 - damage } else { 20 };
                assert_eq!(g.actor.vitals.health, health);
                g.reload();
                g.wait(1);
                assert_eq!(g.actor.vitals.health, health);
                assert_ne!(signal(&g), MobSignal::Strike(0));
            }
        }
    }
}

#[test]
fn guardian_redirects_only_on_the_reacquisition_tick() {
    use Creature::{ElderGuardian, Guardian, Squid};
    use rustcraft_survival::{Difficulty, life::MobSignal};

    for (kind, hp, duration, damage) in [(Guardian, 30, 90, 6), (ElderGuardian, 80, 70, 8)] {
        // Seed 37 finds a replacement on the same pass for both guardians.
        // A missed search or an unstreamed sight line needs a new windup.
        for (seed, stream, redirect) in [(37, true, true), (73, true, false), (37, false, false)] {
            let mut g = Game::new(seed);
            g.life.rules.difficulty = Difficulty::Normal;
            g.life.rules.spawn_animals = true;
            g.life.entity([8.5, 116., 4.5], Body::Creature(kind), hp);
            g.world.set(8, 115, 21, Block::Stone);
            g.actor.pack.items.belt[0] = Some(Stack {
                meta: 94,
                ..Stack::one(383)
            });
            g.player.yaw = std::f32::consts::FRAC_PI_2;
            g.player.pitch = -0.6;
            g.wait(duration - 3);
            g.press(0, Command::Use);
            assert_eq!(g.actor.pack.items.belt[0], None);
            let squid = |g: &Game| {
                g.life
                    .entities
                    .iter()
                    .find(|e| matches!(e.body, Body::Creature(Squid)))
                    .unwrap()
                    .health
            };
            let signal = |g: &Game| {
                g.life
                    .visible(g.player.feet)
                    .into_iter()
                    .find(|e| matches!(e.body, Body::Creature(k) if k == kind))
                    .unwrap()
                    .mob_signal()
            };
            assert_eq!(squid(&g), 10);
            assert_eq!(signal(&g), MobSignal::Draw(19));
            g.player.feet[2] = 21.5;
            g.reload();
            if stream {
                for z in 0..=1 {
                    g.world.column(rustcraft_voxel::ChunkPos { x: 0, z });
                }
            }
            g.wait(1);
            assert_eq!(
                signal(&g) == MobSignal::Draw(19),
                redirect,
                "{kind:?} seed={seed} stream={stream}"
            );
            assert_eq!(squid(&g), 10);
            g.reload();
            g.wait(1);
            assert_eq!(signal(&g) == MobSignal::Strike(0), redirect);
            assert_eq!(squid(&g), if redirect { 10 - damage } else { 10 });
            assert_eq!(g.actor.vitals.health, 20);
        }
    }
}
