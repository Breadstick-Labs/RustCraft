use crate::{avatars::cuboid, terrain::Vertex};
use eframe::egui::{self, Color32};
use glam::Vec3;
use rustcraft_survival::{
    furnishings::Furnishings,
    life::{Cell, Command},
};

#[derive(Default)]
pub struct Inscription {
    target: Option<Cell>,
    row: usize,
    draft: String,
}
impl Inscription {
    pub fn panel(&mut self, ctx: &egui::Context, p: Cell, marks: &Furnishings) -> Option<Command> {
        let lines = marks.signs.get(&p).cloned().unwrap_or_default();
        if self.target != Some(p) {
            self.target = Some(p);
            self.row = 0;
            self.draft = lines[0].clone();
        }
        let mut cmd = None;
        egui::Window::new("Edit sign")
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (i, line) in lines.iter().enumerate() {
                        if ui
                            .selectable_label(i == self.row, format!("Line {}", i + 1))
                            .clicked()
                        {
                            self.row = i;
                            self.draft = line.clone();
                        }
                    }
                });
                let field = ui.add(
                    egui::TextEdit::singleline(&mut self.draft)
                        .char_limit(15)
                        .desired_width(240.),
                );
                let enter = field.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter));
                ui.horizontal(|ui| {
                    if enter || ui.button("Save line").clicked() {
                        let mut chars = ['\0'; 15];
                        for (target, c) in chars.iter_mut().zip(self.draft.chars()) {
                            *target = c;
                        }
                        cmd = Some(Command::WriteSign(self.row as u8, chars));
                    }
                    if ui.button("Done").clicked() {
                        self.target = None;
                        cmd = Some(Command::Close);
                    }
                });
                for (i, line) in lines.iter().enumerate() {
                    ui.colored_label(
                        Color32::from_rgb(225, 193, 145),
                        if i == self.row { &self.draft } else { line },
                    );
                }
            });
        cmd
    }
    pub fn reset(&mut self) {
        self.target = None;
    }
}
pub fn read_sign(ctx: &egui::Context, lines: &[String; 4]) {
    egui::Area::new("placed sign text".into())
        .anchor(egui::Align2::CENTER_CENTER, [0., -60.])
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgb(118, 83, 49))
                .inner_margin(5)
                .show(ui, |ui| {
                    for line in lines.iter().filter(|s| !s.is_empty()) {
                        ui.colored_label(Color32::WHITE, line);
                    }
                });
        });
}
pub fn mesh(vertices: &mut Vec<Vertex>, view: &Furnishings, tick: u64) {
    for (p, lines) in &view.signs {
        let placed = view
            .attachments
            .get(p)
            .copied()
            .unwrap_or([p[0], p[1] - 1, p[2]]);
        let normal = Vec3::from_array(std::array::from_fn(|i| (p[i] - placed[i]) as f32));
        let wall = normal.y == 0.;
        let base = Vec3::from_array(p.map(|v| v as f32)) + Vec3::new(0.5, 0., 0.5)
            - if wall { normal * 0.44 } else { Vec3::ZERO };
        let yaw = if wall { normal.x.atan2(normal.z) } else { 0. };
        if !wall {
            cuboid(
                vertices,
                base.to_array(),
                yaw,
                [0., 0.25, 0.],
                [0.054, 0.25, 0.054],
                [0.35, 0.22, 0.13],
            );
        }
        cuboid(
            vertices,
            base.to_array(),
            yaw,
            [0., 0.65, 0.],
            [0.46, 0.23, 0.041],
            [0.57, 0.37, 0.19],
        );
        for (i, line) in lines.iter().enumerate().filter(|(_, s)| !s.is_empty()) {
            let side = if wall { normal } else { Vec3::Z };
            let at = base + side * 0.047 + Vec3::Y * (0.79 - i as f32 * 0.075);
            cuboid(
                vertices,
                at.to_array(),
                yaw,
                [0.; 3],
                [0.022 * line.chars().count() as f32, 0.011, 0.002],
                [0.17, 0.12, 0.075],
            );
        }
    }
    for (p, painting) in &view.paintings {
        let normal = Vec3::new(
            f32::from(painting.normal[0]),
            0.,
            f32::from(painting.normal[1]),
        );
        let base = Vec3::from_array(p.map(|v| v as f32)) + Vec3::splat(0.5) - normal * 0.478;
        let yaw = normal.x.atan2(normal.z);
        cuboid(
            vertices,
            base.to_array(),
            yaw,
            [0.; 3],
            [0.48, 0.48, 0.018],
            [0.33, 0.21, 0.12],
        );
        let hue = f32::from(painting.motif) / 25.;
        let at = (base + normal * 0.021).to_array();
        cuboid(
            vertices,
            at,
            yaw,
            [0.; 3],
            [0.43, 0.43, 0.002],
            [0.27 + 0.3 * hue, 0.44, 0.53 - 0.12 * hue],
        );
        let tangent = Vec3::new(normal.z, 0., -normal.x);
        for i in 0..8 {
            let offset = (i as f32 - 3.5) * 0.102;
            let height = 0.10 + (hue * 18. + i as f32 * 0.6).sin().abs() * 0.28;
            let hill = base + normal * 0.026 + tangent * offset + Vec3::Y * (-0.42 + height * 0.5);
            cuboid(
                vertices,
                hill.to_array(),
                yaw,
                [0.; 3],
                [0.052, height * 0.5, 0.002],
                [0.14 + 0.14 * hue, 0.29 + 0.03 * i as f32, 0.22],
            );
        }
        let sun =
            base + tangent * (-0.25 + 0.5 * hue) + normal * 0.028 + Vec3::Y * (0.19 + 0.12 * hue);
        cuboid(
            vertices,
            sun.to_array(),
            yaw,
            [0.; 3],
            [0.07, 0.07, 0.002],
            [0.96, 0.76, 0.41],
        );
    }
    for line in view.lines.values() {
        let pos = line.position(tick);
        cuboid(
            vertices,
            pos,
            0.,
            [0., 0.03, 0.],
            [0.07, 0.07, 0.07],
            [0.91, 0.88, 0.74],
        );
        cuboid(
            vertices,
            pos,
            0.,
            [0., 0.12, 0.],
            [0.05, 0.04, 0.05],
            [0.87, 0.22, 0.13],
        );
        let end = Vec3::from_array(pos);
        let start = Vec3::from_array(line.hand);
        let len = end.distance(start);
        if len > 0.01 && len < 36. {
            let mut prior = start;
            for i in 1..=8 {
                let u = i as f32 / 8.;
                let next = start.lerp(end, u) - Vec3::Y * (u * (1. - u) * 0.7);
                crate::ending::spar(vertices, prior, next, 0.009, [0.64, 0.64, 0.63]);
                prior = next;
            }
        }
    }
}
