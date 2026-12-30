use rustcraft_voxel::{
    Block, World,
    lighting::opacity,
    machines::Instrument,
    shape::{self, Bounds},
    signs::{Board, Mount},
    wood,
};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

#[test]
fn appended_boards_preserve_the_original_registry_and_materials() {
    let start = Block::IronChain as usize;
    assert_eq!(Block::WetActiveActivatorRailUpNorth as usize, 4245);
    assert_eq!(start, 4246);
    assert_eq!(Block::WetBambooWallSignW as usize, 5705);
    let manifest = Block::ALL[..start]
        .iter()
        .map(|b| format!("{b:?}={}", b.launch_id()))
        .collect::<Vec<_>>()
        .join(",");
    assert_eq!(
        format!("{:x}", Sha256::digest(manifest)),
        "27eeffef361073fa82339c2893d69a3940b5113ec6affcab15206f1cbd96ca0c"
    );
    assert_eq!(Block::StandingSign.state_id(), 63);
    assert_eq!(Block::WallSign.state_id(), 68);
    assert_eq!(Block::WetBambooWallSignW as usize, start + 1459);
    assert_eq!(
        Block::ALL
            .iter()
            .filter(|b| b.is_inscription_addition())
            .count(),
        1460
    );
    for id in [63, 68, 212, 213, 323, 600] {
        for bad in [13, 14, 15, 16, 256, u64::MAX] {
            assert_eq!(Block::from_item(id, bad), None);
        }
    }
    for id in [63, 68, 212, 213, 214] {
        assert_eq!(Block::from_launch_id(id), Block::from_item(id, 0));
    }
    assert!(Block::from_item(214, 1).is_none());
}

#[test]
fn every_pose_has_a_distinct_stable_save_identity_but_picks_the_plain_item() {
    use Mount::*;
    let mut seen = BTreeSet::new();
    for &k in wood::ALL {
        for (mount, id) in [
            (Post, 63),
            (Wall, 68),
            (Parallel, 212),
            (Converging, 212),
            (Bracket, 213),
        ] {
            for rotation in 0..16 {
                for wet in [false, true] {
                    let board = Board {
                        kind: k.meta,
                        mount,
                        rotation,
                        wet,
                    };
                    if mount.side() && rotation % 4 != 0 {
                        assert_eq!(board.block(), None);
                        continue;
                    }
                    let b = board.block().unwrap();
                    assert!(seen.insert(b.state_id()), "{b:?}");
                    assert_eq!(b.sign(), Some(board));
                    assert_eq!(b.launch_id(), id);
                    assert_eq!(b.variant(), k.meta);
                    assert_eq!(b.wood_kind(), Some(&k));
                    assert!(b.can_waterlog());
                    assert_eq!(b.is_waterlogged(), wet);
                    assert_eq!(opacity(b), if wet { 3 } else { 0 });
                    assert_eq!(b.emission(), 0);
                    assert_eq!(b.with_waterlogged(!wet).with_waterlogged(wet), b);
                    assert_eq!(b.water_material(), if wet { Block::Water } else { b });
                    assert_eq!(Instrument::above(b), Instrument::Bass);
                    let plain = Block::from_item(board.item(), k.meta.into()).unwrap();
                    assert_eq!(plain.wood_kind(), Some(&k));
                    assert_eq!(plain.launch_id(), if mount.hanging() { 212 } else { 63 });
                    assert!(!plain.is_waterlogged());
                    assert!(!shape::at(b, [Block::Air; 4], false).parts().is_empty());
                    assert_eq!(
                        shape::at(b, [Block::Air; 4], true).parts().is_empty(),
                        mount != Bracket
                    );
                    if b.is_inscription_addition() {
                        assert!(format!("{b:?}").contains(&k.name.replace(' ', "")));
                    }
                }
            }
        }
    }
    assert_eq!(seen.len(), 1456);
    assert_eq!(Block::ALL.iter().filter(|b| b.is_sign()).count(), 1456);
    assert!(
        Board {
            kind: 13,
            mount: Wall,
            rotation: 0,
            wet: false
        }
        .block()
        .is_none()
    );
    assert!(
        Board {
            kind: 0,
            mount: Post,
            rotation: 16,
            wet: false
        }
        .block()
        .is_none()
    );
}

