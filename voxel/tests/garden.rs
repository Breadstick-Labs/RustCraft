use rustcraft_voxel::{Block, Tilt, lighting, shape};
use std::collections::HashSet;

#[test]
fn garden_properties_cover_every_pose_without_exposing_extra_stacks() {
    let mut counts = [0; 20];
    let mut wet = 0;
    for &b in Block::ALL {
        let Some(info) = b.garden() else {
            continue;
        };
        counts[usize::from(b.launch_id() - 182)] += 1;
        assert_eq!(b.variant(), 0);
        assert_eq!(Block::from_item(b.launch_id(), 0), Some(info.base));
        assert_eq!(Block::from_item(b.launch_id(), 1), None);
        assert_eq!(Block::from_state_id(b.state_id()), Some(b));
        assert_eq!(
            b.can_waterlog(),
            matches!(b.launch_id(), 193..=195 | 200 | 201)
        );
        if b.can_waterlog() {
            let other = b.with_waterlogged(!b.is_waterlogged());
            assert_ne!(b, other);
            assert_eq!(b, other.with_waterlogged(b.is_waterlogged()));
            assert_eq!(b.natural_leaves(), other.natural_leaves());
            assert_eq!(b.small_upper(), other.small_upper());
            assert_eq!(b.plant_turn(), other.plant_turn());
            assert_eq!(b.tilt(), other.tilt());
        } else {
            assert_eq!(b.with_waterlogged(true), b);
        }
        if b.is_waterlogged() {
            wet += 1;
            assert_eq!(b.water_material(), Block::Water);
            assert_eq!(lighting::opacity(b), 3);
        }
        for mask in 0..16 {
            let neighbors = std::array::from_fn(|n| {
                if mask & (1 << n) == 0 {
                    Block::Air
                } else {
                    Block::Stone
                }
            });
            let pick = shape::at(b, neighbors, false);
            let collide = shape::at(b, neighbors, true);
            assert!(!pick.parts().is_empty(), "{b:?}");
            assert_eq!(collide.parts().is_empty(), !b.is_solid(), "{b:?}");
            for bounds in pick.parts().iter().chain(collide.parts()) {
                assert!(
                    (0..3).all(|d| bounds.min[d] < bounds.max[d] && bounds.max[d] <= 16),
                    "{b:?}"
                );
            }
        }
    }
    assert_eq!(
        counts,
        [
            1, 1, 1, 1, 1, 1, 1, 16, 2, 1, 1, 4, 4, 2, 1, 1, 16, 54, 16, 40
        ]
    );
    assert_eq!(wet, 33);
}

#[test]
fn pale_carpet_edges_follow_full_faces_and_the_saved_upper_mask() {
    use Block::*;
    assert_eq!(Block::moss_fringe(0), None);
    assert_eq!(Block::moss_fringe(16), None);
    assert_eq!(Block::moss_fringe(15), Some(PaleMossFringe));
    for mask in 0..16 {
        let top = Block::moss_fringe(mask).unwrap_or(Air);
        assert_eq!(top.moss_fringe_mask(), mask);
        for lower in 0u8..16 {
            for upper in 0u8..16 {
                let read = |[x, y, z]: [i32; 3]| {
                    if x == 0 && z == 0 {
                        return if y == 0 { PaleMossCarpet } else { top };
                    }
                    let i = Block::MOSS_SIDES
                        .iter()
                        .position(|&d| d == [x, 0, z])
                        .unwrap();
                    let walls = if y == 0 { lower } else { upper };
                    if walls & (1 << i) == 0 { Slab } else { Stone }
                };
                let edges = shape::moss_edges(PaleMossCarpet, [0; 3], read);
                for (i, h) in edges.into_iter().enumerate() {
                    let bit = 1 << i;
                    assert_eq!(
                        h,
                        if lower & bit == 0 {
                            0
                        } else if upper & mask & bit != 0 {
                            16
                        } else {
                            10
                        }
                    );
                }
                let pick = shape::resolve(PaleMossCarpet, [0; 3], false, read);
                assert_eq!(pick.parts().len(), 1 + lower.count_ones() as usize);
                assert_eq!(
                    shape::resolve(PaleMossCarpet, [0; 3], true, read)
                        .parts()
                        .len(),
                    1
                );
                assert!(
                    shape::resolve(top, [0, 1, 0], true, read)
                        .parts()
                        .is_empty()
                );
            }
        }
    }
}

