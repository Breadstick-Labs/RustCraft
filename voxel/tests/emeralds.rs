use rustcraft_voxel::{Block, ChunkPos, Generator, HEIGHT, WIDTH, World, climate::Biome};

#[test]
fn mountain_deposits_replace_only_stone_and_replay_edits() {
    use Block::*;
    let seed = 79;
    for (new, old) in [
        (Generator::EmeraldHighlands, Generator::Uplands),
        (
            Generator::EmeraldHighlandsWilderness,
            Generator::UplandsWilderness,
        ),
    ] {
        let mut first = World::with_generator(seed, new);
        let mut deposits = [0; 2];
        let mut border = false;
        let mut cells = Vec::new();
        let mut heights = [0; HEIGHT];
        for x in -17..=-6 {
            for z in -5..=5 {
                let pos = ChunkPos { x, z };
                let base = old.column(seed, pos);
                let ore = new.column(seed, pos);
                for (y, height_count) in heights.iter_mut().enumerate() {
                    for z in 0..WIDTH {
                        for x in 0..WIDTH {
                            let rock = base.get(x, y, z);
                            let b = ore.get(x, y, z);
                            if b == rock {
                                continue;
                            }
                            assert_eq!(rock, Stone);
                            let wx = pos.x * WIDTH as i32 + x as i32;
                            let wz = pos.z * WIDTH as i32 + z as i32;
                            let climate = first.surface(wx, wz);
                            assert!(matches!(
                                climate.biome,
                                Biome::ExtremeHills | Biome::HighPeaks
                            ));
                            assert!(1 <= y && y <= climate.height as usize);
                            assert!(matches!(b, EmeraldOre | DeepslateEmeraldOre));
                            let deep = b == DeepslateEmeraldOre;
                            assert!(!deep || y <= 8);
                            let count = &mut deposits[usize::from(deep)];
                            if *count < 3 {
                                println!(
                                    "{b:?} {wx} {y} {wz} {:?} height {}",
                                    climate.biome, climate.height
                                );
                            }
                            *count += 1;
                            *height_count += 1;
                            border |= x == 0 || z == 0;
                            cells.push(([wx, y as i32, wz], b));
                        }
                    }
                }
            }
        }
        println!("{new:?} counts {deposits:?} heights {heights:?}");
        assert!(border);
        assert_eq!(deposits, [609, 4]);
        assert!(cells.contains(&([-269, 20, 30], EmeraldOre)));
        assert!(cells.contains(&([-246, 4, 41], DeepslateEmeraldOre)));
        for &([x, y, z], b) in cells.iter().rev() {
            assert_eq!(first.get(x, y, z), b);
        }
        let [x, y, z] = cells[0].0;
        first.set(x, y, z, EmeraldBlock);
        let mut bytes = Vec::new();
        first.snapshot().write_to(&mut bytes).unwrap();
        let mut copy = World::from_bytes(&bytes).unwrap();
        assert_eq!(new, copy.generator());
        assert_eq!(copy.get(x, y, z), EmeraldBlock);
        for &([x, y, z], b) in &cells[1..] {
            assert_eq!(copy.get(x, y, z), b);
        }
    }
}

#[test]
fn surveyed_ores_and_storage_leave_historical_pigment_slots_intact() {
    use rustcraft_voxel::maps::{Atlas, CONCRETE, TERRACOTTA, ink};
    let mut world = World::new(79);
    let mut atlas = Atlas::default();
    let mut map = 0;
    for (block, expected) in [
        (Block::EmeraldOre, [124, 128, 126]),
        (Block::DeepslateEmeraldOre, [73, 73, 82]),
        (Block::EmeraldBlock, [0, 217, 58]),
    ] {
        world.set(4, 127, 4, block);
        let view = atlas.survey(&world, &mut map, [4, 4]);
        assert_eq!(ink(view[view.len() / 2]), Some(expected));
    }
    assert_eq!(ink(142), Some(CONCRETE[14]));
    assert_eq!(ink(143), Some(CONCRETE[15]));
    assert_eq!(ink(144), Some(TERRACOTTA[0]));
}
