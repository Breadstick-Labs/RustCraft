//! Exercise the high selector bank, also through the moving item format.
use super::*;
use crate::{
    item_art,
    textures::{Look, joinery},
};
use rustcraft_survival::Stack;
use rustcraft_voxel::wood;
use std::collections::BTreeSet;

#[test]
fn each_fixture_face_survives_light_occlusion_and_motion() {
    assert_eq!(tile_index(u32::MAX), 511);
    let mut selectors = BTreeSet::new();
    for &b in Block::ALL
        .iter()
        .filter(|b| b.is_joinery() || b.launch_id() == 71)
    {
        for axis in 0..3 {
            for positive in [false, true] {
                let face = face_index(b, axis, positive);
                let packed = face_tile(b, face);
                let selector = tile_index(packed);
                let stable = source_tile(b, face) & 511;
                assert!(stable < 384, "{b:?} {face}");
                if let Some(index) = joinery::index(selector) {
                    assert_eq!(joinery::TILES.start + index, selector);
                    assert_eq!(stable, joinery::source(selector));
                    selectors.insert(selector);
                } else {
                    assert!(
                        b.variant() == 0 && matches!(b.launch_id(), 64 | 71 | 85 | 107),
                        "{b:?} {selector}"
                    );
                }
                let lit = packed | MINIATURE | MOTION | 0x5a << 9;
                assert_eq!(tile_index(lit), selector);
                let v = ColumnVertex::new([0.; 3], color(b, axis, positive), packed, 0x5a, 3);
                assert!(!v.translucent());
                let rebuilt = u32::from(v.material & 511) | (u32::from(v.material & 0x3000) << 18);
                assert_eq!(tile_index(rebuilt), selector);
                assert_eq!(v.color_light[3], 0x5a);
                assert_eq!(v.material >> 10 & 3, 3);
            }
        }
    }
    assert!(selectors.len() >= 150, "{}", selectors.len());
    // The upper mirrored iron door occupies the last slot. The shader
    // uses this range for both atlas lookup and transparent cutouts.
    let tiles = joinery::TILES;
    assert_eq!(selectors.last().copied(), Some(tiles.end - 1));
    let shader = include_str!("../voxel.wgsl");
    assert!(shader.contains(&format!(
        "tile >= {}u && tile < {}u",
        tiles.start, tiles.end
    )));
}

#[test]
fn iron_door_mirrors_the_installed_faces_without_changing_the_source() {
    let mut pack = Look::Classic.terrain();
    let lower = 71 * 3;
    for tile in lower..=lower + 1 {
        for x in 0..16 {
            pack[(tile % 16 * 16 + x, tile / 16 * 16 + 7)].0 = [x as u8, 46, tile as u8, 151];
        }
    }
    let atlas = joinery::sheet(&pack);
    for b in [Block::IronDoor, Block::UpperIronDoor] {
        let source = lower + u32::from(b.is_upper_door());
        assert_eq!(tile_index(face_tile(b, 0)), source);
        let left = b.with_hinge(true);
        let mirror = tile_index(face_tile(left, 0));
        let index = joinery::index(mirror).unwrap();
        assert_eq!(source_tile(left, 0), source);
        assert_eq!(face_tile(b, 2), face_tile(left, 2));
        for x in 0..16 {
            assert_eq!(
                atlas[(index % 16 * 16 + x, index / 16 * 16 + 7)],
                pack[(source % 16 * 16 + 15 - x, source / 16 * 16 + 7)]
            );
        }
    }
}

#[test]
fn each_species_has_a_distinct_panel_and_sprite_with_a_real_opening_or_closed_infill() {
    let mut cells = BTreeSet::new();
    let mut sprites = BTreeSet::new();
    for k in wood::ALL {
        let s = Stack {
            id: 324,
            meta: k.meta.into(),
            count: 1,
        };
        let [x, y] = item_art::sprite_origin(s);
        let sprite = (0..256)
            .map(|i| item_art::sprite_sheet()[(x + i % 16, y + i / 16)].0)
            .collect::<Vec<_>>();
        assert!(
            cells.insert((x, y)) && sprites.insert(sprite.clone()),
            "{}",
            k.name
        );
        assert!((45..248).contains(&sprite.iter().filter(|p| p[3] != 0).count()));
        if k.meta > 0 {
            assert_eq!(y + x / 16, 575 + u32::from(k.meta));
        }
    }
    for style in Look::ALL {
        let pack = style.terrain();
        assert_eq!(pack.dimensions(), (256, 384));
        let atlas = joinery::sheet(&pack);
        assert_eq!(atlas.dimensions(), (256, 320));
        let mut panels = BTreeSet::new();
        for k in wood::ALL {
            let y = u32::from(k.meta) * 16;
            let mut opaque = 0;
            let mut door = Vec::new();
            for u in 0..16 {
                for v in 0..16 {
                    let upper = atlas[(16 + u, y + v)];
                    assert_eq!(atlas[(32 + u, y + v)][3], 255, "{} door edge", k.name);
                    if k.meta != 0 {
                        assert_eq!(atlas[(13 * 16 + u, y + v)][3], 255, "{} hatch edge", k.name);
                    }
                    assert_eq!(atlas[(48 + 15 - u, y + v)], atlas[(u, y + v)]);
                    assert_eq!(atlas[(64 + 15 - u, y + v)], upper);
                    opaque += usize::from(upper[3] == 255);
                    door.push(upper.0);
                }
            }
            assert!(panels.insert(door), "{}", k.name);
            assert_eq!(
                opaque == 256,
                matches!(k.meta, 1 | 2 | 5 | 6 | 8 | 10 | 11),
                "{}",
                k.name
            );
        }
    }
}