#[test]
fn berry_heads_and_stems_hold_separate_light_and_age() {
    let mut seen = HashSet::new();
    for age in (0..=25).map(Some).chain([None]) {
        for fruit in [false, true] {
            let block = Block::cave_vine(age, fruit);
            assert!(seen.insert(block));
            assert_eq!(block.cave_age(), age);
            assert_eq!(block.berries(), fruit);
            assert_eq!(block.emission(), if fruit { 14 } else { 0 });
            assert_eq!(block.ticks_as_plant(), matches!(age, Some(0..=24)));
        }
    }
    assert_eq!(seen.len(), 54);
}

#[test]
fn litter_and_dripleaves_face_the_builder_and_keep_height_when_submerged() {
    let mut seen = HashSet::new();
    for (turn, look) in [[0., 0., 1.], [-1., 0., 0.], [0., 0., -1.], [1., 0., 0.]]
        .into_iter()
        .enumerate()
    {
        let turn = turn as u8;
        for count in 1..=4 {
            let pile = Block::litter(turn, count);
            assert!(seen.insert(pile));
            assert_eq!(pile.litter_count(), Some(count));
            assert_eq!(pile.plant_turn(), Some(turn));
            assert_eq!(Block::litter(0, count).facing(look), pile);
        }
        for wet in [false, true] {
            for upper in [false, true] {
                let leaf = Block::small_leaf(turn, upper, wet);
                assert!(seen.insert(leaf));
                assert_eq!(leaf.plant_turn(), Some(turn));
                assert_eq!(leaf.is_waterlogged(), wet);
                assert_eq!(leaf.small_upper(), upper);
                assert_eq!(Block::small_leaf(0, upper, wet).facing(look), leaf);
            }
            for (tilt, h) in [
                (Tilt::Flat, Some(15)),
                (Tilt::Unstable, Some(15)),
                (Tilt::Partial, Some(13)),
                (Tilt::Full, None),
                (Tilt::Stem, None),
            ] {
                let leaf = Block::big_leaf(turn, tilt, wet);
                assert!(seen.insert(leaf));
                assert_eq!(leaf.plant_turn(), Some(turn));
                assert_eq!(leaf.is_waterlogged(), wet);
                assert_eq!(leaf.tilt(), Some(tilt));
                assert_eq!(Block::big_leaf(0, tilt, wet).facing(look), leaf);
                let collision = shape::at(leaf, [Block::Air; 4], true);
                assert_eq!(collision.bounds().map(|b| b.max[1]), h);
            }
        }
    }
    assert_eq!(seen.len(), 72);
}

