use crate::{avatars::cuboid, terrain::Vertex};
use eframe::egui;
use glam::Vec3;
use rustcraft_survival::{
    dragon::{Dragon, Phase},
    encounter::View,
};

fn triangle(v: &mut Vec<Vertex>, pts: [Vec3; 3], color: [f32; 3]) {
    for p in pts {
        v.push(Vertex {
            tile: u32::MAX,
            pos: p.to_array(),
            color,
        });
    }
}

pub(crate) fn spar(v: &mut Vec<Vertex>, from: Vec3, to: Vec3, width: f32, color: [f32; 3]) {
    let axis = (to - from).normalize_or_zero();
    let right = axis.cross(Vec3::Y).normalize_or_zero() * width;
    let up = axis.cross(right);
    for (a, b) in [(right, up), (up, -right), (-right, -up), (-up, right)] {
        triangle(v, [from + a, to + a, to + b], color);
        triangle(v, [from + a, to + b, from + b], color);
    }
}

fn crystal(v: &mut Vec<Vertex>, at: [f32; 3], t: f32) {
    let p = Vec3::from(at);
    let equator: [Vec3; 4] = std::array::from_fn(|i| {
        let a = t + i as f32 * std::f32::consts::FRAC_PI_2;
        p + Vec3::new(a.sin() * 0.75, 0., a.cos() * 0.75)
    });
    for i in 0..4 {
        let a = equator[i];
        let b = equator[(i + 1) % 4];
        triangle(
            v,
            [a, b, p + Vec3::Y * 0.92],
            [0.36 + 0.15 * i as f32, 0.77, 0.88],
        );
        triangle(
            v,
            [b, a, p - Vec3::Y * 0.75],
            [0.39, 0.19 + 0.1 * i as f32, 0.67],
        );
    }
}

