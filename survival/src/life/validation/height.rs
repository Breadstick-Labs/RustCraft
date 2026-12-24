//! Exercise gameplay at the actual edges of each generator.
use super::*;

#[test]
fn placement_and_mobs_observe_the_active_dimension_limits() {
    for (generator, min, end) in [
        (Generator::Tall, -64, 320),
        (Generator::TallWilderness, -64, 320),
        (Generator::TallNether, 0, 256),
        (Generator::TallEnd, 0, 256),
        (Generator::Natural, 0, 128),
    ] {
        let mut w = World::with_generator(47, generator);
        let mut life = Life::default();
        for y in [min - 1, min, end - 1, end] {
            let p = [-1, y, 15];
            let valid = (min..end).contains(&y);
            w.set(-1, y, 15, Block::Air);
            let prepared = crate::placement::prepare(
                &mut w,
                Block::Stone,
                ([-2, y, 15], p),
                [1., 0., 0.],
                [0.5; 3],
            );
            assert_eq!(prepared.is_some(), valid, "{generator:?} y={y}");
            assert_eq!(life.change(&mut w, p, Block::Stone), valid);
        }
        for (y, valid) in [(min + 1, true), (end - 2, true), (end - 1, false)] {
            w.set(-1, y - 1, 15, Block::Stone);
            w.set(-1, y, 15, Block::Air);
            w.set(-1, y + 1, 15, Block::Air);
            let spawn = life.spawn_position(&mut w, [-1, y, 15], Creature::Zombie);
            assert_eq!(spawn.is_some(), valid, "{generator:?} y={y}");
        }
    }
}

#[test]
fn brewing_stands_survive_reload_without_aliasing_256_levels_apart() {
    let mut w = World::with_generator(47, Generator::Tall);
    let mut life = Life::default();
    let stands = [([-1, -64, 15], 1), ([-1, 192, 15], 2), ([-1, 319, 15], 3)];
    for (p, mask) in stands {
        let block = Block::brewing_stand(mask).unwrap();
        assert!(life.change(&mut w, p, block));
        life.stand(p).fuel.charges = mask;
    }
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut w = World::from_bytes(&bytes).unwrap();
    let mut life = reload(&life);
    for (p, mask) in stands {
        assert_eq!(at(&mut w, p).brewing_wells(), Some(mask));
        assert_eq!(life.stand(p).fuel.charges, mask);
    }
    for y in [-65, 320] {
        let mut invalid = Life::default();
        invalid.stand([0, y, 0]);
        assert!(serde_json::from_slice::<Life>(&serde_json::to_vec(&invalid).unwrap()).is_err());
    }
}
