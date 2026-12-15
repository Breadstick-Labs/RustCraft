//! Local world lifecycle. Only one snapshot can be in flight at a time.
use web_time::{Duration, Instant};

use super::{Desktop, Menu};
use crate::slots::Slot;
use eframe::egui;
use rustcraft_survival::progress::Mode;
use rustcraft_voxel::{World, seed_from_text};
use std::io;
#[cfg(not(target_arch = "wasm32"))]
use std::thread::JoinHandle;

pub(super) struct NewWorld {
    pub name: String,
    pub seed: String,
    pub mode: Mode,
    pub structures: bool,
}

impl Default for NewWorld {
    fn default() -> Self {
        Self {
            name: "New world".into(),
            seed: String::new(),
            mode: Mode::default(),
            structures: true,
        }
    }
}

pub(super) struct Saves {
    pub dirty: bool,
    pub leaving: bool,
    last_start: Instant,
    #[cfg(target_arch = "wasm32")]
    worker: Option<io::Result<()>>,
    #[cfg(not(target_arch = "wasm32"))]
    worker: Option<JoinHandle<io::Result<()>>>,
}

impl Default for Saves {
    fn default() -> Self {
        Self {
            dirty: false,
            leaving: false,
            last_start: Instant::now(),
            worker: None,
        }
    }
}

impl Saves {
    pub fn due(&self) -> bool {
        self.dirty && self.last_start.elapsed() > Duration::from_secs(5)
    }

    fn finish(&mut self) -> io::Result<()> {
        let Some(worker) = self.worker.take() else {
            return Ok(());
        };
        #[cfg(target_arch = "wasm32")]
        let result = worker;
        #[cfg(not(target_arch = "wasm32"))]
        let result = worker
            .join()
            .unwrap_or_else(|_| Err(io::Error::other("Save worker stopped")));
        if result.is_err() {
            self.dirty = true;
            self.leaving = false;
        }
        result
    }
}

impl Desktop {
    pub(super) fn enter(&mut self, ctx: &egui::Context, result: io::Result<(Slot, World)>) {
        let (slot, mut world) = match result {
            Ok(loaded) => loaded,
            Err(error) => {
                self.error = error.to_string();
                return;
            }
        };
        self.player = slot.info.player;
        self.life = slot.info.life.clone();
        self.explorer = slot.info.explorer.clone();
        let recovered = self
            .life
            .machines
            .recover_pushed_player(&mut world, &mut self.player);
        if recovered {
            self.explorer.reset_fall();
        }
        self.encounter = self.life.encounter.view(self.player.feet);
        self.journal.seen_goals = self.explorer.journal.bits();
        self.confirm_delete = false;
        self.input.reset_commands();
        self.slot = Some(slot);
        self.world = world;
        self.reset_scene();
        self.menu = Menu::Loading;
        self.tick = 0;
        self.elapsed = 0.;
        self.last = Instant::now();
        self.saves.last_start = Instant::now();
        self.saves.dirty = recovered;
        self.error.clear();
        self.capture(ctx, false);
    }

    pub(super) fn create(&mut self, ctx: &egui::Context) {
        let seed = if self.new_world.seed.trim().is_empty() {
            uuid::Uuid::new_v4().as_u128() as u64
        } else {
            seed_from_text(self.new_world.seed.trim())
        };
        let name = if self.new_world.name.trim().is_empty() {
            "New world"
        } else {
            self.new_world.name.trim()
        };
        #[cfg(target_arch = "wasm32")]
        let folder = crate::slots::profile_folder(&self.root);
        #[cfg(not(target_arch = "wasm32"))]
        let folder = match crate::slots::save_folder(&self.root, self.folder.as_deref()) {
            Ok(folder) => folder,
            Err(error) => {
                self.error = error.to_string();
                return;
            }
        };
        self.enter(
            ctx,
            Slot::create_with_rules(
                &folder,
                name.to_owned(),
                seed,
                self.new_world.mode,
                self.new_world.structures,
            ),
        );
    }

    pub(super) fn update_slot(&mut self) {
        if let Some(slot) = &mut self.slot {
            slot.info.player = self.player;
            slot.info.life = self.life.clone();
            slot.info.explorer = self.explorer.clone();
        }
    }

    pub(super) fn save(&mut self) {
        if self.saves.worker.is_some() {
            return;
        }
        self.update_slot();
        if let Some(slot) = self.slot.as_ref() {
            let save = slot.snapshot(&self.world);
            #[cfg(target_arch = "wasm32")]
            let worker = save.write();
            #[cfg(not(target_arch = "wasm32"))]
            let worker = std::thread::spawn(move || save.write());
            self.saves.worker = Some(worker);
        }
        self.saves.last_start = Instant::now();
        self.saves.dirty = false;
    }

    pub(super) fn finish_save(&mut self) -> bool {
        match self.saves.finish() {
            Ok(()) => true,
            Err(error) => {
                self.error = format!("Could not save: {error}");
                false
            }
        }
    }

    // A second snapshot may be needed if play continued during an earlier save.
    pub(super) fn poll_save(&mut self, ctx: &egui::Context) {
        #[cfg(target_arch = "wasm32")]
        if let Some(message) = crate::web::storage_error() {
            self.saves.worker = None;
            self.saves.dirty = true;
            self.saves.leaving = false;
            if self.slot.is_some() && self.menu != Menu::Fallen {
                self.pause(ctx);
            }
            self.error = message;
            return;
        }
        #[cfg(target_arch = "wasm32")]
        if crate::web::saving() {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        let ready = self.saves.worker.is_some();
        #[cfg(not(target_arch = "wasm32"))]
        let ready = self.saves.worker.as_ref().is_some_and(|j| j.is_finished());
        if ready && !self.finish_save() {
            self.pause(ctx);
            return;
        }
        if self.saves.leaving && self.saves.worker.is_none() {
            if self.saves.dirty {
                self.save();
            } else {
                self.saves.leaving = false;
                self.slot = None;
                self.menu = Menu::Title;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finishing_a_snapshot_does_not_clear_newer_edits() {
        let mut saves = Saves {
            dirty: true,
            leaving: true,
            worker: Some(std::thread::spawn(|| Ok(()))),
            ..Default::default()
        };
        saves.finish().unwrap();
        assert!(saves.worker.is_none());
        assert!(saves.dirty && saves.leaving);
    }

    #[test]
    fn write_error_keeps_the_world_open_for_a_retry() {
        let mut saves = Saves {
            leaving: true,
            worker: Some(std::thread::spawn(|| Err(io::Error::other("disk full")))),
            ..Default::default()
        };
        assert_eq!(saves.finish().unwrap_err().to_string(), "disk full");
        assert!(saves.worker.is_none());
        assert!(saves.dirty && !saves.leaving);
    }
}
