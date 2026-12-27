fn visit_fortress(generator: rustcraft_voxel::Generator, repair: Option<Block>) -> Game {
    use rustcraft_voxel::ChunkPos;

    let mut g = Game::new(27);
    g.world = World::with_generator(27, generator);
    g.actor
        .journey
        .teleported(rustcraft_survival::travel::Dimension::Nether);
    for x in [77, 93, 109] {
        for z in [79, 95, 111] {
            g.world.column(ChunkPos::at(x, z));
        }
    }
    // Same floor and clearance in the wilderness control as on the bridge.
    if let Some(block) = repair {
        for x in 91..=95 {
            for z in 78..=85 {
                g.world.set(x, 62, z, block);
                for y in 63..=66 {
                    g.world.set(x, y, z, Block::Air);
                }
            }
        }
    }
    g.player.relocate([93.5, 63., 127.5]);
    g.life.time = 19;
    g.life.rules.difficulty = rustcraft_survival::Difficulty::Normal;
    g.life.rules.spawn_monsters = true;
    g.wait(1);
    g.life.rules.spawn_monsters = false;
    g
}

#[test]
fn fortress_bridges_keep_their_guards_after_repairs() {
    use rustcraft_voxel::Generator::{RegionalNether, RegionalNetherWilderness};

    for (terrain, block, expected) in [
        (RegionalNether, Block::NetherBricks, true),
        (RegionalNether, Block::Stone, true),
        (RegionalNetherWilderness, Block::NetherBricks, false),
    ] {
        let mut g = visit_fortress(terrain, Some(block));
        g.reload();
        assert_eq!(g.world.get(93, 62, 80), block);
        assert_eq!(
            g.life
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Creature(Creature::WitherSkeleton))),
            expected,
            "{terrain:?} {block:?}"
        );
    }
}

#[test]
fn fortress_duel_keeps_the_wither_and_pays_the_skull_once() {
    use rustcraft_survival::life::Weapon;

    // Two adjacent finishing ticks on the same unmodified bridge. Both are
    // player kills with an ordinary diamond sword. Only the latter wins.
    for (finish, prize) in [(158, 0), (159, 1)] {
        let mut g = visit_fortress(rustcraft_voxel::Generator::RegionalNether, None);
        let entry = g.player.feet;
        let guard = g
            .life
            .entities
            .iter()
            .find(|e| matches!(e.body, Body::Creature(Creature::WitherSkeleton)))
            .unwrap();
        let id = guard.id;
        assert_eq!(guard.health, 20);
        assert_eq!(g.world.get(93, 62, 80), Block::NetherBricks);
        g.actor.pack.items.belt[0] = stack(276, 1);
        g.wait(finish - 60);
        g.reload();
        for (before, reach) in [(20, 1.15), (13, 2.35), (6, 2.35)] {
            g.player.relocate(entry);
            g.wait(if before == 20 { 13 } else { 12 });
            let e = g.life.entities.iter().find(|e| e.id == id).unwrap();
            assert_eq!((e.weapon(), e.health), (Weapon::StoneSword, before));
            let [x, y, z] = e.at;
            g.player.relocate([x, y, z + reach]);
            face_mount(&mut g, id, 1.);
            g.press(0, Command::Attack);
            assert_eq!(g.actor.vitals.health, 12);
        }
        assert_eq!(g.life.time, finish);
        assert!(g.life.entities.iter().all(|e| e.id != id));
        let skulls = |g: &Game| {
            g.life
                .entities
                .iter()
                .filter(|e| matches!(e.body,Body::Drop(s) if s == Stack::one(4325)))
                .count()
        };
        assert_eq!(skulls(&g), prize);
        g.reload();
        // The attacker died 26 ticks after the landed hit. The first pulse
        // still comes 41 ticks after that hit, even across the checkpoint.
        g.wait(14);
        assert_eq!(g.actor.vitals.health, 12);
        g.wait(1);
        assert_eq!(g.actor.vitals.health, 11);
        assert_eq!(skulls(&g), prize);
        if let Some(drop) = g
            .life
            .entities
            .iter()
            .find(|e| matches!(e.body,Body::Drop(s) if s.id==4325))
        {
            g.player.relocate(drop.at);
            g.wait(2);
        }
        g.reload();
        assert_eq!(skulls(&g), 0);
        assert_eq!(
            g.actor
                .pack
                .items
                .belt
                .iter()
                .flatten()
                .filter(|s| **s == Stack::one(4325))
                .count(),
            prize
        );
    }
}
