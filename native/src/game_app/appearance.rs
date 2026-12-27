//! Keep the profile, preview, GPU textures and multiplayer skin in sync.
use super::Desktop;
use crate::textures::{Art, Look};
use crate::{preferences::Preferences, renderer::TerrainGpu, skin::Wardrobe};
use eframe::{egui, egui_wgpu::RenderState};
use std::path::Path;

// Keep the successfully published preference pair with the GPU. A
// failed desktop repaint rolls back just these two settings.
struct Installed(Look, String);

fn prepare(root: &Path, prefs: &Preferences) -> Result<Art, String> {
    let art = if prefs.texture_pack.is_empty() {
        Art::builtin(prefs.look)
    } else {
        Art::with_terrain(
            prefs.look,
            crate::textures::load(root, &prefs.texture_pack).map_err(|e| e.to_string())?,
        )
    };
    #[cfg(not(target_arch = "wasm32"))]
    {
        let dir = root
            .join("mobpacks")
            .join(prefs.look.name().to_ascii_lowercase());
        match std::fs::symlink_metadata(&dir) {
            Ok(_) => return art.with_skins(Some(dir)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(art)
}

pub(super) fn install(
    ctx: &egui::Context,
    root: &Path,
    prefs: &mut Preferences,
    renderer: &RenderState,
    smoke: bool,
) -> (Wardrobe, String) {
    let mut error = String::new();
    let art = prepare(root, prefs).unwrap_or_else(|e| {
        error = e;
        // There is no preceding GPU generation on startup. A malformed
        // mob override must not displace a working terrain PNG.
        if !prefs.texture_pack.is_empty() {
            if let Ok(terrain) = crate::textures::load(root, &prefs.texture_pack) {
                return Art::with_terrain(prefs.look, terrain);
            }
            prefs.texture_pack.clear();
        }
        Art::builtin(prefs.look)
    });
    crate::item_art::install(ctx, &art.terrain);
    renderer
        .renderer
        .write()
        .callback_resources
        .insert(Installed(prefs.look, prefs.texture_pack.clone()));
    let gpu = TerrainGpu::new(renderer, &art);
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
    pub(super) fn save_preferences(&mut self) {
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
        let private = self.menu == super::Menu::Paused && !self.online.playing;
        #[cfg(not(target_arch = "wasm32"))]
        let private = private && !self.sharing();
        let mut cheats = self
            .slot
            .as_ref()
            .filter(|_| private)
            .map(|slot| slot.info.allow_cheats());
        let closed = self.prefs.panel(ctx, &self.root, cheats.as_mut());
        if let (Some(enabled), Some(slot)) = (cheats, &mut self.slot)
            && enabled != slot.info.allow_cheats()
        {
            slot.info.cheats = Some(enabled);
            self.saves.dirty = true;
            self.save();
        }
        if !closed {
            return;
        }
        self.settings_open = false;
        self.prefs.apply_scale(ctx, false);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let root = self.root.clone();
            let prefs = self.prefs.clone();
            if let Err(err) = self.refresh.start(move || prepare(&root, &prefs)) {
                self.publish_art(ctx, Err(err));
            } else {
                ctx.request_repaint();
            }
        }
        #[cfg(target_arch = "wasm32")]
        self.publish_art(ctx, prepare(&self.root, &self.prefs));
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn poll_art(&mut self, ctx: &egui::Context) {
        // A second open panel may still be editing the next look. Its close
        // will supersede the pending generation before it can be installed.
        if self.settings_open {
            return;
        }
        if let Some(ready) = self.refresh.poll() {
            self.publish_art(ctx, ready);
        }
        if self.refresh.pending() {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
    }

    fn publish_art(&mut self, ctx: &egui::Context, ready: Result<Art, String>) {
        match ready {
            Ok(art) => {
                crate::item_art::install(ctx, &art.terrain);
                let mut renderer = self.renderer.renderer.write();
                if let Some(gpu) = renderer.callback_resources.get_mut::<TerrainGpu>() {
                    gpu.apply_art(&self.renderer.queue, &art);
                    renderer
                        .callback_resources
                        .insert(Installed(self.prefs.look, self.prefs.texture_pack.clone()));
                }
            }
            Err(e) => {
                self.error = format!("Kept the previous look. {e}");
                if let Some(last) = self
                    .renderer
                    .renderer
                    .read()
                    .callback_resources
                    .get::<Installed>()
                {
                    self.prefs.look = last.0;
                    self.prefs.texture_pack.clone_from(&last.1);
                }
            }
        }

        self.save_preferences();
    }
}
