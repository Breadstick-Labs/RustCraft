//! Opening for play is automatic. These offline actions let players defer,
//! inspect costs and recover a fresh copy without entering a session.
use super::{Desktop, heading, theme::action};
use crate::slots::{self, Slot};
use eframe::egui;
use std::path::PathBuf;

#[cfg(not(target_arch = "wasm32"))]
mod disk;

#[derive(Default)]
pub(super) struct Tools {
    pub(super) visible: bool,
    pub(super) message: String,
    backups: Vec<(PathBuf, String)>,
    #[cfg(target_arch = "wasm32")]
    pub(super) pending: bool,
    #[cfg(target_arch = "wasm32")]
    download: bool,
    #[cfg(not(target_arch = "wasm32"))]
    running: Option<disk::Operation>,
}

impl Desktop {
    pub(super) fn escape_world_tools(&mut self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if self.tools.running.is_some() {
            return true;
        }
        #[cfg(target_arch = "wasm32")]
        if self.saves.opening.is_some() || self.tools.pending {
            return true;
        }
        if self.tools.visible {
            self.tools = Tools::default();
            self.error.clear();
            return true;
        }
        false
    }

    fn worlds_folder(&self) -> PathBuf {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(folder) = &self.folder {
            return folder.clone();
        }
        slots::profile_folder(&self.root)
    }

    fn refresh_recovery(&mut self) {
        match Slot::backups(&self.worlds_folder()) {
            Ok(items) => self.tools.backups = items,
            Err(e) => self.error = e.to_string(),
        }
    }

    pub(super) fn show_tools(&mut self) {
        self.error.clear();
        self.tools = Tools {
            visible: true,
            ..Default::default()
        };
        self.refresh_recovery();
    }

    pub(super) fn world_tools(&mut self, ui: &mut egui::Ui) {
        heading(ui, "World tools");
        #[cfg(target_arch = "wasm32")]
        {
            if let Err(e) = Slot::restore_ready(self.tools.download) {
                self.error = e.to_string();
                self.tools.pending = false;
            }
            if crate::web::saving() {
                ui.label("Checking world storage. Keep this tab open…");
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(32));
                return;
            }
            if self.tools.pending && !crate::web::problem() {
                self.tools.pending = false;
                self.tools.message = if self.tools.download {
                    "Download requested. Check your downloads for the original archive."
                } else {
                    "Storage confirmed. Your original recovery copy is safe."
                }
                .into();
                self.refresh_recovery();
                match slots::list(&self.root) {
                    Ok(entries) => self.available = entries,
                    Err(e) => self.error = e.to_string(),
                }
            }
        }
        if action(ui, "Back to worlds") {
            self.tools = Tools::default();
            self.error.clear();
            return;
        }
        ui.label("Opening an older world saves a recovery copy before play. A dry run checks the conversion without saving. Go back to defer.");
        #[cfg(not(target_arch = "wasm32"))]
        ui.label(
            egui::RichText::new(
                "Copies stay in RustCraft Recovery beside your worlds. Keep this folder private.",
            )
            .size(14.),
        );
        #[cfg(target_arch = "wasm32")]
        ui.label(
            egui::RichText::new("Clearing site data removes recovery copies. Export first.")
                .size(14.),
        );
        if !self.tools.message.is_empty() {
            ui.label(&self.tools.message);
        }
        let mut request = None;
        for (path, world) in &self.available {
            ui.separator();
            ui.strong(&world.name);
            ui.horizontal_wrapped(|ui| {
                for (label, op) in [
                    ("Inspect", "inspect"),
                    ("Dry run", "dry-run"),
                    ("Verify", "verify"),
                    ("Upgrade", "upgrade"),
                ] {
                    if ui.button(label).clicked() {
                        request = Some((op, path.clone()));
                    }
                }
            });
        }
        if !self.tools.backups.is_empty() {
            ui.separator();
            ui.strong("Recovery copies");
            ui.label("Restore adds a separate world. It excludes any later play and leaves your current world intact.");
            for (path, name) in &self.tools.backups {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Restore copy").clicked() {
                        request = Some(("restore", path.clone()));
                    }
                    #[cfg(target_arch = "wasm32")]
                    if ui.button("Download original").clicked() {
                        request = Some(("download", path.clone()));
                    }
                    ui.label(name);
                });
            }
        }
        if let Some((operation, path)) = request {
            let folder = self.worlds_folder();
            let destination =
                (operation == "restore").then(|| folder.join(uuid::Uuid::new_v4().to_string()));
            self.error.clear();
            #[cfg(not(target_arch = "wasm32"))]
            self.begin_world_operation(ui.ctx(), operation, path, destination);
            #[cfg(target_arch = "wasm32")]
            match Slot::maintain(operation, &path, destination.as_deref()) {
                Ok(message) => {
                    self.tools.message = message;
                    self.tools.download = operation == "download";
                    self.tools.pending = crate::web::saving();
                }
                Err(e) => {
                    self.tools.message.clear();
                    self.error = format!("{e:#}");
                }
            }
        }
    }
}
