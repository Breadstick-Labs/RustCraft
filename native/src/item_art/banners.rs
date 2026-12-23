//! Draw runs of a dyed cloth face from the installed pack. No persistent
//! textures per design and no per-pixel flat colors hiding the weave.
use super::{BlockIcon, icon_tile, installed_icons, quad};
use crate::textures::pennants::masks::colors;
use eframe::egui::{self, Pos2, Rect};
use rustcraft_survival::Stack;
use rustcraft_voxel::Block;

pub(crate) fn cloth(p: &egui::Painter, rect: Rect, stack: Stack) {
    let Some(icons) = installed_icons(p.ctx()) else {
        return;
    };
    let base = Block::from_launch_id(stack.id).unwrap();
    let mut mesh =
        egui::Mesh::with_texture(BlockIcon::new(base, icon_tile(base, 0), &icons.pages).texture);
    let (upper, lower) = rect.split_top_bottom_at_fraction(0.5);
    for (face, half) in [upper, lower].into_iter().enumerate() {
        append(
            p.ctx(),
            &mut mesh,
            stack,
            face,
            [
                half.left_top(),
                half.right_top(),
                half.right_bottom(),
                half.left_bottom(),
            ],
            255,
        );
    }
    p.add(mesh);
}

pub(crate) fn append(
    ctx: &egui::Context,
    mesh: &mut egui::Mesh,
    stack: Stack,
    face: usize,
    [tl, tr, _, bl]: [Pos2; 4],
    shade: u8,
) {
    let Some(icons) = installed_icons(ctx) else {
        return;
    };
    let palette: [BlockIcon; 16] = std::array::from_fn(|i| {
        let block = Block::from_launch_id(4257 + i as u16).unwrap();
        BlockIcon::new(block, icon_tile(block, 0), &icons.pages)
    });
    let dyes = colors(stack);
    let point =
        |x: usize, y: usize| tl + (tr - tl) * (x as f32 / 16.) + (bl - tl) * (y as f32 / 16.);
    for y in 0..16 {
        let row = &dyes[(face * 16 + y) * 16..][..16];
        let mut x = 0;
        for run in row.chunk_by(|a, b| a == b) {
            let end = x + run.len();
            let icon = &palette[usize::from(run[0])];
            debug_assert_eq!(icon.texture, mesh.texture_id);
            let uv = icon.uv(face, x as f32, y as f32, run.len() as f32, 1.);
            quad(
                mesh,
                [
                    point(x, y),
                    point(end, y),
                    point(end, y + 1),
                    point(x, y + 1),
                ],
                uv,
                shade,
            );
            x = end;
        }
    }
}

#[test]
fn every_loom_motif_uses_the_ordered_dyes_on_both_icon_faces() {
    use crate::textures::Look;
    use rustcraft_survival::stations::{PATTERNS, preview};
    assert_eq!(PATTERNS.len(), 32);
    for look in Look::ALL {
        let ctx = egui::Context::default();
        super::install(&ctx, &look.terrain());
        let icons = installed_icons(&ctx).unwrap();
        let mut unique = std::collections::HashSet::new();
        for pattern in 1..=32 {
            for dye in 0..16u8 {
                // Adjacent dyes avoid collisions from complementary halves
                // with swapped foreground and background.
                let base = (dye + 1) % 16;
                let block = |n: u8| Block::from_launch_id(4257 + u16::from(n)).unwrap();
                let stack = preview(
                    [
                        Stack::one(block(base).launch_id()),
                        Stack {
                            meta: u64::from(15 - dye),
                            ..Stack::one(351)
                        },
                    ],
                    pattern,
                )
                .unwrap();
                let dyes = colors(stack);
                assert!(dyes.contains(&base) && dyes.contains(&dye));
                assert!(unique.insert(dyes));
                for face in [0, 1] {
                    let mut mesh = egui::Mesh::with_texture(
                        BlockIcon::new(block(base), icon_tile(block(base), 0), &icons.pages)
                            .texture,
                    );
                    let r = Rect::from_min_size(Pos2::ZERO, egui::Vec2::splat(16.));
                    append(
                        &ctx,
                        &mut mesh,
                        stack,
                        face,
                        [
                            r.left_top(),
                            r.right_top(),
                            r.right_bottom(),
                            r.left_bottom(),
                        ],
                        255,
                    );
                    let mut pixel = 256 * face;
                    for [tl, tr, br, _] in mesh.vertices.as_chunks::<4>().0 {
                        let width = (tr.pos.x - tl.pos.x) as usize;
                        assert_eq!(
                            tl.pos,
                            egui::pos2((pixel % 16) as f32, (pixel / 16 % 16) as f32)
                        );
                        let color = dyes[pixel];
                        assert!(dyes[pixel..pixel + width].iter().all(|&c| c == color));
                        let uv = BlockIcon::for_test(block(color)).uv(
                            face,
                            tl.pos.x,
                            tl.pos.y,
                            width as f32,
                            1.,
                        );
                        assert_eq!(uv, Rect::from_min_max(tl.uv, br.uv));
                        pixel += width;
                    }
                    assert_eq!(pixel, 256 * (face + 1));
                }
            }
        }
    }
}
