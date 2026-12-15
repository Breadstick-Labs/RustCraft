//! A selection in Open or Save As lasts for that action. Only Settings
//! changes the defaults stored in this player's profile.
use crate::slots;
use eframe::egui;
use std::path::{Path, PathBuf};

pub fn chooser(ui: &mut egui::Ui, root: &Path, folder: &mut Option<PathBuf>, title: &str) -> bool {
    let profile = slots::profile_folder(root);
    let path = folder.as_ref().unwrap_or(&profile);
    let mut change = None;
    ui.horizontal(|ui| {
        if ui.button("Browse…").clicked() {
            let mut dialog = rfd::FileDialog::new().set_title(title);
            if let Some(start) = path.ancestors().find(|p| p.is_dir()) {
                dialog = dialog.set_directory(start);
            }
            if let Some(selected) = dialog.pick_folder() {
                // Selecting a single save should show it in its containing
                // collection, never nest another world inside that save.
                let collection = if selected.join("player.json").is_file() {
                    selected.parent().unwrap_or(&selected).to_path_buf()
                } else {
                    selected
                };
                change = Some((collection != profile).then_some(collection));
            }
        }
        if folder.is_some() && ui.button("Use profile").clicked() {
            change = Some(None);
        }
        let label = match folder.as_ref() {
            None => "Profile · voxel-worlds".into(),
            Some(path) => path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into_owned(),
        };
        ui.add(egui::Label::new(label).truncate())
            .on_hover_text(path.display().to_string());
    });
    if let Some(selected) = change {
        *folder = selected;
        true
    } else {
        false
    }
}
