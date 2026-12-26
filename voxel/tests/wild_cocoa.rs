//! Natural cocoa uses the final terrain and the saved generator version.
use rustcraft_voxel::{Block, ChunkPos, Generator, World, climate::Habitat};

#[test]
fn ordinary_jungle_stems_decorate_only_in_fields() {
    for (seed, [x, y, z], habitat, turn, age) in [
        (0, [-956, 66, -885], Habitat::Jungle, 1, 0),
        (u64::MAX, [119, 104, -969], Habitat::Jungle, 1, 1),
        (i64::MIN as u64, [-399, 65, -1364], Habitat::Jungle, 1, 2),
        (
            i64::MAX as u64,
            [339, 69, -718],
            Habitat::SparseJungle,
            0,
            2,
        ),
    ] {
        for (current, previous) in [
            (Generator::Fields, Generator::Watersheds),
            (Generator::FieldsWilderness, Generator::WatershedsWilderness),
        ] {
            let mut w = World::with_generator(seed, current);
            let pod = Block::cocoa(turn, age);
            let [dx, _, dz] = pod.support().unwrap();
            assert_eq!(w.habitat(x + dx, y, z + dz), habitat);
            assert_eq!(w.get(x + dx, y, z + dz), Block::JungleLog);
            assert_eq!(w.get(x, y, z), pod, "{current:?} seed {seed}");
            let pos = ChunkPos::at(x, z);
            let old = previous.column(seed, pos);
            let new = w.column(pos);
            for i in 0..16 {
                for j in 0..16 {
                    for h in new.min_y()..new.max_y() {
                        let block = new.get_signed(i, h, j);
                        let before = old.get_signed(i, h, j);
                        if block.cocoa_age().is_some() {
                            assert_eq!(before, Block::Air);
                            let [u, _, v] = block.support().unwrap();
                            assert_eq!(
                                new.get_signed((i as i32 + u) as usize, h, (j as i32 + v) as usize),
                                Block::JungleLog
                            );
                        } else {
                            assert_eq!(block, before);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn pods_never_depend_on_loading_a_neighbor_first() {
    let seed = (-6_240_619_567_312_241_825_i64) as u64;
    for g in [Generator::Fields, Generator::FieldsWilderness] {
        let mut w = World::with_generator(seed, g);
        let neighbor = w.get(48, 90, -107);
        assert!(matches!(neighbor, Block::Air | Block::GrassTuft));
        assert_eq!(w.get(47, 90, -107), Block::JungleLog);
        let mut reversed = World::with_generator(seed, g);
        assert_eq!(reversed.get(47, 90, -107), Block::JungleLog);
        assert_eq!(reversed.get(48, 90, -107), neighbor);
        for x in 32..64 {
            for z in -112..-96 {
                for y in 63..112 {
                    assert_eq!(w.get(x, y, z), reversed.get(x, y, z));
                }
            }
        }
    }
}

#[test]
fn broad_jungle_terrain_does_not_make_bamboo_stems_eligible() {
    let seed = (-5_513_710_786_292_897_949_i64) as u64;
    for g in [Generator::Fields, Generator::FieldsWilderness] {
        let mut w = World::with_generator(seed, g);
        assert_eq!(w.habitat(848, 103, -1124), Habitat::BambooJungle);
        assert_eq!(w.get(848, 103, -1124), Block::JungleLog);
        assert_eq!(w.get(848, 103, -1123), Block::Air);
    }
}
