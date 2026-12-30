//! Window shortcuts and brief messages shown over the current screen.
use super::{Desktop, Menu, gamepad, input::Actions};
use crate::preferences::Binding;
use eframe::egui::{self, Color32};
use rustcraft_survival::progress::Mode;
use web_time::Instant;
#[cfg(not(target_arch = "wasm32"))]
use web_time::SystemTime;

// The spyglass and pumpkin masks paint over all middle-layer windows.
// Notices must stay readable without taking a click away from gameplay.
pub(super) fn feedback_area() -> egui::Area {
    egui::Area::new("player_feedback".into())
        .order(egui::Order::Foreground)
        .interactable(false)
}

impl Desktop {
    pub(super) fn play_shortcuts(&mut self, ctx: &egui::Context, actions: &Actions) {
        if actions.pressed(Binding::Hud) {
            self.hide_hud = !self.hide_hud;
        }
        if actions.pressed(Binding::Debug) {
            self.debug_overlay = !self.debug_overlay;
        }
        if actions.pressed(Binding::Perspective) || self.input.pad.hit(gamepad::UP) {
            self.view_mode = self.view_mode.next();
        }
        if actions.pressed(Binding::Fullscreen) {
            #[cfg(not(target_arch = "wasm32"))]
            {
                let fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!fullscreen));
            }
            #[cfg(target_arch = "wasm32")]
            crate::web::fullscreen();
        }
        if actions.pressed(Binding::Screenshot) {
            #[cfg(target_arch = "wasm32")]
            crate::web::screenshot();
            #[cfg(not(target_arch = "wasm32"))]
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(
                "player-screenshot",
            )));
        }
        #[cfg(target_arch = "wasm32")]
        let _ = ctx;
    }

    pub(super) fn toggle_advanced_tooltips(&mut self) {
        self.prefs.advanced_tooltips = !self.prefs.advanced_tooltips;
        self.save_preferences();
        let state = if self.prefs.advanced_tooltips {
            "on"
        } else {
            "off"
        };
        self.feedback = Some((Instant::now(), format!("Advanced tooltips {state}")));
    }

    pub(super) fn special_keys(&mut self, ctx: &egui::Context) {
        #[cfg(not(target_arch = "wasm32"))]
        self.screenshots(ctx);
        if self.menu == Menu::Play
            && self.explorer.mode == Mode::Hardcore
            && self.explorer.vitals.health == 0
        {
            self.capture(ctx, false);
            self.menu = Menu::Fallen;
        }
    }

    fn other_notice(&self) -> Option<&str> {
        let (start, msg) = self.feedback.as_ref()?;
        (start.elapsed().as_secs() < 4).then_some(msg)
    }

    pub(super) fn brief_message(&self) -> Option<&str> {
        if self.hide_hud {
            return None;
        }
        self.other_notice()
            .or_else(|| self.journal.messages().next())
    }

    pub(super) fn brief_messages(&mut self, ctx: &egui::Context) {
        // Remote progress is captured from accepted frames, never from
        // predicted clicks or the temporary empty pack during login.
        if self.menu == Menu::Play && !self.online.playing {
            let announce = self.life.rules.show_advancement_messages;
            // A shared slot already receives the host's chat log.
            #[cfg(not(target_arch = "wasm32"))]
            let announce = announce && !self.sharing();
            self.journal
                .observe_local(&self.explorer, announce.then_some(&mut self.chat));
        }
        // Books and rest replace the HUD without opening a station. Follow
        // the inventory the player sees, including a pending local window.
        let locked = self.menu == Menu::Play
            && (self.controls_locked()
                || self.book.is_some()
                || self.chat.open
                || self.sleep_transition().is_some());
        let room = ctx.screen_rect().size();
        let slots = if self.menu != Menu::Play
            || locked
            || self.hide_hud
            || self.other_notice().is_some()
        {
            0
        } else if room.x >= 800. && room.y >= 540. {
            3
        } else {
            1
        };
        #[cfg(target_arch = "wasm32")]
        let gap = super::view::touch_gap(ctx);
        #[cfg(not(target_arch = "wasm32"))]
        let gap: Option<f32> = None;
        let slots = if gap.is_some() { slots.min(1) } else { slots };
        if let Some(cue) =
            self.journal
                .update_notices(slots, Instant::now(), self.prefs.notice_time())
            && self.gameplay_audio()
        {
            self.audio.journal(cue, self.prefs.sound);
        }
        if locked {
            return;
        }
        if let Some(msg) = self.brief_message() {
            let top = 12.;
            #[cfg(target_arch = "wasm32")]
            let top = crate::web::hud_top(ctx, top, Some(310.));
            // Timed effects occupy the upper right. On short touch screens
            // leave both thumbs free and show the award above the sight.
            let anchor = (egui::Align2::LEFT_TOP, [12., top]);
            let width = ctx.screen_rect().width() * 0.46;
            let (msg, margin, font) = (msg, 8, egui::TextStyle::Body.resolve(&ctx.style()));
            #[cfg(target_arch = "wasm32")]
            let (anchor, width, msg, margin, font) = if let Some(gap) = gap {
                let zoom = ctx.zoom_factor();
                let h = ctx.screen_rect().height();
                // A meal can add a row of hearts. Leave space above the
                // sight for both an achievement and the next action hint.
                let short = h * zoom <= 320.5;
                let anchor = if short {
                    (egui::Align2::CENTER_TOP, [0., 62. / zoom])
                } else {
                    (egui::Align2::CENTER_BOTTOM, [0., -h * 0.5 - 16. / zoom])
                };
                (
                    anchor,
                    (gap - 6. / zoom).min(width),
                    if self.other_notice().is_none() {
                        msg.split_once(" · ").map_or(msg, |(_, title)| title)
                    } else {
                        msg
                    },
                    if short { 2 } else { 3 },
                    egui::FontId::proportional(if short { 9. / zoom } else { 10. / zoom }),
                )
            } else {
                (anchor, width, msg, margin, font)
            };
            feedback_area().anchor(anchor.0, anchor.1).show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_black_alpha(215))
                    .inner_margin(margin)
                    .show(ui, |ui| {
                        ui.set_max_width(width);
                        for (index, line) in std::iter::once(msg)
                            .chain(self.journal.messages().skip(1))
                            .enumerate()
                        {
                            self.journal.message_row(
                                ui,
                                index,
                                egui::RichText::new(line).font(font.clone()),
                                gap.is_some(),
                            );
                        }
                    });
            });
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn screenshots(&mut self, ctx: &egui::Context) {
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
