//! Character picker. Keep file handling, built-in art and preview projection separate.
mod files;
mod outfits;
mod preview;

pub use files::load;
pub use outfits::ranger;

use eframe::egui::{self, TextureHandle};
use image::RgbaImage;
use outfits::STYLES;
use std::{io, path::Path};

pub struct Wardrobe {
    pub texture: TextureHandle,
    pub pixels: RgbaImage,
    pub open: bool,
    portraits: Option<[TextureHandle; STYLES.len()]>,
    files: Vec<String>,
    notice: String,
    yaw: f32,
}

impl Wardrobe {
    pub fn new(ctx: &egui::Context, pixels: RgbaImage) -> Self {
        let texture = ctx.load_texture(
            "Explorer",
            egui::ColorImage::from_rgba_unmultiplied([64, 64], pixels.as_raw()),
            egui::TextureOptions::NEAREST,
        );
        Self {
            pixels,
            texture,
            open: false,
            portraits: None,
            files: vec![],
            notice: String::new(),
            yaw: 0.36,
        }
    }

    pub fn show(&mut self, root: &Path) {
        self.open = true;

        if cfg!(target_arch = "wasm32") {
            return;
        }
        match files::installed(root) {
            Ok(files) => {
                self.files = files;
                self.notice.clear();
            }
            Err(error) => {
                self.files.clear();
                self.notice = error.to_string();
            }
        }
    }

