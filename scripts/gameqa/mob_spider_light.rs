// A distant spider must not extend the player's loaded terrain for a
// brightness check. Repeat with the simulation restored from disk.
#[test]
fn spider_light_stays_inside_the_loaded_world() {
    use rustcraft_voxel::{ChunkPos, Column};
    for kind in [Creature::Spider, Creature::CaveSpider] {
        let mut g = Game::new(64);
        g.life.rules.advance_time = false;
        g.life.set_world_time(18_000);
        g.player.relocate([24.8, 116., 19.875]);
        g.life
            .entity([80.012, 116., 19.875], Body::Creature(kind), 12);
        for saved in [false, true] {
            if saved {
                g.reload();
            }
            for x in -2..=5 {
                for z in -1..=3 {
                    g.world
                        .install(ChunkPos { x, z }, Column::empty_for(g.world.generator()));
                }
            }
            for x in [24, 80] {
                g.world.set(x, 115, 19, Block::Stone);
            }
            assert!(g.world.loaded(ChunkPos { x: 6, z: 1 }).is_none());
            let mut before: Vec<_> = g.world.loaded_positions().collect();
            before.sort();
            g.wait(2);
            let mut after: Vec<_> = g.world.loaded_positions().collect();
            after.sort();
            assert_eq!(before, after, "{kind:?}, saved={saved}");
            assert!(
                g.life
                    .entities
                    .iter()
                    .any(|e| e.health == 12 && matches!(e.body, Body::Creature(k) if k == kind))
            );
        }
    }
}

#[test]
fn spider_light_controls_the_first_attack_after_loading() {
    for kind in [Creature::Spider, Creature::CaveSpider] {
        for lit in [false, true] {
            let mut g = Game::new(64);
            g.life.rules.advance_time = false;
            g.life.set_world_time(18_000);
            if lit {
                g.world.set(10, 115, 8, Block::Glowstone);
            }
            g.life.entity([10.5, 116., 8.5], Body::Creature(kind), 12);
            g.reload();
            g.wait(40);
            assert_eq!(g.actor.vitals.health < 20, !lit, "{kind:?}, lit={lit}");
        }
    }
}
