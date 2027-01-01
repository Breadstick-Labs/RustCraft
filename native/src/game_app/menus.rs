//! Title, world selection and pause screens. Overlay panels take precedence.
use super::{
    Desktop, Menu, menu_frame, menu_style, primary,
    theme::{MenuIcon, action, title_button},
};
use crate::slots::{self, Slot};
use eframe::egui::{self, Key};
#[cfg(target_arch = "wasm32")]
use egui::Color32;
use rustcraft_survival::progress::Mode;

fn seed_text(seed: u64) -> String {
    // New game parses signed decimals. Preserve all 64 bits, even for random or named seeds.
    (seed as i64).to_string()
}

#[test]
fn displayed_seed_recreates_the_world() {
    use rustcraft_voxel::seed_from_text;
    for seed in [
        0,
        64,
        i64::MAX as u64,
        1 << 63,
        u64::MAX,
        seed_from_text("Highlands"),
    ] {
        assert_eq!(seed_from_text(&seed_text(seed)), seed);
    }
}

pub(crate) fn mode_select(
    ui: &mut egui::Ui,
    mode: &mut Mode,
    structures: &mut bool,
    void: Option<&mut bool>,
) {
    let single = void.is_some();
    ui.horizontal_wrapped(|ui| {
        ui.radio_value(mode, Mode::Survival, "Survival");
        ui.radio_value(mode, Mode::Creative, "Creative");
        if single {
            ui.radio_value(mode, Mode::Hardcore, "Hardcore");
        }
    });
    if single {
        ui.label(match mode {
            Mode::Survival => "Gather supplies, craft tools and manage hunger.",
            Mode::Creative => "Build freely. Double-tap jump to fly.",
            Mode::Hardcore => "Hard difficulty. Death ends this world.",
        });
    }
    ui.horizontal_wrapped(|ui| {
        let enabled = !void.as_deref().copied().unwrap_or(false);
        ui.add_enabled_ui(enabled, |ui| {
            ui.checkbox(structures, "Generate structures");
        });
        if let Some(void) = void {
            ui.checkbox(void, "The Void")
                .on_hover_text("Start on a single stone platform in an empty world.");
        }
    });
}

