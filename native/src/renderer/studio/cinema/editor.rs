//! Script editing and frame-accurate playback in the Studio window.
mod agent;
mod changes;
mod controls;
mod monitor;
mod source;
#[cfg(test)]
mod tests;

use super::super::ui::{INK, MINT, PANEL, SELECTED, SOFT, Tab};
use super::*;
use egui::{Color32, FontId, Key, RichText, Ui, vec2};
use std::{
    sync::{Arc, atomic::Ordering, mpsc::TryRecvError},
    time::Duration,
};
use worker::{Reply, Request, Worker};

const GOLD: Color32 = Color32::from_rgb(248, 198, 118);

struct Document {
    generated: bool,
    title: String,
    text: String,
    path: Option<PathBuf>,
}

struct Playback {
    film: Arc<Script>,
    worker: Worker,
    shown: Option<(u32, egui::TextureHandle, Camera, String)>,
    busy: bool,
    // A user job can wait behind one preview frame. Never queue more frames.
    after_frame: Option<Request>,
    movie: Option<String>,
    prepared: bool,
    progress: Option<(u32, u32)>,
}

impl Playback {
    fn cancel_job(&mut self) {
        if self.after_frame.take().is_some() {
            // Drop only the queued job. The displayed frame still needs to finish.
            self.progress = None;
            self.movie = None;
        } else {
            self.worker.cancel.store(true, Ordering::Relaxed);
        }
    }
}

pub(in crate::renderer::studio) struct Editor {
    pub(in crate::renderer::studio) terrain: Option<pack::Action>,
    pub(in crate::renderer::studio) library: Library,
    changes: Option<changes::Dialog>,
    doc: Document,
    pages: source::Pages,
    movie_dir: Option<PathBuf>,
    saved: String,
    replace: Option<Document>,
    playback: Option<Playback>,
    number: u32,
    playing: bool,
    due: f64,
    apply: bool,
    prepare: bool,
    help: bool,
    close: bool,
    exit: bool,
    note: Result<String, String>,
}

impl Editor {
    pub fn new() -> Self {
        Self {
            terrain: None,
            changes: None,
            library: Library::default(),
            movie_dir: None,
            doc: Document {
                generated: false,
                title: "Workshop".into(),
                text: WORKSHOP.into(),
                path: None,
            },
            pages: source::Pages::new(WORKSHOP),
            saved: WORKSHOP.into(),
            replace: None,
            playback: None,
            number: 0,
            playing: false,
            due: 0.,
            apply: true,
            prepare: false,
            help: false,
            close: false,
            exit: false,
            note: Ok(String::new()),
        }
    }

