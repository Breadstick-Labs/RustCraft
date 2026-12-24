use rustcraft_voxel::{Block, Block::*, shape, wood};
use std::collections::BTreeSet;

#[test]
fn every_joinery_pose_round_trips_and_uses_an_exact_species() {
    let mut families = [0; 5];
    let mut seen = BTreeSet::new();
    assert_eq!(wood::ALL.len(), 13);
    for (index, k) in wood::ALL.iter().enumerate() {
        let meta = index as u64;
        assert_eq!(k.meta as usize, index);
        assert_eq!(Block::from_item(5, meta), Some(k.planks));
        assert_eq!(k.planks.wood_kind(), Some(k));
        for id in [64, 85, 96, 107, 324, 138, 141] {
            let b = Block::from_item(id, meta).unwrap();
            assert_eq!(b.variant(), k.meta);
            assert_eq!(b.wood_kind(), Some(k));
            assert_eq!(k.burns(), !matches!(index, 10 | 11));
            assert_eq!(b.nether_wood(), !k.burns());
        }
    }
    for &b in Block::ALL {
        if !b.is_joinery() {
            continue;
        }
        assert!(seen.insert(b.state_id()));
        assert_eq!(Block::from_state_id(b.state_id()), Some(b));
        let id = b.launch_id();
        let meta = b.variant();
        let base = Block::from_item(id, meta.into()).unwrap();
        assert_eq!(base.wood_kind(), b.wood_kind());
        assert_eq!(base.variant(), meta);
        let i = match id {
            203..=205 | 5 | 138 | 141 => 0,
            85 => 1,
            107 => 2,
            64 => 3,
            96 => 4,
            _ => panic!("{b:?}"),
        };
        families[i] += 1;
        if b.can_waterlog() {
            let wet = b.with_waterlogged(true);
            let dry = b.with_waterlogged(false);
            assert_ne!(wet, dry);
            assert_eq!(wet.variant(), meta);
            assert_eq!(wet.with_waterlogged(false), dry);
            assert_eq!(dry.with_waterlogged(true), wet);
            assert_eq!(wet.water_material(), Water);
            assert_eq!(dry.water_material(), dry);
        }
        if id == 64 {
            let (at, partner) = b.door_partner([1, 62, 3]).unwrap();
            assert_eq!(partner.door_partner(at), Some(([1, 62, 3], b)));
            assert_eq!(partner.left_hinge(), b.left_hinge());
            assert_ne!(partner.is_upper_door(), b.is_upper_door());
        }
        for collision in [false, true] {
            let geo = shape::at(b, [Block::Stone; 4], collision);
            assert_eq!(
                geo.parts().is_empty(),
                collision && (b.is_open_gate() || b == BambooShoot),
                "{b:?}"
            );
        }
    }
    assert_eq!(families, [63, 25, 100, 400, 408]);
    assert_eq!(SlimeBlock.state_id(), 2689);
    let start = Bamboo.state_id();
    assert_eq!(start, 2690);
    assert_eq!(WetUpperOpenBambooTrapdoorWest.state_id(), 3685);
    assert!(seen.into_iter().eq(start..start + 996));
    for (id, first_bad) in [
        (203, 1),
        (204, 2),
        (205, 1),
        (5, 13),
        (17, 12),
        (18, 12),
        (6, 10),
        (64, 13),
        (85, 13),
        (96, 13),
        (107, 13),
        (324, 13),
        (138, 14),
        (141, 14),
    ] {
        for meta in [first_bad, 16, 256, 1 << 32, u64::MAX] {
            assert_eq!(Block::from_item(id, meta), None, "{id}:{meta}");
        }
    }
}

