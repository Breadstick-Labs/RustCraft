//! Choose a terrain atlas for both the catalog and the script editor.
//! Studio only writes a new template. It never overwrites the loaded pack.
use super::*;
use anyhow::{Result, ensure};

pub(super) enum Action {
    Open(PathBuf),
    Original,
    Template(PathBuf),
    Reload,
}

pub(super) fn menu(ui: &mut egui::Ui, custom: bool) -> Option<Action> {
    let mut action = None;
    ui.menu_button("Terrain", |ui| {
        if ui.button("Open PNG…").clicked() {
            ui.close_menu();
            action = dialog().pick_file().map(Action::Open);
        }
        if ui
            .button("Save original PNG…")
            .on_hover_text("Start a new terrain pack from RustCraft's original art")
            .clicked()
        {
            ui.close_menu();
            action = dialog()
                .set_file_name("terrain.png")
                .save_file()
                .map(Action::Template);
        }
        ui.add_enabled_ui(custom, |ui| {
            if ui.button("Reload  ·  F5").clicked() {
                ui.close_menu();
                action = Some(Action::Reload);
            }
            if ui.button("Use original").clicked() {
                ui.close_menu();
                action = Some(Action::Original);
            }
        });
    });
    action
}

fn dialog() -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter("Terrain • 256 × 384 PNG", &["png"])
}

pub(super) fn template(path: &Path) -> Result<()> {
    ensure!(
        path.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("png")),
        "Choose a .png file"
    );
    let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    textures::original().write_to(&mut file, image::ImageFormat::Png)?;
    file.persist_noclobber(path).map_err(|e| e.error)?;
    Ok(())
}

#[test]
fn a_texture_template_is_editable_and_never_replaces_an_existing_file() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("wood.png");
    template(&path)?;
    assert_eq!(textures::load_png(&path)?, textures::original());
    std::fs::write(&path, b"work in progress")?;
    assert!(template(&path).is_err());
    assert_eq!(std::fs::read(&path)?, b"work in progress");
    assert!(template(&temp.path().join("textures.jpg")).is_err());
    Ok(())
}
