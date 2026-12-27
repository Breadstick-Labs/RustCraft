#[test]
fn monument_elders_survive_the_first_visit_once() {
    use rustcraft_survival::Difficulty;
    use rustcraft_voxel::{ChunkPos, Generator::Trials, structures};
    let seed = 3_905_553;
    let mut g = Game::new(seed);
    g.world = World::with_generator(seed, Trials);
    let [x, y, z] = structures::sites_in(Trials, seed, ChunkPos::at(712, -2360))
        .into_iter()
        .find(|site| site.kind == structures::Kind::OceanMonument)
        .unwrap()
        .origin;
    g.player.feet = [x as f32 + 3.5, y as f32 + 6., z as f32 + 0.5];
    let load = |g: &mut Game| {
        for (dx, dz) in [(0, 0), (-6, -10), (-6, -8), (-6, 8), (-6, 10)] {
            g.world.get(x + dx, y, z + dz);
        }
    };
    let elders = |g: &Game| {
        g.life
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Creature(Creature::ElderGuardian)))
            .map(|e| e.id)
            .collect::<Vec<_>>()
    };
    load(&mut g);
    g.wait(19);
    assert!(elders(&g).is_empty());
    g.reload();
    load(&mut g);
    g.life.rules.spawn_monsters = true;
    g.wait(1);
    let first = elders(&g);
    assert_eq!(first.len(), 3);
    g.reload();
    load(&mut g);
    g.wait(20);
    assert_eq!(elders(&g), first);
    g.life.rules.difficulty = Difficulty::Peaceful;
    g.wait(1);
    assert!(elders(&g).is_empty());
    g.reload();
    load(&mut g);
    g.life.rules.difficulty = Difficulty::Normal;
    g.wait(19);
    assert!(elders(&g).is_empty());
}

#[test]
fn monument_guardians_return_but_elders_are_finite() {
    use rustcraft_survival::Difficulty;
    use rustcraft_voxel::{
        ChunkPos,
        Generator::{Watersheds, WatershedsWilderness},
    };
    for layout in [WatershedsWilderness, Watersheds] {
        let mut g = Game::new(3_905_553);
        g.world = World::with_generator(3_905_553, layout);
        let load = |g: &mut Game| {
            for x in [584, 600, 616] {
                for z in [200, 216, 232] {
                    g.world.column(ChunkPos::at(x, z));
                }
            }
        };
        g.player.feet = [636.5, 64., 216.5];
        g.world.set(636, 63, 216, Block::Stone);
        load(&mut g);
        // First visit on Peaceful spends all three resident markers.
        g.life.rules.difficulty = Difficulty::Peaceful;
        g.life.rules.spawn_monsters = true;
        g.wait(20);
        let guardians = |g: &Game| {
            assert!(
                !g.life
                    .entities
                    .iter()
                    .any(|e| matches!(e.body, Body::Creature(Creature::ElderGuardian)))
            );
            g.life
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::Creature(Creature::Guardian)))
                .map(|e| e.id)
                .collect::<Vec<_>>()
        };
        assert!(guardians(&g).is_empty());
        let mut previous = vec![];
        for _ in 0..2 {
            g.reload();
            load(&mut g);
            g.life.rules.difficulty = Difficulty::Normal;
            g.wait(60);
            let now = guardians(&g);
            assert_eq!(
                !now.is_empty(),
                layout == Watersheds,
                "{layout:?} t={}",
                g.life.time
            );
            g.reload();
            load(&mut g);
            assert_eq!(guardians(&g), now);
            assert!(now.iter().all(|id| !previous.contains(id)));
            previous = now;
            g.life.rules.difficulty = Difficulty::Peaceful;
            g.wait(20);
            assert!(guardians(&g).is_empty());
        }
    }
}
