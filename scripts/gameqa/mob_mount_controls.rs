mod mount_controls {
    use super::*;
    use Creature::*;
    use rustcraft_survival::{
        Difficulty,
        life::{Jockey, Weapon},
    };
    use rustcraft_voxel::{
        ChunkPos, Column,
        Generator::{Trials, Watersheds},
        structures,
    };

    fn adults(g: &Game, kind: Creature) -> Vec<u64> {
        g.life
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Creature(k) if k == kind))
            .map(|e| e.id)
            .collect()
    }

    fn wild_pair() -> Game {
        let mut g = Game::new(12);
        for x in 5..=11 {
            for z in 3..=10 {
                for y in 116..120 {
                    g.world.set(x, y, z, Block::Water);
                }
            }
        }
        g.life.set_world_time(18_000);
        g.life
            .entity([8.5, 116., 6.5], Body::Creature(ZombieNautilus), 15);
        g.life
            .entity([8.5, 116.4375, 6.5], Body::Creature(Drowned), 1);
        g.life.entities[1].kit = g.life.entities[1].kit.with_weapon(Weapon::Trident);
        // Start with a wild pair. A structure resident would already be persistent.
        let mut save = serde_json::to_value(&g.life).unwrap();
        save["wild_since"] = serde_json::json!({"1":0, "2":0});
        save["jockeys"] = serde_json::json!([Jockey { mount: 1, rider: 2 }]);
        g.life = serde_json::from_value(save).unwrap();
        assert!(g.life.valid_horses());
        g.actor.pack.items.belt[0] = stack(420, 2);
        g.actor.pack.items.belt[1] = stack(276, 1);
        g
    }

    #[test]
    fn freed_nautilus_outlasts_a_released_lead() {
        let links = |g: &Game| {
            g.life
                .lead_views(&g.life.visible(g.player.feet), &g.actor, g.player.feet, [])
        };
        let mut occupied = wild_pair();
        face_mount(&mut occupied, 1, 0.15);
        occupied.press(0, Command::Use);
        assert_eq!(occupied.actor.pack.items.belt[0], stack(420, 2));
        assert!(links(&occupied).is_empty());
        assert_eq!(occupied.life.jockeys(), [Jockey { mount: 1, rider: 2 }]);

        for attach in [false, true] {
            let mut g = wild_pair();
            // Charge the sword outside melee range, then kill just the rider.
            g.player.feet[2] = 14.5;
            g.player.slot = 1;
            g.wait(20);
            g.player.feet[2] = 9.5;
            face_mount(&mut g, 2, 1.2);
            g.press(1, Command::Attack);
            g.reload();
            assert!(g.life.jockeys().is_empty() && adults(&g, Drowned).is_empty());
            assert_eq!(g.actor.journal.kills, 1);
            for first in [true, false] {
                if attach {
                    face_mount(&mut g, 1, 0.15);
                    g.press(0, Command::Use);
                } else {
                    g.wait(1);
                }
                g.reload();
                assert_eq!(adults(&g, ZombieNautilus), [1]);
                assert_eq!(
                    g.actor.pack.items.belt[0],
                    stack(420, if attach { 1 } else { 2 })
                );
                if attach && first {
                    assert!(matches!(&links(&g)[..], [link] if link.local && !link.knot));
                } else {
                    assert!(links(&g).is_empty());
                }
            }
            let coils = g
                .life
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::Drop(s) if s == Stack::one(420)))
                .count();
            assert_eq!(coils, usize::from(attach));
            // Keep the original column live when the observer leaves the hard radius.
            g.world.get(8, 116, 6);
            g.player.feet[0] += 132.;
            g.wait(1);
            assert_eq!(adults(&g, ZombieNautilus).contains(&1), attach);
        }
    }

    #[test]
    fn twin_ruin_only_spends_each_marker_once() {
        for peaceful in [false, true] {
            let mut g = Game::new(3_905_553);
            g.world = World::with_generator(3_905_553, Trials);
            g.life.time = 19;
            g.life.rules.spawn_monsters = true;
            g.life.rules.difficulty = if peaceful {
                Difficulty::Peaceful
            } else {
                Difficulty::Normal
            };
            g.life.set_world_time(6000);
            g.player.feet = [-894.5, 53., 1361.5];
            g.player.yaw = std::f32::consts::PI;
            // Only the observer's column is loaded at the first census.
            g.world.get(-895, 53, 1361);
            g.wait(1);
            assert_eq!(g.world.loaded_count(), 1);
            assert!(g.life.entities.is_empty());
            g.reload();
            assert_eq!(g.world.get(-903, 53, 1361), Block::Water);
            assert_eq!(g.world.get(-905, 58, 1374), Block::Water);
            g.wait(20);
            let shells = adults(&g, ZombieNautilus);
            assert_eq!(shells.len(), 1);
            let guards = adults(&g, Drowned);
            if peaceful {
                assert!(guards.is_empty() && g.life.jockeys().is_empty());
            } else {
                assert_eq!(guards.len(), 2);
                let [seat] = g.life.jockeys() else {
                    panic!("missing trident rider")
                };
                assert_eq!(seat.mount, shells[0]);
                assert!(guards.contains(&seat.rider));
                let rider = g.life.entities.iter().find(|e| e.id == seat.rider).unwrap();
                assert_eq!(rider.weapon(), Weapon::Trident);
            }
            let seats = g.life.jockeys().to_vec();
            g.reload();
            g.life.rules.difficulty = Difficulty::Normal;
            g.world.get(-903, 53, 1361);
            g.wait(20);
            assert_eq!(adults(&g, ZombieNautilus), shells);
            assert_eq!(adults(&g, Drowned), guards);
            assert_eq!(g.life.jockeys(), seats);
        }
    }

    #[test]
    fn border_residents_retry_without_streaming_neighbors() {
        for (seed, terrain, [x, y, z], kind, dy) in [
            (3_905_553, Trials, [-4983, 59, -1105], Drowned, 7.),
            (888_721, Watersheds, [-19491, 74, -696], Camel, 5.),
        ] {
            for obstruction in [None, Some(Block::Fence), Some(Block::GlassPane)] {
                let mut g = Game::new(seed);
                g.world = World::with_generator(seed, terrain);
                let cap = g.world.get(x, y + 1, z);
                if kind == Drowned {
                    for [a, b, c] in structures::ruin_residents(terrain, seed, [x, z]) {
                        if [a, b, c] != [x, y, z] {
                            g.world.set(a, b, c, Block::Stone);
                        }
                    }
                }
                if let Some(block) = obstruction {
                    g.world.set(x, y + 1, z, block);
                }
                g.life.time = 19;
                g.life
                    .set_world_time(if kind == Camel { 18_000 } else { 6000 });
                g.life.rules.spawn_animals = kind == Camel;
                g.life.rules.spawn_monsters = kind == Drowned;
                g.player.feet = [x as f32 + 0.5, y as f32 + dy, z as f32 + 0.5];
                g.player.pitch = -0.1;
                g.wait(1);
                let before = adults(&g, kind);
                assert_eq!(before.len(), usize::from(obstruction.is_none()));
                assert_eq!(g.world.loaded_count(), 1);
                g.reload();
                g.world.set(x, y + 1, z, cap);
                g.wait(20);
                assert_eq!(g.world.loaded_count(), 1);
                let after = adults(&g, kind);
                assert_eq!(after.len(), 1);
                if obstruction.is_none() {
                    assert_eq!(after, before);
                }
                g.reload();
                assert_eq!(adults(&g, kind), after);
            }
        }
    }

    fn cap(g: &Game, id: u64) -> u16 {
        let near = g.life.visible(g.player.feet);
        let view = g.life.horse_view(g.player.feet, &near, &g.actor, []);
        assert!(view.valid(&near, &g.actor, 0) && g.life.valid_horses());
        view.animal(id).unwrap().max_health
    }

    #[test]
    fn fresh_and_legacy_pack_mounts_keep_distinct_healing_limits() {
        for (meta, kind) in [(180, Donkey), (181, Mule), (182, Llama), (183, TraderLlama)] {
            let mut g = Game::new(33);
            g.life.rules.spawn_animals = true;
            g.player.pitch = -0.48;
            g.actor.pack.items.belt[0] = Some(Stack {
                meta,
                ..Stack::one(383)
            });
            g.actor.pack.items.belt[1] = stack(296, 2);
            // An adult from an older save has no rolled trait record.
            g.life.entity([5.5, 116., 8.5], Body::Creature(kind), 30);
            g.reload();
            g.press(0, Command::Use);
            assert_eq!(adults(&g, kind), [1, 2]);
            assert!(g.actor.pack.items.belt[0].is_none());
            let fresh = cap(&g, 2);
            assert!((15..30).contains(&fresh));
            let health = |g: &Game| g.life.entities.iter().find(|e| e.id == 2).unwrap().health;
            assert_eq!(health(&g), fresh);
            face_mount(&mut g, 2, 1.);
            g.press(0, Command::Attack);
            g.reload();
            assert_eq!(health(&g), fresh - 1);
            assert_eq!(cap(&g, 2), fresh);
            face_mount(&mut g, 2, 1.);
            g.press(1, Command::Use);
            g.reload();
            assert_eq!(g.actor.pack.items.belt[1], stack(296, 1));
            assert_eq!((health(&g), cap(&g, 2), cap(&g, 1)), (fresh, fresh, 30));
        }
    }

    #[test]
    fn periodic_pasture_has_adult_leaders_and_mixed_followers() {
        // Start two ticks before the selected 400-tick animal turn. Keep a flat
        // grassy patch on the natural surface in plains and on a savanna plateau.
        for (seed, tick, x, z, kind, count, calf, coat) in [
            (11, 1_983_600, 544, 542, Donkey, 3, 1, 0),
            (109, 27_200, 516, 488, Llama, 4, 1, 1),
            (109, 134_000, 551, 509, Llama, 4, 3, 0),
        ] {
            let mut g = Game::new(seed);
            g.world = World::with_generator(seed, Watersheds);
            for x in 31..=33 {
                for z in 31..=33 {
                    g.world
                        .install(ChunkPos { x, z }, Column::empty_for(Watersheds));
                }
            }
            let y = g.world.surface(520, 520).height;
            for a in 515..=525 {
                for b in 515..=525 {
                    g.world.set(a, y, b, Block::Grass);
                }
            }
            g.player.feet = [x as f32 + 0.5, y as f32 + 1., z as f32 + 0.5];
            g.life.rules.spawn_animals = true;
            g.life.time = tick - 2;
            g.life.set_world_time(6000);
            g.wait(1);
            assert!(g.life.entities.is_empty());
            g.wait(1);
            g.reload();
            assert_eq!(g.life.entities.len(), count);
            let leader = &g.life.entities[0];
            assert!(g.life.entities.iter().any(|e| e.health != leader.health));
            for (i, e) in g.life.entities.iter().enumerate() {
                if i == calf {
                    assert!(matches!(e.body, Body::Young(k) if k == kind));
                } else {
                    assert!(matches!(e.body, Body::Creature(k) if k == kind));
                }
                assert_eq!(e.form.coat(), coat);
                assert_eq!(cap(&g, e.id), e.health);
            }
        }
    }
}
