mod polar_family {
    use super::*;
    use rustcraft_survival::life::{Creature::PolarBear, ActorView, MobSignal};

    fn encounter(with_cub: bool) -> Game {
        let mut g = Game::new(41);
        g.actor.vitals.food = 20;
        for x in 13..=33 {
            g.world.set(x, 115, 8, Block::Stone);
            for y in 116..120 {
                g.world.set(x, y, 8, Block::Air);
            }
        }
        g.life
            .entity([8.5, 116., 7.], Body::Creature(PolarBear), 30);
        if with_cub {
            g.life.entity([6.5, 116., 6.5], Body::Young(PolarBear), 30);
        }
        g
    }

    fn adult(g: &Game) -> ActorView {
        g.life
            .visible(g.player.feet)
            .into_iter()
            .find(|e| matches!(e.body, Body::Creature(PolarBear)))
            .unwrap()
    }

    #[test]
    fn a_guardian_warns_then_follows_beyond_the_nursery_until_out_of_range() {
        let mut g = encounter(true);
        for _ in 0..80 {
            g.wait(1);
            if g.actor.vitals.health < 20 {
                break;
            }
        }
        assert_eq!(g.actor.vitals.health, 14);
        g.wait(10);
        let first = adult(&g);
        assert!(first.bear_warning());
        assert_eq!(first.bear_stance(), 1);
        g.reload();
        assert_eq!(adult(&g).bear_stance(), 1);
        g.wait(5);
        assert_eq!(adult(&g).bear_stance(), 6);
        g.player.feet[0] = 23.5;
        g.wait(1);
        assert_eq!(adult(&g).mob_signal(), MobSignal::Follow);
        g.reload();
        // Stream both ends of the chase after the restart.
        for x in [8, 23] {
            assert_eq!(g.world.get(x, 115, 8), Block::Stone);
        }
        g.wait(1);
        assert_eq!(adult(&g).mob_signal(), MobSignal::Follow);
        g.player.feet[0] = 32.5;
        g.wait(8);
        assert_ne!(adult(&g).mob_signal(), MobSignal::Follow);
        assert_eq!(adult(&g).bear_stance(), 0);
        assert!(!adult(&g).bear_warning());
        assert_eq!(g.actor.vitals.health, 14);
    }

    #[test]
    fn fish_cannot_start_a_family_or_accelerate_a_cub() {
        for young in [false, true] {
            let mut g = encounter(false);
            if young {
                g.life.entities[0].body = Body::Young(PolarBear);
            }
            let id = g.life.entities[0].id;
            let mut saved = serde_json::to_value(&g.life).unwrap();
            if young {
                saved["entities"][0]["age"] = 23994.into();
            }
            g.life = serde_json::from_value(saved).unwrap();
            for (slot, fish) in [
                349,
                350,
                rustcraft_survival::fish::RAW_SALMON,
                rustcraft_survival::fish::COOKED_SALMON,
            ]
            .into_iter()
            .enumerate()
            {
                g.actor.pack.items.belt[slot] = stack(fish, 1);
                face_mount(&mut g, id, if young { 0.35 } else { 0.9 });
                g.press(slot, Command::Use);
                assert_eq!(g.actor.pack.items.belt[slot], stack(fish, 1));
            }
            g.reload();
            g.wait(1);
            let e = g.life.entities.iter().find(|e| e.id == id).unwrap();
            assert_eq!(matches!(e.body, Body::Young(PolarBear)), young);
            if young {
                assert_eq!(serde_json::to_value(e).unwrap()["age"], 23999);
            }
            g.wait(1);
            assert_eq!(adult(&g).id, id);
            g.wait(40);
            assert_eq!(g.actor.vitals.health, 20);
            assert_eq!(
                g.life
                    .entities
                    .iter()
                    .filter(|e| matches!(
                        e.body,
                        Body::Young(PolarBear) | Body::Creature(PolarBear)
                    ))
                    .count(),
                1
            );
            assert!(!adult(&g).bear_warning());
        }
    }

    #[test]
    fn a_frozen_ocean_family_keeps_both_identities_after_reload() {
        use rustcraft_voxel::{ChunkPos, Generator};
        for allowed in [false, true] {
            let mut g = Game::new(3_905_553);
            g.world = World::with_generator(3_905_553, Generator::Watersheds);
            g.player.feet = [1352.5, 63., -1558.5];
            g.life.rules.spawn_animals = allowed;
            let load = |w: &mut World| {
                let c = ChunkPos::at(1321, -1559);
                for dx in -1..=1 {
                    for dz in -1..=1 {
                        w.column(ChunkPos {
                            x: c.x + dx,
                            z: c.z + dz,
                        });
                    }
                }
                assert_eq!(w.get(1321, 62, -1559), Block::Ice);
            };
            let family = |g: &Game| {
                let mut ids = Vec::new();
                for e in &g.life.entities {
                    match e.body {
                        Body::Creature(PolarBear) => ids.push((false, e.id)),
                        Body::Young(PolarBear) => ids.push((true, e.id)),
                        _ => {}
                    }
                }
                ids.sort_unstable();
                ids
            };
            load(&mut g.world);
            g.wait(1);
            let first = family(&g);
            if allowed {
                assert_eq!(first.len(), 2);
                assert!(!first[0].0 && first[1].0);
            } else {
                assert!(first.is_empty());
            }
            g.reload();
            load(&mut g.world);
            g.wait(20);
            assert_eq!(family(&g), first);
        }
    }
}
