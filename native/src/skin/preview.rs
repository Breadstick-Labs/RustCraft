//! Draw the equipped player in the wardrobe and inventory panels.
use super::Wardrobe;
use eframe::egui;

impl Wardrobe {
    pub(super) fn preview(&mut self, ui: &mut egui::Ui, height: f32) {
        let width = ui.available_width().min(190.);
        let size = egui::vec2(width, (height - 44.).clamp(80., 220.).min(width * 1.42));
        let (r, gesture) = ui.allocate_exact_size(size, egui::Sense::drag());
        self.yaw = (self.yaw + gesture.drag_delta().x * 0.018).rem_euclid(std::f32::consts::TAU);
        let t = ui.input(|i| i.time) as f32;
        self.draw(
            ui,
            r,
            self.yaw,
            0.055 * (1.5 * t).sin(),
            0.18 * (t * 3.).sin(),
            ([0; 4], None),
        );
        if ui.button("Turn around").clicked() {
            self.yaw += std::f32::consts::PI;
        }
    }

    pub fn inventory(
        &self,
        ui: &mut egui::Ui,
        size: egui::Vec2,
        armor: [u16; 4],
        held: Option<rustcraft_survival::Stack>,
    ) {
        let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        ui.painter()
            .rect_filled(r, 0., egui::Color32::from_rgb(20, 21, 35));
        let offset = ui
            .ctx()
            .pointer_hover_pos()
            .map(|p| p - r.center())
            .unwrap_or(egui::vec2(-70., 0.));
        let yaw = -(offset.x / 235.).atan() * 0.67;
        let pitch = -((offset.y + r.height() * 0.27) / 320.).atan() * 0.46;
        self.draw(ui, r, yaw, pitch, 0., (armor, held));
    }

    // Project the same articulated model and UVs that appear in third person.
    fn draw(
        &self,
        ui: &egui::Ui,
        r: egui::Rect,
        yaw: f32,
        pitch: f32,
        stride: f32,
        (armor, held): ([u16; 4], Option<rustcraft_survival::Stack>),
    ) {
        use glam::{Quat, Vec3};
        let peer = rustcraft_net::Peer {
            name: String::new(),
            skin: None,
            feet: [0., -0.9, 0.],
            yaw,
            pitch,
            armor,
            held,
            swing: 0,
            weapon_pose: None,
            sneak: false,
        };
        let mut model = Vec::with_capacity(432);
        crate::avatars::append_peer(&mut model, &peer, 0, stride);
        let tilt = Quat::from_rotation_x(-0.125);
        for v in &mut model {
            v.pos = (tilt * Vec3::from(v.pos)).to_array();
        }
        let mut faces: Vec<_> = model
            .as_chunks::<6>()
            .0
            .iter()
            .filter(|face| {
                let [a, b, c, ..] = face.map(|v| Vec3::from(v.pos));
                (b - a).cross(c - a).z < 0.
            })
            .collect();
        faces.sort_by(|a, b| (b[0].pos[2] + b[2].pos[2]).total_cmp(&(a[0].pos[2] + a[2].pos[2])));
        // Preserve depth ordering between flat-shaded gear and cutout skin
        // layers. Batch successive faces using the same texture together.
        let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(r));
        let is_gear = |f: &[crate::terrain::Vertex; 6]| (f[0].tile & 511) != 400;
        for run in faces.chunk_by(|a, b| is_gear(a) == is_gear(b)) {
            let gear = is_gear(run[0]);
            let mut mesh = if gear {
                egui::Mesh::default()
            } else {
                egui::Mesh::with_texture(self.texture.id())
            };
            for face in run {
                let points = [0, 5, 2, 1].map(|i| {
                    let [x, y, _] = face[i].pos;
                    r.center() - egui::vec2(x, y) * (r.height() / 2.1)
                });
                if gear {
                    let [red, green, blue] = face[0].color.map(|x| (255. * x) as u8);
                    let color = egui::Color32::from_rgb(red, green, blue);
                    let start = mesh.vertices.len() as u32;
                    for p in points {
                        mesh.colored_vertex(p, color);
                    }
                    mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|i| start + i));
                } else {
                    let uv = |i: usize| egui::pos2(face[i].color[0], face[i].color[1]) / 64.;
                    crate::item_art::quad(
                        &mut mesh,
                        points,
                        egui::Rect::from_two_pos(uv(0), uv(2)),
                        (face[0].color[2] * 255.) as u8,
                    );
                }
            }
            painter.add(mesh);
        }
    }
}
