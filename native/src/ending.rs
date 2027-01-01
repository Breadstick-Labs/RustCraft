mod dragon;
use crate::{avatars::projectiles, terrain::Vertex};
use eframe::egui;
use glam::Vec3;
use rustcraft_survival::{
    dragon::{Dragon, Phase},
    encounter::View,
};

fn triangle(v: &mut Vec<Vertex>, pts: [Vec3; 3], color: [f32; 3]) {
    v.extend(pts.map(|p| Vertex {
        tile: u32::MAX,
        pos: p.to_array(),
        color,
    }));
}

// A closed, flat-shaded square section. The alternate reference keeps the
// cross section open when a beam or a line hangs straight down.
fn taper(v: &mut Vec<Vertex>, from: Vec3, to: Vec3, start: f32, end: f32, color: [f32; 3]) {
    let Some(axis) = (to - from).try_normalize() else {
        return;
    };
    let reference = if axis.y.abs() < 0.98 {
        Vec3::Y
    } else {
        Vec3::Z
    };
    let right = axis.cross(reference).normalize();
    let up = axis.cross(right);
    let corners = [-right - up, right - up, right + up, up - right];
    let a = corners.map(|d| from + d * start);
    let b = corners.map(|d| to + d * end);
    let tone = |normal: Vec3| color.map(|t| t * (0.83 + 0.14 * normal.y + 0.03 * normal.x));
    for (i, normal) in [-up, right, up, -right].into_iter().enumerate() {
        let j = (i + 1) % 4;
        triangle(v, [a[i], a[j], b[j]], tone(normal));
        triangle(v, [a[i], b[j], b[i]], tone(normal));
    }
    for i in 1..3 {
        triangle(v, [a[0], a[i + 1], a[i]], tone(-axis));
        triangle(v, [b[0], b[i], b[i + 1]], tone(axis));
    }
}

pub(crate) fn spar(v: &mut Vec<Vertex>, from: Vec3, to: Vec3, width: f32, color: [f32; 3]) {
    let half = width * std::f32::consts::FRAC_1_SQRT_2;
    taper(v, from, to, half, half, color);
}

pub(crate) type GatewayBeams = [Option<([i32; 3], bool, f32)>; 2];

pub(crate) fn gateway_beams(v: &mut Vec<Vertex>, beams: GatewayBeams) {
    for (cell, creation, intensity) in beams.into_iter().flatten() {
        if intensity <= 0. {
            continue;
        }
        let center = Vec3::from(cell.map(|n| n as f32 + 0.5));
        let (low, high, color) = if creation {
            (0., 256., [1., 0.28, 0.84])
        } else {
            (center.y - 50., center.y + 50., [0.56, 0.29, 1.])
        };
        let start = v.len();
        spar(
            v,
            center.with_y(low),
            center.with_y(high),
            0.22 * intensity,
            color,
        );
        for vertex in &mut v[start..] {
            vertex.tile = 510 | crate::terrain::BRIGHT;
            vertex.color = vertex.color.map(|c| c * intensity);
        }
    }
}

#[test]
fn passage_beams_use_separate_colors_lengths_and_reset() {
    let mut v = vec![];
    for (creation, bounds) in [(false, [20.5, 120.5]), (true, [0., 256.])] {
        v.clear();
        gateway_beams(&mut v, [Some(([2, 70, 1], creation, 1.)), None]);
        assert_eq!(v.len(), 36);
        assert!(v.iter().all(|p| bounds.contains(&p.pos[1])));
        assert!(v.iter().all(|p| (p.color[0] > p.color[2]) == creation));
    }
    v.clear();
    gateway_beams(&mut v, [None, Some(([2, 70, 1], true, 0.))]);
    assert!(v.is_empty());
}

