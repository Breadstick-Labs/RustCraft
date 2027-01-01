//! A fixed-frame turntable for the same entities drawn by the game.
use super::*;
use display::{SIZE, angles};
use egui::{
    Align2, Color32, FontId, Key, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};
use ui::{INK, MINT, PANEL, SELECTED, SOFT};

struct Row {
    actor: Actor,
    title: String,
    key: String,
    search: String,
    thumbnail: Option<egui::TextureId>,
}

impl Row {
    fn new(actor: Actor) -> Self {
        let title = actor.title();
        let key = actor.key();
        Self {
            actor,
            search: format!("{title} {key} {}", actor.young_name().unwrap_or_default())
                .to_lowercase(),
            title,
            key,
            thumbnail: None,
        }
    }

    fn paint(&mut self, ui: &mut Ui, stage: &mut Stage, selected: bool) -> bool {
        let image = *self.thumbnail.get_or_insert_with(|| {
            // The egui renderer retains the sampled view. Allocate at most one
            // thumbnail per actor, lazily as rows scroll into the viewport.
            let (target, id) = Target::new(&stage.state, [96, 72]);
            let display = Display::new(self.actor);
            display.stage(stage).draw(stage, &target, display);
            id
        });
        let (rect, click) = ui.allocate_exact_size(vec2(ui.available_width(), 46.), Sense::click());
        let painter = ui.painter_at(rect);
        if selected || click.hovered() {
            painter.rect_filled(rect, 4., if selected { SELECTED } else { INK });
        }
        let tile = Rect::from_min_size(rect.min + vec2(4., 5.), vec2(48., 36.));
        painter.image(image, tile, uv(), Color32::WHITE);
        painter.text(
            rect.min + vec2(60., 5.),
            Align2::LEFT_TOP,
            &self.title,
            FontId::proportional(14.),
            if selected { MINT } else { Color32::WHITE },
        );
        painter.text(
            rect.min + vec2(60., 25.),
            Align2::LEFT_TOP,
            &self.key,
            FontId::monospace(10.5),
            SOFT,
        );
        click
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    }
}

