//! Exercise the real textured triangles, including the nearest-sampled UVs.
use super::*;
use rustcraft_voxel::Block;

fn draw(ctx: &egui::Context, rect: Rect, stack: Stack) -> Vec<egui::epaint::Vertex> {
    draw_on(ctx, rect, stack, None)
}

fn draw_on(
    ctx: &egui::Context,
    rect: Rect,
    stack: Stack,
    texture: Option<egui::TextureId>,
) -> Vec<egui::epaint::Vertex> {
    let output = ctx.run(Default::default(), |ctx| {
        icon(&ctx.layer_painter(egui::LayerId::background()), rect, stack);
    });
    let mut vertices = Vec::new();
    for shape in output.shapes {
        if let egui::Shape::Mesh(mesh) = shape.shape {
            if let Some(expected) = texture {
                assert_eq!(mesh.texture_id, expected, "{stack:?}");
            }
            vertices.extend_from_slice(&mesh.vertices);
        }
    }
    assert!(!vertices.is_empty(), "{stack:?}");
    vertices
}

#[test]
fn log_has_tall_sides_a_lit_cap_and_space_for_the_slot_border() {
    let ctx = egui::Context::default();
    install(&ctx, &crate::textures::original());
    for width in [21., 26., 42., 56., 76., 128.] {
        let slot = Rect::from_min_size(egui::pos2(3.25, 8.75), egui::Vec2::splat(width));
        let v = draw(&ctx, slot.shrink(width * 0.1), Stack::one(17));
        assert_eq!(v.len(), 12);
        let [left, right, top] = v.as_chunks::<4>().0 else {
            unreachable!()
        };
        let (x, y) = (right[1].pos.x - left[0].pos.x, left[2].pos.y - top[0].pos.y);
        let cap = (top[2].pos.y - top[0].pos.y) / y;
        assert!((0.68..=0.72).contains(&(x / width)));
        assert!((0.74..=0.79).contains(&(y / width)), "height {}", y / width);
        assert!((0.40..=0.46).contains(&cap));
        assert_eq!(left[1].pos, right[0].pos);
        assert_eq!(left[1].pos, top[2].pos);
        assert_eq!(left[0].pos, top[3].pos);
        assert_eq!(right[1].pos, top[1].pos);
        assert_eq!(top[0].color, Color32::WHITE);
        assert!(top[0].color.r() > left[0].color.r() && left[0].color.r() > right[0].color.r());
    }
}

#[test]
fn moving_a_face_to_another_column_preserves_the_sampling_center() {
    // At slot scale the central pixels of a narrow support can land
    // exactly on the boundary between two texels. Check the actual
    // vertex pair in double precision before rounding to either side.
    for &block in Block::ALL {
        let icon = BlockIcon::for_test(block);
        let [width, height] = icon.size.map(|n| n as f64);
        for (side, &tile) in icon.tiles.iter().enumerate() {
            let (x, y) = icon_texel(icon_address(tile as usize).1, 0, 0);
            let uv = icon.uv(side, 0., 0., 16., 16.);
            let mid = |a: f32, b: f32| (f64::from(a) + f64::from(b)) / 2.;
            assert!(
                (width * mid(uv.min.x, uv.max.x) - f64::from(x + 8)).abs() < 1e-6,
                "{block:?} {side} X"
            );
            assert!(
                (height * mid(uv.min.y, uv.max.y) - f64::from(y + 8)).abs() < 1e-6,
                "{block:?} {side} Y"
            );
        }
    }
}

#[test]
fn walls_break_sampling_ties_to_the_lower_left() {
    let mut mesh = egui::Mesh::default();
    for id in [1, 17, 23, 44, 4290, 4299, 4354] {
        let icon = BlockIcon::for_test(Block::from_item(id, 0).unwrap());
        let [width, height] = icon.size.map(|n| n as f32);
        for half in 1..=8 {
            let edge = rustcraft_voxel::shape::Bounds {
                min: [8 - half, 0, 8 - half],
                max: [8 + half, 16, 8 + half],
            };
            mesh.clear();
            project_part(&mut mesh, &icon, &edge, |x, y, z| egui::pos2(x - z, -y));
            // At the pixel centered on either wall, tiny differences in
            // triangle interpolation must not select the other texel.
            for face in mesh.vertices[..8].as_chunks::<4>().0 {
                let a = face[0].uv.x * width;
                let b = face[1].uv.x * width;
                let mid = (a + b) * 0.5;
                let expected = if a < b { 7 } else { 8 };
                let top = face[0].uv.y * height;
                let bottom = face[3].uv.y * height;
                let row = (top + bottom) * 0.5;
                // At the 104 px Studio size, this sample is just above
                // row two. The face starts 67.5625 px down the screen.
                let t = (81.5 - 67.5625 - 15.0 * 3.25 / 7.0) / (6.5 * 8.75);
                let near_top = top + (bottom - top) * t;
                for offset in [-0.00025, 0.0, 0.00025] {
                    assert_eq!((mid + offset) as u32 % 16, expected, "{id} {half}");
                    // The shelf has pixels just over 1/1024 texel from a
                    // boundary. They must keep their own side of it.
                    let u = mid + offset;
                    assert_eq!((u - 1.0 / 1024.0) as u32 % 16, 7);
                    assert_eq!((u + 1.0 / 1024.0) as u32 % 16, 8);
                }
                // One float step at the bottom of a 2048 px atlas.
                let error = 1024.0 * f32::EPSILON;
                for offset in [-error, 0.0, error] {
                    let v = row + offset;
                    assert_eq!(v as u32 % 16, 8, "{id} {half}");
                    assert_eq!((v - 1.0 / 2048.0) as u32 % 16, 7);
                    assert_eq!((near_top + offset) as u32 % 16, 1);
                }
            }
        }
    }
}

