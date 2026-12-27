//! Keep the profile, preview, GPU textures and multiplayer skin in sync.
use super::Desktop;
use crate::textures::{Art, Look};
use crate::{preferences::Preferences, renderer::TerrainGpu, skin::Wardrobe};
use eframe::{egui, egui_wgpu::RenderState};
use std::path::Path;

pub(super) type Ready = (Art, Option<crate::textures::TerrainUpdate>);

// Keep the successfully published preference pair with the GPU. A
// failed desktop repaint rolls back just these two settings.
struct Installed {
    look: Look,
    terrain: String,
    problem: String,
}

impl Installed {
    fn new(prefs: &Preferences, problem: String) -> Self {
        Self {
            look: prefs.look,
            terrain: prefs.texture_pack.clone(),
            problem,
        }
    }

    fn rollback(&mut self, prefs: &mut Preferences, message: &str) {
        self.problem = format!("Kept the previous look. {message}");
        prefs.look = self.look;
        prefs.texture_pack.clone_from(&self.terrain);
    }
}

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

fn startup_art(root: &Path, prefs: &mut Preferences) -> (Art, String) {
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
            // The terrain failed before any local skins could be read.
            // Retry those independently against the built-in terrain.
            return prepare(root, prefs).unwrap_or_else(|_| Art::builtin(prefs.look));
        }
        Art::builtin(prefs.look)
    });
    (art, error)
}

pub(super) fn install(
    ctx: &egui::Context,
    root: &Path,
    prefs: &mut Preferences,
    renderer: &RenderState,
    smoke: bool,
) -> (Wardrobe, String) {
    let (art, mut error) = startup_art(root, prefs);
    crate::item_art::install(ctx, &art.terrain);
    renderer
        .renderer
        .write()
        .callback_resources
        .insert(Installed::new(prefs, error.clone()));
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
        self.start_repaint(ctx);
        #[cfg(target_arch = "wasm32")]
        self.publish_art(ctx, prepare(&self.root, &self.prefs).map(|art| (art, None)));
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn start_repaint(&mut self, ctx: &egui::Context) {
        let root = self.root.clone();
        let prefs = self.prefs.clone();
        let before = self
            .renderer
            .renderer
            .read()
            .callback_resources
            .get::<TerrainGpu>()
            .expect("installed art")
            .terrain_snapshot();
        let job = move || {
            let art = prepare(&root, &prefs)?;
            let update = crate::textures::TerrainUpdate::changed(&before, &art.terrain);
            Ok((art, update))
        };
        if let Err(err) = self.refresh.start(job) {
            self.publish_art(ctx, Err(err));
        } else {
            ctx.request_repaint();
        }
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

    fn publish_art(&mut self, ctx: &egui::Context, ready: Result<Ready, String>) {
        match ready {
            Ok((art, update)) => {
                let mut renderer = self.renderer.renderer.write();
                if let Some(gpu) = renderer.callback_resources.get_mut::<TerrainGpu>() {
                    let terrain_changed =
                        gpu.apply_edit(&self.renderer.queue, &art, update.as_ref());
                    let previous = renderer
                        .callback_resources
                        .insert(Installed::new(&self.prefs, String::new()));
                    // A retry only retires its own message. Save or connection
                    // errors can arrive while the painter is still loading.
                    if let Some(last) = previous.filter(|art| !art.problem.is_empty()) {
                        if last.problem == self.error {
                            self.error.clear();
                        }
                        if self
                            .feedback
                            .as_ref()
                            .is_some_and(|(_, msg)| *msg == last.problem)
                        {
                            self.feedback = None;
                        }
                    }
                    drop(renderer);
                    if terrain_changed {
                        if let Some(update) = update {
                            update.icons.install(ctx);
                        } else {
                            crate::item_art::install(ctx, &art.terrain);
                        }
                    }
                }
            }
            Err(e) => {
                let mut renderer = self.renderer.renderer.write();
                let last = renderer
                    .callback_resources
                    .get_mut::<Installed>()
                    .expect("installed art");
                last.rollback(&mut self.prefs, &e);
                self.error.clone_from(&last.problem);
                if self.menu == super::Menu::Play {
                    self.feedback = Some((web_time::Instant::now(), self.error.clone()));
                }
            }
        }

        self.save_preferences();
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn game_repaints_are_per_look_and_startup_keeps_the_valid_layer() {
    use image::{Rgba, RgbaImage};
    use std::{fs, sync::Arc};
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("texturepacks")).unwrap();
    let terrain = root.join("texturepacks/field.png");
    let field = Rgba([92, 16, 213, 255]);
    RgbaImage::from_pixel(256, 384, field)
        .save(&terrain)
        .unwrap();
    let mut prefs = Preferences::load(root);
    prefs.texture_pack = "field.png".into();
    for look in Look::ALL {
        prefs.look = look;
        let folder = root.join("mobpacks").join(look.name().to_ascii_lowercase());
        fs::create_dir_all(&folder).unwrap();
        let cow = crate::textures::mob::catalog(look == Look::Storybook)
            .skin("Cow")
            .unwrap();
        let file = folder.join("Cow.png");
        let paint = |value| {
            RgbaImage::from_pixel(cow.size.0, cow.size.1, Rgba([value, 0, 0, 255]))
                .save(&file)
                .unwrap()
        };
        let at = (cow.origin[0], cow.origin[1]);
        paint(90u8);
        let first = prepare(root, &prefs).unwrap();
        paint(127);
        let second = prepare(root, &prefs).unwrap();
        assert_eq!((first.mobs[at][0], second.mobs[at][0]), (90, 127));
        assert_eq!(second.terrain[(0, 0)], field);
        assert!(second.skins.as_deref() == Some(folder.as_path()));

        fs::write(&file, b"still saving").unwrap();
        assert!(prepare(root, &prefs).is_err());
        let (safe, error) = startup_art(root, &mut prefs);
        assert!(error.contains("Cow.png"));
        assert!(Arc::ptr_eq(&safe.mobs, &Art::builtin(look).mobs));
        assert_eq!(safe.terrain[(0, 0)], field);
        paint(190);
        prefs.texture_pack = "missing.png".into();
        let (safe, error) = startup_art(root, &mut prefs);
        assert!(!error.is_empty());
        assert_eq!(safe.mobs[at][0], 190);
        assert!(safe.terrain == look.terrain());
        assert!(prefs.texture_pack.is_empty());
        prefs.texture_pack = "field.png".into();
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn failed_skin_edit_rolls_back_only_the_last_published_look_and_terrain() {
    let dir = tempfile::tempdir().unwrap();
    let mut prefs = Preferences::load(dir.path());
    prefs.look = Look::Storybook;
    prefs.texture_pack = "first.png".into();
    let mut last = Installed::new(&prefs, String::new());
    prefs.look = Look::Classic;
    prefs.texture_pack = "next.png".into();
    prefs.music = 0.24;
    last.rollback(&mut prefs, "Cow.mask.png is incomplete");
    assert_eq!(prefs.look, Look::Storybook);
    assert_eq!(prefs.texture_pack, "first.png");
    assert_eq!(prefs.music, 0.24);
    assert!(last.problem.contains("Cow.mask.png"));
}
