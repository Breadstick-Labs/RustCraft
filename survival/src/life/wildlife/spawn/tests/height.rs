use super::super::schedule::monster_floor;
use rustcraft_voxel::{Block, ChunkPos, Generator, World};

#[test]
fn a_land_attempt_draws_one_floor_from_the_loaded_column() {
    for generator in [Generator::Launch, Generator::Trials] {
        let mut world = World::with_generator(64, generator);
        let (x, z) = (-17, 16);
        let low = world.min_y();
        let high = world.max_y();
        assert_eq!(monster_floor(&world, x, z, 0), None);
        assert_eq!(world.loaded_positions().count(), 0);
        for y in low..high {
            world.set(x, y, z, Block::Air);
        }
        assert_eq!(monster_floor(&world, x, z, 0), None);
        // The bottom and last two-block recess can each fit the same body.
        let levels = [low + 1, 48, 116, high - 2];
        for y in levels {
            world.set(x, y - 1, z, Block::Stone);
        }
        let mut visits = [0; 4];
        for roll in 0..4096 {
            let [a, y, b] = monster_floor(&world, x, z, roll).unwrap();
            assert_eq!((a, b), (x, z));
            visits[levels.iter().position(|&h| h == y).unwrap()] += 1;
        }
        for n in visits {
            assert!((800..1250).contains(&n), "{visits:?}");
        }
        // A surface is still needed. No other column may supply it.
        world.set(x, low + 1, z, Block::Water);
        world.set(x, 47, z, Block::Glass);
        world.set(x, 115, z, Block::MagmaBlock);
        world.set(x, high - 2, z, Block::Stone);
        assert_eq!(monster_floor(&world, x, z, 0), None);
        assert_eq!(
            world.loaded_positions().collect::<Vec<_>>(),
            [ChunkPos::at(x, z)]
        );
    }
}