#[test]
fn faces_follow_world_xz_on_top_and_increasing_z_on_the_east_wall() {
    let ctx = egui::Context::default();
    install(&ctx, &crate::textures::original());
    for stack in [
        Stack::one(17),
        Stack::one(44),
        Stack::one(20),
        Stack::one(235),
    ] {
        let b = Block::from_item(stack.id, stack.meta).unwrap();
        let icon = block_icon(&ctx, b).unwrap();
        let [width, height] = icon.size;
        let v = draw_on(
            &ctx,
            Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(128.)),
            stack,
            Some(icon.texture),
        );
        let [left, right, top] = v.as_chunks::<4>().0 else {
            unreachable!()
        };
        assert!(top[0].uv.x < top[1].uv.x && top[0].uv.y < top[3].uv.y);
        assert!(left[0].uv.x < left[1].uv.x && left[0].uv.y < left[3].uv.y);
        // East is seen from the south. The near edge is the high end of z.
        assert!(
            right[0].uv.x > right[1].uv.x && right[0].uv.y < right[3].uv.y,
            "{b:?}"
        );
        for (face, axis) in [(left, 2), (right, 0), (top, 1)] {
            let tile = icon_tile(b, crate::terrain::face_index(b, axis, true) as usize);
            let (x, y) = icon_texel(icon_address(tile).1, 0, 0);
            for corner in face {
                assert_eq!((corner.uv.x * width as f32) as u32 / 16, x / 16);
                assert_eq!((corner.uv.y * height as f32) as u32 / 16, y / 16);
            }
        }
    }
}

#[test]
fn barrel_icon_top_follows_the_world_grain() {
    use crate::{terrain, textures::Look};
    for look in Look::ALL {
        let ctx = egui::Context::default();
        install(&ctx, &look.terrain());
        for open in [false, true] {
            for (turn, vertical) in [(0, Block::BarrelUp), (2, Block::BarrelDown)] {
                let block = Block::Barrel.barrel_pose(turn, open);
                let icon = block_icon(&ctx, block).unwrap();
                let top = terrain::face_tile(block, 3);
                assert_eq!(icon.face(top), 3);
                assert_eq!(top, terrain::face_tile(vertical, 0));
                assert_eq!(icon_tile(block, 3), icon_tile(vertical, 0));
                assert_eq!(icon.texture, block_icon(&ctx, vertical).unwrap().texture);
            }
        }
        let square = Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(64.));
        let vertices = draw(&ctx, square, Stack::one(4250));
        let [_, _, top] = vertices.as_chunks::<4>().0 else {
            unreachable!()
        };
        let expected = block_icon(&ctx, Block::BarrelDown)
            .unwrap()
            .uv(0, 0., 0., 16., 16.);
        assert_eq!(top[0].uv, expected.left_top());
        assert_eq!(top[2].uv, expected.right_bottom());
    }
}