#[test]
fn every_lattice_and_mirrored_face_is_attached_to_its_frame() {
    for look in Look::ALL {
        let atlas = joinery::sheet(&look.terrain());
        for k in &wood::ALL[1..] {
            for slot in 0..=13 {
                let visible = |x, y| atlas[(16 * slot + x, 16 * u32::from(k.meta) + y)][3] != 0;
                let mut seen = [[false; 16]; 16];
                let mut stack = vec![(0u32, 0u32)];
                while let Some((x, y)) = stack.pop() {
                    if x >= 16 || y >= 16 || !visible(x, y) || seen[y as usize][x as usize] {
                        continue;
                    }
                    seen[y as usize][x as usize] = true;
                    stack.extend([
                        (x.wrapping_sub(1), y),
                        (x + 1, y),
                        (x, y.wrapping_sub(1)),
                        (x, y + 1),
                    ]);
                }
                for x in 0..16 {
                    for y in 0..16 {
                        assert_eq!(
                            visible(x, y),
                            seen[y as usize][x as usize],
                            "{} slot {slot}, ({x},{y})",
                            k.name
                        );
                    }
                }
                let solid = seen.iter().flatten().all(|v| *v);
                match slot {
                    0 | 3 => assert_eq!(solid, k.meta != 4),
                    5..=12 => assert_eq!(solid, matches!(k.meta, 1 | 2 | 5 | 8)),
                    _ => {}
                }
            }
        }
    }
}

#[test]
fn signed_bamboo_columns_use_the_pick_offset_on_both_leaf_planes() {
    let mut centers = BTreeSet::new();
    for (x, z) in (-32..=32).flat_map(|x| [-17, -16, -1, 0, 15, 16].map(|z| (x, z))) {
        let cell = [x, 111, z];
        let stem =
            rustcraft_voxel::shape::resolve(Block::ThickBambooLarge, cell, false, |_| Block::Air);
        let bounds = stem.parts()[0];
        for axis in [0, 2] {
            let c = (bounds.min[axis] + bounds.max[axis]) / 2;
            centers.insert(c);
            for stage in 1..=3 {
                let tile = joinery::leaves(stage, c);
                assert_eq!(tile_index(pack_tile(tile)), tile);
                assert_eq!(
                    joinery::index(tile),
                    Some(224 + 9 * u32::from(stage - 1) + u32::from(c - 4))
                );
            }
        }
    }
    assert_eq!(centers, (4..=12).collect());
}

#[test]
fn belt_scale_preserves_the_glazing_bindings_and_frame() {
    let atlas = item_art::sprite_sheet();
    for k in wood::ALL {
        let [x, y] = item_art::sprite_origin(Stack {
            id: 324,
            meta: k.meta.into(),
            count: 1,
        });
        let pixel = |u, v| atlas[(x + u, y + v)].0;
        let hole = |u, v| pixel(u, v)[3] == 0;
        for v in 1..=14 {
            assert!(hole(1, v) && hole(14, v), "{} width", k.name);
            assert!(!hole(3, v) && !hole(12, v), "{} jambs", k.name);
        }
        let clear = (3..=12).any(|u| (1..=14).any(|v| hole(u, v)));
        assert_eq!(
            clear,
            matches!(k.meta, 0 | 3 | 4 | 7 | 9 | 12),
            "{}",
            k.name
        );
        match k.meta {
            1 | 8 => {
                for v in [3, 12] {
                    assert!(
                        (5..10)
                            .all(|u| pixel(u, v) == pixel(5, v) && pixel(u, v) != pixel(u, v + 1))
                    );
                }
            }
            4 => {
                for v in [4, 11] {
                    assert!((5..=9).all(|u| hole(u, v) == (u % 2 == 1)));
                }
            }
            7 => {
                for v in 2..=6 {
                    assert!((5..=9).all(|u| hole(u, v) == (u % 2 == 1 && v % 2 == 0)));
                }
            }
            12 => assert!((6..=8).all(|u| (4..=6).all(|v| hole(u, v)))),
            _ => {}
        }
    }
}

