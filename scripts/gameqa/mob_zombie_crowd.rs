fn zombie_crowd_pair(axis: usize, restart: bool) -> ([f32; 2], Vec<(u64, u8)>) {
    let mut g = Game::new(11241);
    g.life.rules.difficulty = rustcraft_survival::Difficulty::Normal;
    g.life.rules.advance_time = false;
    g.life.set_world_time(15_000);
    let origin = g.player.feet;
    for offset in [-1., 1.] {
        let mut at = origin;
        at[axis] += offset;
        g.life.entity(at, Body::Creature(Creature::Zombie), 20);
    }
    let mut hits = Vec::new();
    let mut braking = false;
    while g.life.time < 80 {
        let before = g.actor.vitals.health;
        g.wait(1);
        if g.actor.vitals.health < before {
            hits.push((g.life.time, g.actor.vitals.health));
        }
        let left = origin[axis] - g.life.entities[0].at[axis];
        if restart && !braking && left < 0.45 {
            braking = true;
            g.reload();
        }
    }
    assert_eq!(g.player.feet, origin);
    assert!(braking || !restart);
    let offsets = std::array::from_fn(|i| g.life.entities[i].at[axis] - origin[axis]);
    (offsets, hits)
}

#[test]
fn zombie_crowd_opposite_approaches_brake_after_reload() {
    for axis in [0, 2] {
        let (ends, hits) = zombie_crowd_pair(axis, false);
        assert_eq!(hits.first(), Some(&(21, 17)));
        assert!(hits.len() >= 3);
        assert!(ends[0] < -0.3 && ends[1] > 0.3, "{ends:?}");
        assert!(ends.iter().all(|d| d.abs() < 0.32));
        assert_eq!((ends, hits), zombie_crowd_pair(axis, true));
    }
}

#[test]
fn zombie_crowd_already_at_rest_stays_put_while_attacking() {
    for axis in [0, 2] {
        let mut g = Game::new(11241);
        g.life.rules.difficulty = rustcraft_survival::Difficulty::Normal;
        g.life.rules.advance_time = false;
        g.life.set_world_time(15_000);
        let mut at = g.player.feet;
        at[axis] -= 0.4;
        g.life.entity(at, Body::Creature(Creature::Zombie), 20);
        g.wait(21);
        assert_eq!(g.actor.vitals.health, 17);
        assert_eq!(g.life.entities[0].at, at);
        g.reload();
        g.wait(20);
        assert_eq!(g.actor.vitals.health, 14);
        assert_eq!(g.life.entities[0].at, at);
    }
}

#[test]
fn zombie_crowd_last_step_checks_connections_at_the_loaded_edge() {
    use rustcraft_voxel::{ChunkPos, Column};

    for x in [1.03, 1.07] {
        for reload in [false, true] {
            for (bars, loaded) in [(false, false), (true, true), (true, false)] {
                let mut g = Game::new(11241);
                g.life.rules.difficulty = rustcraft_survival::Difficulty::Normal;
                g.life.rules.advance_time = false;
                g.life.set_world_time(15_000);
                g.world = World::new(11241);
                let neighbor = ChunkPos { x: -1, z: 0 };
                let install = |w: &mut World, pos| w.install(pos, Column::empty_for(w.generator()));
                install(&mut g.world, ChunkPos { x: 0, z: 0 });
                if loaded {
                    install(&mut g.world, neighbor);
                }
                for i in 0..=4 {
                    for z in 7..=9 {
                        g.world.set(i, 115, z, Block::Stone);
                    }
                }
                if bars {
                    g.world.set(0, 116, 8, Block::IronBars);
                }
                g.player.feet = [x, 116., 8.5];
                g.life
                    .entity([x + 1.25, 116., 8.5], Body::Creature(Creature::Zombie), 20);
                let id = g.life.entities[0].id;
                // The server has no client targeting ray to load the neighbor.
                for tick in 1..=39 {
                    if reload && tick == 30 {
                        g.reload();
                        if loaded {
                            install(&mut g.world, neighbor);
                        }
                    }
                    g.life.tick_players(&mut g.world, [(&g.actor, &g.player)]);
                    assert_eq!(
                        g.world.loaded(neighbor).is_some(),
                        loaded,
                        "{tick} {x} {reload}"
                    );
                }
                let end = g.life.entities.iter().find(|e| e.id == id).unwrap().at[0];
                assert!(end < x + 0.4, "{end}");
                assert_eq!(end >= 1.3, bars && !loaded, "{end} {x} {bars} {loaded}");
            }
        }
    }
}
