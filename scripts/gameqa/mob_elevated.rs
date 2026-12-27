fn elevated_room_arrivals(
    y: i32,
    lit: bool,
    level: rustcraft_survival::Difficulty,
    enabled: bool,
) -> [usize; 2] {
    use rustcraft_voxel::ChunkPos;
    // Remove the standard starting platform so it cannot shade the lower room.
    let mut g = Game::new(64);
    g.world = World::new(64);
    for x in -32i32..=32 {
        for z in -32i32..=32 {
            for dy in -1..=3 {
                let b = if x.abs() == 32 || z.abs() == 32 || dy < 0 || dy == 3 {
                    Block::Stone
                } else if lit && dy == 0 && (x + 28) % 8 == 0 && (z + 28) % 8 == 0 {
                    Block::Torch
                } else {
                    Block::Air
                };
                g.world.set(x, y + dy, z, b);
            }
        }
    }
    g.life.rules.difficulty = level;
    g.life.rules.spawn_monsters = enabled;
    g.life.rules.advance_time = false;
    g.life.set_world_time(18000);
    g.player.feet = [0.5, y as f32, 0.5];
    let mut seen = std::collections::BTreeSet::new();
    let mut indoor = [0; 2];
    for (half, arrivals) in indoor.iter_mut().enumerate() {
        if half == 1 {
            g.reload();
        }
        // Reload keeps edits. Restore the same loaded lighting apron too.
        for x in -5..=5 {
            for z in -5..=5 {
                g.world.column(ChunkPos { x, z });
            }
        }
        for x in -31..=31 {
            for z in -31..=31 {
                assert_eq!(g.world.light_at([x, y, z], 0) > 0, lit);
            }
        }
        for _ in 0..120 {
            g.step(None);
            for e in &g.life.entities {
                if e.health == 0
                    || !matches!(e.body, Body::Creature(k) | Body::Young(k) if k.monster())
                    || !seen.insert(e.id)
                {
                    continue;
                }
                let [x, h, z] = e.at;
                if (-31.0..32.0).contains(&x)
                    && (-31.0..32.0).contains(&z)
                    && (y as f32..(y + 3) as f32).contains(&h)
                {
                    *arrivals += 1;
                }
            }
        }
    }
    indoor
}

#[test]
fn elevated_and_buried_rooms_respect_light_difficulty_and_spawn_rule() {
    use rustcraft_survival::Difficulty::{Normal, Peaceful};
    for floor in [48, 116] {
        assert_eq!(elevated_room_arrivals(floor, true, Normal, true), [0, 0]);
        assert_eq!(elevated_room_arrivals(floor, false, Peaceful, true), [0, 0]);
        assert_eq!(elevated_room_arrivals(floor, false, Normal, false), [0, 0]);
    }
}

#[test]
fn buried_dark_room_can_host_monsters_across_reload() {
    assert!(elevated_room_arrivals(48, false, rustcraft_survival::Difficulty::Normal, true)[1] > 0);
}

#[test]
fn elevated_dark_room_can_host_monsters_across_reload() {
    assert!(
        elevated_room_arrivals(116, false, rustcraft_survival::Difficulty::Normal, true)[1] > 0
    );
}