fn uv() -> Rect {
    Rect::from_min_max(pos2(0., 0.), pos2(1., 1.))
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Group {
    All,
    Mobs,
    Projectiles,
}

pub(in crate::renderer::studio) struct Workbench {
    rows: Vec<Row>,
    group: Group,
    query: String,
    scroll: bool,
    selected: usize,
    display: Display,
    rendered: Option<Display>,
    dimensions: Vec3,
    image: (Target, egui::TextureId),
    angles: [(Target, egui::TextureId); 5],
    playing: bool,
    elapsed: f32,
    notice: Option<Result<String, String>>,
}

impl Workbench {
    pub fn new(state: &RenderState) -> Self {
        let rows = Actor::all().map(Row::new).collect::<Vec<_>>();
        let actor = Actor::Mob(Mob::new(Creature::Sheep));
        let selected = rows.iter().position(|row| row.actor == actor).unwrap();
        Self {
            rows,
            selected,
            display: Display::new(actor),
            query: String::new(),
            group: Group::All,
            scroll: true,
            image: Target::new(state, SIZE),
            angles: angles(actor).map(|_| Target::new(state, [256, 192])),
            playing: false,
            elapsed: 0.,
            notice: None,
            rendered: None,
            dimensions: Vec3::ZERO,
        }
    }

    pub fn pause(&mut self) {
        self.playing = false;
        self.elapsed = 0.;
    }
    pub fn invalidate(&mut self, state: &RenderState, changed_look: bool) {
        self.rendered = None;
        if changed_look {
            let mut renderer = state.renderer.write();
            for row in &mut self.rows {
                if let Some(texture) = row.thumbnail.take() {
                    renderer.free_texture(&texture);
                }
            }
        }
    }

    fn select(&mut self, index: usize) {
        if index == self.selected {
            return;
        }
        self.selected = index;
        let actor = self.rows[index].actor;
        if [self.display.yaw, self.display.pitch] == angles(self.display.actor)[0].1 {
            [self.display.yaw, self.display.pitch] = angles(actor)[0].1;
        }
        self.display.actor = actor;
        self.display.kit = Default::default();
        self.display.attack = None;
        self.display.gear = Default::default();
        self.display.goggles = false;
        self.display.chest = false;
        self.display.collar = None;
        self.display.scutes = None;
        actions::controls::refresh(&mut self.display);
        self.display.curing &= actor.infected();
        self.notice = None;
    }

    pub fn browser(&mut self, ui: &mut Ui, stage: &mut Stage) -> bool {
        let search = ui.add(
            egui::TextEdit::singleline(&mut self.query)
                .desired_width(f32::INFINITY)
                .hint_text("Search actors or keys")
                .margin(8.),
        );
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::F)) {
            search.request_focus();
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            self.query.clear();
            search.surrender_focus();
            self.scroll = true;
        }
        let old = self.group;
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.group, Group::All, "All");
            ui.selectable_value(&mut self.group, Group::Mobs, "Mobs");
            ui.selectable_value(&mut self.group, Group::Projectiles, "Projectiles");
        });
        self.scroll |= search.changed() || old != self.group;
        let query = self.query.trim().to_lowercase();
        let filtered = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                let group = if row.actor.is_mob() {
                    Group::Mobs
                } else {
                    Group::Projectiles
                };
                (self.group == Group::All || self.group == group)
                    && query
                        .split_whitespace()
                        .all(|word| row.search.contains(word))
            })
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        if filtered.is_empty() {
            self.pause();
            ui.label("No matching actors");
            if ui.button("Clear filters").clicked() {
                self.query.clear();
                self.group = Group::All;
                self.scroll = true;
            }
            return false;
        }
        let mut index = filtered
            .iter()
            .position(|&i| i == self.selected)
            .unwrap_or(0);
        let len = filtered.len();
        ui.horizontal(|ui| {
            let prev = ui.button("Prev").clicked();
            ui.label(
                RichText::new(format!("{} / {len}", index + 1))
                    .monospace()
                    .color(SOFT),
            );
            let next = ui.button("Next").clicked();
            let key = |a, b| {
                !ui.ctx().wants_keyboard_input()
                    && ui.input(|i| i.key_pressed(a) || i.key_pressed(b))
            };
            if prev || key(Key::ArrowLeft, Key::ArrowUp) {
                index = (index + len - 1) % len;
                self.scroll = true;
            }
            if next || key(Key::ArrowRight, Key::ArrowDown) {
                index = (index + 1) % len;
                self.scroll = true;
            }
        });
        let mut list = egui::ScrollArea::vertical()
            .id_salt("actor list")
            .auto_shrink([false; 2]);
        if std::mem::take(&mut self.scroll) {
            let row = 46. + ui.spacing().item_spacing.y;
            let above = (ui.available_height() * 0.4 / row) as usize;
            list = list.vertical_scroll_offset(index.saturating_sub(above) as f32 * row);
        }
        list.show_rows(ui, 46., len, |ui, range| {
            for n in range {
                if self.rows[filtered[n]].paint(ui, stage, index == n) {
                    index = n;
                }
            }
        });
        self.select(filtered[index]);
        true
    }

    fn reset(&mut self) {
        self.pause();
        self.display = Display::new(self.display.actor);
    }

    fn advance(&mut self, ctx: &egui::Context) {
        if !ctx.wants_keyboard_input() {
            ctx.input(|i| {
                if i.key_pressed(Key::Space) {
                    self.playing = !self.playing;
                }
                if i.key_pressed(Key::R) {
                    self.reset();
                }
                for (key, (_, angle)) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5]
                    .into_iter()
                    .zip(angles(self.display.actor))
                {
                    if i.key_pressed(key) {
                        self.pause();
                        self.display.preset(angle);
                    }
                }
            });
        }
        if self.playing {
            self.elapsed += ctx.input(|i| i.stable_dt.min(0.1)) * 20.;
            self.display.frame = (self.display.frame + self.elapsed as u32) % self.display.frames();
            self.elapsed = self.elapsed.fract();
            ctx.request_repaint();
        }
    }

    fn inspect(&mut self, ui: &mut Ui, stage: &mut Stage) -> bool {
        let key = &self.rows[self.selected].key;
        if ui
            .button(RichText::new(key).monospace().size(11.))
            .on_hover_text("Copy this preview key")
            .clicked()
        {
            ui.ctx().copy_text(key.clone());
        }
        ui::heading(ui, "APPEARANCE");
        let young_name = self.display.actor.young_name().unwrap_or("Young");
        match &mut self.display.actor {
            Actor::Mob(Mob::Fish(style)) => fish::controls(ui, style),
            Actor::Mob(Mob::Creature {
                kind: Creature::Shulker,
                look,
                ..
            }) => {
                let mut shell = look.form.shell();
                let colors = rustcraft_survival::fish::COLORS;
                egui::ComboBox::from_label("Shell")
                    .selected_text(shell.dye.map_or("Undyed", |n| colors[usize::from(n)]))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut shell.dye, None, "Undyed");
                        for (i, name) in colors.iter().enumerate() {
                            ui.selectable_value(&mut shell.dye, Some(i as u8), *name);
                        }
                    });
                ui.checkbox(&mut shell.open, "Open");
                ui.label("Attached to");
                ui.horizontal_wrapped(|ui| {
                    for (face, name) in SUPPORTS.iter().enumerate() {
                        ui.selectable_value(&mut shell.face, face as u8, *name);
                    }
                });
                look.form = Form::Shulker(shell);
            }
            Actor::Mob(Mob::Creature { kind, young, look }) => {
                let forms = if matches!(kind, Creature::Slime | Creature::MagmaCube) {
                    ["Variant", "Small"]
                } else {
                    ["Adult", young_name]
                };
                if young_form(*kind) && !look.adult_only() {
                    ui.horizontal(|ui| {
                        ui.selectable_value(young, false, forms[0]);
                        ui.selectable_value(young, true, forms[1]);
                    });
                }
                if forms::applies(*kind) {
                    forms::controls(ui, *kind, *young, look);
                    if matches!(kind, Creature::Cat | Creature::Wolf)
                        && (look.bonded()
                            || self.display.exercise == Some(super::display::Exercise::Sit))
                    {
                        let colors = rustcraft_survival::fish::COLORS;
                        let mut dye = self.display.collar.unwrap_or(1);
                        egui::ComboBox::from_label("Collar")
                            .selected_text(colors[usize::from(15 - dye)])
                            .show_ui(ui, |ui| {
                                for (i, name) in colors.iter().enumerate() {
                                    ui.selectable_value(&mut dye, 15 - i as u8, *name);
                                }
                            });
                        self.display.collar = (dye != 1).then_some(dye);
                        if *kind == Creature::Wolf && !*young {
                            scutes::controls(ui, &mut self.display.scutes);
                        } else {
                            self.display.scutes = None;
                        }
                    } else {
                        self.display.scutes = None;
                        self.display.collar = None;
                    }
                }
                if kind.tack_mount() {
                    horse::controls(ui, *kind, &mut look.form, *young, &mut self.display.gear);
                    if self.display.gear.harness().is_some() {
                        ui.checkbox(&mut self.display.goggles, "Lower goggles");
                    } else {
                        self.display.goggles = false;
                    }
                    if !*young && kind.pack_slots() > 0 {
                        ui.checkbox(&mut self.display.chest, "Chest");
                    } else {
                        self.display.chest = false;
                    }
                } else if *kind == Creature::Bee {
                    let mut marked = look.form.bee().nectar;
                    ui.checkbox(&mut marked, "Nectar");
                    let mut mood = if look.form.bee().angry {
                        2
                    } else if look.form.bee().spent {
                        4
                    } else {
                        0
                    };
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(&mut mood, 0, "Calm");
                        ui.selectable_value(&mut mood, 2, "Angry");
                        ui.selectable_value(&mut mood, 4, "Spent");
                    });
                    look.form = Form::Bee(form::Bee {
                        nectar: marked,
                        angry: mood == 2,
                        spent: mood == 4,
                        foraging: false,
                    });
                } else if *kind == Creature::GlowSquid {
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut look.form, Form::Natural, "Glow");
                        ui.selectable_value(&mut look.form, DIMMED, "Dim");
                        ui.selectable_value(&mut look.form, INK_BURST, "Ink");
                    });
                } else if *kind == Creature::Sheep {
                    wool(ui, look, *young);
                } else if *kind == Creature::Villager || matches!(look.form, Form::Infected(_)) {
                    let mut outfit = match look.form {
                        Form::Villager { outfit, .. } | Form::Infected(outfit) => outfit,
                        _ => Outfit::newcomer(Origin::Plains),
                    };
                    if *young {
                        outfit = Outfit::newcomer(outfit.origin);
                    }
                    egui::ComboBox::from_id_salt("birthplace")
                        .selected_text(outfit.origin.name())
                        .show_ui(ui, |ui| {
                            for &v in Origin::ALL {
                                ui.selectable_value(&mut outfit.origin, v, v.name());
                            }
                        });
                    if !*young {
                        egui::ComboBox::from_id_salt("profession")
                            .selected_text(outfit.profession.name())
                            .show_ui(ui, |ui| {
                                for &v in Profession::ALL {
                                    ui.selectable_value(&mut outfit.profession, v, v.name());
                                }
                            });
                    }
                    look.form = if *kind == Creature::Zombie {
                        Form::Infected(outfit)
                    } else {
                        Form::Villager {
                            outfit,
                            exhausted: false,
                        }
                    };
                    if *kind == Creature::Zombie {
                        ui.checkbox(&mut self.display.curing, "Curing");
                    }
                }
            }
            Actor::Dragon => {
                ui.label("Dragon flight · 20 fps");
                ui.colored_label(SOFT, "Play or scrub to inspect the wings. Drag to orbit.");
            }
            Actor::Eye => {
                ui.label("Eye of Ender in flight");
            }
            Actor::Projectile(p) => {
                let caption = match p.body([0.; 3]) {
                    Body::Thrown { item, .. } => format!("Thrown model · {item}"),
                    _ => "Mob projectile model".into(),
                };
                ui.label(caption);
            }
        }
        ui.colored_label(
            SOFT,
            "A terrain PNG changes the field. Repaint a skin to change the actor.",
        );
        ui::heading(ui, "STAGE");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.display.field, false, "Isolated");
            ui.selectable_value(&mut self.display.field, true, "Field");
        });
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.display.night, false, "Day");
            ui.selectable_value(&mut self.display.night, true, "Night");
        });
        actions::controls::show(ui, &mut self.display);
        ui::heading(ui, "OUTPUT");
        let actor = self.display.actor;
        if self.display.attack.is_some() || self.display.kit != Default::default() {
            ui.small("Scripts use the base actor. Save PNG keeps this gear and pose.");
        }
        let open = ui
            .add_sized(
                [ui.available_width(), 28.],
                egui::Button::new(RichText::new("Open in Scripts").color(INK).strong()).fill(MINT),
            )
            .on_hover_text("Stage this actor in a new 60-frame example")
            .clicked();
        ui.horizontal(|ui| {
            if ui
                .button("Copy actor")
                .on_hover_text("Copy a declaration and pose for your existing shot")
                .clicked()
            {
                ui.ctx().copy_text(actor.snippet());
                self.notice = Some(Ok("Actor and pose copied".into()));
            }
            if ui
                .button("Copy shot")
                .on_hover_text("Copy a complete example to paste into Scripts")
                .clicked()
            {
                ui.ctx().copy_text(actor.shot());
                self.notice = Some(Ok("Example script copied".into()));
            }
        });
        if ui
            .button(RichText::new("Save PNG…").color(MINT))
            .on_hover_text("Save the current view at 1024 × 768 without controls")
            .clicked()
        {
            self.pause();
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("PNG", &["png"])
                .set_file_name(format!("{}.png", actor.name()))
                .save_file()
            {
                self.notice = Some(
                    save(stage, self.display, &path)
                        .map(|()| {
                            format!(
                                "Saved {}",
                                path.file_name().unwrap_or_default().to_string_lossy()
                            )
                        })
                        .map_err(|e| format!("{e:#}")),
                );
            }
        }
        if let Some(message) = &self.notice {
            match message {
                Ok(text) => ui.colored_label(MINT, text),
                Err(text) => ui.colored_label(Color32::LIGHT_RED, text),
            };
        }
        open
    }

    fn render(&mut self, stage: &mut Stage) {
        if self.rendered == Some(self.display) {
            return;
        }
        let model = self.display.stage(stage);
        self.dimensions = model.size;
        model.draw(stage, &self.image.0, self.display);
        if self.rendered.is_none_or(|d| {
            d.actor != self.display.actor
                || d.night != self.display.night
                || d.field != self.display.field
                || d.walk != self.display.walk
                || d.shoot != self.display.shoot
                || d.kit != self.display.kit
                || d.attack != self.display.attack
                || d.exercise != self.display.exercise
                || d.swim != self.display.swim
                || d.hover != self.display.hover
                || d.curing != self.display.curing
                || d.gear != self.display.gear
                || d.chest != self.display.chest
                || d.goggles != self.display.goggles
                || d.collar != self.display.collar
                || d.scutes != self.display.scutes
                || (d.fixed_angle() && d.frame != self.display.frame)
        }) {
            for ((target, _), (_, angle)) in self.angles.iter().zip(angles(self.display.actor)) {
                let mut view = self.display;
                view.preset(angle);
                model.draw(stage, target, view);
            }
        }
        self.rendered = Some(self.display);
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        stage: &mut Stage,
        frame: egui::Frame,
        pack_message: Option<&Result<String, String>>,
    ) -> Option<(&'static str, String)> {
        self.advance(ctx);
        let mut open = false;
        egui::SidePanel::right("actor inspector")
            .resizable(false)
            .exact_width(228.)
            .frame(frame)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    open = self.inspect(ui, stage);
                    if let Some(Err(error)) = pack_message {
                        ui.colored_label(Color32::LIGHT_RED, error);
                    }
                });
            });
        egui::CentralPanel::default()
            .frame(frame.fill(INK).inner_margin(16))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.heading(
                        RichText::new(&self.rows[self.selected].title)
                            .size(20.)
                            .strong(),
                    );
                    if ui.button("Reset").clicked() {
                        self.reset();
                    }
                });
                let width = ui.available_width();
                let count = self.angles.len() as f32;
                let thumb = ((width - (count - 1.) * ui.spacing().item_spacing.x) / count).floor();
                let strip = (thumb * 0.75).min(106.) + 24.;
                let height = (ui.available_height() - strip - 110.).max(115.);
                let (rect, response) =
                    ui.allocate_exact_size(vec2(width, height), Sense::click_and_drag());
                if response.dragged() {
                    self.pause();
                    let d = response.drag_delta();
                    self.display.yaw -= d.x * 0.012;
                    self.display.pitch = (self.display.pitch + d.y * 0.01).clamp(-1.5, 1.5);
                }
                if response.hovered() {
                    self.display.zoom = (self.display.zoom
                        + ui.input(|i| i.smooth_scroll_delta.y) * 0.005)
                        .clamp(-0.9, 1.);
                }
                if response.double_clicked() {
                    self.reset();
                }
                ui.horizontal(|ui| {
                    if ui
                        .button(if self.playing { "Pause" } else { "Play" })
                        .clicked()
                    {
                        self.playing = !self.playing;
                    }
                    let frames = self.display.frames();
                    self.display.frame %= frames;
                    ui.spacing_mut().slider_width = (ui.available_width() - 102.).max(64.);
                    if ui
                        .add(
                            egui::Slider::new(&mut self.display.frame, 0..=frames - 1)
                                .show_value(false),
                        )
                        .changed()
                    {
                        self.pause();
                    }
                    ui.monospace(format!("{:02} / {}", self.display.frame, frames - 1));
                });
                self.render(stage);
                let paint = |rect: Rect, id| {
                    let w = rect.width().min(rect.height() * 4. / 3.);
                    ui.painter().image(
                        id,
                        Rect::from_center_size(rect.center(), vec2(w, w * 0.75)),
                        uv(),
                        Color32::WHITE,
                    );
                };
                paint(rect, self.image.1);
                let v = self.dimensions;
                ui.colored_label(
                    SOFT,
                    format!(
                        "{:.2} × {:.2} × {:.2} blocks    ·    Drag to orbit, scroll to zoom",
                        v.x, v.y, v.z
                    ),
                );
                ui.horizontal(|ui| {
                    for ((name, angle), (_, id)) in
                        angles(self.display.actor).into_iter().zip(&self.angles)
                    {
                        let (tile, r) = ui.allocate_exact_size(vec2(thumb, strip), Sense::click());
                        if r.clicked() {
                            self.playing = false;
                            self.display.preset(angle);
                        }
                        let selected = [self.display.yaw, self.display.pitch] == angle
                            && (self.display.fixed_angle() || self.display.frame == 0);
                        let p = ui.painter();
                        p.rect_filled(tile, 4., if selected { SELECTED } else { PANEL });
                        let h = strip - 28.;
                        p.image(
                            *id,
                            Rect::from_center_size(
                                tile.center_top() + vec2(0., h * 0.5 + 3.),
                                vec2(h * 4. / 3., h),
                            ),
                            uv(),
                            Color32::WHITE,
                        );
                        p.text(
                            tile.center_bottom() - vec2(0., 5.),
                            Align2::CENTER_BOTTOM,
                            name,
                            FontId::proportional(13.),
                            if selected { MINT } else { Color32::WHITE },
                        );
                        if selected || r.hovered() {
                            p.rect_stroke(
                                tile,
                                4.,
                                Stroke::new(1_f32, if selected { MINT } else { SOFT }),
                                StrokeKind::Inside,
                            );
                        }
                    }
                });
                ui.colored_label(SOFT, "1–5 views  ·  Arrows browse  ·  Space plays");
            });
        open.then(|| (self.display.actor.name(), self.display.actor.shot()))
    }
}