#[test]
fn portable_beds_show_both_quilt_halves_four_feet_and_a_pillow() {
    let square = Rect::from_min_size(egui::pos2(11., 4.), egui::Vec2::splat(36.));
    for look in crate::textures::Look::ALL {
        let ctx = egui::Context::default();
        install(&ctx, &look.terrain());
        for meta in 0..16 {
            let foot = Block::from_item(26, meta).unwrap().facing([0., 0., -1.]);
            let head = foot.bed_partner([0; 3]).unwrap().1;
            let icon = block_icon(&ctx, foot).unwrap();
            let [width, height] = icon.size;
            let vertices = draw_on(
                &ctx,
                square,
                Stack {
                    id: 355,
                    count: 1,
                    meta,
                },
                Some(icon.texture),
            );
            assert_eq!(vertices.len(), 10 * 3 * 4);
            let placed = draw_on(
                &ctx,
                square,
                Stack {
                    id: 26,
                    meta,
                    count: 1,
                },
                Some(icon.texture),
            );
            assert_eq!(placed.len(), vertices.len());
            assert_eq!(placed, vertices);
            let mut extent = Rect::NOTHING;
            for v in &vertices {
                assert!(square.contains(v.pos));
                extent.extend_with(v.pos);
            }
            assert!((extent.center() - square.center()).length() < 0.05);
            assert!(extent.width() >= square.width() * 0.88);
            // Two parts can share a material. Verify each part's position in
            // draw order and all four corners of its own material crop.
            let legs = Block::Planks;
            let parts = [
                (legs, 0, 0, 3, 3),
                (legs, 13, 0, 16, 3),
                (legs, 1, 0, 15, 16),
                (head, 0, 0, 16, 16),
                (Block::Wool, 1, 1, 15, 8),
                (head, 0, 8, 16, 11),
                (legs, 0, 13, 3, 16),
                (legs, 13, 13, 16, 16),
                (legs, 1, 0, 15, 16),
                (foot, 0, 0, 16, 16),
            ];
            for (part, (material, x, z, a, d)) in vertices.as_chunks::<12>().0.iter().zip(parts) {
                assert_eq!(block_icon(&ctx, material).unwrap().texture, icon.texture);
                let (_, local) = icon_address(icon_tile(material, 1));
                let (u, v) = icon_texel(local, 0, 0);
                let corners = [(x, z), (a - 1, z), (a - 1, d - 1), (x, d - 1)];
                for (vertex, (dx, dz)) in part[8..].iter().zip(corners) {
                    let actual = (
                        (vertex.uv.x * width as f32) as u32,
                        (vertex.uv.y * height as f32) as u32,
                    );
                    assert_eq!(actual, (u + dx, v + dz), "{material:?} {look:?} {meta}");
                }
            }
        }
    }
}

#[test]
fn straw_bed_shows_both_halves_and_the_bolster() {
    let square = Rect::from_min_size(egui::pos2(11., 4.), egui::Vec2::splat(36.));
    for look in crate::textures::Look::ALL {
        let ctx = egui::Context::default();
        install(&ctx, &look.terrain());
        let vertices = draw(&ctx, square, Stack::one(4173));
        assert_eq!(vertices.len(), 11 * 3 * 4);
        let mut extent = Rect::NOTHING;
        for v in &vertices {
            assert!(square.contains(v.pos));
            extent.extend_with(v.pos);
        }
        assert!((extent.center() - square.center()).length() < 0.05);
        assert!(extent.width() > square.width() * 0.86);
        let [head, _, _, _, _, roll, foot, _, _, _, _] = vertices.as_chunks::<12>().0 else {
            unreachable!()
        };
        let top = |part: &[egui::epaint::Vertex; 12]| {
            let uv = part[8].uv;
            let icon = block_icon(&ctx, Block::StrawBedHeadNorth).unwrap();
            [
                (uv.x * icon.size[0] as f32) as u32 / 16,
                (uv.y * icon.size[1] as f32) as u32 / 16,
            ]
        };
        assert_eq!(top(head), top(roll));
        assert_ne!(top(head), top(foot));
        assert!(roll[8].pos.y < foot[8].pos.y);
    }
}

#[test]
fn incomplete_terrain_packs_fall_back_to_the_whole_bed_sprite() {
    let ctx = egui::Context::default();
    let square = Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(36.));
    let stack = Stack::one(355);
    let before = draw(&ctx, square, stack);
    assert_eq!(before.len(), 4);
    let mut pixels = crate::textures::original();
    // Remove only wool. A late failure must discard the unfinished frame.
    for (x, y, texel) in pixels.enumerate_pixels_mut() {
        if (x / 16 + y / 16 * 16) / 3 == 35 {
            texel.0[3] = 0;
        }
    }
    install(&ctx, &pixels);
    assert_eq!(draw(&ctx, square, stack), before);
    install(&ctx, &crate::textures::original());
    assert_eq!(draw(&ctx, square, stack).len(), 10 * 3 * 4);
}

#[test]
fn quilt_stitches_leave_the_pillow_visible() {
    for look in crate::textures::Look::ALL {
        let terrain = look.terrain();
        let (icons, _) = icon_pixels(&terrain);
        let top = |block, i: u32| icon_pixel(&icons, icon_tile(block, 1) as u32, i % 16, i / 16).0;
        let brightest = (0..256).map(|i| top(Block::Bed, i)[1]).max().unwrap();
        assert!(brightest < 145, "{look:?} green {brightest}");
        let white = Block::from_item(26, 14).unwrap();
        let mean = |block| (0..256).map(|i| u32::from(top(block, i)[1])).sum::<u32>() / 256;
        assert!(mean(Block::Wool) > mean(white) + 14);
        let head = white.bed_partner([0; 3]).unwrap().1;
        let shape = rustcraft_voxel::shape::item(head);
        let pillow = shape.parts().iter().find(|p| p.min[1] == 9).unwrap();
        assert_eq!(pillow.max[0] - pillow.min[0], 14);
        assert_eq!(pillow.max[2] - pillow.min[2], 7);
    }
}