#[test]
fn nether_door_inlay_bridges_both_halves_and_stays_visible_on_the_belt() {
    for x in 3..=10 {
        let top = joinery::panel(11, true, false, x, 15);
        let bottom = joinery::panel(11, false, false, x, 0);
        assert_eq!(top[3], 255);
        assert_eq!(bottom[3], 255);
        // The center and its deep inset meet at the same column.
        if (5..=10).contains(&x) {
            assert_eq!(top[1] > 150, (6..=9).contains(&x));
            assert_eq!(bottom[1] > 150, (6..=9).contains(&x));
        }
    }
    for (upper, y) in [(true, 6), (false, 9)] {
        assert!(joinery::panel(10, upper, false, 2, y)[0] > 150);
        assert!(joinery::panel(10, upper, false, 7, y)[0] < 70);
    }
    let [x, y] = item_art::sprite_origin(Stack {
        id: 324,
        meta: 11,
        count: 1,
    });
    let sheet = item_art::sprite_sheet();
    for v in [7, 8] {
        assert!(sheet[(x + 7, y + v)][1] > 190);
        assert!(sheet[(x + 5, y + v)][1] < 60);
    }
}

#[test]
fn hatch_hardware_follows_the_mount_when_the_panel_swings() {
    // A custom pack makes a reflected or swapped panel visible even when the
    // built-in hardware is symmetric. Give each face a unique gradient.
    let mut marked = Look::Classic.terrain();
    for side in 1..=2 {
        for x in 0..16 {
            for y in 0..16 {
                marked[(side * 16 + x, 288 + y)].0 =
                    [x as u8 * 16, y as u8 * 16, side as u8 * 120, 255];
            }
        }
    }
    for pack in Look::ALL
        .map(|look| look.terrain())
        .into_iter()
        .chain([marked])
    {
        let atlas = joinery::sheet(&pack);
        let pixel = |b: Block, face, u, v| {
            let tile = tile_index(face_tile(b, face));
            let slot = joinery::index(tile).unwrap();
            atlas[(16 * (slot % 16) + u, 16 * (slot / 16) + v)].0
        };
        let mut count = 0;
        for &b in Block::ALL
            .iter()
            .filter(|b| b.launch_id() == 96 && b.is_open_trapdoor())
        {
            let side = b.hatch_side().unwrap();
            let axis = if side[0] == 0 { 2 } else { 0 };
            let upper = b.is_upper_hatch();
            let closed = Block::ALL
                .iter()
                .copied()
                .find(|c| {
                    c.launch_id() == 96
                        && c.hatch_side() == Some(side)
                        && !c.is_open_trapdoor()
                        && c.variant() == b.variant()
                        && c.is_upper_hatch() == upper
                        && c.is_waterlogged() == b.is_waterlogged()
                })
                .unwrap();
            let part = rustcraft_voxel::shape::at(b, [Block::Air; 4], false).parts()[0];
            for top in [true, false] {
                let positive = (side[axis] > 0) ^ upper ^ !top;
                let vertical = part_face(b, &part, axis, positive);
                let horizontal = face_index(closed, 1, top);
                let source = 96 * 3 + horizontal;
                assert_eq!(source_tile(b, vertical), source, "{b:?}");
                // Check both end caps and both small edges too.
                for edge in [1, 2 - axis] {
                    let face = part_face(b, &part, edge, positive);
                    assert_eq!(source_tile(b, face), 96 * 3, "{b:?}");
                }
                for along in 0..16 {
                    for distance in 0..16 {
                        let depth = if side[axis] < 0 {
                            distance
                        } else {
                            15 - distance
                        };
                        let (x, z) = if axis == 0 {
                            (depth, along)
                        } else {
                            (along, depth)
                        };
                        let height = if upper { distance } else { 15 - distance };
                        let before = pixel(closed, horizontal, x, z);
                        let after = pixel(b, vertical, along, height);
                        assert_eq!(after, before, "{b:?}, {top}, {x}, {z}");
                        count += 1;
                    }
                }
            }
        }
        assert_eq!(count, 209 * 2 * 256);
    }
}

