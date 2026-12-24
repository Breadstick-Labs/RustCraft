use rustcraft_voxel::{Block, ChunkPos, Generator, HEIGHT, WIDTH, World, lighting, maps, shape};
use sha2::{Digest, Sha256};

#[test]
fn cutter_forms_are_appended_after_the_original_color_banks() {
    let names = Block::ALL[..1613]
        .iter()
        .map(|b| format!("{b:?}"))
        .collect::<Vec<_>>()
        .join(",");
    assert_eq!(
        format!("{:x}", Sha256::digest(names)),
        "bf5b26926e2e2984717869a681a0d6fd9498706fb720edf8fcadf7db7d427eb3"
    );
    assert_eq!(Block::from_item(149, 0), Some(Block::Stonecutter));
    let mut w = World::new(15);
    let mut atlas = maps::Atlas::default();
    let mut map = 0;
    for (turn, b) in [
        Block::Stonecutter,
        Block::StonecutterEast,
        Block::StonecutterSouth,
        Block::StonecutterWest,
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(b.state_id(), 1613 + turn as u16);
        assert_eq!(b.stonecutter_turn(), turn);
        assert_eq!(Block::from_state_id(b.state_id()), Some(b));
        assert_eq!((b.launch_id(), b.variant()), (149, 0));
        assert_eq!(lighting::opacity(b), 15);
        assert_eq!(b.emission(), 0);
        assert!(!shape::supports_trail(b, Block::Rail));
        for axis in [
            [1, 0, 0],
            [-1, 0, 0],
            [0, 0, 1],
            [0, 0, -1],
            [0, -1, 0],
            [0, 1, 0],
        ] {
            assert_eq!(shape::full_face(b, axis), axis == [0, 1, 0]);
        }
        w.set(4, 127, 4, b);
        let view = atlas.survey(&w, &mut map, [4, 4]);
        assert_eq!(maps::ink(view[view.len() / 2]), maps::ink(1));
    }
    for invalid in [1, 2, 3, 4, 16, u64::MAX] {
        assert_eq!(Block::from_item(149, invalid), None);
    }
}

#[test]
fn only_the_new_mason_house_changes_across_village_borders_and_reloads() {
    use Block::*;
    let g = Generator::MasonVillages;
    assert!(Generator::CURRENT.has_mason_houses());
    assert!(!Generator::WILDERNESS.has_mason_houses());
    assert_eq!(Generator::from_version(13), Some(g));
    assert!(g.has_emeralds() && g.has_millwater() && g.structures());
    for v in 1..=12 {
        assert!(!Generator::from_version(v).unwrap().has_mason_houses());
    }
    // Candidate floor cells in plains and desert villages. The approach or
    // adjacent workbench crosses an east/west or north/south chunk seam.
    for (seed, x, y, z) in [
        (15, 130, 72, 92),
        (13, -93, 69, -32),
        (36, -160, 70, 242),
        (35, 223, 65, 311),
        (19, 351, 70, -350),
        (6, -1548, 74, -1856),
    ] {
        let old = Generator::EmeraldHighlands;
        assert_eq!(old.spawn(seed), g.spawn(seed));
        let mut before = World::with_generator(seed, old);
        let mut after = World::with_generator(seed, g);
        let mut columns = Vec::new();
        for dx in [-4, 5] {
            for dz in [-5, 4] {
                let pos = ChunkPos::at(x + dx, z + dz);
                if !columns.contains(&pos) {
                    columns.push(pos);
                }
            }
        }
        for pos in columns.iter().rev() {
            after.column(*pos);
        }
        let mut changes = Vec::new();
        for pos in columns {
            let a = before.column(pos);
            let b = after.column(pos);
            for cy in 0..HEIGHT {
                for cz in 0..WIDTH {
                    for cx in 0..WIDTH {
                        let previous = a.get(cx, cy, cz);
                        let now = b.get(cx, cy, cz);
                        if previous != now {
                            changes.push((
                                pos.x * WIDTH as i32 + cx as i32,
                                cy as i32,
                                pos.z * WIDTH as i32 + cz as i32,
                                previous,
                                now,
                            ));
                        }
                    }
                }
            }
        }
        assert_eq!(changes, [(x, y, z, Air, Stonecutter)], "seed {seed}");
        assert_eq!(after.get(x, y - 1, z), Planks);
        assert_eq!(after.get(x, y + 1, z), Air);
        assert_eq!(after.get(x + 1, y, z), Air);
        assert_eq!(after.get(x + 2, y, z), CraftingTable);
        for mut w in [after, before] {
            let generator = w.generator();
            let original = w.get(x, y, z);
            for b in [original, Air, StonecutterWest] {
                w.set(x, y, z, b);
                let mut bytes = Vec::new();
                w.snapshot().write_to(&mut bytes).unwrap();
                w = World::from_bytes(&bytes).unwrap();
                assert_eq!(w.generator(), generator);
                assert_eq!(w.get(x, y, z), b);
            }
        }
    }
}