#[test]
fn slots_show_the_width_and_thin_edge_of_unplaced_glass_panes() {
    let ctx = egui::Context::default();
    install(&ctx, &crate::textures::original());
    for stack in std::iter::once(Stack::one(102)).chain((0..16).map(|meta| Stack {
        id: 160,
        meta,
        count: 1,
    })) {
        for width in [21., 32., 76.] {
            let rect = Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(width));
            let mesh = draw(&ctx, rect, stack);
            let [front, side, top] = mesh.as_chunks::<4>().0 else {
                panic!("expected a sheet with two thin edges for {stack:?}");
            };
            let span = front[1].pos.x - front[0].pos.x;
            let edge = side[1].pos.x - side[0].pos.x;
            assert!((0.60..0.72).contains(&(span / width)));
            assert!((0.05..0.09).contains(&(edge / width)));
            assert!(top[0].pos.y < top[3].pos.y);
            assert!((front[1].pos.y - front[0].pos.y) > 0.2 * width);
        }
    }
}

#[test]
fn every_projected_stack_stays_inside_its_cell() {
    for look in crate::textures::Look::ALL {
        let ctx = egui::Context::default();
        install(&ctx, &look.terrain());
        let mut checked = 0;
        for &b in &Block::ALL[1..] {
            let id = b.launch_id();
            let meta = u64::from(b.variant());
            if Block::from_item(id, meta) != Some(b)
                || id == 50
                || crate::machine_art::special(b)
                || block_icon(&ctx, b).is_none()
                || crate::terrain::visual_parts(b, &rustcraft_voxel::shape::item(b)).is_empty()
                    && flat_icon_face(b).is_none()
            {
                continue;
            }
            let square = Rect::from_min_size(egui::pos2(11., 4.), egui::Vec2::splat(42.));
            let v = draw(&ctx, square, Stack { id, count: 1, meta });
            let mut extent = Rect::NOTHING;
            for vertex in v {
                assert!(square.contains(vertex.pos), "{b:?} at {:?}", vertex.pos);
                assert!(
                    vertex.uv.x > 0. && vertex.uv.x < 1. && vertex.uv.y > 0. && vertex.uv.y < 1.,
                    "{b:?} {:?}",
                    vertex.uv
                );
                extent.extend_with(vertex.pos);
            }
            assert!(
                (extent.center() - square.center()).length() < 0.05,
                "{b:?} {extent:?}"
            );
            checked += 1;
        }
        assert!(checked > 200, "{checked} shapes tested");
    }
}

#[test]
fn stair_icons_show_both_risers_and_the_near_tread() {
    let ctx = egui::Context::default();
    install(&ctx, &crate::textures::original());
    let mut materials = 0;
    for &block in Block::ALL {
        let Some(stair) = block.stair() else { continue };
        if block != stair.item() {
            continue;
        }
        materials += 1;
        let stack = Stack {
            id: block.launch_id(),
            meta: u64::from(stair.meta()),
            count: 1,
        };
        for size in [21., 32., 128.] {
            let rect = Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(size));
            let verts = draw(&ctx, rect, stack);
            let [lower, _, tread, upper, _, top] = verts.as_chunks::<4>().0 else {
                panic!("expected two steps for {stack:?}");
            };
            // The high step starts halfway back. Both front edges span
            // the width, leaving a visible lower step at the near left.
            assert!(top[3].pos.x - tread[3].pos.x > 0.2 * size, "{block:?}");
            for side in [lower, upper] {
                assert!(side[1].pos.x - side[0].pos.x > 0.4 * size);
                assert!(side[3].pos.y - side[0].pos.y > 0.25 * size);
            }
            assert_eq!(upper[0].pos, top[3].pos);
        }
    }
    assert!(materials >= 15);
}

#[test]
fn slabs_glass_stairs_and_irregular_parts_are_centered_inside_their_own_cells() {
    let ctx = egui::Context::default();
    install(&ctx, &crate::textures::original());
    let rect = Rect::from_min_size(egui::pos2(13., 17.), egui::Vec2::splat(32.));
    for id in [
        2, 17, 20, 44, 53, 54, 78, 81, 85, 107, 118, 122, 159, 160, 235, 253,
    ] {
        let v = draw(&ctx, rect, Stack::one(id));
        let mut extent = Rect::NOTHING;
        for vertex in v {
            assert!(
                rect.contains(vertex.pos),
                "outside {id} at {:?}",
                vertex.pos
            );
            extent.extend_with(vertex.pos);
        }
        assert!(
            (rect.center() - extent.center()).length() < 0.05,
            "{id} {extent:?}"
        );
    }
}

#[test]
fn expanding_the_block_palette_preserves_complete_power_of_two_tiles() {
    for states in [636, 677, 678, 1360, 1361, 1629, 5456] {
        let faces = states * 3 + 16;
        let [w, h] = icon_size(faces);
        assert!(w <= 2048 && h <= 2048, "{states}: {w} x {h}");
        assert!(w.is_power_of_two() && h.is_power_of_two());
        assert_eq!((w / 16) * (h / 16), faces.next_power_of_two());
    }
    for tile in 0..2048 {
        assert_eq!(icon_texel(tile, 0, 0), (tile % 16 * 16, tile / 16 * 16));
    }
    for tile in 0..16384 {
        let (x, y) = icon_texel(tile, 15, 15);
        assert_eq!(icon_address(tile as usize), (0, tile));
        let [w, h] = icon_size(tile as usize + 1);
        assert!(x < w as u32 && y < h as u32);
        assert_eq!((x % 16, y % 16), (15, 15));
        assert_eq!(x / 256 * 2048 + y / 16 * 16 + x % 256 / 16, tile);
    }
}

