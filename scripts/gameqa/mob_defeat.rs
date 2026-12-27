#[test]
fn defeated_skeleton_stays_in_view_without_streaming_a_neighbor() {
    use rustcraft_voxel::ChunkPos;

    for (loaded, wall) in [(true, false), (true, true), (false, false)] {
        let mut g = Game::new(9);
        g.life.set_world_time(18000);
        g.player.feet = [8.5, 116., 3.5];
        g.actor.pack.items.belt[0] = stack(276, 1);
        // An edited column is deliberately reloaded by the farm simulation.
        // Leave the unstreamed side pristine even while aiming across it.
        let edge = if loaded { -2 } else { 0 };
        for z in edge..=1 {
            g.world.set(8, 115, z, Block::Stone);
            for y in 116..=120 {
                g.world.set(
                    8,
                    y,
                    z,
                    if wall && z == -1 {
                        Block::Stone
                    } else {
                        Block::Air
                    },
                );
            }
        }
        g.life
            .entity([8.5, 116., 1.0], Body::Creature(Creature::Skeleton), 1);
        let id = g.life.entities[0].id;
        let view = |g: &Game, observer| {
            g.life
                .visible(observer)
                .into_iter()
                .find(|e| e.id == id)
                .map(|e| e.at)
        };
        g.press(0, Command::Attack);
        assert_eq!(g.actor.journal.kills, 1);
        assert!(g.life.entities.iter().all(|e| e.id != id));
        let start = view(&g, g.player.feet).unwrap();
        assert!(start[2] > 0.3 && start[2] < 1., "{start:?}");
        let rewards = |g: &Game| {
            g.life
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(item) if e.at[1] >= 115. => Some((e.id, item)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let drops = rewards(&g);
        assert!(!drops.is_empty());
        if !loaded {
            g.world.unload(ChunkPos { x: 0, z: -1 });
        }
        // Keep the player's own targeting ray away from the boundary.
        g.player.yaw = std::f32::consts::PI;
        let count = g.world.loaded_count();
        g.wait(8);
        let end = view(&g, g.player.feet).unwrap();
        assert_eq!(view(&g, [10., 116., 4.]), Some(end));
        assert!(end[1] > start[1]);
        assert_eq!(g.world.loaded_count(), count);
        assert_eq!(g.world.loaded_block([8, 116, -1]).is_some(), loaded);
        assert_eq!(end[2] < 0., loaded && !wall, "{start:?} {end:?}");
        if !loaded || wall {
            assert!(end[2] >= 0.3);
        }
        assert_eq!(rewards(&g), drops);
        g.reload();
        assert_eq!(rewards(&g), drops);
        assert_eq!(view(&g, g.player.feet), None);
        g.wait(24);
        assert_eq!(g.actor.journal.kills, 1);
        assert_eq!(view(&g, g.player.feet), None);
    }
}