#[test]
fn stems_strip_once_and_mosaic_is_a_distinct_shape_source() {
    for (axis, side) in [[1, 0, 0], [0, -1, 0], [0, 0, 1]].into_iter().enumerate() {
        for d in [side, side.map(|n| -n)] {
            let stem = BambooBlock.attached(d).unwrap();
            assert_eq!(stem.timber_axis(), Some(axis));
            let stripped = stem.stripped().unwrap();
            assert_eq!(stripped.timber_axis(), Some(axis));
            assert_eq!(stripped.stripped(), None);
            assert_eq!(stripped.variant(), 1);
        }
    }
    for (m, b) in [(12, BambooPlanks), (13, BambooMosaic)] {
        let slab = Block::from_item(138, m).unwrap().slab().unwrap();
        assert_eq!(slab.source, b);
        let stair = Block::from_item(141, m).unwrap().stair().unwrap();
        assert_eq!(stair.source(), b);
        for face in 0..4 {
            for upper in [false, true] {
                for wet in [false, true] {
                    let pose = stair.block(face, upper, wet);
                    assert_eq!(pose.variant() as u64, m);
                    assert_eq!(pose.is_waterlogged(), wet);
                    assert_eq!(pose.is_upper_stair(), upper);
                }
            }
        }
    }
    for thick in [false, true] {
        for leaves in 0..3 {
            for stopped in [false, true] {
                let b = Block::bamboo(thick, leaves, stopped);
                assert_eq!(b.stalk(), Some((thick, leaves, stopped)));
                assert!(b.ticks_as_plant());
            }
        }
    }
    assert_eq!(BambooShoot.stalk(), None);
}

#[test]
fn gate_rays_follow_the_latch_and_leave_the_swing_clear() {
    use glam::Vec3;
    let mut count = 0;
    for &gate in Block::ALL.iter().filter(|b| b.launch_id() == 107) {
        let closed = !gate.is_open_gate();
        let (depth, width) = if gate.fixture_side().unwrap()[0] == 0 {
            (Vec3::Z, Vec3::X)
        } else {
            (Vec3::X, Vec3::Z)
        };
        for (neighbor, dip) in [(Air, 0.), (CobblestoneWall, 3.)] {
            let looks = shape::at(gate, [neighbor; 4], false);
            let body = shape::at(gate, [neighbor; 4], true);
            assert_eq!(body.parts().len(), usize::from(closed));
            for direction in [depth, -depth] {
                let aim = |part: &shape::Shape, x: f32, y: f32| {
                    let origin =
                        Vec3::new(0.5, y / 16., 0.5) + width * ((x - 8.) / 16.) - 1.5 * direction;
                    part.parts()
                        .iter()
                        .any(|bounds| bounds.ray(origin, direction, 3.).is_some())
                };
                assert_eq!(
                    aim(&looks, 8., 9. - dip),
                    closed,
                    "{gate:?} at {neighbor:?}"
                );
                assert_eq!(aim(&looks, 5., 12. - dip), closed);
                assert!(!aim(&looks, 5., 9. - dip));
                assert!(aim(&looks, 1., 9. - dip));
                for x in [1., 5., 8., 13., 15.] {
                    assert_eq!(aim(&body, x, 9. - dip), closed);
                    assert_eq!(aim(&body, x, 23.5), closed);
                    assert!(!aim(&body, x, 24.5));
                }
            }
        }
        count += 1;
    }
    assert_eq!(count, 13 * 4 * 2);
}

#[test]
fn all_mixed_fences_gates_and_walls_join_on_post_ends() {
    for first in 0..13 {
        for second in 0..13 {
            for water in [true, false] {
                let fence = Block::from_item(85, first).unwrap().with_waterlogged(water);
                let other = Block::from_item(85, second)
                    .unwrap()
                    .with_waterlogged(!water);
                let joined = shape::at(fence, [other; 4], true);
                assert_eq!(joined.parts().len(), 5);
                assert!(joined.parts().iter().all(|b| b.max[1] == 24));
                assert_eq!(shape::at(fence, [NetherFence; 4], true).parts().len(), 1);
                for dir in [[0., 0., -1.], [0., 0., 1.], [1., 0., 0.], [-1., 0., 0.]] {
                    let gate = Block::from_item(107, second).unwrap().facing(dir);
                    assert_eq!(shape::at(fence, [gate; 4], true).parts().len(), 3);
                    let floating = shape::at(gate, [Air; 4], false);
                    let dipped = shape::at(gate, [CobblestoneWall; 4], false);
                    assert_eq!(floating.parts()[0].max[1], 16);
                    assert_eq!(dipped.parts()[0].max[1], 13);
                }
            }
        }
    }
}