#[test]
fn both_hinge_pins_sit_on_the_mounted_edge_of_each_closed_hatch() {
    let pack = Look::Classic.terrain();
    let atlas = joinery::sheet(&pack);
    let mut checked = 0;
    for &b in Block::ALL
        .iter()
        .filter(|b| b.launch_id() == 96 && !b.is_open_trapdoor())
    {
        let [x, _, z] = b.hatch_side().unwrap();
        let pin = if b.variant() == 0 { 2 } else { 3 };
        for face in [1, 2] {
            let tile = tile_index(face_tile(b, face));
            let slot = joinery::index(tile).unwrap();
            for along in [pin, 15 - pin] {
                let (u, v) = match (x, z) {
                    (0, -1) => (along, 1),
                    (1, 0) => (14, along),
                    (0, 1) => (15 - along, 14),
                    (-1, 0) => (1, 15 - along),
                    _ => unreachable!(),
                };
                let actual = atlas[(16 * (slot % 16) + u, 16 * (slot / 16) + v)].0;
                let expected = if b.variant() == 0 {
                    pack[(16 * face + along, 289)].0
                } else {
                    [62, 53, 51, 255]
                };
                assert_eq!(actual, expected, "{b:?} {face} {along}");
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 209 * 2 * 2);
}

#[test]
fn copper_panel_grain_swings_with_the_mount_on_both_sides() {
    use crate::textures::{Look, copper};
    let dark = image::RgbaImage::from_pixel(256, 384, image::Rgba([7, 7, 7, 255]));
    let bright = image::RgbaImage::from_pixel(256, 384, image::Rgba([247, 247, 247, 255]));
    let mut marked = Look::Classic.terrain();
    for side in 0..3 {
        let tile = 42 * 3 + side;
        for x in 0..16 {
            for y in 0..16 {
                marked[(16 * (tile % 16) + x, 16 * (tile / 16) + y)].0 =
                    [(x * 16) as u8, (y * 16) as u8, (side * 80) as u8, 255];
            }
        }
    }
    for pack in [
        Look::Classic.terrain(),
        crate::textures::repainted(),
        marked,
        dark,
        bright,
    ] {
        let atlas = copper::sheet(&pack);
        let pixel = |b: Block, f, x: u32, y: u32| {
            let slot = copper::index(tile_index(face_tile(b, f))).unwrap();
            atlas[((slot % 16) * 16 + x, (slot / 16) * 16 + 16 + y)].0
        };
        let mut total = 0;
        for &b in Block::ALL
            .iter()
            .filter(|b| b.launch_id() == 229 && b.is_open_trapdoor())
        {
            let mut p = b.copper_fixture().unwrap();
            p.open = false;
            let closed = p.block().unwrap();
            let side = b.hatch_side().unwrap();
            let axis = if side[0] == 0 { 2 } else { 0 };
            let part = rustcraft_voxel::shape::at(b, [Block::Air; 4], false).parts()[0];
            for top in [true, false] {
                let positive = (side[axis] > 0) ^ p.upper ^ !top;
                let vertical = part_face(b, &part, axis, positive);
                let horizontal = face_index(closed, 1, top);
                for along in 0..16 {
                    for distance in 0..16 {
                        let depth = if side[axis] < 0 {
                            distance
                        } else {
                            15 - distance
                        };
                        let (x, z) = if axis == 0 {
                            (depth, along)
                        } else {
                            (along, depth)
                        };
                        let height = if p.upper { distance } else { 15 - distance };
                        assert_eq!(
                            pixel(b, vertical, along, height),
                            pixel(closed, horizontal, x, z),
                            "{b:?} {top} {x} {z}"
                        );
                        total += 1;
                    }
                }
            }
        }
        assert_eq!(total, 256 * 2 * 256);
        for &b in Block::ALL.iter().filter(|b| b.launch_id() == 228) {
            let p = b.copper_fixture().unwrap();
            let base = Block::from_item(228, p.finish.into()).unwrap();
            let part = rustcraft_voxel::shape::at(b, [Block::Air; 4], false).parts()[0];
            let axis = if part.max[0] - part.min[0] == 3 { 0 } else { 2 };
            // Keep the knuckle at the hinged end, before and after the swing.
            let [x, _, z] = b.fixture_side().unwrap();
            let along = if p.open {
                if axis == 0 { z } else { x }
            } else if axis == 0 {
                -x
            } else {
                z
            };
            let high = if p.open {
                along > 0
            } else {
                (along > 0) != b.left_hinge()
            };
            for positive in [false, true] {
                let face = part_face(b, &part, axis, positive);
                let half = if p.upper { 1 } else { 0 };
                for v in 0..16 {
                    for u in 0..16 {
                        assert_eq!(
                            pixel(b, face, u, v),
                            pixel(base, half, if high { u } else { 15 - u }, v),
                            "{b:?}"
                        );
                    }
                }
                for edge in [1, 2 - axis] {
                    let rim = part_face(b, &part, edge, positive);
                    for v in 0..16 {
                        for u in 0..16 {
                            assert_eq!(pixel(b, rim, u, v)[3], 255, "{b:?}");
                        }
                    }
                }
            }
        }
    }
}
