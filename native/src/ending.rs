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

// Faceted healing crystal. Keep the bright girdle and the orbiting chips
// inside the same target as the original rotating gem.
fn crystal(v: &mut Vec<Vertex>, at: [f32; 3], t: f32, ornate: bool) {
    let p = Vec3::from(at);
    let ring: [Vec3; 6] = std::array::from_fn(|i| {
        let (s, c) = (t + i as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
        Vec3::new(s, 0., c)
    });
    // The smooth Classic silhouette takes up some of the space reserved
    // for orbiting chips in Storybook.
    let radius = if ornate { 0.59 } else { 0.74 };
    let bright = [0.76, 1., 0.96];
    for i in 0..6 {
        let a = ring[i];
        let b = ring[(i + 1) % 6];
        let upper = |d: Vec3| p + d * radius + Vec3::Y * 0.09;
        let lower = |d: Vec3| p + d * radius - Vec3::Y * 0.09;
        let crown = [[0.27, 0.68, 0.89], [0.52, 0.88, 0.96], [0.55, 0.49, 0.91]][i % 3];
        let base = [[0.27, 0.17, 0.54], [0.53, 0.32, 0.76]][i % 2];
        triangle(v, [upper(a), upper(b), p + Vec3::Y * 0.93], crown);
        triangle(v, [lower(b), lower(a), p - Vec3::Y * 0.85], base);
        let start = v.len();
        triangle(v, [lower(a), lower(b), upper(a)], bright);
        triangle(v, [upper(a), lower(b), upper(b)], [0.29, 0.95, 0.90]);
        projectiles::luminous(&mut v[start..]);
        if ornate && i % 2 == 0 {
            let chip = p + a * 0.84;
            taper(
                v,
                chip - Vec3::Y * 0.22,
                chip + Vec3::Y * 0.24,
                0.085,
                0.03,
                bright,
            );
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

pub(crate) fn cage_dragon(v: &mut Vec<Vertex>, center: Vec3, tick: u64, ornate: bool) {
    let mut model = Dragon::new(0);
    model.position = [0.; 3];
    let i = v.len();
    dragon::append(v, &model, ornate);
    let turn = glam::Quat::from_rotation_y((tick % 100) as f32 * std::f32::consts::TAU / 100.);
    for vertex in &mut v[i..] {
        vertex.pos = (center + turn * Vec3::from(vertex.pos) * 0.036).to_array();
    }
}

#[test]
fn summoned_dragon_fits_a_cage_and_renders_outside_the_end() {
    for ornate in [true, false] {
        let mut v = Vec::new();
        for tick in 0..100 {
            v.clear();
            cage_dragon(&mut v, Vec3::ZERO, tick, ornate);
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
        mesh_with_style(&mut v, &view, 44, ornate);
        assert!(!v.is_empty());
    }
}

pub fn mesh_with_style(v: &mut Vec<Vertex>, view: &View, seed: u64, ornate: bool) {
    for &p in &view.eyes {
        projectiles::eye(v, p, false, ornate);
    }
    for &[x, y, z] in &view.filled {
        projectiles::eye(
            v,
            [x as f32 + 0.5, y as f32 + 1., z as f32 + 0.5],
            true,
            ornate,
        );
    }
    for &p in &view.rewards {
        reward(v, p);
    }
    for d in &view.summons {
        dragon::append(v, d, ornate);
    }
    let Some(d) = &view.dragon else { return };
    let beam = |v: &mut Vec<Vertex>, from: [f32; 3], to: [f32; 3]| {
        let start = v.len();
        spar(v, Vec3::from(from), Vec3::from(to), 0.12, [0.54, 0.98, 1.]);
        projectiles::luminous(&mut v[start..]);
    };
    for p in d.summoning_crystals() {
        crystal(v, p, d.wing_phase() * 0.16, ornate);
        if let Some(target) = d.ritual_target(seed) {
            beam(v, p, target);
        }
    }
    for (i, p) in Dragon::crystal_positions(seed).into_iter().enumerate() {
        if d.crystals & (1 << i) != 0 {
            crystal(v, p, d.wing_phase() * 0.16, ornate);
            if d.restoring_spike(i) {
                beam(v, p, [0., 128., 0.]);
            }
        }
    }
    if d.phase == Phase::Finished {
        return;
    }
    dragon::append(v, d, ornate);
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
    fn dragon_refight_fourth_crystal_lights_the_sky_in_both_looks() {
        let mut d = Dragon::new(19);
        d.phase = Phase::Finished;
        d.health = 0;
        d.crystals = 0;
        for ornate in [false, true] {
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
                mesh_with_style(&mut v, &view, 19, ornate);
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
            let ornate = step % 2 == 0;
            crystal(&mut gems, [0.; 3], step as f32 * 0.1, ornate);
            if !ornate {
                for face in gems[start..].as_chunks::<3>().0 {
                    let [a, b, c] = face.map(|v| Vec3::from(v.pos));
                    assert!((b - a).cross(c - a).dot(a) > 0.);
                    assert!([a, b, c].iter().any(|p| p.x.hypot(p.z) > 0.7));
                }
            }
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
        for ornate in [false, true] {
            let mut peak = f32::NEG_INFINITY;
            let mut trough = f32::INFINITY;
            for frame in 0..80 {
                let d = Dragon::staged(73, [0.; 3], [0., 0., -1.], frame);
                mesh.clear();
                dragon::append(&mut mesh, &d, ornate);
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
            for ornate in [false, true] {
                let mut mesh = Vec::new();
                dragon::append(&mut mesh, &d, ornate);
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
