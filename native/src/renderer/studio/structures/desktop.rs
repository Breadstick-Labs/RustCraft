use super::*;
use egui::{Color32, Key, RichText, Sense, Ui, vec2};
use ui::{INK, MINT, SOFT};

const SIZE: [u32; 2] = [1024, 768];

pub(in crate::renderer::studio) struct Workbench {
    site: Site,
    image: (Target, egui::TextureId),
    rendered: Option<Camera>,
    camera: Camera,
    query: String,
    realm: Option<&'static str>,
    notice: Option<String>,
    rotating: bool,
}

impl Workbench {
    pub fn new(state: &RenderState) -> Self {
        Self {
            site: Site::new(catalog()[0]),
            image: Target::new(state, SIZE),
            camera: Camera::default(),
            rendered: None,
            query: String::new(),
            realm: None,
            notice: None,
            rotating: false,
        }
    }

    pub fn invalidate(&mut self) {
        self.rendered = None;
    }

    pub fn pause(&mut self) {
        self.rotating = false;
    }

    pub fn browser(&mut self, ui: &mut Ui) -> bool {
        let search = ui.add(
            egui::TextEdit::singleline(&mut self.query)
                .hint_text("Find a structure…")
                .desired_width(f32::INFINITY)
                .margin(8.),
        );
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::F)) {
            search.request_focus();
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            self.query.clear();
            search.surrender_focus();
        }
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.realm, None, "All");
            for realm in ["Overworld", "Nether", "End", "Pieces"] {
                ui.selectable_value(&mut self.realm, Some(realm), realm);
            }
        });
        let query = self.query.trim().to_lowercase();
        let list: Vec<_> = choices()
            .iter()
            .copied()
            .filter(|kind| {
                self.realm
                    .map_or(matches!(kind, Choice::Start(_)), |r| kind.realm() == r)
                    && (query.is_empty() || kind.name().to_lowercase().contains(&query))
            })
            .collect();
        if list.is_empty() {
            return false;
        }
        let mut index = list
            .iter()
            .position(|&kind| kind == self.site.kind)
            .unwrap_or(0);
        ui.horizontal(|ui| {
            let ctx = ui.ctx().clone();
            let pressed = |key| !ctx.wants_keyboard_input() && ctx.input(|i| i.key_pressed(key));
            if ui.button("Prev").clicked() || pressed(Key::ArrowUp) || pressed(Key::ArrowLeft) {
                index = (index + list.len() - 1) % list.len();
            }
            ui.colored_label(SOFT, format!("{} of {}", index + 1, list.len()));
            if ui.button("Next").clicked() || pressed(Key::ArrowDown) || pressed(Key::ArrowRight) {
                index = (index + 1) % list.len();
            }
        });
        ui.separator();
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt("structures")
            .auto_shrink([false, false]);
        let row = 31.;
        if list[index] != self.site.kind || search.changed() {
            let offset = (row + ui.spacing().item_spacing.y) * index as f32;
            scroll = scroll.vertical_scroll_offset((offset - ui.available_height() * 0.4).max(0.));
        }
        scroll.show_rows(ui, row, list.len(), |ui, range| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
            for i in range {
                let name = list[i].name();
                let response = ui.add_sized(
                    [ui.available_width(), row],
                    egui::SelectableLabel::new(index == i, name.as_str()),
                );
                if response.on_hover_text(name).clicked() {
                    index = i;
                }
            }
        });
        if list[index] != self.site.kind {
            self.site = Site::new(list[index]);
            self.notice = None;
            self.reset();
            self.invalidate();
        }
        true
    }

    fn reset(&mut self) {
        self.camera = Camera {
            angle: self.camera.angle,
            night: self.camera.night,
            layer: 1,
            ..Default::default()
        };
        self.pause();
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        stage: &mut Stage,
        frame: egui::Frame,
        pack_message: Option<&Result<String, String>>,
    ) {
        egui::CentralPanel::default()
            .frame(frame.fill(INK).inner_margin(16))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let name = self.site.kind.name();
                    ui.add_sized(
                        [(ui.available_width() - 232.).clamp(80., 480.), 25.],
                        egui::Label::new(RichText::new(&name).heading().color(MINT)).truncate(),
                    )
                    .on_hover_text(name);
                    ui.colored_label(SOFT, self.site.kind.realm());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Save PNG…").clicked() {
                            self.pause();
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("PNG", &["png"])
                                .set_file_name(format!(
                                    "{}-{:?}.png",
                                    self.site.kind.name().replace('/', "-"),
                                    self.camera.angle
                                ))
                                .save_file()
                            {
                                self.notice =
                                    Some(match save(stage, &mut self.site, self.camera, &path) {
                                        Ok(()) => format!("Saved {}", path.display()),
                                        Err(e) => format!("{e:#}"),
                                    });
                            }
                        }
                        ui.checkbox(&mut self.camera.night, "Night");
                    });
                });
                ui.horizontal_wrapped(|ui| {
                    for ((angle, label), key) in
                        ANGLES
                            .into_iter()
                            .zip([Key::Num1, Key::Num2, Key::Num3, Key::Num4])
                    {
                        if ui
                            .selectable_label(self.camera.angle == angle, label)
                            .clicked()
                            || (!ctx.wants_keyboard_input() && ctx.input(|i| i.key_pressed(key)))
                        {
                            self.camera.angle = angle;
                            self.reset();
                        }
                    }
                    if matches!(self.camera.angle, Angle::Inside | Angle::Special) {
                        ui.add(
                            egui::Slider::new(&mut self.camera.layer, 0..=6).text("Layers above"),
                        );
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button(if self.rotating { "Pause" } else { "Orbit" })
                        .clicked()
                    {
                        self.rotating = !self.rotating;
                    }
                    ui.add(
                        egui::Slider::new(&mut self.camera.zoom, -0.65..=0.85)
                            .text("Zoom")
                            .show_value(false),
                    );
                    if ui.button("Reset view").clicked() {
                        self.reset();
                    }
                    ui.colored_label(SOFT, "Drag to orbit · Scroll to zoom");
                });
                let description = self.site.description();
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Copy location").clicked() {
                        ctx.copy_text(description.clone());
                    }
                    ui.monospace(&description);
                });
                if let Some(Err(error)) = pack_message {
                    ui.colored_label(Color32::LIGHT_RED, error);
                }
                if let Some(text) = &self.notice {
                    ui.colored_label(MINT, text);
                }
                if self.rotating {
                    self.camera.yaw = (self.camera.yaw + ctx.input(|i| i.stable_dt).min(0.1) * 0.6)
                        % std::f32::consts::TAU;
                    ctx.request_repaint();
                }
                let size = ui.available_size().max(vec2(1., 1.));
                let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
                if response.dragged() {
                    self.pause();
                    let delta = response.drag_delta();
                    self.camera.yaw -= delta.x * 0.012;
                    self.camera.pitch = (self.camera.pitch + delta.y * 0.01).clamp(-1.45, 1.45);
                }
                if response.hovered() {
                    self.camera.zoom = (self.camera.zoom
                        + ctx.input(|i| i.smooth_scroll_delta.y) * 0.003)
                        .clamp(-0.65, 0.85);
                }
                if response.double_clicked() {
                    self.reset();
                }
                if self.rendered != Some(self.camera) {
                    self.site.draw(stage, &self.image.0, self.camera);
                    self.rendered = Some(self.camera);
                }
                let width = size.x.min(size.y * self.image.0.aspect);
                let target = egui::Rect::from_center_size(
                    rect.center(),
                    vec2(width, width / self.image.0.aspect),
                );
                let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.));
                ui.painter().image(self.image.1, target, uv, Color32::WHITE);
            });
    }
}

