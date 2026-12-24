//! Window shortcuts and brief messages shown over the current screen.
use super::{Desktop, Menu, input::just_pressed};
use crate::preferences::Binding;
use eframe::egui::{self, Color32, Key};
use rustcraft_survival::progress::Mode;
use web_time::Instant;
#[cfg(not(target_arch = "wasm32"))]
use web_time::SystemTime;

impl Desktop {
    pub(super) fn play_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| just_pressed(i, Key::F1)) {
            self.hide_hud = !self.hide_hud;
        }
        if ctx.input(|i| just_pressed(i, Key::F3)) {
            self.debug_overlay = !self.debug_overlay;
        }
        if ctx.input(|i| just_pressed(i, Key::F5)) {
            self.view_mode = self.view_mode.next();
        }
    }

    pub(super) fn special_keys(&mut self, ctx: &egui::Context) {
        let typing = self.chat.open
            || (self.menu == Menu::Play
                && ctx.input(|i| {
                    just_pressed(i, self.prefs.key(Binding::Chat))
                        || just_pressed(i, self.prefs.key(Binding::Command))
                }));
        if !typing
            && !self.settings_open
            && self.menu == Menu::Play
            && self.book.is_none()
            && !self.palette.typing
            && !ctx.wants_keyboard_input()
            && ctx.input_mut(|i| {
                let key = self.prefs.key(Binding::Advanced);
                just_pressed(i, key) && i.consume_key(egui::Modifiers::NONE, key)
            })
        {
            self.prefs.advanced_tooltips = !self.prefs.advanced_tooltips;
            self.save_preferences();
            let state = if self.prefs.advanced_tooltips {
                "on"
            } else {
                "off"
            };
            self.feedback = Some((Instant::now(), format!("Advanced tooltips {state}")));
        }
        if !typing && self.benchmark.is_none() && ctx.input(|i| i.key_pressed(Key::F11)) {
            let fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!fullscreen));
        }
        #[cfg(target_arch = "wasm32")]
        if !typing && ctx.input(|i| i.key_pressed(Key::F2)) {
            crate::web::screenshot();
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.screenshots(ctx, typing);
        if self.menu == Menu::Play
            && self.explorer.mode == Mode::Hardcore
            && self.explorer.vitals.health == 0
        {
            self.capture(ctx, false);
            self.menu = Menu::Fallen;
        }
    }

    pub(super) fn brief_messages(&mut self, ctx: &egui::Context) {
        if self.menu == Menu::Play {
            // Opening a station can itself earn an achievement. Wait until
            // the panel closes before marking the award seen and starting
            // its timer. Check after this frame's input and server updates.
            if super::input::locked(&self.explorer) {
                return;
            }
            self.check_goals();
        }
        if let Some((start, msg)) = &self.feedback
            && start.elapsed().as_secs() < 4
            && !self.hide_hud
        {
            let top = 12.;
            #[cfg(target_arch = "wasm32")]
            let top = crate::web::hud_top(ctx, top, Some(310.));
            egui::Area::new("player_feedback".into())
                .anchor(egui::Align2::RIGHT_TOP, [-12., top])
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(Color32::from_black_alpha(215))
                        .inner_margin(8)
                        .show(ui, |ui| {
                            ui.label(msg);
                        });
                });
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn screenshots(&mut self, ctx: &egui::Context, typing: bool) {
        if !typing && ctx.input(|i| i.key_pressed(Key::F2)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(
                "player-screenshot",
            )));
        }
        for image in ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| {
                    if let egui::Event::Screenshot {
                        user_data, image, ..
                    } = e
                        && user_data.data.as_ref()?.downcast_ref::<&str>()
                            == Some(&"player-screenshot")
                    {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
        }) {
            let folder = self.root.join("screenshots");
            let ts = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis();
            let path = folder.join(format!("RustCraft-{ts}.png"));
            let bytes: Vec<_> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
            self.feedback = Some((
                Instant::now(),
                match std::fs::create_dir_all(&folder).and_then(|()| {
                    image::save_buffer(
                        &path,
                        &bytes,
                        image.width() as u32,
                        image.height() as u32,
                        image::ColorType::Rgba8,
                    )
                    .map_err(std::io::Error::other)
                }) {
                    Ok(()) => format!("Saved {}", path.display()),
                    Err(e) => e.to_string(),
                },
            ));
        }
    }
}
