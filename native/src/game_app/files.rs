//! Native world selection and Save As. Keep the original session live until
//! the destination and every visited dimension have been committed.
use super::{Desktop, Menu, primary, theme::action};
use crate::{folders::chooser, slots};
use eframe::egui;
use std::{io, path::PathBuf};

pub(super) struct SaveAs {
    name: String,
    folder: Option<PathBuf>,
    pending: Option<slots::CopyPlan>,
}

impl Desktop {
    pub(super) fn open_worlds(&mut self) {
        self.folder.clone_from(&self.prefs.open_folder);
        self.menu = Menu::Load;
        self.refresh_worlds();
    }

    pub(super) fn refresh_worlds(&mut self) {
        self.rename = None;
        self.error.clear();
        self.available.clear();
        let result = match &self.folder {
            Some(folder) => slots::list_folder(folder),
            None => slots::list(&self.root),
        };
        match result {
            Ok(worlds) => self.available = worlds,
            Err(e) => {
                self.error = format!("Cannot open this folder. Browse for another location. {e}")
            }
        }
    }

    pub(super) fn open_folder_menu(&mut self, ui: &mut egui::Ui) {
        crate::game_app::heading(ui, "Open world");
        if chooser(ui, &self.root, &mut self.folder, "Open worlds from") {
            self.refresh_worlds();
        }
    }

    pub(super) fn folder_actions(&mut self, ui: &mut egui::Ui) {
        if ui.button("Refresh").clicked() {
            self.refresh_worlds();
        }
        if self.folder != self.prefs.save_folder
            && self.prefs.save_folder.is_some()
            && ui.button("Save As folder").clicked()
        {
            self.folder.clone_from(&self.prefs.save_folder);
            self.refresh_worlds();
        }
    }

    pub(super) fn begin_save_as(&mut self) {
        if let Some(slot) = &self.slot {
            self.error.clear();
            self.save_as = Some(SaveAs {
                name: format!("{} copy", slot.info.name),
                folder: self.prefs.save_folder.clone(),
                pending: None,
            });
        }
    }

    pub(super) fn cancel_copy(&mut self) {
        if let Some(copy) = &mut self.save_as
            && copy.pending.take().is_none()
        {
            self.save_as = None;
        }
        self.error.clear();
    }

    pub(super) fn save_as_menu(&mut self, ui: &mut egui::Ui) {
        let copy = self.save_as.as_mut().unwrap();
        let replacing = copy.pending.as_ref().and_then(slots::CopyPlan::replacement);
        if let Some((path, summary)) = replacing {
            crate::game_app::heading(ui, "Replace world?");
            ui.label(format!("“{}” · {}", summary.name, summary.details));
            ui.label(path.display().to_string());
            ui.label("This replaces its player, terrain and all saved dimensions. This cannot be undone.");
        } else {
            crate::game_app::heading(ui, "Save As");
            ui.label("World name");
            ui.add(egui::TextEdit::singleline(&mut copy.name).desired_width(f32::INFINITY));
            if chooser(ui, &self.root, &mut copy.folder, "Save a copy in") {
                self.error.clear();
            }
            ui.colored_label(
                crate::game_app::HINT,
                "Continue playing in the copy. Future saves go to this folder.",
            );
        }
        let label = if replacing.is_some() {
            "Replace world"
        } else {
            "Save copy"
        };
        ui.columns(2, |cols| {
            if action(&mut cols[0], "Cancel") {
                self.cancel_copy();
            } else if primary(&mut cols[1], label) {
                self.error.clear();
                if let Err(e) = self.confirm_copy() {
                    self.error = format!("Could not save a copy. {e}");
                }
            }
        });
    }

    fn confirm_copy(&mut self) -> io::Result<()> {
        let copy = self.save_as.as_mut().unwrap();
        let plan = if let Some(confirmed) = copy.pending.take() {
            confirmed
        } else {
            let folder = slots::save_folder(&self.root, copy.folder.as_deref())?;
            let plan = self.slot.as_ref().unwrap().plan_copy(&folder, &copy.name)?;
            if plan.replacement().is_some() {
                copy.pending = Some(plan);
                return Ok(());
            }
            plan
        };
        // A failed autosave (e.g. a disconnected drive) must not prevent rescue.
        self.finish_save();
        self.update_slot();
        let slot = self.slot.as_mut().unwrap();
        slot.save_as(&self.world, plan)?;
        self.folder = self.save_as.take().unwrap().folder;
        self.error.clear();
        self.saves.dirty = false;
        self.feedback = Some((
            web_time::Instant::now(),
            format!("Saved “{}”", slot.info.name),
        ));
        Ok(())
    }
}