// Spin the two open glass frames independently. Even the outer corners
// stay inside the same target through a full turn.
pub(crate) fn crystal(v: &mut Vec<Vertex>, at: [f32; 3], t: f32) {
    use crate::item_art::panels::Panel;
    use glam::Quat;
    let center = Vec3::from(at);
    let start = v.len();
    crate::avatars::cuboid(v, [0.; 3], 0., [0.; 3], [0.285; 3], [1.; 3]);
    let spin = Quat::from_rotation_y(t * 1.5 + 0.53) * Quat::from_rotation_z(0.58);
    for (face, quad) in v[start..].as_chunks_mut::<6>().0.iter_mut().enumerate() {
        let [x, y] = match face {
            3 => [0., 0.],
            2 => [8., 8.],
            0 | 1 => [0., 8.],
            _ => [8., 0.],
        };
        for (vertex, [u, w]) in
            quad.iter_mut()
                .zip([[0., 8.], [8., 8.], [8., 0.], [0., 8.], [8., 0.], [0., 0.]])
        {
            vertex.pos = (center + spin * Vec3::from(vertex.pos)).to_array();
            Panel::Crystal.map(vertex, [x + u, y + w]);
            // Sprite texels use xy only. Give the core its own light.
            vertex.color[2] = 2.;
        }
    }
    for (outer, radius, width, rotation) in [
        (
            false,
            0.413,
            0.031,
            Quat::from_rotation_y(-t + 0.77) * Quat::from_rotation_x(0.66),
        ),
        (
            true,
            0.561,
            0.057,
            Quat::from_rotation_y(t + 0.23)
                * Quat::from_rotation_z(0.26)
                * Quat::from_rotation_x(0.31),
        ),
    ] {
        for (i, axis) in Vec3::AXES.into_iter().enumerate() {
            for a in [-radius, radius] {
                for b in [-radius, radius] {
                    let base = Vec3::AXES[(i + 1) % 3] * a + Vec3::AXES[(i + 2) % 3] * b;
                    let offset = rotation * base;
                    let end = rotation * axis * radius;
                    let color = match (outer, offset.y > 0.) {
                        (true, true) => [0.80, 0.96, 1.],
                        (true, false) => [0.54, 0.76, 0.91],
                        (false, true) => [0.73, 0.78, 1.],
                        (false, false) => [0.58, 0.42, 0.85],
                    };
                    let first = v.len();
                    spar(
                        v,
                        center + offset - end,
                        center + offset + end,
                        width,
                        color,
                    );
                    if outer && offset.y > 0. {
                        projectiles::luminous(&mut v[first..]);
                    }
                }
            }
        }
    }
}

fn reward(v: &mut Vec<Vertex>, at: [f32; 3]) {
    let p = Vec3::from(at);
    let ring = [Vec3::Z, Vec3::X, -Vec3::Z, -Vec3::X];
    for i in 0..4 {
        let a = p + ring[i] * 0.21;
        let b = p + ring[(i + 1) % 4] * 0.21;
        let light = if i % 2 == 0 {
            [0.91, 1., 0.44]
        } else {
            [0.67, 0.97, 0.16]
        };
        triangle(v, [a, b, p + Vec3::Y * 0.22], light);
        triangle(v, [b, a, p - Vec3::Y * 0.22], [0.29, 0.78, 0.25]);
    }
}

pub(crate) fn cage_dragon(v: &mut Vec<Vertex>, center: Vec3, tick: u64) {
    let mut model = Dragon::new(0);
    model.position = [0.; 3];
    let i = v.len();
    dragon::append(v, &model);
    let turn = glam::Quat::from_rotation_y((tick % 100) as f32 * std::f32::consts::TAU / 100.);
    for vertex in &mut v[i..] {
        vertex.pos = (center + turn * Vec3::from(vertex.pos) * 0.036).to_array();
    }
}

#[test]
fn an_inserted_eye_fits_between_the_frame_rim_and_the_top_of_the_cell() {
    let mut vertices = Vec::new();
    let view = View {
        filled: vec![[8, 110, 8]],
        ..View::default()
    };
    mesh(&mut vertices, &view, 44);
    let mut bottom = f32::INFINITY;
    let mut top = f32::NEG_INFINITY;
    for v in vertices {
        bottom = bottom.min(v.pos[1]);
        top = top.max(v.pos[1]);
    }
    assert!((bottom - 110.8125).abs() < 0.0001, "{bottom}");
    assert!((top - 111.).abs() < 0.0001, "{top}");
}