#[test]
fn full_and_partial_pages_stay_inside_the_device_limit() {
    for start in [0, PAGE_TILES, 2 * PAGE_TILES, 12 * PAGE_TILES] {
        let (page, _) = icon_address(start);
        for (extra, size) in [
            (3, [256, 16]),
            (15, [256, 16]),
            (18, [256, 32]),
            (2046, [256, 2048]),
            (2049, [512, 2048]),
            (16383, [2048, 2048]),
        ] {
            assert_eq!(page_size(start + extra, page), size);
        }
    }
}

#[test]
fn projected_faces_sample_the_compact_page_across_a_row_boundary() {
    // Place a three-material cube in the sixth slot on the new page.
    // Its front is in row zero, side and cap in row one.
    let ctx = egui::Context::default();
    let mut images = empty_pages(16384 + 18);
    assert_eq!(images.len(), 2);
    assert_eq!(images[0].dimensions(), (2048, 2048));
    assert_eq!(images[1].dimensions(), (256, 32));
    for (face, ox, oy) in [(0, 240, 0), (1, 0, 16), (2, 16, 16)] {
        for y in 0..16 {
            for x in 0..16 {
                images[1][(ox + x, oy + y)] = image::Rgba([face, x as u8, y as u8, 255]);
            }
        }
    }
    PreparedIcons::from_pages(images, [true; STATES]).install(&ctx);
    let icons = installed_icons(&ctx).unwrap();
    let pages = &icons.pages;
    let output = ctx.run(Default::default(), |_| {});
    let icon = BlockIcon::from_tiles(Block::Pumpkin, &[16399, 16400, 16401], pages);
    assert_ne!(icon.texture, pages[0].id());
    let (_, upload) = output
        .textures_delta
        .set
        .iter()
        .find(|(id, _)| *id == icon.texture)
        .unwrap();
    assert_eq!(upload.options, egui::TextureOptions::NEAREST);
    let egui::ImageData::Color(image) = &upload.image else {
        panic!("missing color texture")
    };
    let mut mesh = egui::Mesh::with_texture(icon.texture);
    let cube = rustcraft_voxel::shape::item(Block::Pumpkin);
    project_part(&mut mesh, &icon, &cube.parts()[0], |x, y, z| {
        project(86, x, y, z).to_pos2()
    });
    let [front, side, top] = mesh.vertices.as_chunks::<4>().0 else {
        panic!("three quads")
    };
    for (quad, face, left, right) in [(front, 0, 0, 15), (side, 2, 15, 0), (top, 1, 0, 15)] {
        for (i, x, y) in [(0, left, 0), (1, right, 0), (2, right, 15), (3, left, 15)] {
            let uv = quad[i].uv;
            let sample = image[((uv.x * 256.) as usize, (uv.y * 32.) as usize)];
            assert_eq!(sample, Color32::from_rgb(face, x, y));
        }
    }
}

#[test]
fn an_asymmetric_pack_keeps_the_grain_and_glass_alpha_at_both_edges() {
    let pack = image::RgbaImage::from_fn(256, 384, |x, y| {
        image::Rgba([
            (x % 16) as u8,
            (y % 16) as u8,
            (y / 16) as u8,
            if x % 16 == 0 { 0 } else { 171 },
        ])
    });
    let (pages, visible) = icon_pixels(&pack);
    let pixels = &pages[0];
    let ctx = egui::Context::default();
    install(&ctx, &pack);
    for id in [17, 20] {
        let b = Block::from_item(id, 0).unwrap();
        assert!(visible[b as usize]);
        let v = draw(
            &ctx,
            Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(64.)),
            Stack::one(id),
        );
        let [left, right, top] = v.as_chunks::<4>().0 else {
            unreachable!()
        };
        for (quad, axis, start, end) in [(left, 2, 0, 15), (right, 0, 15, 0), (top, 1, 0, 15)] {
            let face = crate::terrain::face_index(b, axis, true);
            let src = crate::terrain::face_tile(b, face);
            let sample = |i: usize| {
                let uv = quad[i].uv;
                pixels[(
                    (uv.x * pixels.width() as f32) as u32,
                    (uv.y * pixels.height() as f32) as u32,
                )]
            };
            for (i, x, y) in [(0, start, 0), (1, end, 0), (2, end, 15), (3, start, 15)] {
                assert_eq!(
                    sample(i),
                    pack[(src % 16 * 16 + x, src / 16 * 16 + y)],
                    "{b:?} {axis} {i}"
                );
            }
        }
    }
}

