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
    prompt_on_launch: bool,
}

impl Updates {
    pub fn start(&mut self) {
        self.prompt_on_launch = true;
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
            Err(_) => self.state = State::Failed("Could not start the updater.".into()),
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
        let downloading = matches!(self.state, State::Downloading(..));
        self.state = match receiver.try_recv() {
            Ok(Ok(state)) => state,
            Ok(Err(error)) => State::Failed(error.to_string()),
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                State::Failed("Update interrupted. Try again later.".into())
            }
        };
        self.task = None;
        self.open |= (self.prompt_on_launch && matches!(self.state, State::Available(_)))
            || (downloading && matches!(self.state, State::Failed(_)));
        self.prompt_on_launch = false;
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
                    // The area remembers its previous size. Let a short progress
                    // panel grow again when the next action becomes available.
                    let height = (screen.height() - 48.).max(120.);
                    ui.set_max_height(height);
                    ui.spacing_mut().item_spacing.y = 8.;
                    egui::ScrollArea::vertical()
                        .max_height(height)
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
                        crate::game_app::theme::GOLD
                    } else {
                        crate::game_app::theme::PAPER
                    });
                if ui
                    .add(egui::Button::new(text).fill(crate::game_app::theme::NIGHT))
                    .clicked()
                {
                    self.open = true;
                    self.prompt_on_launch = false;
                    if matches!(self.state, State::Idle | State::Current | State::Failed(_)) {
                        self.check();
                    }
                }
            });
    }

    fn panel(&mut self, ui: &mut egui::Ui) {
        crate::game_app::heading(ui, "Client updates");
        ui.colored_label(
            crate::game_app::theme::HINT,
            format!("Installed · RustCraft {VERSION}"),
        );
        ui.separator();
        match &self.state {
            State::Idle | State::Checking => busy(ui, "Checking for updates…"),
            State::Current => {
                ui.label("You’re up to date.");
            }
            State::Available(release) => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("RustCraft {} is available.", release.version));
                    ui.hyperlink_to(
                        link("Release notes"),
                        format!(
                            "https://github.com/Breadstick-Labs/RustCraft/releases/tag/v{}",
                            release.version
                        ),
                    );
                });
                if self.installation.is_some() {
                    ui.label("Only the game client will change. Back up your worlds first.");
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
                ui.label(
                    "Choose Later to keep playing. If you quit, you’ll need to download it again.",
                );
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
            ui.spacing_mut().item_spacing.x = 18.;
            ui.hyperlink_to(link("Manual downloads"), DOWNLOADS);
            if matches!(
                self.state,
                State::Available(_) | State::Failed(_) | State::Current
            ) && ui.link(link("Check again")).clicked()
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

fn link(text: &str) -> RichText {
    RichText::new(text)
        .color(crate::game_app::theme::GOLD)
        .underline()
}

fn busy(ui: &mut egui::Ui, text: &str) {
    ui.horizontal(|ui| {
        ui.spinner();
        ui.label(text);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use release::Platform;

    fn frame(ui: &mut Updates, ctx: &egui::Context, events: Vec<egui::Event>) -> egui::FullOutput {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(480., 340.),
            )),
            events,
            ..Default::default()
        };
        ctx.run(input, |ctx| {
            ui.title(ctx);
        })
    }

    fn button(output: &egui::FullOutput, label: &str) -> egui::Pos2 {
        output
            .shapes
            .iter()
            .find_map(|shape| {
                if let egui::Shape::Text(text) = &shape.shape
                    && text.galley.text().starts_with(label)
                {
                    let rect = text.visual_bounding_rect();
                    assert!(shape.clip_rect.contains_rect(rect), "Clipped {label}");
                    return Some(rect.center());
                }
                None
            })
            .unwrap_or_else(|| panic!("Missing {label}"))
    }

    fn click(ui: &mut Updates, ctx: &egui::Context, pos: egui::Pos2) {
        for pressed in [true, false] {
            frame(
                ui,
                ctx,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
    }

    #[test]
    fn defer_and_return_without_starting_a_download_or_restart() -> Result<()> {
        let root = tempfile::tempdir()?;
        let path = root.path().join("rustcraft");
        std::fs::write(&path, b"original")?;
        let archive = Verified::fixture(Platform::Linux, vec![1]);
        let (sender, receiver) = mpsc::channel();
        let mut ui = Updates {
            prompt_on_launch: true,
            installation: Some(Arc::new(Installation::locate(Platform::Linux, &path)?)),
            task: Some(receiver),
            state: State::Checking,
            ..Default::default()
        };
        let ctx = egui::Context::default();
        sender
            .send(Ok(State::Available(archive.release.clone())))
            .unwrap();
        frame(&mut ui, &ctx, vec![]);
        let offered = frame(&mut ui, &ctx, vec![]);
        button(&offered, "Download and verify");
        button(&offered, "Manual downloads");
        click(&mut ui, &ctx, button(&offered, "Later"));
        assert!(!ui.open && ui.task.is_none());
        frame(&mut ui, &ctx, vec![]);
        let title = frame(&mut ui, &ctx, vec![]);
        click(
            &mut ui,
            &ctx,
            button(
                &title,
                &format!("RustCraft {VERSION}   ·   Update available"),
            ),
        );
        assert!(ui.open && matches!(ui.state, State::Available(_)));
        ui.state = State::Ready(archive);
        frame(&mut ui, &ctx, vec![]);
        let ready = frame(&mut ui, &ctx, vec![]);
        button(&ready, "Install and restart");
        click(&mut ui, &ctx, button(&ready, "Later"));
        assert!(!ui.open && ui.task.is_none() && matches!(ui.state, State::Ready(_)));
        assert_eq!(std::fs::read(path)?, b"original");
        Ok(())
    }

    #[test]
    fn panel_expands_after_checking_and_downloading() {
        let ctx = egui::Context::default();
        let mut ui = Updates {
            open: true,
            ..Default::default()
        };
        let mut show = |state| {
            ui.state = state;
            frame(&mut ui, &ctx, vec![]);
            frame(&mut ui, &ctx, vec![])
        };
        let archive = Verified::fixture(Platform::Linux, vec![1]);
        button(&show(State::Checking), "Checking for updates");
        button(&show(State::Available(archive.release.clone())), "Later");
        let progress = show(State::Downloading(Arc::default(), 1));
        button(&progress, "Continue in background");
        let ready = show(State::Ready(archive));
        button(&ready, "Install and restart");
        button(&ready, "Manual downloads");
        button(&ready, "Later");
    }

    #[test]
    fn offline_launch_does_not_block_play() {
        let (sender, receiver) = mpsc::channel();
        let mut ui = Updates {
            task: Some(receiver),
            state: State::Checking,
            ..Default::default()
        };
        sender.send(Err(anyhow::anyhow!("offline"))).unwrap();
        ui.poll();
        assert!(!ui.open && ui.task.is_none());
        assert!(matches!(ui.state, State::Failed(_)));
    }
}