#[test]
fn gardens_follow_the_saved_world_version_and_leave_ores_and_structures_alone() {
    use Block::*;
    use rustcraft_voxel::{ChunkPos, Generator, HEIGHT, WIDTH};
    let mut found = HashSet::new();
    for (old, new) in [
        (Generator::Bamboo, Generator::LushCaves),
        (Generator::BambooWilderness, Generator::LushCavesWilderness),
    ] {
        assert_eq!(old.spawn(64), new.spawn(64));
        assert_eq!(old.nether(), new.nether());
        for (x, z) in [
            (0, 0),
            (1, -1),
            (-174, -4),
            (-138, 123),
            (-148, 43),
            (45, 9),
            (149, -54),
        ] {
            let pos = ChunkPos { x, z };
            let a = old.column(64, pos);
            let b = new.column(64, pos);
            let mut ticks = HashSet::new();
            for y in 0..HEIGHT {
                for dz in 0..WIDTH {
                    for dx in 0..WIDTH {
                        let before = a.get(dx, y, dz);
                        let after = b.get(dx, y, dz);
                        if after.ticks_randomly() {
                            ticks.insert(y / WIDTH);
                        }
                        if before == after {
                            continue;
                        }
                        assert!(x.abs().max(z.abs()) > 5);
                        assert!(matches!(
                            before,
                            Air | Stone
                                | Dirt
                                | Grass
                                | Granite
                                | Diorite
                                | Andesite
                                | Deepslate
                                | Gravel
                                | Podzol
                        ));
                        assert!(
                            after.is_garden() || matches!(after, Log | Water | Clay | TallGrass)
                        );
                        found.insert(after.launch_id());
                        if after == HangingRoots {
                            assert_eq!(b.get(dx, y + 1, dz), RootedDirt);
                        }
                        if after.launch_id() == 199 {
                            let next = b.get(dx, y - 1, dz).launch_id() == 199;
                            assert_eq!(next, after.cave_age().is_none());
                            assert!(matches!(b.get(dx, y + 1, dz).launch_id(), 186 | 199));
                        }
                        if after.launch_id() == 200 && !after.small_upper() {
                            let upper = b.get(dx, y + 1, dz);
                            assert!(after.is_waterlogged() && upper.small_upper());
                            assert_eq!(upper.plant_turn(), after.plant_turn());
                        }
                    }
                }
            }
            assert_eq!(b.plant_sections().collect::<HashSet<_>>(), ticks);
        }
    }
    for id in [
        182, 186, 187, 188, 189, 190, 191, 192, 193, 194, 195, 196, 197, 198, 199, 200, 201,
    ] {
        assert!(found.contains(&id), "missing natural material {id}");
    }
}

#[test]
fn azalea_crowns_have_no_duplicate_cells_or_logs_disguised_as_leaves() {
    use Block::*;
    for turn in 0..4 {
        let mut seen = HashSet::new();
        let mut trunk = 0;
        rustcraft_voxel::trees::azalea(turn << 16, |p, b| {
            assert!(seen.insert(p));
            assert!(matches!(b, Log | AzaleaLeaves | FloweringAzaleaLeaves));
            trunk += usize::from(b == Log);
        });
        assert_eq!(trunk, 7);
        assert!(seen.contains(&[0, 0, 0]));
        assert!(seen.contains(&[0, 5, 0]));
    }
}

#[test]
fn cave_vines_climb_with_jump_or_wall_contact_at_every_age() {
    use glam::Vec2;
    use rustcraft_voxel::{
        Generator, World,
        player::{Player, contact},
    };

    let mut w = World::with_generator(54, Generator::End);
    let mut player = Player::in_world(&w);
    player.yaw = 0.;
    let feet = [15.5, 110., 0.31];
    let mut count = 0;
    for &b in Block::ALL.iter().filter(|b| b.launch_id() == 199) {
        count += 1;
        w.set(15, 110, 0, b);
        assert!(contact(&mut w, feet).climbing, "{b:?}");
        for (wall, jump, rises) in [
            (false, true, true),
            (false, false, false),
            (true, false, true),
        ] {
            w.set(15, 110, -1, if wall { Block::Stone } else { Block::Air });
            player.relocate(feet);
            player.step(&mut w, if jump { Vec2::ZERO } else { Vec2::Y }, jump, 0.05);
            assert_eq!(
                player.feet[1] > feet[1],
                rises,
                "{b:?} wall={wall} jump={jump}"
            );
        }
    }
    assert_eq!(count, 54);
    for b in [
        Block::HangingRoots,
        Block::PaleHangingMoss,
        Block::SporeBlossom,
    ] {
        w.set(15, 110, 0, b);
        assert!(!contact(&mut w, feet).climbing);
    }
}