use rustcraft_voxel::{ChunkPos, Generator, HEIGHT, WIDTH};
use sha2::{Digest, Sha256};
#[test]
fn quarry_columns_are_reproducible() {
    let mut hash = Sha256::new();
    for id in 17..=19 {
        let g = Generator::from_version(id).unwrap();
        assert_eq!(g as u16, id);
        for (seed, x, z) in [
            (64, -1009, -544),
            (64, -1008, -544),
            (64, -1007, -560),
            (64, 864, 580),
            (9472, 0, 0),
            (9472, 256, 0),
            (1, 32, 0),
            (1, -320, -256),
            (871, -96, 80),
            (445, 240, -144),
            (99, -1234, -768),
        ] {
            let column = g.column(seed, ChunkPos::at(x, z));
            for y in 0..HEIGHT {
                for z in 0..WIDTH {
                    for x in 0..WIDTH {
                        hash.update(column.get(x, y, z).state_id().to_le_bytes());
                    }
                }
            }
        }
    }
    assert_eq!(
        format!("{:x}", hash.finalize()),
        "875e565ccee22e5f94c61e3b2e56e6b4e73a629b1efeab67845da3d80a6a83b5"
    );
}

#[test]
fn stems_share_one_offset_across_shoots_and_mature_sections() {
    let mut offsets = BTreeSet::new();
    for x in -20..=20 {
        let mut centers = BTreeSet::new();
        for b in Block::ALL.iter().copied().filter(|b| b.launch_id() == 203) {
            assert!(b.ticks_randomly());
            for collision in [true, false] {
                let s = shape::resolve(b, [x, (b.state_id() % 128) as i32, 9], collision, |_| Air);
                if b == BambooShoot && collision {
                    assert!(s.parts().is_empty());
                    continue;
                }
                let bounds = s.parts()[0];
                assert!(bounds.max.into_iter().all(|x| x <= 16));
                let center = [0, 2].map(|i| (bounds.min[i] + bounds.max[i]) / 2);
                offsets.insert(center);
                centers.insert(center);
            }
        }
        assert_eq!(centers.len(), 1);
    }
    assert!(offsets.len() > 10);
}