#[test]
fn fence_icons_show_two_uprights_and_gate_icons_have_a_shorter_frame() {
    for look in crate::textures::Look::ALL {
        let ctx = egui::Context::default();
        install(&ctx, &look.terrain());
        for kind in rustcraft_voxel::wood::ALL {
            for width in [16., 26., 56.] {
                let rect = Rect::from_min_size(egui::pos2(2.5, 3.25), egui::Vec2::splat(width));
                for (id, pieces) in [(85, 4), (107, 5)] {
                    let stack = Stack {
                        id,
                        meta: u64::from(kind.meta),
                        count: 1,
                    };
                    let vertices = draw(&ctx, rect, stack);
                    assert_eq!(vertices.len(), 12 * pieces, "{stack:?}");
                    let extent = |part: &[egui::epaint::Vertex]| {
                        let mut r = Rect::NOTHING;
                        for vertex in part {
                            assert!(rect.contains(vertex.pos));
                            r.extend_with(vertex.pos);
                        }
                        r
                    };
                    let far = extent(&vertices[..12]);
                    let near = extent(&vertices[vertices.len() - 12..]);
                    assert!(near.right() < far.left());
                    assert!(near.center().y > far.center().y);
                    assert!((far.height() - near.height()).abs() < 0.01);
                    let height = extent(&vertices).height() / width;
                    if id == 85 {
                        assert!((0.88..=0.96).contains(&height));
                    } else {
                        assert!((0.71..=0.81).contains(&height));
                        let tie = extent(&vertices[24..36]);
                        assert!(tie.contains(rect.center()));
                    }
                }
            }
        }
    }
}

#[test]
fn bamboo_door_has_side_lights_and_a_divided_belt_window() {
    let atlas = sprite_sheet();
    let [x, y] = sprite_origin(Stack {
        id: 324,
        meta: 12,
        count: 1,
    });
    for v in 4..=6 {
        for u in 3..=12 {
            let open = matches!(u, 4 | 6..=8 | 10);
            assert_eq!(atlas[(x + u, y + v)][3] == 0, open, "column {u} row {v}");
        }
    }
}

#[test]
fn bow_grip_and_string_surround_open_space_even_with_the_outline() {
    let atlas = sprite_sheet();
    let [x, y] = sprite_origin(Stack::one(261));
    let pixel = |u: u32, v: u32| atlas[(x + u, y + v)].0;
    for v in 4..=10 {
        assert_eq!(pixel(16 - v, v)[3], 255, "string {v}");
        assert_eq!(pixel(15 - v, v)[3], 0, "open {v}");
    }
    let binding = pixel(7, 3);
    let grip = pixel(4, 5);
    assert_ne!(binding, grip);
    assert_eq!((binding[3], grip[3]), (255, 255));
    assert_ne!(pixel(6, 4), grip);
    assert!((5..=8).all(|u| pixel(u, 7)[3] == 0));
}

#[test]
fn carpet_and_pressure_plate_edges_survive_the_smallest_slots() {
    let ctx = egui::Context::default();
    install(&ctx, &crate::textures::original());
    for id in [72, 171, 179, 188, 189, 207, 208] {
        for size in [16., 22., 32.] {
            let slot = Rect::from_min_size(egui::pos2(3.25, 8.75), egui::Vec2::splat(size));
            let vertices = draw(&ctx, slot, Stack::one(id));
            let [south, east, _] = vertices.as_chunks::<4>().0 else {
                panic!("Expected one slab for {id}");
            };
            for side in [south, east] {
                let edge = (side[3].pos.y - side[0].pos.y).abs();
                assert!(edge >= 1. - 1e-5, "Item {id} has a {edge} pixel edge");
            }
            assert!(vertices.iter().all(|v| slot.contains(v.pos)));
        }
    }
}

#[test]
fn the_blackstone_button_keeps_its_pressing_face_at_hotbar_scale() {
    let ctx = egui::Context::default();
    install(&ctx, &crate::textures::original());
    for size in [16., 21., 42., 128.] {
        let slot = Rect::from_min_size(egui::pos2(3.25, 8.75), egui::Vec2::splat(size));
        let vertices = draw(&ctx, slot, Stack::one(178));
        let [front, _, top] = vertices.as_chunks::<4>().0 else {
            unreachable!()
        };
        // The resting button is six by four with a two-unit front lip.
        let face = top[1].pos.x - top[3].pos.x;
        let lip = front[3].pos.y - front[0].pos.y;
        assert!(face.abs() >= size * 0.6);
        assert!(lip.abs() >= size * 0.15);
        assert!(vertices.iter().all(|v| slot.contains(v.pos)));
    }
}