    pub fn confirm_close(&mut self, ctx: &egui::Context) {
        if self.exit {
            if self.working() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return;
        }
        if ctx.input(|i| i.viewport().close_requested())
            && (self.doc.text != self.saved || self.working())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.playing = false;
            self.close = true;
        }
        if self.close {
            let modal = egui::Modal::new("close studio".into()).show(ctx, |ui| {
                ui.heading("Close Studio?");
                if self.doc.text != self.saved {
                    ui.label("This script has unsaved changes.");
                }
                if self.working() {
                    if self.playback.as_ref().is_some_and(|p| p.movie.is_some()) {
                        ui.label("Closing cancels the video export.");
                    } else {
                        ui.label("Closing stops the current job. Exported PNGs will remain.");
                    }
                }
                ui.horizontal(|ui| {
                    if ui.button("Keep Studio open").clicked() {
                        self.close = false;
                    }
                    if ui.button("Discard and close").clicked() {
                        self.exit = true;
                        self.close = false;
                        if let Some(p) = &mut self.playback
                            && p.progress.is_some()
                        {
                            p.cancel_job();
                        }
                        ctx.request_repaint();
                    }
                });
            });
            if modal.should_close() {
                self.close = false;
            }
        }
    }

    pub fn open_passengers(&mut self, text: String) {
        self.replace(Document {
            generated: true,
            title: "Passengers".into(),
            text,
            path: None,
        });
    }

    pub fn open_example(&mut self, title: &str, text: String) {
        self.replace(Document {
            generated: false,
            title: title.into(),
            text,
            path: None,
        });
    }

    pub fn open(&mut self, path: &Path) {
        match Script::read(path) {
            Ok(text) => self.replace(Document {
                generated: false,
                title: path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                text,
                path: Some(path.to_owned()),
            }),
            Err(err) => {
                self.apply = false;
                self.note = Err(format!("{err:#}"));
            }
        }
    }

    pub fn prepare_on_open(&mut self) {
        self.prepare = self.apply;
    }

    pub fn working(&self) -> bool {
        self.playback.as_ref().is_some_and(|p| p.progress.is_some())
    }

    pub fn reload(&mut self) {
        self.playing = false;
        self.prepare = false;
        self.apply = true;
    }

    fn replace(&mut self, doc: Document) {
        self.playing = false;
        if self.doc.text != self.saved {
            self.replace = Some(doc);
        } else {
            self.load(doc);
        }
    }

    fn load(&mut self, doc: Document) {
        self.number = 0;
        self.saved = if doc.generated {
            String::new()
        } else {
            doc.text.clone()
        };
        self.pages = source::Pages::new(&doc.text);
        self.doc = doc;
        self.reload();
    }

    fn compile(&mut self, ctx: &egui::Context, state: &RenderState, art: &Art) {
        self.apply = false;
        self.playing = false;
        self.playback = None;
        match Script::compile_with_art(&self.doc.text, art, &self.library) {
            Ok(script) => {
                let film = Arc::new(script);
                self.number = self.number.min(film.length - 1);
                let worker = Worker::new(
                    ctx.clone(),
                    state.clone(),
                    art.clone(),
                    self.doc.text.clone(),
                    film.clone(),
                );
                self.playback = Some(Playback {
                    film,
                    worker,
                    shown: None,
                    busy: false,
                    after_frame: None,
                    movie: None,
                    prepared: false,
                    progress: None,
                });
                self.note = Ok(String::new());
            }
            Err(e) => self.note = Err(format!("{e:#}")),
        }
    }

    fn save(&mut self, path: &Path) -> Result<()> {
        ensure!(
            path.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("shot")),
            "Choose a .shot file"
        );
        capacity::source_size(self.doc.text.len())?;
        let mut file = tempfile::NamedTempFile::new_in(path.parent().context("Select a folder")?)?;
        file.write_all(self.doc.text.as_bytes())?;
        file.flush()?;
        if let Some(original) = &self.doc.path
            && (path == original || same_file::is_same_file(path, original).unwrap_or(false))
        {
            ensure!(
                Script::read(original)? == self.saved,
                "Script changed on disk. Save under a new name or reload from disk."
            );
        }
        file.persist(path)?;
        self.doc.path = Some(path.to_owned());
        self.saved = self.doc.text.clone();
        self.doc.title = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        Ok(())
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let Some(p) = &mut self.playback else {
            return;
        };
        while p.busy {
            let reply = match p.worker.replies.try_recv() {
                Ok(r) => r,
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(80));
                    break;
                }
                Err(TryRecvError::Disconnected) => {
                    Reply::Failed("Renderer stopped. Apply to restart.".into())
                }
            };
            match reply {
                Reply::Progress(n, total) => {
                    p.progress = Some((n, total));
                    continue;
                }
                Reply::Still(still) => {
                    let [w, h] = [still.image.width() as usize, still.image.height() as usize];
                    let image =
                        egui::ColorImage::from_rgba_unmultiplied([w, h], still.image.as_raw());
                    let texture = if let Some((_, mut old, ..)) = p.shown.take() {
                        old.set(image, egui::TextureOptions::LINEAR);
                        old
                    } else {
                        ctx.load_texture("Film preview", image, egui::TextureOptions::LINEAR)
                    };
                    p.shown = Some((still.number, texture, still.camera, still.digest));
                    if let Some(job) = p.after_frame.take() {
                        if p.worker.send.send(job).is_ok() {
                            continue;
                        } else {
                            self.playback = None;
                            self.note = Err("Renderer stopped. Apply to restart.".into());
                            return;
                        }
                    }
                }
                Reply::Prepared => {
                    p.prepared = true;
                    self.note = Ok("Preview ready. Press Play or Space.".into());
                }
                Reply::Done(msg) => self.note = Ok(msg),
                Reply::Failed(e) => {
                    self.playing = false;
                    self.note = Err(e);
                    if p.progress.is_none() || p.after_frame.is_some() {
                        self.playback = None;
                        return;
                    }
                }
            }
            p.progress = None;
            p.movie = None;
            p.busy = false;
        }
    }

    fn request(&mut self, request: Request) {
        let Some(p) = &mut self.playback else {
            return;
        };
        let frame = matches!(request, Request::Frame(_));
        if p.progress.is_some() || (frame && p.busy) {
            return;
        }
        if !frame {
            self.playing = false;
            self.prepare = false;
            self.due = 0.;
            self.note = Ok(String::new());
            p.movie = match &request {
                Request::Movie(dest) => {
                    self.note = Ok(format!("Exporting to {}", dest.path.display()));
                    Some(
                        dest.path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned(),
                    )
                }
                _ => None,
            };
            p.progress = Some((0, 0));
            if p.busy {
                p.after_frame = Some(request);
                return;
            }
        }
        p.worker.cancel.store(false, Ordering::Relaxed);
        if p.worker.send.send(request).is_ok() {
            p.busy = true;
        } else {
            self.playback = None;
            self.note = Err("Renderer stopped. Apply to restart.".into());
        }
    }

    fn advance(&mut self, ctx: &egui::Context) {
        let Some(p) = &self.playback else {
            return;
        };
        if p.busy {
            return;
        }
        if p.shown.as_ref().is_none_or(|s| s.0 != self.number) {
            self.request(Request::Frame(self.number));
        } else if std::mem::take(&mut self.prepare) {
            self.request(Request::Prepare);
        } else if self.playing {
            let now = ctx.input(|i| i.time);
            if now >= self.due {
                self.number = (self.number + 1) % p.film.length;
                // Anchor playback to the clock while always presenting every
                // frame. Never speed up to catch up after a slow render.
                let interval = 1. / f64::from(p.film.fps);
                self.due = if self.due == 0. || now - self.due > interval {
                    now + interval
                } else {
                    self.due + interval
                };
                self.request(Request::Frame(self.number));
            } else {
                ctx.request_repaint_after(Duration::from_secs_f64(self.due - now));
            }
        } else {
            self.due = 0.;
        }
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        state: &RenderState,
        art: &Art,
        pack_path: Option<&Path>,
        pack_message: Option<&Result<String, String>>,
    ) -> Tab {
        self.poll(ctx);
        let working = self.working();
        if self.changes.is_none()
            && !working
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::Enter))
        {
            self.reload();
        }
        let panel = egui::Frame::new().fill(PANEL).inner_margin(12);
        let tab = egui::TopBottomPanel::top("script controls")
            .frame(panel)
            .show(ctx, |ui| {
                let tab = self.toolbar(ui, pack_path, art.skins.is_some());
                // The top panel clips to its previous height when the controls
                // wrap. Lay out the new row before presenting the resized frame.
                if ui.min_rect().bottom() > ui.clip_rect().bottom() {
                    ctx.request_discard("Studio toolbar wrapped");
                }
                tab
            })
            .inner;
        if tab != Tab::Scripts {
            self.playing = false;
            return tab;
        }
        // F5 may prepare a newer generation during export. Keep the
        // original worker and its frozen pages until that job completes.
        if self.apply && !self.working() {
            self.compile(ctx, state, art);
        }
        egui::TopBottomPanel::bottom("script status")
            .frame(panel)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if let Some(path) = pack_path {
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        ui.colored_label(MINT, format!("{name}  ·  F5 reload"));
                        ui.separator();
                    }
                    match pack_message {
                        Some(Err(err)) => {
                            ui.colored_label(Color32::LIGHT_RED, err);
                        }
                        Some(Ok(msg)) if !msg.is_empty() && pack_path.is_none() => {
                            ui.colored_label(MINT, msg);
                        }
                        _ => {}
                    }
                    match &self.note {
                        Ok(msg) if msg.is_empty() => {
                            ui.colored_label(
                                SOFT,
                                "Ctrl/Cmd + Enter to apply    ·    Space to play    ·    Arrow keys to step",
                            );
                        }
                        Ok(msg) => {
                            ui.colored_label(MINT, msg);
                        }
                        Err(e) => {
                            ui.colored_label(Color32::LIGHT_RED, e);
                        }
                    }
                });
            });
        let width = ctx.screen_rect().width();
        egui::SidePanel::left("script text")
            .width_range(300.0..=(width - 440.).max(300.))
            .default_width((width * 0.43).max(300.))
            .resizable(true)
            .frame(panel.fill(INK))
            .show(ctx, |ui| self.source(ui, self.working()));
        egui::CentralPanel::default()
            .frame(panel)
            .show(ctx, |ui| self.monitor(ui));
        self.pack_changes(ctx);
        if self.replace.is_some() {
            let mut discard = false;
            let mut keep = false;
            let r = egui::Modal::new("replace draft".into()).show(ctx, |ui| {
                ui.heading("Replace unsaved script?");
                ui.label("Open the selected script and discard these edits?");
                ui.horizontal(|ui| {
                    keep = ui.button("Keep editing").clicked();
                    discard = ui.button("Discard and open").clicked();
                });
            });
            if discard {
                let doc = self.replace.take().unwrap();
                self.load(doc);
            } else if keep || r.should_close() {
                self.replace = None;
            }
        }
        if self.help {
            egui::Window::new("Writing a shot")
                .open(&mut self.help)
                .resizable(true)
                .default_width(470.)
                .show(ctx, |ui| {
                    ui.label("Choose New or Workshop. Edit the source, apply it, then check all frames.");
                    ui.label("Each shot starts with a fresh seeded world at local frame zero.");
                    ui.monospace(STARTER);
                    ui.label("Pack changes… adds an instant cut or a swipe to the current shot. The new look fills the frame after the chosen duration.");
                    ui.monospace("at 12 pack current left 24");
                    ui.label("Set the camera eye, aim and vertical FOV in degrees. Choose cut, linear or smooth on the destination key.");
                    ui.label("Player poses use feet, yaw and pitch in radians. Use ID:meta for items and block names or #state for edits.");
                    ui.label("See docs/shot-scripting.md for all commands.");
                });
        }
        self.advance(ctx);
        Tab::Scripts
    }
}
