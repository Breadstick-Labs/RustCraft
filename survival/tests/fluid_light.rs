//! Follow the host's scheduled wave with the same cached light queries that
//! gameplay uses. Air directly above the stream samples the light on the roof.
use rustcraft_survival::life::Life;
use rustcraft_voxel::{Block::*, ChunkPos, Column, Generator, World};

#[test]
fn a_sealed_tunnel_lights_and_goes_dark_across_the_column_boundary() {
    for (generator, y, source, period) in [
        (Generator::Watersheds, -29, Lava, 30),
        (Generator::Watersheds, -29, Water, 5),
        (Generator::TallNether, 110, Lava, 10),
    ] {
        let mut world = World::with_generator(73, generator);
        for x in [-1, 0] {
            world.install(ChunkPos::at(x, 8), Column::empty_for(generator));
        }
        for x in -3..=2 {
            for z in 7..=9 {
                for h in y - 1..=y + 2 {
                    if x == -3 || x == 2 || z != 8 || h == y - 1 || h == y + 2 {
                        world.set(x, h, z, Stone);
                    }
                }
            }
        }
        let mut life = Life::default();
        let pos = [-2, y, 8];
        for x in -2..=1 {
            assert_eq!(world.loaded_light_at([x, y, 8], 15), Some(0));
        }
        assert!(life.change(&mut world, pos, source));
        for wave in 0..=9 {
            if wave > 0 {
                for _ in 0..period {
                    life.time += 1;
                    life.environment
                        .tick(&mut world, life.time, &[[0.5, y as f32 + 1., 8.5]]);
                }
            }
            if wave == 4 {
                assert!(life.change(&mut world, pos, Air));
            }
            for x in -2..=1 {
                let cell = world.loaded_block([x, y, 8]).unwrap();
                if wave < 4 {
                    assert_eq!(cell.is_fluid(), x + 2 <= wave);
                    assert_eq!(cell.is_lava(), source == Lava && x + 2 <= wave);
                } else if wave == 9 {
                    assert_eq!(cell, Air, "{generator:?} {source:?} x={x} failed to drain");
                }
                // Derive the expected field from the current front, including
                // any receding tip. A cached value from the last wave is stale.
                let light = (-2..=1)
                    .filter(|&i| world.loaded_block([i, y, 8]).unwrap().is_lava())
                    .map(|i| 15 - x.abs_diff(i) as u8)
                    .max()
                    .unwrap_or(0);
                for h in 0..=1 {
                    assert_eq!(
                        world.loaded_light_at([x, y + h, 8], 15),
                        Some(light.saturating_sub(h as u8)),
                        "{generator:?} {source:?} wave={wave} x={x} h={h}"
                    );
                }
            }
            assert_eq!(world.loaded_count(), 2);
        }
    }
}
