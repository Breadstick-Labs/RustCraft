#[test]
fn bastion_guards_stay_gone() {
    use rustcraft_survival::{life::Weapon, travel::Dimension};
    use rustcraft_voxel::{ChunkPos, Generator};

    fn guards(g: &Game) -> Vec<(u64, Weapon)> {
        g.life
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Creature(Creature::PiglinBrute)))
            .map(|e| (e.id, e.weapon()))
            .collect()
    }

    // Two untouched treasure rooms with different orientations and central floors.
    for ([x, y, z], wall) in [
        ([-72, 43, -200], [-85.5, 44., -208.5]),
        ([-328, 36, 696], [-341.5, 37., 688.5]),
    ] {
        let mut g = Game::new(3_905_553);
        g.world = World::with_generator(3_905_553, Generator::RegionalNether);
        g.actor.journey.teleported(Dimension::Nether);
        let visit = |g: &mut Game| {
            for a in [x - 16, x, x + 16] {
                for b in [z - 16, z, z + 16] {
                    g.world.column(ChunkPos::at(a, b));
                }
            }
            g.player
                .relocate([x as f32 + 0.5, y as f32 + 8., z as f32 + 0.5]);
        };
        visit(&mut g);
        g.wait(1);
        assert!(guards(&g).is_empty());
        g.reload();
        visit(&mut g);
        g.life.rules.spawn_monsters = true;
        g.wait(19);
        let mut surviving = guards(&g);
        assert!(surviving.len() >= 2);
        assert!(surviving.iter().all(|(_, hand)| *hand == Weapon::GoldenAxe));
        let guard = g
            .life
            .entities
            .iter()
            .find(|e| e.at.into_iter().zip(wall).all(|(a, b)| (a - b).abs() < 0.5))
            .unwrap();
        assert!(matches!(guard.body, Body::Creature(Creature::PiglinBrute)));
        let id = guard.id;
        surviving.retain(|(n, _)| *n != id);

        // A Brute refuses the same ingot an ordinary Piglin accepts.
        g.actor.pack.items.belt[0] = stack(266, 1);
        g.actor.pack.items.belt[1] = stack(276, 1);
        g.player.relocate([wall[0], wall[1], wall[2] + 2.]);
        face_mount(&mut g, id, 1.);
        g.press(0, Command::Use);
        assert_eq!(g.actor.pack.items.belt[0], stack(266, 1));
        // Finish a wounded guard with an actual player hit.
        g.life
            .entities
            .iter_mut()
            .find(|e| e.id == id)
            .unwrap()
            .health = 1;
        face_mount(&mut g, id, 1.);
        g.press(1, Command::Attack);
        assert_eq!(guards(&g), surviving);

        for pos in g.world.loaded_positions().collect::<Vec<_>>() {
            g.world.unload(pos);
        }
        assert_eq!(g.world.loaded_count(), 0);
        g.reload();
        visit(&mut g);
        g.wait(18);
        assert_eq!(guards(&g), surviving);
    }
}