#[test]
fn wood_button_icons_show_the_upright_face_in_compact_slots() {
    for look in crate::textures::Look::ALL {
        let ctx = egui::Context::default();
        install(&ctx, &look.terrain());
        for kind in rustcraft_voxel::wood::ALL {
            let stack = Stack {
                id: 206,
                meta: kind.meta.into(),
                count: 1,
            };
            for size in [21., 42., 128.] {
                let slot = Rect::from_min_size(egui::pos2(3.25, 8.75), egui::Vec2::splat(size));
                let vertices = draw(&ctx, slot.shrink(size * 0.1), stack);
                assert_eq!(vertices.len(), 12);
                let [front, side, top] = vertices.as_chunks::<4>().0 else {
                    unreachable!()
                };
                let width = front[1].pos.x - front[0].pos.x;
                let depth = side[1].pos.x - side[0].pos.x;
                let height = front[2].pos.y - top[0].pos.y;
                // The face is six units across, with a two-unit rim.
                assert!((width - 3. * depth).abs() < 0.01, "{stack:?}");
                assert!((0.85..=0.97).contains(&((width + depth) / height)));
                assert!(height >= size * 0.45);
            }
        }
    }
}

#[test]
fn azaleas_share_their_wooden_stem_and_leaf_faces_across_slots_and_drops() {
    for look in crate::textures::Look::ALL {
        let ctx = egui::Context::default();
        install(&ctx, &look.terrain());
        for b in [Block::Azalea, Block::FloweringAzalea] {
            let stack = Stack::one(b.launch_id());
            let icon = block_icon(&ctx, b).unwrap();
            let root = icon.uv(2, 0., 0., 16., 16.);
            let cap = icon.uv(1, 0., 0., 16., 16.);
            for size in [16., 24., 42.] {
                let square = Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(size));
                let vertices = draw(&ctx, square, stack);
                assert_eq!(vertices.len(), 24);
                assert!(vertices[..12].iter().all(|v| root.contains(v.uv)));
                assert!(vertices[20..].iter().all(|v| cap.contains(v.uv)));
                assert!(vertices.iter().all(|v| square.contains(v.pos)));
            }
            let mut drop = Vec::new();
            crate::avatars::miniature(&mut drop, [1., 2., 3.], 0.8, stack);
            assert_eq!(drop.len(), 72);
            let stem = crate::textures::lush::ROOT;
            assert!(
                drop[..36]
                    .iter()
                    .all(|v| crate::terrain::tile_index(v.tile) == stem)
            );
            assert!(
                drop[36..]
                    .iter()
                    .all(|v| crate::terrain::tile_index(v.tile) != stem)
            );
        }
    }
}

#[test]
fn standing_and_wall_signs_use_the_board_crop_and_keep_their_grain() {
    let ctx = egui::Context::default();
    let art = crate::textures::original();
    install(&ctx, &art);
    let slot = Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(48.));
    for id in [63, 68] {
        let stack = Stack::one(id);
        let block = model_block(stack).unwrap();
        let icon = block_icon(&ctx, block).unwrap();
        let quad = draw_on(&ctx, slot, stack, Some(icon.texture));
        let face = icon.face(crate::textures::timber::writing_tile(0));
        assert_eq!(face, 3);
        let uv = icon.uv(face, 0., 0., 16., 8.);
        assert_eq!(quad.len(), 4);
        assert_eq!(quad[0].uv, uv.left_top());
        assert_eq!(quad[2].uv, uv.right_bottom());
        assert!(quad[0].pos.y < quad[3].pos.y);
    }
}