#[test]
fn new_jungle_stands_cross_signed_borders_and_preserve_existing_terrain() {
    use rustcraft_voxel::{World, climate::Biome};
    for (old, new) in [
        (Generator::Quarry, Generator::Bamboo),
        (Generator::QuarryWilderness, Generator::BambooWilderness),
    ] {
        let mut world = World::with_generator(64, new);
        assert_eq!(old.spawn(64), new.spawn(64));
        for (x, y, z, height) in [
            (-273, 70, -278, 11),
            (-272, 70, -278, 6),
            (607, 71, 1147, 11),
            (608, 70, 1142, 10),
        ] {
            assert_eq!(world.surface(x, z).biome, Biome::Jungle);
            for i in (0..height).rev() {
                let remaining = height - 1 - i;
                assert_eq!(
                    world.get(x, y + i, z),
                    Block::bamboo(
                        true,
                        if remaining < 2 {
                            2
                        } else if remaining == 2 {
                            1
                        } else {
                            0
                        },
                        remaining == 0
                    )
                );
            }
            assert!(world.get(x, y - 1, z).bamboo_soil());
            assert_ne!(world.get(x, y + height, z).launch_id(), 203);
        }
        for (x, z) in [
            (-272, -278),
            (-273, -278),
            (608, 1142),
            (607, 1147),
            (0, 0),
            (32, -4),
            (-1016, -529),
            (41, 1),
            (256, 0),
        ] {
            let pos = ChunkPos::at(x, z);
            let a = old.column(64, pos);
            let b = new.column(64, pos);
            for y in 0..HEIGHT {
                for z in 0..WIDTH {
                    for x in 0..WIDTH {
                        let stem = b.get(x, y, z);
                        if stem.launch_id() == 203 {
                            assert!(pos.x.abs().max(pos.z.abs()) > 5);
                            assert!(a.get(x, y, z) == Air && stem.stalk().is_some());
                            assert!(b.plant_sections().any(|section| section == y / WIDTH));
                        } else {
                            assert_eq!(a.get(x, y, z), stem);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn every_rail_and_hatch_gap_is_disjoint_from_its_model_and_agrees_with_immersion() {
    use rustcraft_voxel::{World, water};
    let mut w = World::new(73);
    let at = [-16, 115, 15];
    let dirs = [[-1, 0, 0], [1, 0, 0], [0, 0, -1], [0, 0, 1]];
    for &b in Block::ALL.iter().filter(|b| {
        b.is_waterlogged()
            && (matches!(b.launch_id(), 85 | 96) && b.variant() == 12 || b.launch_id() == 229)
    }) {
        for mask in 0..if b.launch_id() == 85 { 16 } else { 1 } {
            w.set(-16, 115, 15, b);
            w.set(-16, 116, 15, Air);
            for (i, [dx, _, dz]) in dirs.iter().copied().enumerate() {
                w.set(
                    -16 + dx,
                    115,
                    15 + dz,
                    if mask & (1 << i) != 0 { Fence } else { Air },
                );
            }
            let resolved = shape::resolve(b, at, false, |[x, y, z]| w.get(x, y, z));
            let mut cells = [0; 4096];
            let mut mark = |bounds: shape::Bounds, value: u8| {
                for x in bounds.min[0]..bounds.max[0] {
                    for y in bounds.min[1]..bounds.max[1] {
                        for z in bounds.min[2]..bounds.max[2] {
                            let slot = &mut cells
                                [usize::from(x) * 256 + usize::from(y) * 16 + usize::from(z)];
                            assert_eq!(*slot, 0, "{b:?}/{mask}: {x},{y},{z}");
                            *slot = value;
                        }
                    }
                }
            };
            for solid in resolved.parts() {
                mark(*solid, 1)
            }
            for void in shape::fixture_water(b, &resolved) {
                mark(void, 2)
            }
            for (idx, value) in cells.into_iter().enumerate() {
                assert_ne!(value, 0, "{b:?}/{mask}: {idx}");
                let point = std::array::from_fn(|k| {
                    at[k] as f32 + (((idx >> (8 - 4 * k)) & 15) as f32 + 0.5) / 16.
                });
                let medium = w.medium(point);
                if value == 1 {
                    assert_eq!(medium, b.with_waterlogged(false), "{b:?}/{mask} {point:?}");
                } else {
                    assert_eq!(medium.is_water(), point[1] < w.water_surface(point));
                }
            }
            if b.is_open_trapdoor() {
                assert!(!water::side_open(&mut w, at, b.fixture_side().unwrap()));
            }
        }
    }
}

#[test]
fn hollow_stalks_keep_the_default_voice_and_wooden_parts_sound_bass() {
    use rustcraft_voxel::machines::Instrument;
    for &b in Block::ALL.iter().filter(|b| b.is_joinery()) {
        let expected = if b.launch_id() == 203 {
            Instrument::Harp
        } else {
            Instrument::Bass
        };
        assert_eq!(Instrument::above(b), expected, "{b:?}");
    }
}