impl Desktop {
    pub(super) fn menu_escape(&mut self, ctx: &egui::Context) {
        #[cfg(not(target_arch = "wasm32"))]
        self.poll_art(ctx);
        if self.journal.shortcut_pressed(ctx, &self.prefs) {
            self.close_journal(ctx);
            return;
        }
        if !ctx.input(|i| super::input::just_pressed(i, Key::Escape)) {
            return;
        }
        if self.menu == Menu::Load && self.escape_world_tools() {
            return;
        }
        if self.menu == Menu::Fallen && self.confirm_delete {
            self.confirm_delete = false;
            return;
        }
        if self.journal.open && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape))
        {
            self.close_journal(ctx);
            return;
        }
        if !self.settings_open
            && !self.journal.open
            && matches!(self.menu, Menu::Paused | Menu::New | Menu::Load)
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape))
        {
            #[cfg(not(target_arch = "wasm32"))]
            if self.invite.take().is_some() {
                self.error.clear();
                return;
            }
            #[cfg(not(target_arch = "wasm32"))]
            if self.save_as.is_some() {
                self.cancel_copy();
                return;
            }
            if self.rename.take().is_some() {
                self.error.clear();
            } else if matches!(self.menu, Menu::Paused) {
                if !self.saves.leaving {
                    self.resume(ctx);
                }
            } else {
                self.menu = Menu::Title;
                self.error.clear();
            }
        }
    }

    pub(super) fn controls(&mut self, ctx: &egui::Context, target: Option<[i32; 3]>) {
        if self.wardrobe.open {
            self.character_panel(ctx);
        } else if self.journal.open {
            self.journal_window(ctx);
        } else if self.settings_open {
            self.settings_panel(ctx);
        } else {
            match self.menu {
                Menu::Title => self.home(ctx),
                Menu::Multiplayer => {
                    #[cfg(not(target_arch = "wasm32"))]
                    self.online.panels(ctx);
                    #[cfg(target_arch = "wasm32")]
                    self.dialog(ctx);
                    if !self.online.open {
                        self.menu = Menu::Title;
                    }
                }
                Menu::Play => self.hud(ctx, target),
                Menu::New | Menu::Load | Menu::Loading | Menu::Paused | Menu::Fallen => {
                    self.dialog(ctx)
                }
            }
        }

        #[cfg(target_arch = "wasm32")]
        {
            use rustcraft_survival::life::Station;
            // Match gameplay keys when assigning or using shortcuts. Keep
            // typed symbols intact in search fields, chat, signs and books.
            let inventory = self.menu == Menu::Play
                && !matches!(self.explorer.station, Station::Closed | Station::Sign(_))
                && !self.palette.typing
                && !ctx.wants_keyboard_input();
            crate::web::menu_keys(
                self.journal.open
                    || (self.settings_open && self.prefs.waiting_for_binding())
                    || inventory,
            );
        }
    }

    fn dialog(&mut self, ctx: &egui::Context) {
        let screen = ctx.screen_rect();
        let max_width = match self.menu {
            Menu::New | Menu::Multiplayer => 430.,
            Menu::Load => 492.,
            _ => 360.,
        };
        let height = (screen.height() - 48.).max(100.);
        super::theme::dim(ctx);
        let id = egui::Id::new(("menu", std::mem::discriminant(&self.menu)));
        egui::Area::new(id)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .movable(false)
            .show(ctx, |ui| {
                menu_frame().show(ui, |ui| {
                    ui.set_width((screen.width() - 52.).clamp(150., max_width));
                    ui.set_max_height(height);
                    menu_style(ui);
                    egui::ScrollArea::vertical()
                        .id_salt("menu-body")
                        .max_height(height)
                        .show(ui, |ui| {
                            self.dialog_body(ui, ctx);
                            super::pad_ui::scroll(ui);
                        });
                });
            });
    }

    fn dialog_body(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.spacing_mut().item_spacing.y = 6.;
        match self.menu {
            Menu::New => self.create_world_menu(ui, ctx),
            Menu::Load => self.load_world_menu(ui, ctx),
            Menu::Loading => {
                crate::game_app::heading(ui, "Preparing terrain");
                if let Some(slot) = &self.slot {
                    ui.label(&slot.info.name);
                }
                ui.add(
                    egui::ProgressBar::new(self.scene.spawn_progress()).fill(super::theme::GOLD),
                );
            }
            Menu::Fallen => self.fallen_menu(ui),
            Menu::Paused => self.pause_menu(ui, ctx),
            #[cfg(target_arch = "wasm32")]
            Menu::Multiplayer => self.online.join_menu(ui, &mut self.error),
            #[cfg(not(target_arch = "wasm32"))]
            Menu::Multiplayer => return,
            Menu::Title | Menu::Play => return,
        }
        if !self.error.is_empty() {
            ui.colored_label(ui.visuals().error_fg_color, &self.error);
        }
    }

    fn load_world_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        #[cfg(not(target_arch = "wasm32"))]
        if self.poll_world_operation(ui) {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        if self.saves.opening.is_some() {
            ui.label("Verifying the recovery copy and opening the world…");
            return;
        }
        if self.tools.visible {
            self.world_tools(ui);
            return;
        }
        if let Some((index, name)) = &mut self.rename {
            let (path, summary) = &mut self.available[*index];
            crate::game_app::heading(ui, "Rename world");
            let field = ui.add(egui::TextEdit::singleline(name).desired_width(f32::INFINITY));
            let submit = field.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter));
            let mut close = false;
            ui.columns(2, |cols| {
                if action(&mut cols[0], "Cancel") {
                    close = true;
                } else if primary(&mut cols[1], "Save name") || submit {
                    match Slot::rename(path, name) {
                        Ok(()) => {
                            summary.name = name.trim().to_owned();
                            close = true;
                        }
                        Err(e) => self.error = e.to_string(),
                    }
                }
            });
            if close {
                self.rename = None;
                self.error.clear();
            }
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.open_folder_menu(ui);
        #[cfg(target_arch = "wasm32")]
        crate::game_app::heading(ui, "Saved worlds");
        let clicked = ui
            .horizontal_wrapped(|ui| {
                #[cfg(not(target_arch = "wasm32"))]
                self.folder_actions(ui);
                let import = ui
                    .button("Import world…")
                    .on_hover_text(
                        "Add a .rcworld file as a new copy. Existing worlds stay intact.",
                    )
                    .clicked();
                if ui
                    .button("World tools")
                    .on_hover_text("Inspect, verify, upgrade or restore an older world")
                    .clicked()
                {
                    self.show_tools();
                }
                import
            })
            .inner;
        if clicked {
            self.error.clear();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if clicked {
            match slots::transfer::pick(&self.root, self.folder.as_deref()) {
                Ok(true) => self.refresh_worlds(),
                Ok(false) => (),
                Err(e) => self.error = format!("Could not import world. {e}"),
            }
        }
        #[cfg(target_arch = "wasm32")]
        match slots::transfer::poll(&slots::profile_folder(&self.root), clicked) {
            Ok(true) => match slots::list(&self.root) {
                Ok(entries) => self.available = entries,
                Err(e) => self.error = e.to_string(),
            },
            Ok(false) => (),
            Err(e) => self.error = format!("Could not import world. {e}"),
        }
        if self.available.is_empty() {
            if self.error.is_empty() {
                ui.label("Create a world to start exploring.");
            }
        } else {
            ui.colored_label(crate::game_app::HINT, "Most recently saved first");
        }
        let mut selected = None;
        for (i, (path, summary)) in self.available.iter().enumerate() {
            ui.horizontal(|ui| {
                let mut name: String = summary.name.chars().take(28).collect();
                if name.len() < summary.name.len() {
                    name.push('…');
                }
                let label = format!("{name}\n{}", summary.details);
                let width = (ui.available_width() - 110.).max(80.);
                let world = super::theme::entry(
                    ui,
                    egui::vec2(width, 58.),
                    &label,
                    Some(MenuIcon::Item(2)),
                    false,
                );
                super::tooltip::show(&world, || summary.name.clone());
                if world.clicked() {
                    selected = Some(path.clone());
                }
                ui.vertical(|ui| {
                    // Stack the two actions within the height of the world entry.
                    ui.spacing_mut().button_padding = egui::vec2(6., 2.);
                    let size = [
                        ui.available_width(),
                        (58. - ui.spacing().item_spacing.y) / 2.,
                    ];
                    if ui.add_sized(size, egui::Button::new("Rename")).clicked() {
                        self.rename = Some((i, summary.name.clone()));
                        self.error.clear();
                    }
                    if ui
                        .add_sized(size, egui::Button::new("Export"))
                        .on_hover_text("Save a .rcworld file for browser or desktop")
                        .clicked()
                    {
                        self.error.clear();
                        if let Err(e) = slots::transfer::export(path) {
                            self.error = format!("Could not export world. {e}");
                        }
                    }
                });
            });
        }
        if let Some(path) = selected {
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(trace) = &mut self.trace {
                trace.opening_slot();
            }
            #[cfg(not(target_arch = "wasm32"))]
            self.begin_world_operation(ctx, "open", path, None);
            #[cfg(target_arch = "wasm32")]
            self.enter(ctx, Slot::open(path));
            return;
        }
        ui.separator();
        ui.columns(2, |cols| {
            if action(&mut cols[0], "Back") {
                self.menu = Menu::Title;
                self.error.clear();
            }
            if primary(&mut cols[1], "New game") {
                self.new_game_menu();
            }
        });
    }

    fn fallen_menu(&mut self, ui: &mut egui::Ui) {
        crate::game_app::heading(ui, "Hardcore world ended");
        if self.confirm_delete {
            ui.label("Permanently delete this world and its saved dimensions?");
            // The first focus target should be safe to confirm.
            if action(ui, "Cancel") {
                self.confirm_delete = false;
            }
            if action(ui, "Delete permanently")
                && let Some(slot) = &self.slot
            {
                #[cfg(not(target_arch = "wasm32"))]
                let folder = self
                    .folder
                    .clone()
                    .unwrap_or_else(|| slots::profile_folder(&self.root));
                #[cfg(target_arch = "wasm32")]
                let folder = slots::profile_folder(&self.root);
                match slot.delete_fallen(&folder) {
                    Ok(()) => self.close_fallen_world(),
                    Err(error) => self.error = error.to_string(),
                }
            }
        } else {
            if action(ui, "Achievements and statistics") {
                self.journal.open = true;
            }
            if action(ui, "Return to title") {
                self.close_fallen_world();
            }
            if action(ui, "Delete world…") {
                self.confirm_delete = true;
            }
        }
    }

    fn close_fallen_world(&mut self) {
        self.slot = None;
        self.embedded = None;
        self.saves.dirty = false;
        self.menu = Menu::Title;
        self.confirm_delete = false;
    }

    fn pause_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        #[cfg(not(target_arch = "wasm32"))]
        if self.save_as.is_some() {
            self.save_as_menu(ui);
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.invite.is_some() {
            self.invitation_menu(ui, ctx);
            return;
        }
        let multiplayer = self.online.playing;
        #[cfg(not(target_arch = "wasm32"))]
        let multiplayer = multiplayer || self.sharing();
        ui.spacing_mut().item_spacing.y = 4.;
        ui.vertical_centered(|ui| {
            crate::game_app::heading(
                ui,
                if multiplayer {
                    "Multiplayer menu"
                } else {
                    "Game paused"
                },
            );
        });
        if self.saves.leaving {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Saving world…");
            });
            return;
        }
        let seed = seed_text(self.world.seed());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().button_padding = egui::vec2(8., 3.);
            ui.label("World seed");
            ui.label(egui::RichText::new(&seed).monospace().size(15.));
            if ui.button("Copy").clicked() {
                ctx.copy_text(seed);
            }
        });
        if primary(ui, "Resume") {
            self.resume(ctx);
        }
        ui.columns(2, |columns| {
            for (col, (label, stats)) in columns
                .iter_mut()
                .zip([("Achievements", false), ("Statistics", true)])
            {
                if action(col, label) {
                    self.journal.stats_page = stats;
                    self.journal.open = true;
                }
            }
        });
        #[cfg(not(target_arch = "wasm32"))]
        if !self.online.playing {
            if self.saves.can_retry() && action(ui, "Retry save") {
                self.save();
            }
            self.invitation_menu(ui, ctx);
            ui.columns(2, |columns| {
                if action(&mut columns[0], "Settings") {
                    self.settings_open = true;
                }
                if !self.sharing() && action(&mut columns[1], "Save As…") {
                    self.begin_save_as();
                }
            });
        }
        if (cfg!(target_arch = "wasm32") || self.online.playing) && action(ui, "Settings") {
            self.settings_open = true;
        }
        ui.separator();
        if self.online.playing {
            #[cfg(not(target_arch = "wasm32"))]
            self.online.host_details(ui);
            if action(ui, "Leave game") {
                self.leave_network(ctx);
                self.online.open = false;
                self.menu = Menu::Title;
            }
        } else {
            if action(ui, "Save and return to title") {
                #[cfg(not(target_arch = "wasm32"))]
                self.detach_guests();
                self.finish_local_rest();
                self.saves.leaving = true;
                self.save();
            }
        }
    }

    fn home(&mut self, ctx: &egui::Context) {
        #[cfg(not(target_arch = "wasm32"))]
        if self.updates.title(ctx) {
            return;
        }
        let screen = ctx.screen_rect();
        let width = (screen.width() - 32.)
            .clamp(155., 608.)
            .min((screen.height() * 0.94).max(245.));
        let compact = screen.height() < 480.;
        let headroom = if compact {
            0.
        } else {
            (screen.height() * 0.05).min(44.)
        };
        egui::Area::new("home".into())
            .anchor(
                egui::Align2::CENTER_CENTER,
                egui::vec2(0., -screen.height() * 0.035 - headroom * 0.5),
            )
            .movable(false)
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.set_max_height((screen.height() * 0.88).max(110.));
                menu_style(ui);
                egui::ScrollArea::vertical()
                    .max_height((screen.height() * 0.88).max(110.))
                    .show(ui, |ui| {
                        ui.vertical_centered(crate::wordmark::show);
                        ui.add_space(if compact {
                            12.
                        } else {
                            (screen.height() * 0.085).min(90.) + headroom
                        });
                        ui.vertical_centered(|ui| self.home_actions(ui, width, compact));
                        super::pad_ui::scroll(ui);
                    });
            });
        #[cfg(target_arch = "wasm32")]
        {
            let painter = ctx.layer_painter(egui::LayerId::background());
            let pos = screen.left_bottom() + egui::vec2(18., -12.);
            let align = egui::Align2::LEFT_BOTTOM;
            let text = concat!("RustCraft  ", env!("CARGO_PKG_VERSION"));
            let font = egui::TextStyle::Name("Accent".into()).resolve(&ctx.style());
            painter.text(
                pos + egui::vec2(1., 1.),
                align,
                text,
                font.clone(),
                Color32::BLACK,
            );
            painter.text(pos, align, text, font, Color32::WHITE);
        }
    }

    fn home_actions(&mut self, ui: &mut egui::Ui, width: f32, compact: bool) {
        ui.set_width(width.min(448.));
        ui.spacing_mut().item_spacing = egui::vec2(8., if compact { 4. } else { 8. });
        if title_button(ui, "New game", true, MenuIcon::Item(278)) {
            self.new_game_menu();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if title_button(ui, "Open world", false, MenuIcon::Item(54)) {
            self.open_worlds();
        }
        #[cfg(target_arch = "wasm32")]
        if title_button(ui, "Load world", false, MenuIcon::Item(54)) {
            match slots::list(&self.root) {
                Ok(v) => {
                    self.available = v;
                    self.menu = Menu::Load;
                    self.error.clear();
                }
                Err(e) => self.error = e.to_string(),
            }
        }
        #[cfg(target_arch = "wasm32")]
        if title_button(ui, "Join game", false, MenuIcon::Item(345)) {
            self.error.clear();
            self.online.show();
            self.menu = Menu::Multiplayer;
        }
        #[cfg(not(target_arch = "wasm32"))]
        ui.columns(2, |cols| {
            if title_button(&mut cols[0], "Host game", false, MenuIcon::Item(2)) {
                self.online.show(crate::online::Mode::Host);
                self.menu = Menu::Multiplayer;
            }
            if title_button(&mut cols[1], "Join game", false, MenuIcon::Item(345)) {
                self.online.show(crate::online::Mode::Join);
                self.menu = Menu::Multiplayer;
            }
        });
        if title_button(
            ui,
            "Character",
            false,
            MenuIcon::Face(self.wardrobe.texture.id()),
        ) {
            self.wardrobe.show(&self.root);
        }
        ui.add_space(if compact { 0. } else { 7. });
        ui.columns(2, |cols| {
            if title_button(&mut cols[0], "Settings", false, MenuIcon::Gear) {
                self.settings_open = true;
            }
            #[cfg(target_arch = "wasm32")]
            if title_button(&mut cols[1], "Website", false, MenuIcon::Item(358)) {
                crate::web::home();
            }
            #[cfg(not(target_arch = "wasm32"))]
            if title_button(&mut cols[1], "Quit", false, MenuIcon::Item(324)) {
                cols[1]
                    .ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
        if !self.error.is_empty() {
            ui.colored_label(ui.visuals().error_fg_color, &self.error);
        }
    }

    fn new_game_menu(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        self.folder.clone_from(&self.prefs.save_folder);
        self.menu = Menu::New;
        self.error.clear();
    }

    fn create_world_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal_wrapped(|ui| {
            crate::game_app::heading(ui, "Create world");
            let mut enabled = self
                .new_world
                .cheats
                .unwrap_or(self.new_world.mode == Mode::Creative);
            if crate::preferences::cheats_toggle(ui, &mut enabled) {
                self.new_world.cheats = Some(enabled);
            }
        });
        ui.add_space(4.);
        let compact = ctx.screen_rect().height() < 460. && ui.available_width() >= 400.;
        let mut name = |ui: &mut egui::Ui| {
            let label = ui.label("World name");
            ui.add(
                egui::TextEdit::singleline(&mut self.new_world.name)
                    .desired_width(f32::INFINITY)
                    .margin(egui::Margin::symmetric(9, 6)),
            )
            .labelled_by(label.id)
        };
        let mut seed = |ui: &mut egui::Ui| {
            let label = ui.label("Seed (optional)");
            ui.add(
                egui::TextEdit::singleline(&mut self.new_world.seed)
                    .desired_width(f32::INFINITY)
                    .margin(egui::Margin::symmetric(9, 6))
                    .hint_text(egui::RichText::new("Random if left blank").color(super::HINT)),
            )
            .labelled_by(label.id)
        };
        let (name_field, seed_field) = if compact {
            ui.spacing_mut().item_spacing.y = 3.;
            ui.columns(2, |cols| (name(&mut cols[0]), seed(&mut cols[1])))
        } else {
            (name(ui), seed(ui))
        };
        let submit = (name_field.lost_focus() || seed_field.lost_focus())
            && ctx.input(|i| i.key_pressed(Key::Enter));
        if !compact {
            ui.label("Game mode");
        }
        mode_select(
            ui,
            &mut self.new_world.mode,
            &mut self.new_world.structures,
            Some(&mut self.new_world.void),
        );
        #[cfg(not(target_arch = "wasm32"))]
        {
            ui.label("Save in");
            if crate::folders::chooser(ui, &self.root, &mut self.folder, "Save new world in") {
                self.error.clear();
            }
        }
        ui.separator();
        ui.columns(2, |columns| {
            if action(&mut columns[0], "Back") {
                self.menu = Menu::Title;
            }
            let generate = super::theme::action_button(&mut columns[1], "Generate world", true);
            // A accepts the defaults without toggling cheats or opening a keyboard.
            if super::pad_ui::navigation(ctx).initial_focus {
                generate.request_focus();
            }
            if generate.clicked() || submit {
                self.create(ctx);
            }
        });
    }
}