#[test]
fn beam_holds_feet_and_the_writing_surface_only_catches_a_ray() {
    for rotation in [0, 4, 8, 12] {
        let b = Board {
            kind: 3,
            mount: Mount::Bracket,
            rotation,
            wet: false,
        }
        .block()
        .unwrap();
        let (beam, board) = if rotation % 8 == 4 {
            (
                Bounds {
                    min: [0, 14, 6],
                    max: [16, 16, 10],
                },
                Bounds {
                    min: [1, 0, 7],
                    max: [15, 10, 9],
                },
            )
        } else {
            (
                Bounds {
                    min: [6, 14, 0],
                    max: [10, 16, 16],
                },
                Bounds {
                    min: [7, 0, 1],
                    max: [9, 10, 15],
                },
            )
        };
        assert_eq!(shape::at(b, [Block::Air; 4], true).parts(), &[beam]);
        assert_eq!(shape::at(b, [Block::Air; 4], false).parts(), &[beam, board]);
        let mut w = World::new(9);
        w.set(-16, 116, 15, b);
        let normal = glam::Vec3::from(b.sign().unwrap().normal());
        let p = glam::Vec3::new(-15.5, 116.4, 15.5) + normal * 2.;
        let dist = rustcraft_voxel::player::surface_distance(
            &mut w,
            [-16, 116, 15],
            p.to_array(),
            (-normal).to_array(),
        );
        assert_eq!(dist, Some(2. - 1. / 16.));
        assert_eq!(
            rustcraft_voxel::player::standing_on(&mut w, [-16, 116, 15]),
            Some([-15.5, 117., 15.5])
        );
    }
}

#[test]
fn chains_keep_the_axis_when_their_source_is_added_or_removed() {
    let mut seen = BTreeSet::new();
    for axis in 0..3 {
        for dir in [-1, 1] {
            let mut offset = [0; 3];
            offset[axis] = dir;
            for wet in [false, true] {
                let b = Block::IronChain
                    .attached(offset)
                    .unwrap()
                    .with_waterlogged(wet);
                assert_eq!(b, Block::chain(axis, wet));
                assert_eq!(b.chain_axis(), Some(axis));
                assert_eq!(b.variant(), 0);
                assert_eq!(b.is_waterlogged(), wet);
                assert_eq!(b.support(), None);
                assert_eq!(Instrument::above(b), Instrument::Harp);
                let bounds = shape::at(b, [Block::Air; 4], true).bounds().unwrap();
                assert_eq!(bounds.max[axis] - bounds.min[axis], 16);
                for perpendicular in (0..3).filter(|&i| i != axis) {
                    assert_eq!(bounds.max[perpendicular] - bounds.min[perpendicular], 4);
                }
                seen.insert(b.state_id());
            }
        }
    }
    assert_eq!(seen.len(), 6);
    assert_eq!(Block::IronChain.attached([1, 1, 0]), None);
}

#[test]
fn old_wall_corners_never_fill_the_empty_area_between_faces() {
    use glam::Vec3;
    let p = [-16, 116, 15];
    for mask in 0..16 {
        let support = |q: [i32; 3]| {
            let side = match std::array::from_fn::<_, 3, _>(|i| q[i] - p[i]) {
                [-1, 0, 0] => 0,
                [1, 0, 0] => 1,
                [0, 0, -1] => 2,
                [0, 0, 1] => 3,
                _ => panic!("not adjacent"),
            };
            if mask & (1 << side) != 0 {
                Block::Stone
            } else {
                Block::Air
            }
        };
        let shape = shape::resolve(Block::WallSign, p, false, support);
        assert!(
            shape::resolve(Block::WallSign, p, true, support)
                .parts()
                .is_empty()
        );
        for x in 0..16 {
            for z in 0..16 {
                let origin = Vec3::new((x as f32 + 0.5) / 16., 2., (z as f32 + 0.5) / 16.);
                let hit = shape
                    .parts()
                    .iter()
                    .any(|b| b.ray(origin, Vec3::NEG_Y, 3.).is_some());
                let expected = mask & 1 != 0 && x < 2
                    || mask & 2 != 0 && x >= 14
                    || mask & 4 != 0 && z < 2
                    || mask & 8 != 0 && z >= 14;
                assert_eq!(hit, expected, "mask {mask}, x {x}, z {z}");
            }
        }
        for b in Block::ALL
            .iter()
            .copied()
            .filter(|b| b.launch_id() == 68 && *b != Block::WallSign)
        {
            assert_eq!(
                shape::resolve(b, p, false, support).parts(),
                shape::at(b, [Block::Air; 4], false).parts()
            );
        }
    }
}

#[test]
fn wall_writing_faces_meet_at_the_center_of_the_thin_board() {
    let p = [-16, 112, 16];
    for rotation in [0, 4, 8, 12] {
        let board = Board {
            kind: 0,
            mount: Mount::Wall,
            rotation,
            wet: false,
        };
        let normal = board.normal();
        for (inset, back) in [
            (0., false),
            (0.4, false),
            (7. / 16., false),
            (0.44, true),
            (2., true),
        ] {
            let feet = std::array::from_fn(|i| p[i] as f32 + 0.5 - normal[i] * inset);
            assert_eq!(board.back_from(p, feet), back, "{rotation} {inset}");
        }
    }
}