#[test]
fn boards_and_panels_match_the_expected_pixels_and_a_custom_pack() {
    let custom = image::RgbaImage::from_fn(256, 384, |x, y| {
        image::Rgba([
            (x % 16) as u8,
            (y % 16) as u8,
            (x + 3 * y) as u8,
            if (x + y) % 5 == 0 { 0 } else { 189 },
        ])
    });
    use crate::textures::{Look, copper};
    for source in [
        Look::Classic.terrain(),
        crate::textures::repainted(),
        custom,
    ] {
        let (sheet, visible) = icon_pixels(&source);
        assert!(
            sheet
                .iter()
                .all(|p| p.width() <= 2048 && p.height() <= 2048)
        );
        for &board in Block::ALL
            .iter()
            .filter(|b| b.is_inscription_addition() && b.is_sign())
        {
            let plank = board.wood_kind().unwrap().planks;
            assert_eq!(visible[board as usize], visible[plank as usize]);
            for face in 0..3 {
                assert_eq!(
                    crate::terrain::face_tile(board, face),
                    crate::terrain::face_tile(plank, face)
                );
                for i in 0..256 {
                    let pixel =
                        |b| icon_pixel(&sheet, icon_tile(b, face as usize) as u32, i % 16, i / 16);
                    assert_eq!(pixel(board), pixel(plank), "{board:?} {face} {i}");
                }
            }
        }
        let expected = copper::inventory_sheet(&source);
        for &panel in Block::ALL.iter().filter(|b| b.copper_fixture().is_some()) {
            let mut pose = panel.copper_fixture().unwrap();
            pose.powered = false;
            pose.wet = false;
            let canonical = pose.block().unwrap();
            if panel == canonical {
                continue;
            }
            assert_eq!(
                visible[panel as usize], visible[canonical as usize],
                "{panel:?}"
            );
            for face in 0..3 {
                let tile = icon_tile(panel, face);
                assert_eq!(tile, icon_tile(canonical, face), "{panel:?} {face}");
                // Comparing the two aliases would just read the same pixel twice.
                let slot = copper::index(copper::selector(panel, face as u32)).unwrap();
                for y in 0..16 {
                    for x in 0..16 {
                        assert_eq!(
                            icon_pixel(&sheet, tile as u32, x, y),
                            expected[(slot % 16 * 16 + x, slot / 16 * 16 + y)],
                            "{panel:?} {face} {x} {y}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn slot_lids_and_end_rod_cover_the_hidden_parts_beneath_them() {
    let ctx = egui::Context::default();
    install(&ctx, &crate::textures::original());
    let slot = Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(64.));
    // The piston plate and both hive lids span the whole block. Only
    // the two-pixel shaft should cap the rod, even over its wider foot.
    for (id, span) in [(34, 16.), (236, 16.), (237, 16.), (4177, 2.)] {
        let v = draw(&ctx, slot, Stack::one(id));
        let cap = v.last_chunk::<4>().unwrap();
        let top = v.iter().map(|p| p.pos.y).fold(f32::INFINITY, f32::min);
        assert_eq!(cap[0].pos.y, top, "{id}");
        let diagonal = cap[1].pos - cap[3].pos;
        let expected = project(id, span, 0., 0.) - project(id, 0., 0., span);
        assert!((diagonal - expected * 4.).length() < 1e-4, "{id}");
    }
}

#[test]
fn piston_caps_are_distinct_and_visible() {
    let slot = Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(48.));
    for look in crate::textures::Look::ALL {
        let ctx = egui::Context::default();
        let atlas = look.terrain();
        install(&ctx, &atlas);
        let tile = |id: u32, face: u32| {
            let index = id * 3 + face;
            (0..256)
                .map(|i| atlas[(index % 16 * 16 + i % 16, index / 16 * 16 + i / 16)])
                .collect::<Vec<_>>()
        };
        for id in [29, 33, 34, 36] {
            for face in 0..3 {
                assert!(tile(id, face).iter().all(|p| p[3] == 255));
            }
            let vertices = draw(&ctx, slot, Stack::one(id as u16));
            assert!(vertices.iter().all(|v| slot.contains(v.pos)));
        }
        for id in [29, 33] {
            assert_ne!(tile(id, 1), tile(id, 0));
            assert_ne!(tile(id, 1), tile(id, 2));
        }
        assert_ne!(tile(29, 1), tile(33, 1));
    }
}

#[test]
fn sherds_show_only_the_front_and_right_of_the_portable_pot() {
    let ctx = egui::Context::default();
    let rect = Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(48.));
    for look in crate::textures::Look::ALL {
        install(&ctx, &look.terrain());
        let plain = Stack::one(4328);
        let icon = block_icon(&ctx, Block::DecoratedPot).unwrap();
        let base = draw(&ctx, rect, plain);
        let hidden = draw(
            &ctx,
            rect,
            Stack {
                meta: 4096 | 1 | 2 << 3,
                ..plain
            },
        );
        assert_eq!(base, hidden);
        for (i, item) in earthen::SHERDS.into_iter().enumerate() {
            let face = icon.face(crate::terrain::pack_tile(earthen::mark(item).unwrap()));
            assert_eq!(face, 3 + i);
            let crop = icon.uv(face, 3., 3., 10., 9.);
            for (side, shade) in [(3, LEFT_LIGHT), (2, RIGHT_LIGHT)] {
                let mut materials = [336; 4];
                materials[side] = item;
                let stack = crate::terrain::sherds::crafted_pot(materials);
                let model = draw(&ctx, rect, stack);
                assert_eq!(&model[..base.len()], &base);
                let mark = &model[base.len()..];
                assert_eq!(mark.len(), 4);
                assert_eq!(mark[0].uv, crop.left_top());
                assert_eq!(mark[2].uv, crop.right_bottom());
                assert!(mark[0].pos.x < mark[1].pos.x && mark[0].pos.y < mark[3].pos.y);
                assert!(
                    mark.iter()
                        .all(|v| rect.contains(v.pos) && v.color == Color32::from_gray(shade))
                );
            }
        }
    }
}

#[test]
fn page_reuses_whole_pixel_allocations_and_matches_egui_at_every_opacity() {
    for spare in [0, 1] {
        let mut raw = Vec::with_capacity(16 * 16 * 4 + spare);
        for a in 0..=255_u8 {
            raw.extend([167, 255 - a, a.wrapping_mul(31), a]);
        }
        let original = raw.as_ptr();
        let reference = egui::ColorImage::from_rgba_unmultiplied([16, 16], &raw);
        let page = PreparedIcons::page(image::RgbaImage::from_raw(16, 16, raw).unwrap());
        assert_eq!(page.size, reference.size);
        assert_eq!(page.pixels, reference.pixels);
        if spare == 0 {
            assert_eq!(page.pixels.as_ptr().cast::<u8>(), original);
        }
    }
}
