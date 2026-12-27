// Both players tick in one simulation step, even when they share a column.
fn activation_pair(g: &mut Game, reverse: bool) {
    let mut guest = Explorer::default();
    guest.owner = 73;
    let mut other = Player::new(g.world.seed());
    other.feet = g.player.feet;
    other.feet[0] -= 0.5;
    let mut viewers = [(&g.actor, &g.player), (&guest, &other)];
    if reverse {
        viewers.reverse();
    }
    g.life.tick_players(&mut g.world, viewers);
    g.life
        .tick_actor(&mut g.world, &mut g.actor, g.player.feet, false);
    g.life
        .tick_actor(&mut g.world, &mut guest, other.feet, false);
}

#[test]
fn activation_arrow_waits_for_last_loaded_corner() {
    use rustcraft_voxel::ChunkPos;
    let corner = ChunkPos { x: 6, z: 1 };
    let stream = |g: &mut Game| {
        for x in 4..=6 {
            for z in -1..=1 {
                let q = ChunkPos { x, z };
                if q != corner {
                    g.world.column(q);
                }
            }
        }
        assert!(g.world.loaded(corner).is_none());
    };
    let start = [88.5, 119., 8.5];
    for reverse in [false, true] {
        for restore in [true, false] {
            let mut g = Game::new(7);
            g.life.time = 158;
            g.life.entity(
                start,
                Body::Missile {
                    velocity: [0.3, 0., 0.],
                    arrow: true,
                },
                20,
            );
            let id = g.life.entities[0].id;
            let projectile = |g: &Game| g.life.entities.iter().find(|e| e.id == id).unwrap().at;
            stream(&mut g);
            g.wait(1);
            assert_eq!(g.life.time, 159);
            assert_eq!(projectile(&g), start);
            assert!(g.world.loaded(corner).is_none());
            g.reload();
            stream(&mut g);
            if restore {
                g.world.column(corner);
            }
            activation_pair(&mut g, reverse);
            assert_eq!(g.life.time, 160);
            assert_eq!(g.world.loaded(corner).is_some(), restore);
            let advanced = [88.8, 119., 8.5];
            assert_eq!(projectile(&g), if restore { advanced } else { start });
            if !restore {
                g.world.column(corner);
                g.wait(1);
                assert_eq!(projectile(&g), advanced);
            }
        }
    }
}

#[test]
fn activation_loaded_pack_respects_shared_cap_at_turn_160() {
    use rustcraft_voxel::ChunkPos;
    for reverse in [false, true] {
        for count in [0, 69, 70] {
            let mut g = Game::new(64);
            // Leave a single possible floor at the witch's surface draw.
            // The generated caves below it are also valid land candidates.
            for y in g.world.min_y()..91 {
                g.world.set(119, y, 12, Block::Stone);
            }
            g.player.feet[0] = 7.5;
            g.life.rules.spawn_monsters = true;
            g.life.rules.advance_time = false;
            g.life.set_world_time(18_000);
            g.life.time = 158;
            // Every skeleton is within 128 blocks, but its column's center
            // is outside both local caps. It counts towards the global cap.
            for i in 0..count {
                let at = [128.5 + (i % 7) as f32, 116., 3.5 + (i / 7) as f32];
                g.life.entity(at, Body::Creature(Creature::Skeleton), 20);
            }
            let stream = |g: &mut Game| {
                for x in 5..=8 {
                    for z in -1..=1 {
                        g.world.column(ChunkPos { x, z });
                    }
                }
            };
            stream(&mut g);
            g.wait(1);
            assert_eq!(g.life.time, 159);
            assert_eq!(g.life.entities.len(), count);
            g.reload();
            stream(&mut g);
            activation_pair(&mut g, reverse);
            assert_eq!(g.life.time, 160);
            let expected = match count {
                0 => &[Creature::Witch, Creature::Spider][..],
                69 => &[Creature::Witch][..],
                _ => &[],
            };
            let arrivals = &g.life.entities[count..];
            assert_eq!(arrivals.len(), expected.len());
            for (entity, &kind) in arrivals.iter().zip(expected) {
                assert!(matches!(entity.body, Body::Creature(k) if k == kind));
            }
            assert!(
                g.life.entities[..count]
                    .iter()
                    .all(|e| matches!(e.body, Body::Creature(Creature::Skeleton)))
            );
        }
    }
}
