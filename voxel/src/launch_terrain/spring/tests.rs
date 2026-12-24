use super::*;
use crate::World;

#[test]
fn every_weighted_piece_preserves_air_void_water_and_vent_geometry_across_four_columns() {
    let mut weights = [0; 4];
    for draw in 0..315 {
        let s = Spring {
            x: -16,
            z: 0,
            ceiling: -31,
            bits: draw << 20,
        };
        weights[s.size()] += 1;
    }
    assert_eq!(weights, [200, 90, 20, 5]);
    for turn in 0..4 {
        let (mut air, mut absent, mut wet, mut vents) = (0, 0, 0, 0);
        for (pieces, draw) in PIECES.iter().zip([0, 200, 290, 310]) {
            for (i, &name) in pieces.iter().enumerate() {
                let spring = Spring {
                    x: -16,
                    z: 0,
                    ceiling: -31,
                    bits: (turn << 60) | ((i as u64) << 40) | (draw << 20),
                };
                assert_eq!(spring.piece().name(), name);
                let mut w = World::with_generator(0, Generator::Trials);
                for x0 in [-32, -16] {
                    for z0 in [-16, 0] {
                        let mut col = Column::empty_for(Generator::Trials);
                        for x in 0..WIDTH {
                            for z in 0..WIDTH {
                                for y in 64..=80 {
                                    col.set_signed(x, y, z, DiamondBlock);
                                }
                            }
                        }
                        spring.stamp(&mut col, [x0.into(), z0.into()], 71);
                        w.install(ChunkPos::at(x0, z0), col);
                    }
                }
                let piece = templates::get(name).unwrap();
                let [width, height, depth] = piece.size();
                let mut expected = vec![DiamondBlock; (width * height * depth) as usize];
                piece.visit(0, turn, |[x, y, z], b| {
                    expected[((y * depth + z) * width + x) as usize] = b;
                });
                for (i, b) in expected.into_iter().enumerate() {
                    let i = i as i32;
                    let (mut x, mut z) = (i % width - width / 2, i / width % depth - depth / 2);
                    for _ in 0..turn {
                        (x, z) = (-z, x);
                    }
                    assert_eq!(
                        w.block_state([x - 16, 64 + i / (width * depth), z]),
                        b,
                        "{name} turn {turn} at {i}"
                    );
                    air += i32::from(b == Air);
                    absent += i32::from(b == DiamondBlock);
                    wet += i32::from(b == Block::spike(false, 0, true));
                }
                let hot: Vec<_> = w
                    .loaded_columns()
                    .flat_map(|(p, c)| c.potent_sulfur(p))
                    .collect();
                for p @ [x, y, z] in hot {
                    vents += 1;
                    assert_eq!(w.block_state(p), DormantPotentSulfur);
                    assert_eq!(w.get(x, y - 1, z), MagmaBlock);
                    let (top, plume) = w.sulfur_spring(p).unwrap();
                    assert_eq!(top, if name.ends_with("small_1") { 71 } else { 70 });
                    assert_eq!(plume, 0);
                    assert!(w.set(x, y, z, EruptingPotentSulfur));
                    assert_eq!(w.sulfur_spring(p), Some((top, 5 * (top - y))));
                }
            }
        }
        assert_eq!((air, absent, wet, vents), (4081, 3090, 29, 11));
    }
}

#[test]
fn real_spring_crosses_a_negative_seam_and_edits_survive_replay() {
    let seed = 64;
    let (spring, y) = (-512..0)
        .flat_map(|cx| (4..260).flat_map(move |cz| draws(Generator::Trials, seed, cx, cz)))
        .filter(|s| matches!(s.x.rem_euclid(SIDE), 0 | 15))
        .find_map(|s| s.anchor(Generator::Trials, seed).map(|y| (s, y)))
        .expect("a spring crossing a seam");
    let (x, z) = (spring.x as i32, spring.z as i32);
    let pos = ChunkPos::at(x, z);
    assert!(sulfur_cave(seed, spring.x, spring.z));
    assert!(structures::sites_near(Generator::Trials, seed, pos, WIDTH as i32).is_empty());
    let mut world = World::with_generator(seed, Generator::Trials);
    let piece = spring.piece();
    let [w, _, d] = piece.size();
    let mut vent = None;
    let mut cross = false;
    piece.visit(0, spring.bits >> 60, |[a, h, b], block| {
        let [dx, dz] = spring.rotate(a - w / 2, b - d / 2);
        let p = [x + dx, y - 7 + h, z + dz];
        cross |= block != Air && ChunkPos::at(p[0], p[2]) != pos;
        assert_eq!(world.block_state(p), block, "{p:?}");
        if block == DormantPotentSulfur {
            vent = Some(p);
        }
    });
    assert!(cross);
    let p @ [u, v, r] = vent.unwrap();
    let owner = ChunkPos::at(u, r);
    assert!(world.column(owner).potent_sulfur(owner).any(|q| q == p));
    assert!(world.sulfur_spring(p).is_some());
    assert!((spring.ceiling..y - 7).any(|h| world.get(x, h, z) == Sulfur));
    for version in 1..=45 {
        let col = Generator::from_version(version)
            .unwrap()
            .column(seed, owner);
        assert!(!col.potent_sulfur(owner).any(|q| q == p), "{version}");
    }
    assert!(world.set(u, v, r, Air));
    world.unload(owner);
    assert_eq!(world.block_state(p), Air);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("spring");
    world.save(&path).unwrap();
    let mut reloaded = World::load(&path).unwrap();
    assert_eq!(reloaded.generator(), Generator::Trials);
    assert_eq!(reloaded.block_state(p), Air);
    assert_eq!(reloaded.get(u, v - 1, r), MagmaBlock);
    assert!(!reloaded.column(owner).potent_sulfur(owner).any(|q| q == p));
}

#[test]
fn no_spring_at_spawn_millwater_or_an_adjacent_landmark_and_roots_spare_ores() {
    for (x, z) in [(0, 0), (95, 33), (-105, -109)] {
        let s = Spring {
            x,
            z,
            ceiling: -25,
            bits: 0,
        };
        assert_eq!(s.anchor(Generator::Trials, 64), None);
    }
    for b in [
        DiamondOre,
        DeepslateCopperOre,
        Calcite,
        Sulfur,
        Cinnabar,
        MagmaBlock,
        WhiteGlazedTerracotta,
    ] {
        assert!(!root_host(b));
    }
    for b in [Deepslate, Stone, RedTerracotta, Podzol, Gravel, Clay] {
        assert!(root_host(b));
    }
}