#[test]
fn summoned_dragon_fits_a_cage_and_renders_outside_the_end() {
    {
        let mut v = Vec::new();
        for tick in 0..100 {
            v.clear();
            cage_dragon(&mut v, Vec3::ZERO, tick);
            assert!(
                !v.is_empty()
                    && v.iter()
                        .all(|p| Vec3::from(p.pos).abs().max_element() < 0.5)
            );
        }
        let mut d = Dragon::new(44);
        d.crystals = 0;
        let view = View {
            summons: vec![d],
            ..View::default()
        };
        v.clear();
        mesh(&mut v, &view, 44);
        assert!(!v.is_empty());
    }
}

pub fn mesh(v: &mut Vec<Vertex>, view: &View, seed: u64) {
    for &p in &view.eyes {
        projectiles::eye(v, p, false);
    }
    for &[x, y, z] in &view.filled {
        let center = (16. + f32::from(rustcraft_voxel::shape::END_FRAME_HEIGHT)) / 32.;
        projectiles::eye(v, [x as f32 + 0.5, y as f32 + center, z as f32 + 0.5], true);
    }
    for &p in &view.rewards {
        reward(v, p);
    }
    for d in &view.summons {
        dragon::append(v, d);
    }
    let Some(d) = &view.dragon else { return };
    let beam = |v: &mut Vec<Vertex>, from: [f32; 3], to: [f32; 3]| {
        let start = v.len();
        spar(v, Vec3::from(from), Vec3::from(to), 0.12, [0.54, 0.98, 1.]);
        projectiles::luminous(&mut v[start..]);
    };
    for p in d.summoning_crystals() {
        crystal(v, p, d.wing_phase() * 0.16);
        if let Some(target) = d.ritual_target(seed) {
            beam(v, p, target);
        }
    }
    for (i, p) in Dragon::crystal_positions(seed).into_iter().enumerate() {
        if d.crystals & (1 << i) != 0 {
            crystal(v, p, d.wing_phase() * 0.16);
            if d.restoring_spike(i) {
                beam(v, p, [0., 128., 0.]);
            }
        }
    }
    if d.phase == Phase::Finished {
        return;
    }
    dragon::append(v, d);
    if let Some(c) = d.beam(seed) {
        beam(v, c, d.position);
    }
}

