//! Project the game's small mechanisms into the hotbar. Their open
//! silhouettes and colored parts are lost on the generic block icon.
use super::{Canvas, Rgb, block_icon, egui, quad};
use crate::machine_art;
use glam::{Quat, Vec2, Vec3};
use rustcraft_voxel::Block;
use std::sync::OnceLock;

struct Face {
    points: [[f32; 2]; 4],
    rgb: Rgb,
    writing: bool,
}

pub(super) fn paint(canvas: &Canvas<'_>, block: Block) {
    static ICONS: [OnceLock<Vec<Face>>; Block::ALL.len()] =
        [const { OnceLock::new() }; Block::ALL.len()];
    let board = block.sign().and_then(|board| {
        let icon = block_icon(canvas.p.ctx(), block)?;
        let y = if board.mount.hanging() { 8. } else { 0. };
        Some((icon.texture, icon.uv(3, 0., y, 16., 8.)))
    });
    for face in ICONS[block as usize].get_or_init(|| project(block)) {
        if face.writing
            && let Some((texture, uv)) = board
        {
            let mut mesh = egui::Mesh::with_texture(texture);
            let [bl, br, tr, tl] = face.points.map(|p| canvas.at(p));
            quad(&mut mesh, [tl, tr, br, bl], uv, 255);
            canvas.p.add(mesh);
        } else {
            canvas.poly(&face.points, face.rgb);
        }
    }
}

fn project(block: Block) -> Vec<Face> {
    // Look down the track but stay near level with tall handles and signs.
    let (pitch, yaw) = match block.launch_id() {
        27 | 28 | 66 | 211 => (0.89, -0.37),
        63 | 68 | 212 | 213 => (0.22, -0.28),
        69 => (0.38, -0.46),
        93 | 94 => (0.61, -0.75),
        _ => (0.59, -0.76),
    };
    let camera = Quat::from_rotation_x(pitch) * Quat::from_rotation_y(yaw);
    let mut low = Vec2::splat(f32::INFINITY);
    let mut high = -low;
    let mut faces = Vec::new();
    // Parts are authored from the base up, then the trim.
    for face in machine_art::portable(block).as_chunks::<6>().0 {
        let points = [0, 1, 2, 5].map(|i| camera * Vec3::from(face[i].pos));
        let normal = (points[1] - points[0]).cross(points[2] - points[0]);
        if normal.z <= 0. {
            continue;
        }
        let points = points.map(|p| {
            let xy = Vec2::new(p.x, -p.y);
            low = low.min(xy);
            high = high.max(xy);
            xy
        });
        // Stone sits close to the slot's gray. Separate the lit pad and
        // the two edges without making the contact underneath taller.
        let pad = matches!(block.launch_id(), 70 | 77) && face[0].tile != u32::MAX;
        let light = match block.launch_id() {
            55 => 1.8,
            _ if pad => 1.26,
            70 | 77 if normal.x > 0. => 0.76,
            70 | 77 => 1.,
            _ if normal.x > 0. => 0.92,
            _ => 1.18,
        };
        let color = face[0].fallback_color().map(|v| (v * light * 255.) as u8);
        let writing = block.is_sign() && face[0].tile != u32::MAX;
        faces.push((points, color, writing));
        if pad {
            // A few broad inclusions survive downsampling to a hotbar slot.
            let [a, b, _, d] = points;
            for (x, y, w, gain) in [
                (2., 4., 4., 1.10),
                (9., 5., 3., 0.89),
                (5., 11., 4., 0.92),
                (10., 10., 2., 1.08),
            ] {
                let stain = [[x, y], [x + w, y], [x + w, y + 2.], [x, y + 2.]]
                    .map(|[u, v]| a + (b - a) * (u / 16.) + (d - a) * (v / 16.));
                faces.push((stain, color.map(|c| (f32::from(c) * gain) as u8), false));
            }
        }
    }
    let diameter = if block.launch_id() == 77 { 10.5 } else { 14.5 };
    let scale = diameter / (high - low).max_element();
    let center = (low + high) * 0.5;
    faces
        .into_iter()
        .map(|(points, rgb, writing)| Face {
            writing,
            points: points.map(|p| (Vec2::splat(8.) + (p - center) * scale).to_array()),
            rgb,
        })
        .collect()
}

#[test]
fn every_device_has_a_complete_model_and_slot_silhouette() {
    for &block in Block::ALL.iter().filter(|&&b| machine_art::special(b)) {
        let model = machine_art::portable(block);
        assert!(
            !model.is_empty() && model.len().is_multiple_of(36),
            "{block:?}"
        );
        let icon = project(block);
        assert!(!icon.is_empty());
        for face in icon {
            assert!(
                face.points
                    .iter()
                    .flatten()
                    .all(|v| (0.5..15.5).contains(v)),
                "{block:?}"
            );
        }
    }
}
