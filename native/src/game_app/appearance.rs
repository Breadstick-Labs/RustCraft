//! Keep the profile, preview, GPU textures and multiplayer skin in sync.
use super::Desktop;
use crate::{preferences::Preferences, renderer::TerrainGpu, skin::Wardrobe};
use eframe::{egui, egui_wgpu::RenderState};
use std::path::Path;

fn install_atlas(
    ctx: &egui::Context,
    root: &Path,
    prefs: &mut Preferences,
    error: &mut String,
) -> image::RgbaImage {
    let pixels = crate::textures::load(root, &prefs.texture_pack).unwrap_or_else(|err| {
        *error = err.to_string();
        prefs.texture_pack.clear();
        crate::textures::original()
    });
    crate::item_art::install(ctx, &pixels);
    pixels
}

pub(super) fn install(
    ctx: &egui::Context,
    root: &Path,
    prefs: &mut Preferences,
    renderer: &RenderState,
    smoke: bool,
) -> (Wardrobe, String) {
    let mut error = String::new();
    let pixels = install_atlas(ctx, root, prefs, &mut error);
    let gpu = TerrainGpu::new(renderer, &pixels);
    let skin = crate::skin::load(root, &prefs.skin).unwrap_or_else(|err| {
        prefs.skin.clear();
        error = err.to_string();
        crate::skin::ranger()
    });
    let mut wardrobe = Wardrobe::new(ctx, skin);
    if smoke && std::env::var("RUSTCRAFT_PREVIEW_SCENE").as_deref() == Ok("wardrobe") {
        wardrobe.show(root);
    }
    gpu.upload_skin(&renderer.queue, 0, wardrobe.pixels.as_raw());
    gpu.upload_skin(&renderer.queue, 1, crate::skin::ranger().as_raw());

    renderer.renderer.write().callback_resources.insert(gpu);
    (wardrobe, error)
}

impl Desktop {
    fn save_preferences(&mut self) {
        if let Err(error) = self.prefs.save(&self.root) {
            self.error = error.to_string();
        }
    }

    pub(super) fn character_panel(&mut self, ctx: &egui::Context) {
        if !self.wardrobe.panel(ctx, &self.root, &mut self.prefs.skin) {
            return;
        }
        self.renderer
            .renderer
            .read()
            .callback_resources
            .get::<TerrainGpu>()
            .expect("GPU initialized")
            .upload_skin(&self.renderer.queue, 0, self.wardrobe.pixels.as_raw());
        self.online.skin = if self.prefs.skin.is_empty() {
            vec![]
        } else {
            self.wardrobe.pixels.as_raw().clone()
        };

        self.save_preferences();
    }

    pub(super) fn settings_panel(&mut self, ctx: &egui::Context) {
        if !self.prefs.panel(ctx, &self.root) {
            return;
        }
        self.settings_open = false;
        self.prefs.apply_scale(ctx, false);
        let pixels = install_atlas(ctx, &self.root, &mut self.prefs, &mut self.error);
        if let Some(gpu) = self
            .renderer
            .renderer
            .read()
            .callback_resources
            .get::<TerrainGpu>()
        {
            crate::textures::upload(&self.renderer.queue, &gpu.atlas, &pixels);
        }

        self.save_preferences();
    }
}