pub fn credits(ctx: &egui::Context) -> bool {
    let mut close =
        ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Enter));
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(crate::game_app::theme::NIGHT))
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space((ui.available_height() * 0.18).max(12.));
                ui.heading(
                    egui::RichText::new("Homeward")
                        .size(39.)
                        .color(crate::game_app::theme::GOLD),
                );
                ui.add_space(28.);
                for line in [
                    "Far beneath the hill, a circle opened.",
                    "Beyond it, ten small lights went out.",
                    "You crossed the dark on a bridge you made.",
                    "Now there is a door in the earth again.",
                    "On the other side, your world is waiting.",
                ] {
                    ui.label(line);
                }
                ui.add_space(32.);
                ui.strong("RustCraft");
                ui.label("Breadstick Labs");
                ui.add_space(24.);
                close |= ui.button("Return to your world").clicked();
            });
        });
    close
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragon_refight_fourth_crystal_lights_the_sky() {
        let mut d = Dragon::new(19);
        d.phase = Phase::Finished;
        d.health = 0;
        d.crystals = 0;
        {
            for active in [false, true] {
                let mut saved = serde_json::to_value(&d).unwrap();
                saved["rematch"] = serde_json::json!({
                    "center":[0,65,0], "victories":1, "broken":0, "elapsed":0,
                    "offsets":[0,0,0,active.then_some(0)]
                });
                let view = View {
                    dragon: Some(serde_json::from_value(saved).unwrap()),
                    ..Default::default()
                };
                let mut v = Vec::new();
                mesh(&mut v, &view, 19);
                assert!(!v.is_empty());
                assert_eq!(
                    v.iter().filter(|p| p.pos[1] > 127.).count(),
                    if active { 4 * 18 } else { 0 }
                );
                for point in view.dragon.unwrap().summoning_crystals() {
                    assert!(
                        v.iter()
                            .any(|p| Vec3::from(p.pos).distance_squared(Vec3::from(point)) < 1.2)
                    );
                }
            }
        }
    }

    #[test]
    fn vertical_beams_and_rotating_crystals_have_visible_outward_faces() {
        let mut beam = Vec::new();
        spar(&mut beam, -Vec3::Y, Vec3::Y, 0.12, [1.; 3]);
        assert!(!beam.is_empty());
        for face in beam.as_chunks::<3>().0 {
            let [a, b, c] = face.map(|v| Vec3::from(v.pos));
            assert!((b - a).cross(c - a).dot(a) > 0.);
        }
        let mut gems = Vec::new();
        for step in 0..20 {
            let start = gems.len();
            crystal(&mut gems, [0.; 3], step as f32 * 0.1);

            let parts = gems[start..].as_chunks::<36>().0;
            assert_eq!(parts.len(), 25);
            // The core and all 24 rails are closed solids with their own
            // windings. A rail facing the viewer must also have a back.
            for (i, part) in parts.iter().enumerate() {
                let center = part.iter().map(|v| Vec3::from(v.pos)).sum::<Vec3>() / 36.;
                if i == 0 {
                    assert!(part.iter().all(|v| v.tile & 511 == 480));
                } else {
                    assert!(center.length() > 0.55);
                }
                for face in part.as_chunks::<3>().0 {
                    let [a, b, c] = face.map(|v| Vec3::from(v.pos));
                    assert!((b - a).cross(c - a).dot(a - center) > 0.);
                }
            }
            assert!(
                gems[start..]
                    .iter()
                    .any(|v| Vec3::from(v.pos).length() > 0.9)
            );
        }
        assert!(!gems.is_empty());
        assert!(
            gems.iter()
                .all(|v| Vec3::from(v.pos).length_squared() < 1.2)
        );
    }

    #[cfg(feature = "item-studio")]
    #[test]
    fn both_dragon_looks_fit_the_stage_throughout_flight() {
        let mut mesh = Vec::new();
        {
            let mut peak = f32::NEG_INFINITY;
            let mut trough = f32::INFINITY;
            for frame in 0..80 {
                let d = Dragon::staged(73, [0.; 3], [0., 0., -1.], frame);
                mesh.clear();
                dragon::append(&mut mesh, &d);
                for face in mesh.as_chunks::<3>().0 {
                    let [a, b, c] = face.map(|v| Vec3::from(v.pos));
                    assert!((b - a).cross(c - a).length_squared() > 0.);
                    for p in [a, b, c] {
                        assert!(p.y > -3. && p.length() < 8.75);
                        if p.x > 7. {
                            peak = peak.max(p.y);
                            trough = trough.min(p.y);
                        }
                    }
                }
            }
            assert!(peak > 2. && trough < -1.);
        }
    }

    #[test]
    fn turning_the_dragon_keeps_the_face_at_the_encounter_head() {
        let mut d = Dragon::new(19);
        d.position = [2., 91., -4.];
        d.crystals = 0;
        for velocity in [[0., 0., 1.], [1., 0., 0.], [-1., 0., -1.]] {
            d.velocity = velocity;
            {
                let mut mesh = Vec::new();
                dragon::append(&mut mesh, &d);
                let head = Vec3::from(d.head());
                let origin = Vec3::from(d.position);
                assert!(
                    mesh.iter()
                        .all(|v| Vec3::from(v.pos).distance(origin) < 8.75)
                );
                let mut eyes = mesh
                    .iter()
                    .filter(|v| {
                        v.tile & 511 == 510 && Vec3::from(v.pos).distance_squared(head) < 2.5
                    })
                    .map(|v| Vec3::from(v.pos) - head);
                let side = Vec3::from(velocity).cross(Vec3::Y);
                assert!(eyes.clone().any(|v| v.dot(side) > 0.45));
                assert!(eyes.any(|v| v.dot(side) < -0.45));
            }
        }
    }
}