    pub fn panel(&mut self, ctx: &egui::Context, root: &Path, name: &mut String) -> bool {
        let mut changed = false;
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.open = false;
        }
        crate::game_app::theme::dim(ctx);
        let screen = ctx.screen_rect().size();
        let width = (screen.x - 50.).clamp(260., 600.);
        let height = (screen.y - 150.).clamp(145., 300.);
        let preview = (width * 0.34).min(204.);
        egui::Area::new("character-picker".into())
            .movable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                crate::game_app::menu_frame().show(ui, |ui| {
                    ui.set_width(width);
                    crate::game_app::menu_style(ui);
                    crate::game_app::heading(ui, "Character");
                    ui.separator();
                    // The explorer stays visible as the player scrolls through a long skin list.
                    ui.horizontal_top(|ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(preview, height.min(270.)),
                            egui::Layout::top_down(egui::Align::Center),
                            |ui| self.preview(ui, height),
                        );
                        ui.vertical(|ui| {
                            ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
                            egui::ScrollArea::vertical()
                                .max_height(height)
                                .show(ui, |ui| {
                                    changed = self.choose(ui, root, name);
                                    crate::game_app::pad_ui::scroll(ui);
                                });
                        });
                    });
                    ui.separator();
                    ui.small("Other players see your selected skin in multiplayer.");
                    if crate::game_app::primary(ui, "Done") {
                        self.open = false;
                    }
                });
            });
        changed
    }

    fn choose(&mut self, ui: &mut egui::Ui, root: &Path, name: &mut String) -> bool {
        let folder = root.join("skins");
        let mut changed = false;
        let ctx = ui.ctx().clone();
        let mut pick = None;
        if let Some(path) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
        {
            match files::import(&folder, &path) {
                Ok(file) => {
                    self.show(root);
                    pick = Some(file);
                }
                Err(e) => self.notice = e.to_string(),
            }
        }
        let portraits = self.portraits.get_or_insert_with(|| {
            STYLES.map(|style| {
                let pixels = outfits::outfit(style.key);
                ctx.load_texture(
                    style.label,
                    egui::ColorImage::from_rgba_unmultiplied([64, 64], pixels.as_raw()),
                    egui::TextureOptions::NEAREST,
                )
            })
        });
        let size = egui::vec2(
            ui.available_width(),
            if ctx.screen_rect().height() < 480. {
                34.
            } else {
                48.
            },
        );
        for (style, face) in STYLES.iter().zip(portraits) {
            let icon = crate::game_app::theme::MenuIcon::Face(face.id());
            if crate::game_app::theme::entry(ui, size, style.label, Some(icon), name == style.key)
                .clicked()
            {
                pick = Some(style.key.to_owned());
            }
        }
        for file in &self.files {
            if crate::game_app::theme::entry(ui, size, file, None, name == file).clicked() {
                pick = Some(file.clone());
            }
        }
        if !cfg!(target_arch = "wasm32") {
            ui.separator();
            ui.label("Drop a 64×32 or 64×64 PNG here (up to 1 MiB).");
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("Copy path")
                    .on_hover_text(folder.display().to_string())
                    .clicked()
                {
                    ctx.copy_text(folder.display().to_string());
                    self.notice = "Copied the skins folder path.".into();
                }
                if ui.button("Refresh").clicked() {
                    self.show(root);
                    pick = Some(name.clone());
                }
                if ui.button("Export template").clicked() {
                    let (filename, result) = files::export(&folder, name);
                    self.show(root);
                    self.notice = match result {
                        Ok(()) => format!("Saved {filename} in your skins folder."),
                        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                            format!("{filename} already exists. Rename it to export again.")
                        }
                        Err(e) => e.to_string(),
                    };
                }
            });
        }
        if let Some(file) = pick {
            match load(root, &file) {
                Ok(pixels) => {
                    self.texture.set(
                        egui::ColorImage::from_rgba_unmultiplied([64, 64], pixels.as_raw()),
                        egui::TextureOptions::NEAREST,
                    );
                    self.pixels = pixels;
                    *name = file;
                    changed = true;
                    self.notice.clear();
                }
                Err(e) => self.notice = e.to_string(),
            }
        }
        if !self.notice.is_empty() {
            ui.label(&self.notice);
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use outfits::outfit;
    use std::fs;

    #[test]
    fn character_panel_imports_once_and_preserves_the_selection_on_error() {
        let root = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut wardrobe = Wardrobe::new(&ctx, ranger());
        wardrobe.show(root.path());
        let mut selected = String::new();
        let path = root.path().join("Coat.png");
        outfit("coast").save(&path).unwrap();
        let input = |path| egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(960., 540.),
            )),
            dropped_files: vec![egui::DroppedFile {
                path: Some(path),
                ..Default::default()
            }],
            ..Default::default()
        };
        let _ = ctx.run(input(path.clone()), |ctx| {
            wardrobe.panel(ctx, root.path(), &mut selected);
        });
        assert_eq!(selected, "Coat.png");
        assert_eq!(wardrobe.pixels, outfit("coast"));
        assert_eq!(fs::read_dir(root.path().join("skins")).unwrap().count(), 1);
        fs::write(&path, b"corrupt").unwrap();
        let _ = ctx.run(input(path), |ctx| {
            wardrobe.panel(ctx, root.path(), &mut selected);
        });
        assert!(!wardrobe.notice.is_empty());
        assert_eq!(selected, "Coat.png");
        assert_eq!(load(root.path(), &selected).unwrap(), outfit("coast"));
    }

    #[test]
    fn compact_picker_keeps_the_outfits_preview_and_done_visible() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        crate::game_app::theme::configure_theme(&ctx);
        let mut wardrobe = Wardrobe::new(&ctx, ranger());
        let mut selection = String::new();
        wardrobe.show(dir.path());
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(480., 340.));
        let mut draw = || {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ctx| {
                    assert!(!wardrobe.panel(ctx, dir.path(), &mut selection));
                },
            )
        };
        let _ = draw();
        let out = draw();
        for label in [
            "Turn around",
            "Lantern keeper",
            "Shore scout",
            "Orchard hand",
            "Other players see your selected skin in multiplayer.",
            "Done",
        ] {
            assert!(
                out.shapes.iter().any(|shape| {
                    let egui::Shape::Text(text) = &shape.shape else {
                        return false;
                    };
                    text.galley.text() == label
                        && shape
                            .clip_rect
                            .intersect(screen)
                            .contains_rect(text.visual_bounding_rect())
                }),
                "compact picker clipped {label}"
            );
        }
    }
}