fn save(stage: &mut Stage, site: &mut Site, camera: Camera, path: &Path) -> Result<()> {
    anyhow::ensure!(
        path.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("png")),
        "Choose a .png file"
    );
    let state = stage.state.clone();
    let pixels = readback::Readback::new(&state, SIZE)
        .scene(&state, |target| site.draw(stage, target, camera))?;
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    pixels.write_to(&mut temp, image::ImageFormat::Png)?;
    temp.persist_noclobber(path)
        .context("Choose a new file in an existing directory")?;
    Ok(())
}

pub(in crate::renderer::studio) fn capture(
    config: &WgpuConfiguration,
    art: &Art,
    key: &str,
    options: &[OsString],
    path: &Path,
) -> Result<()> {
    let &kind = choices()
        .iter()
        .find(|k| k.name().eq_ignore_ascii_case(key))
        .context("Choose a name from structures list or structures pieces")?;
    let angle = match options {
        [] => Angle::Global,
        [value] => {
            ANGLES
                .iter()
                .find(|(_, name)| value.to_str().is_some_and(|v| v.eq_ignore_ascii_case(name)))
                .context("Choose global, outside, inside or special")?
                .0
        }
        _ => anyhow::bail!("Choose one view"),
    };
    let mut stage = Stage::new(&egui::Context::default(), export::headless(config)?, art);
    save(
        &mut stage,
        &mut Site::new(kind),
        Camera {
            angle,
            layer: 1,
            ..Default::default()
        },
        path,
    )
}