pub fn mesh(v: &mut Vec<Vertex>, view: &View, seed: u64) {
    for &p in &view.eyes {
        cuboid(v, p, 0.5, [0.; 3], [0.25, 0.13, 0.25], [0.15, 0.92, 0.62]);
    }
    for &[x, y, z] in &view.filled {
        cuboid(
            v,
            [x as f32 + 0.5, y as f32 + 1., z as f32 + 0.5],
            0.,
            [0.; 3],
            [0.25, 0.12, 0.25],
            [0.27, 0.86, 0.59],
        );
    }
    for &p in &view.rewards {
        cuboid(v, p, 0.6, [0.; 3], [0.19; 3], [0.68, 0.96, 0.14]);
    }
    let Some(d) = &view.dragon else { return };
    for (i, p) in Dragon::crystal_positions(seed).into_iter().enumerate() {
        if d.crystals & (1 << i) != 0 {
            crystal(v, p, d.wing_phase() * 0.16);
        }
    }
    if d.phase == Phase::Finished {
        return;
    }
    let p = d.position;
    let yaw = d.heading();
    let dark = [0.135, 0.116, 0.20];
    let plates = [0.26, 0.24, 0.35];
    let eye = [0.22, 0.95, 0.83];
    cuboid(v, p, yaw, [0., 0., 0.], [1.25, 0.88, 2.75], dark);
    cuboid(v, p, yaw, [0., 0.37, 2.8], [0.64, 0.57, 1.4], plates);
    cuboid(v, p, yaw, [0., 0.45, 4.], [0.82, 0.56, 0.85], dark);
    cuboid(v, p, yaw, [0., 0.27, 4.94], [0.56, 0.23, 0.42], plates);
    for sign in [-1., 1.] {
        cuboid(v, p, yaw, [sign * 0.72, 0.6, 4.6], [0.15, 0.12, 0.23], eye);
        cuboid(
            v,
            p,
            yaw,
            [sign * 0.52, 1.1, 3.52],
            [0.14, 0.3, 0.14],
            plates,
        );
    }
    for i in 0..5 {
        let size = 0.52 - i as f32 * 0.075;
        cuboid(
            v,
            p,
            yaw,
            [
                (d.wing_phase() * 0.23 + i as f32 * 0.46).sin() * i as f32 * 0.13,
                0.1,
                -2.7 - i as f32 * 0.86,
            ],
            [size, size, 0.56],
            plates,
        );
    }
    let (s, c) = yaw.sin_cos();
    let point = |x: f32, y: f32, z: f32| Vec3::from(p) + Vec3::new(c * x - s * z, y, s * x + c * z);
    for sign in [-1., 1.] {
        let up = d.wing_phase().sin() * 1.8;
        let shoulder = point(sign * 0.9, 0.7, 1.);
        let wrist = point(sign * 3.5, 1.2 + up * 0.55, 1.5);
        let tip = point(sign * 8., up, -1.4);
        let rear = point(sign * 2.8, 0.15 + up * 0.4, -2.35);
        let wing = [0.35, 0.22, 0.45];
        let bone = [0.43, 0.38, 0.52];
        let outer = point(sign * 6.8, up * 0.84, -2.5);
        let inner = point(sign * 4.5, up * 0.64, -2.8);
        triangle(v, [wrist, tip, outer], wing);
        triangle(v, [wrist, outer, inner], [0.27, 0.19, 0.39]);
        triangle(v, [wrist, inner, rear], wing);
        for (from, to, width) in [
            (shoulder, wrist, 0.19),
            (wrist, tip, 0.12),
            (wrist, inner, 0.08),
            (wrist, outer, 0.085),
        ] {
            spar(v, from, to, width, bone);
        }
        for z in [-1.7, 1.5] {
            let hip = point(sign * 0.8, -0.4, z);
            let knee = point(sign * 1.2, -1.5, z - 0.15);
            let ankle = point(sign * 1.05, -1.8, z - 0.8);
            spar(v, hip, knee, 0.24, plates);
            spar(v, knee, ankle, 0.15, dark);
            cuboid(
                v,
                ankle.to_array(),
                yaw,
                [0., 0., 0.12],
                [0.17, 0.10, 0.32],
                [0.53, 0.48, 0.53],
            );
        }
        triangle(v, [shoulder, wrist, rear], plates);
        triangle(v, [wrist, tip, rear], wing);
        triangle(v, [rear, tip, wrist], wing);
        triangle(v, [rear, wrist, shoulder], plates);
    }
    if let Some(c) = d.beam(seed) {
        let from = Vec3::from(c);
        let to = Vec3::from(p);
        for side in [Vec3::X * 0.12, Vec3::Z * 0.12] {
            triangle(v, [from - side, from + side, to + side], [0.46, 0.94, 0.96]);
            triangle(v, [from - side, to + side, to - side], [0.46, 0.94, 0.96]);
        }
    }
}

pub fn boss_bar(ctx: &egui::Context, dragon: Option<&Dragon>) {
    let Some(d) = dragon.filter(|d| d.phase != Phase::Finished) else {
        return;
    };
    let top = 18.;
    #[cfg(target_arch = "wasm32")]
    let top = crate::web::hud_top(ctx, top, None);
    egui::Area::new("end-dragon-health".into())
        .anchor(egui::Align2::CENTER_TOP, [0., top])
        .show(ctx, |ui| {
            ui.set_width(280.);
            ui.add(
                egui::ProgressBar::new(f32::from(d.health) / 200.)
                    .fill(egui::Color32::from_rgb(123, 86, 167))
                    .text("Ender Dragon"),
            );
        });
}

pub fn credits(ctx: &egui::Context) -> bool {
    let mut close =
        ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Enter));
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(egui::Color32::from_rgb(13, 21, 29)))
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space((ui.available_height() * 0.18).max(12.));
                ui.heading(
                    egui::RichText::new("Homeward")
                        .size(39.)
                        .color(egui::Color32::from_rgb(151, 224, 201)),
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
