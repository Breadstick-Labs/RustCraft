fn pale_garden(aligned: bool) -> Game {
    let mut g = Game::new(1);
    g.life.rules.advance_time = false;
    g.life.rules.spawn_monsters = true;
    g.life.set_world_time(13000);
    g.life
        .change(&mut g.world, [8, 117, 6], Block::creaking_heart(1, 0, true));
    g.life.change(&mut g.world, [8, 116, 6], Block::PaleOakLog);
    if aligned {
        g.life.change(&mut g.world, [8, 118, 6], Block::PaleOakLog);
    }
    g.wait(26);
    g
}

fn heart_resin(g: &Game) -> u32 {
    let mut count = 0;
    for x in 7..=9 {
        for z in 5..=7 {
            for y in 115..=119 {
                count += g
                    .world
                    .loaded_block([x, y, z])
                    .unwrap()
                    .resin_faces()
                    .count_ones();
            }
        }
    }
    count
}

fn walkers(g: &Game) -> Vec<u64> {
    g.life
        .entities
        .iter()
        .filter(|e| e.health > 0 && matches!(e.body, Body::Creature(Creature::Creaking)))
        .map(|e| e.id)
        .collect()
}

#[test]
fn creaking_resin_requires_the_bond_and_breaking_the_heart_ends_it() {
    assert!(walkers(&pale_garden(false)).is_empty());
    let mut g = pale_garden(true);
    let ids = walkers(&g);
    assert_eq!(ids.len(), 1);
    g.actor.pack.items.belt[0] = stack(279, 1);
    g.player.feet = [6.5, 116., 8.];
    g.press(0, Command::Attack);
    let count = heart_resin(&g);
    assert!((2..=3).contains(&count));
    g.reload();
    g.wait(20);
    g.press(0, Command::Attack);
    assert_eq!(walkers(&g), ids);
    assert_eq!(heart_resin(&g), count);
    g.player.feet = [8.5, 116., 9.];
    for _ in 0..80 {
        g.press(0, Command::Attack);
        if g.world.loaded_block([8, 117, 6]) == Some(Block::Air) {
            break;
        }
    }
    assert_eq!(g.world.loaded_block([8, 117, 6]), Some(Block::Air));
    assert!(walkers(&g).is_empty());
    g.reload();
    g.wait(28);
    assert!(walkers(&g).is_empty());
}

#[test]
fn creaking_stops_at_an_unloaded_column_then_resumes_under_watch() {
    let mut g = pale_garden(true);
    let ids = walkers(&g);
    assert_eq!(ids.len(), 1);
    let pose = |g: &Game| {
        let e = g.life.entities.iter().find(|e| e.id == ids[0]).unwrap();
        (e.at, e.creaking_frozen())
    };
    let (at, frozen) = pose(&g);
    assert!(frozen);
    g.player.feet = [-5.5, 116., 5.5];
    g.player.yaw = -std::f32::consts::FRAC_PI_2;
    g.world.unload(rustcraft_voxel::ChunkPos::at(6, 5));
    g.wait(1);
    assert!(g.world.loaded_block([6, 116, 5]).is_none());
    assert_eq!(pose(&g), (at, false));
    g.reload();
    g.player.feet = [6.5, 116., 8.];
    g.player.yaw = 0.;
    g.world.get(6, 116, 5);
    g.wait(1);
    assert_eq!(pose(&g), (at, true));
    g.player.yaw = std::f32::consts::PI;
    g.wait(4);
    assert_ne!(pose(&g).0, at);
    assert_eq!(walkers(&g), ids);
}
