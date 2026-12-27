#[test]
fn missed_skeleton_arrow_respects_loaded_terrain_after_restart() {
    use rustcraft_survival::Difficulty;
    use rustcraft_voxel::ChunkPos;

    for loaded in [true, false] {
        let mut g = Game::new(13);
        g.life.set_world_time(18000);
        g.life.rules.difficulty = Difficulty::Easy;
        g.player.feet = [13.5, 116., 8.5];
        g.life
            .entity([5.5, 116., 8.5], Body::Creature(Creature::Skeleton), 20);
        // The first shot misses to the south. Save just before it crosses x=16.
        g.wait(43);
        g.reload();
        let arrow = g
            .life
            .entities
            .iter()
            .find(|e| e.arrow_sample().is_some())
            .unwrap();
        let id = arrow.id;
        let (v, _) = arrow.arrow_sample().unwrap();
        assert!(arrow.at[0] < 16. && arrow.at[0] + v[0] > 16.);
        let next = ChunkPos::at(16, 9);
        assert!(g.world.loaded(next).is_none());
        if loaded {
            assert_eq!(g.world.get(16, 116, 9), Block::Air);
        }
        g.wait(1);
        assert_eq!(g.world.loaded(next).is_some(), loaded);
        assert_eq!(g.actor.vitals.health, 20);
        g.reload();
        let shot = g.life.entities.iter().find(|e| e.id == id);
        assert_eq!(shot.is_some(), loaded);
        if let Some(e) = shot {
            assert!(e.at[0] > 16. && e.arrow_sample().is_some());
        } else {
            assert!(!g.life.visible(g.player.feet).iter().any(|e| e.id == id));
        }
    }
}
