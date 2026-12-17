//! Exercise the real textured triangles, including the nearest-sampled UVs.
use super::*;
use rustcraft_voxel::Block;

fn draw(ctx: &egui::Context, rect: Rect, stack: Stack) -> Vec<egui::epaint::Vertex> {
    let output = ctx.run(Default::default(), |ctx| {
        icon(&ctx.layer_painter(egui::LayerId::background()), rect, stack);
    });
    let mut vertices = Vec::new();
    for shape in output.shapes {
        if let egui::Shape::Mesh(mesh) = shape.shape {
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
        let v = draw(
            &ctx,
            Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(128.)),
            stack,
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
            for corner in face {
                assert_eq!(
                    (corner.uv.x * ICON_COLUMNS as f32) as usize,
                    tile % ICON_COLUMNS
                );
                assert_eq!(
                    (corner.uv.y * (ICON_SIZE[1] / 16) as f32) as usize,
                    tile / ICON_COLUMNS
                );
            }
        }
    }
}

#[test]
fn every_projected_stack_stays_inside_its_cell_in_both_looks() {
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
    for tile in 0..(STATES * 3 + 16) as u32 {
        let (x, y) = icon_texel(tile, 15, 15);
        assert!(x < ICON_SIZE[0] as u32 && y < ICON_SIZE[1] as u32);
        assert_eq!((x % 16, y % 16), (15, 15));
        assert_eq!(x / 16 + (y / 16) * ICON_COLUMNS as u32, tile);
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
    let (pixels, visible) = icon_pixels(&pack);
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
