//! Update checks run off the render thread. Only the title screen can start
//! installation, after the player has left their world and explicitly agreed.
mod install;
mod package;
mod release;

use crate::game_app::{menu_frame, menu_style, primary};
use anyhow::{Context, Result};
use eframe::egui::{self, Color32, RichText};
use install::Installation;
use release::{Release, Verified};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
    mpsc::{self, Receiver, TryRecvError},
};

const DOWNLOADS: &str = "https://rustcraft.breadsticklabs.com/#download";
const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Default)]
enum State {
    #[default]
    Idle,
    Checking,
    Current,
    Available(Release),
    Downloading(Arc<AtomicUsize>, usize),
    Ready(Verified),
    Installing,
    Restarted,
    Failed(String),
}

#[derive(Default)]
pub struct Updates {
    installation: Option<Arc<Installation>>,
    state: State,
    task: Option<Receiver<Result<State>>>,
    open: bool,
}

impl Updates {
    pub fn start(&mut self) {
        self.installation = Installation::current().map(Arc::new);
        self.check();
    }

    fn run(&mut self, state: State, job: impl FnOnce() -> Result<State> + Send + 'static) {
        let (sender, receiver) = mpsc::channel();
        match std::thread::Builder::new()
            .name("rustcraft-update".into())
            .spawn(move || {
                let _ = sender.send(job());
            }) {
            Ok(_) => {
                self.task = Some(receiver);
                self.state = state;
            }
            Err(_) => self.state = State::Failed("Could not start an update check.".into()),
        }
    }

    fn check(&mut self) {
        self.run(State::Checking, || {
            let release =
                release::check().context("Could not check for updates. Try again later.")?;
            Ok(release.map_or(State::Current, State::Available))
        });
    }

    fn poll(&mut self) {
        let Some(receiver) = &self.task else { return };
        self.state = match receiver.try_recv() {
            Ok(Ok(state)) => state,
            Ok(Err(error)) => State::Failed(error.to_string()),
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                State::Failed("Update interrupted. Try again later.".into())
            }
        };
        self.task = None;
        if matches!(self.state, State::Available(_)) {
            self.open = true;
        }
    }

    pub fn title(&mut self, ctx: &egui::Context) -> bool {
        self.poll();
        if matches!(self.state, State::Restarted) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return true;
        }
        if !self.open {
            self.footer(ctx);
            return false;
        }
        let installing = matches!(self.state, State::Installing);
        if installing && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        if !installing && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.open = false;
            return true;
        }
        let screen = ctx.screen_rect();
        ctx.layer_painter(egui::LayerId::background()).rect_filled(
            screen,
            0.,
            Color32::from_black_alpha(82),
        );
        egui::Area::new("client-updates".into())
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .movable(false)
            .show(ctx, |ui| {
                menu_frame().show(ui, |ui| {
                    menu_style(ui);
                    ui.set_width((screen.width() - 52.).clamp(200., 420.));
                    ui.spacing_mut().item_spacing.y = 8.;
                    egui::ScrollArea::vertical()
                        .max_height((screen.height() - 48.).max(120.))
                        .show(ui, |ui| self.panel(ui));
                });
            });
        true
    }

    fn footer(&mut self, ctx: &egui::Context) {
        let (label, accent) = match self.state {
            State::Available(_) => ("Update available", true),
            State::Ready(_) => ("Update ready", true),
            State::Downloading(..) => ("Downloading update…", true),
            _ => ("Check for updates", false),
        };
        egui::Area::new("client-version".into())
            .anchor(egui::Align2::LEFT_BOTTOM, [12., -8.])
            .movable(false)
            .show(ctx, |ui| {
                ui.spacing_mut().button_padding = egui::vec2(8., 4.);
                let text = RichText::new(format!("RustCraft {VERSION}   ·   {label}"))
                    .size(14.)
                    .color(if accent {
                        Color32::from_rgb(255, 218, 140)
                    } else {
                        Color32::WHITE
                    });
                if ui
                    .add(egui::Button::new(text).fill(Color32::from_black_alpha(170)))
                    .clicked()
                {
                    self.open = true;
                    if matches!(self.state, State::Idle | State::Current | State::Failed(_)) {
                        self.check();
                    }
                }
            });
    }

    fn panel(&mut self, ui: &mut egui::Ui) {
        ui.heading("Client updates");
        ui.weak(format!("Installed · RustCraft {VERSION}"));
        ui.separator();
        match &self.state {
            State::Idle | State::Checking => busy(ui, "Checking for updates…"),
            State::Current => {
                ui.label("You’re up to date.");
            }
            State::Available(release) => {
                ui.label(format!("RustCraft {} is available.", release.version));
                ui.hyperlink_to(
                    "Release notes",
                    format!(
                        "https://github.com/Breadstick-Labs/RustCraft/releases/tag/v{}",
                        release.version
                    ),
                );
                if self.installation.is_some() {
                    ui.label(
                        "Only the game client will change. Back up your worlds before upgrading.",
                    );
                    if primary(
                        ui,
                        &format!(
                            "Download and verify ({:.1} MB)",
                            release.size as f64 / 1_000_000.
                        ),
                    ) {
                        let release = release.clone();
                        let progress = Arc::new(AtomicUsize::new(0));
                        self.run(
                            State::Downloading(progress.clone(), release.size),
                            move || {
                                let archive = release.download(&progress).context(
                                    "Download or SHA-256 check failed. Your game hasn’t changed.",
                                )?;
                                Ok(State::Ready(archive))
                            },
                        );
                    }
                } else {
                    ui.label("Use a manual download for this installation.");
                }
            }
            State::Downloading(progress, size) => {
                ui.label("Downloading and verifying…");
                ui.add(
                    egui::ProgressBar::new(progress.load(Ordering::Relaxed) as f32 / *size as f32)
                        .show_percentage(),
                );
            }
            State::Ready(archive) => {
                ui.label(format!(
                    "RustCraft {} passed the SHA-256 check.",
                    archive.release.version
                ));
                ui.label("Restart now to install, or come back before quitting. Quitting discards this download.");
                if primary(ui, "Install and restart")
                    && let State::Ready(archive) = std::mem::take(&mut self.state)
                {
                    let installation = self.installation.clone();
                    self.run(State::Installing, move || {
                        installation
                            .context("Use a manual download.")?
                            .install(archive)?;
                        Ok(State::Restarted)
                    });
                }
            }
            State::Installing | State::Restarted => {
                busy(ui, "Installing and restarting…");
                return;
            }
            State::Failed(message) => {
                ui.colored_label(Color32::LIGHT_RED, message);
            }
        }
        if matches!(self.state, State::Installing) {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.hyperlink_to("Manual downloads", DOWNLOADS);
            if matches!(
                self.state,
                State::Available(_) | State::Failed(_) | State::Current
            ) && ui.link("Check again").clicked()
            {
                self.check();
            }
        });
        let back = match self.state {
            State::Available(_) | State::Ready(_) => "Later",
            State::Downloading(..) => "Continue in background",
            _ => "Back",
        };
        if ui
            .add_sized([ui.available_width(), 36.], egui::Button::new(back))
            .clicked()
        {
            self.open = false;
        }
    }
}

fn busy(ui: &mut egui::Ui, text: &str) {
    ui.horizontal(|ui| {
        ui.spinner();
        ui.label(text);
    });
}