fn wool(ui: &mut Ui, look: &mut Appearance, young: bool) {
    let mut shorn = look.form.shorn();
    ui.horizontal(|ui| {
        ui.checkbox(&mut shorn, "Shorn");
        let dye = look.form.coat();
        let shade = rustcraft_survival::labels::name(Some(Stack {
            id: 35,
            meta: u64::from(dye),
            count: 1,
        }));
        ui.colored_label(SOFT, format!("{shade} · {dye}"));
    });
    let mut rainbow = look.preset == Preset::Rainbow;
    ui.checkbox(&mut rainbow, "Rainbow (jeb_)");
    let mut current = usize::from(look.form.coat());
    ui.add_enabled_ui(!shorn || !young, |ui| {
        ui.spacing_mut().item_spacing = vec2(4., 4.);
        for row in 0..2 {
            ui.horizontal(|ui| {
                for i in row * 8..row * 8 + 8 {
                    let rgb = item_art::DYES[i];
                    let color = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                    let (cell, click) = ui.allocate_exact_size(vec2(20., 20.), Sense::click());
                    let label = rustcraft_survival::labels::name(Some(Stack {
                        id: 35,
                        meta: i as u64,
                        count: 1,
                    }));
                    if click.on_hover_text(format!("{label} · {i}")).clicked() {
                        current = i;
                    }
                    ui.painter().rect_filled(cell.shrink(1.5), 3., color);
                    if i == current {
                        ui.painter().rect_stroke(
                            cell,
                            3.,
                            Stroke::new(1.5_f32, MINT),
                            StrokeKind::Outside,
                        );
                    }
                }
            });
        }
    });
    look.form = Form::Wool {
        dye: current as u8,
        shorn,
    };
    look.preset = if rainbow {
        Preset::Rainbow
    } else {
        Preset::Plain
    };
}
