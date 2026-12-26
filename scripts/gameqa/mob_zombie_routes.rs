fn zombie_route_arena(young: bool, distance: f32) -> Game {
    let seed = 11241;
    use rustcraft_voxel::{ChunkPos, Column};
    let mut g = Game::new(seed);
    g.life.rules.difficulty = rustcraft_survival::Difficulty::Normal;
    g.life.rules.advance_time = false;
    g.life.set_world_time(15_000);
    g.world = World::new(seed);
    for z in -2..=1 {
        g.world
            .install(ChunkPos { x: 0, z }, Column::empty_for(g.world.generator()));
    }
    for x in 5..=11 {
        for z in -27..=22 {
            g.world.set(x, 115, z, Block::Stone);
        }
    }
    g.player.relocate([8.5, 116., 12.5]);
    let body = if young {
        Body::Young(Creature::Zombie)
    } else {
        Body::Creature(Creature::Zombie)
    };
    g.life.entity([8.5, 116., 12.5 - distance], body, 20);
    g
}

fn zombie_route_swings(mut g: Game, move_at: u64, reload: bool) -> Vec<(u64, u8)> {
    use rustcraft_survival::life::MobSignal;
    let id = g.life.entities[0].id;
    let mut strikes = Vec::new();
    for tick in 1..=365 {
        if tick == move_at {
            g.player.feet[2] += 1.;
        }
        g.wait(1);
        let mob = g
            .life
            .visible(g.player.feet)
            .into_iter()
            .find(|e| e.id == id)
            .unwrap();
        if mob.mob_signal() == MobSignal::Strike(0) {
            strikes.push((tick, g.actor.vitals.health));
            if strikes.len() == 3 {
                break;
            }
            if reload && strikes.len() == 1 {
                g.reload();
            }
        }
        if reload && tick == 80 {
            g.reload();
        }
    }
    strikes
}

#[test]
fn zombie_route_at_follow_limit_restarts_without_bypassing_immunity() {
    // At 35 the juvenile reaches the final node before its first swing.
    // Starting slightly closer puts that swing before the restart instead.
    for (young, distance, expected) in [
        (false, 35., [(311, 17), (313, 17), (333, 14)]),
        (true, 35., [(151, 17), (171, 14), (191, 11)]),
        (true, 34.501, [(149, 17), (151, 17), (171, 14)]),
    ] {
        for reload in [false, true] {
            let g = zombie_route_arena(young, distance);
            assert_eq!(zombie_route_swings(g, 0, reload), expected);
        }
    }
}

#[test]
fn zombie_route_tracks_new_destination_and_keeps_shorter_pursuits() {
    for (distance, moving, expected) in [
        (34., 0, [(302, 17), (313, 14), (333, 11)]),
        (35., 60, [(319, 17), (331, 14), (351, 11)]),
        (35., 312, [(311, 17), (331, 14), (351, 11)]),
    ] {
        let g = zombie_route_arena(false, distance);
        assert_eq!(zombie_route_swings(g, moving, true), expected);
    }
}

#[test]
fn zombie_route_cannot_strike_through_cover_or_follow_a_departed_target() {
    for wall in [true, false] {
        let mut g = zombie_route_arena(false, 35.);
        g.wait(240);
        let before = g.life.entities[0].at;
        assert!(before[2] > 0. && before[2] < 8.);
        if wall {
            for x in 5..=11 {
                for y in 116..=119 {
                    g.world.set(x, y, 9, Block::Stone);
                }
            }
        } else {
            g.player.feet[2] += 40.;
        }
        g.reload();
        g.wait(120);
        assert_eq!(g.actor.vitals.health, 20);
        if wall {
            assert!(g.life.entities[0].at[2] < 9.);
        }
    }
}
