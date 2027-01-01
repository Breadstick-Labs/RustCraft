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
    pub cheats: Option<bool>,
    pub structures: bool,
    pub void: bool,
}

impl Default for NewWorld {
    fn default() -> Self {
        Self {
            name: "New world".into(),
            seed: String::new(),
            mode: Mode::default(),
            cheats: None,
            structures: true,
            void: false,
        }
    }
}

pub(super) struct Saves {
    pub dirty: bool,
    // No play, admission or autosave until IndexedDB acknowledges commit.
    #[cfg(target_arch = "wasm32")]
    pub(super) opening: Option<Box<(Slot, World)>>,
    pub leaving: bool,
    write_error: Option<String>,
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
            #[cfg(target_arch = "wasm32")]
            opening: None,
            leaving: false,
            write_error: None,
            last_start: Instant::now(),
            worker: None,
        }
    }
}

impl Saves {
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn can_retry(&self) -> bool {
        self.worker.is_none() && self.write_error.is_some()
    }
    pub fn due(&self) -> bool {
        self.dirty && self.last_start.elapsed() > Duration::from_secs(5)
    }

    pub(super) fn paused_dirty(&self, menu: Menu, local: bool) -> bool {
        self.dirty && local && menu == Menu::Paused
    }

    #[cfg(any(test, target_arch = "wasm32"))]
    pub(super) fn protect_tab(&self, menu: Menu, local: bool) -> bool {
        self.paused_dirty(menu, local) || local && self.write_error.is_some()
    }

    fn saved(&mut self, notice: &mut String) {
        // Keep unrelated messages, such as a separate export failure.
        if self.write_error.take().as_ref() == Some(notice) {
            notice.clear();
        }
    }

    // A pause can arrive while an older snapshot is writing. Retry only on
    // successful completion, never every paused frame after a write failure.
    fn needs_snapshot(&self, finished: bool, menu: Menu, local: bool) -> bool {
        self.worker.is_none()
            && (self.leaving && self.dirty || finished && self.paused_dirty(menu, local))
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
        let (mut slot, mut world) = match result {
            Ok(loaded) => loaded,
            Err(error) => {
                self.error = error.to_string();
                return;
            }
        };
        #[cfg(target_arch = "wasm32")]
        if crate::web::saving() || crate::web::problem() {
            self.saves.opening = Some(Box::new((slot, world)));
            ctx.request_repaint();
            return;
        }
        self.chat.clear();
        self.player = slot.info.player;
        self.life = slot.info.life.clone();
        self.explorer = slot.info.explorer.clone();
        let recovered = self
            .life
            .recover_rider(&mut world, &mut self.player, &mut self.explorer);
        self.embedded = match slot.attach(
            &mut world,
            &mut self.life,
            &mut self.player,
            &mut self.explorer,
        ) {
            Ok(driver) => Some(driver),
            Err(error) => {
                self.error = error.to_string();
                return;
            }
        };
        self.encounter = self
            .life
            .encounter_view(&world, self.player.feet, &self.explorer);
        self.journal = super::journal::Journal::start(self.explorer.journal.completed());
        self.journal.seen_recipes = self.explorer.journal.learned_recipes();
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
        self.saves.write_error = None;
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
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(trace) = &mut self.trace {
            trace.opening_slot();
        }
        self.enter(
            ctx,
            Slot::create_with_profile(
                &folder,
                name.to_owned(),
                seed,
                self.new_world.mode,
                if self.new_world.void {
                    rustcraft_voxel::Generator::Void
                } else if self.new_world.structures {
                    rustcraft_voxel::Generator::CURRENT
                } else {
                    rustcraft_voxel::Generator::WILDERNESS
                },
                self.new_world
                    .cheats
                    .unwrap_or(self.new_world.mode == Mode::Creative),
            ),
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn update_slot(&mut self) {
        if let Some(slot) = &mut self.slot {
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(driver) = &self.embedded
                && let Some(shared) = &mut slot.info.sharing
            {
                driver.checkpoint_guests(&mut shared.guests);
            }
            slot.info.player = self.player;
            slot.info.life = self.life.clone();
            slot.info.explorer = self.explorer.clone();
        }
    }

    // Only a real departure ends a rest. Autosaves can run while lying down.
    pub(super) fn finish_local_rest(&mut self) {
        if self.slot.is_some() && self.explorer.interaction.resting() {
            self.life.leave_bed(&mut self.world, &mut self.explorer);
            self.saves.dirty = true;
        }
    }

    pub(super) fn save(&mut self) {
        if self.saves.worker.is_some() {
            return;
        }
        if let Some(slot) = self.slot.as_ref() {
            let save = slot.live_snapshot(
                &self.world,
                self.player,
                &self.life,
                &self.explorer,
                self.embedded.as_deref(),
            );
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
        if self.saves.worker.is_none() {
            return true;
        }
        match self.saves.finish() {
            Ok(()) => {
                self.saves.saved(&mut self.error);
                true
            }
            Err(error) => {
                self.error = format!("Could not save: {error}");
                self.saves.write_error = Some(self.error.clone());
                false
            }
        }
    }

    // A second snapshot may be needed if play continued during an earlier save.
    pub(super) fn poll_save(&mut self, ctx: &egui::Context) {
        #[cfg(target_arch = "wasm32")]
        if let Some(message) = crate::web::storage_error() {
            if self.tools.pending {
                self.tools.pending = false;
                self.tools.message.clear();
            }
            self.saves.opening = None;
            self.saves.worker = None;
            self.saves.dirty = true;
            self.saves.leaving = false;
            if self.slot.is_some() && self.menu != Menu::Fallen {
                self.pause(ctx);
            }
            if self.slot.is_some() {
                self.saves.write_error = Some(message.clone());
            }
            self.error = message;
            return;
        }
        #[cfg(target_arch = "wasm32")]
        if crate::web::saving() {
            ctx.request_repaint_after(Duration::from_millis(32));
            return;
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(opening) = self.saves.opening.take() {
            self.enter(ctx, Ok(*opening));
            return;
        }
        #[cfg(target_arch = "wasm32")]
        let ready = self.saves.worker.is_some();
        #[cfg(not(target_arch = "wasm32"))]
        let ready = self.saves.worker.as_ref().is_some_and(|j| j.is_finished());
        if ready && !self.finish_save() {
            #[cfg(not(target_arch = "wasm32"))]
            self.detach_guests();
            self.pause(ctx);
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.sharing() {
            return;
        }
        if self
            .saves
            .needs_snapshot(ready, self.menu, self.slot.is_some())
        {
            self.save();
        } else if self.saves.leaving && self.saves.worker.is_none() {
            self.saves.leaving = false;
            self.chat.clear();
            self.slot = None;
            self.embedded = None;
            self.menu = Menu::Title;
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
    fn failed_local_saves_stay_protected_until_retry_and_clear_only_their_own_error() {
        let mut notice = String::from("No space");
        let mut saves = Saves {
            write_error: Some(notice.clone()),
            ..Default::default()
        };
        assert!(saves.protect_tab(Menu::Play, true));
        assert!(!saves.protect_tab(Menu::Paused, false));
        saves.saved(&mut notice);
        assert!(notice.is_empty());
        assert!(!saves.protect_tab(Menu::Paused, true));
        saves.write_error = Some("No space".into());
        notice.push_str("Invalid folder");
        saves.saved(&mut notice);
        assert_eq!(notice, "Invalid folder");
    }

    #[test]
    fn pause_during_autosave_flushes_only_new_local_changes() -> io::Result<()> {
        use rustcraft_survival::{Stack, life::Station};

        let dir = tempfile::tempdir()?;
        let (mut slot, world) = Slot::create(dir.path(), "Pause".into(), 66)?;
        let path = crate::slots::list(dir.path())?[0].0.clone();
        slot.info.explorer.pack.items.belt[0] = Some(Stack::one(17));
        let old = slot.snapshot(&world);
        let mut saves = Saves {
            worker: Some(std::thread::spawn(move || old.write())),
            ..Default::default()
        };
        let actor = &mut slot.info.explorer;
        actor.station = Station::Pack;
        actor.pack.cursor = actor.pack.items.belt[0].take();
        for _ in 0..3 {
            actor.journal.jumps += 1;
            saves.dirty = true;
            assert!(saves.paused_dirty(Menu::Paused, true));
            assert!(!saves.needs_snapshot(false, Menu::Paused, true));
        }
        saves.finish()?;
        assert!(!saves.needs_snapshot(true, Menu::Play, true));
        assert!(!saves.needs_snapshot(true, Menu::Paused, false));
        assert!(!saves.paused_dirty(Menu::Paused, false));
        if saves.needs_snapshot(true, Menu::Paused, true) {
            slot.save(&world)?;
            saves.dirty = false;
        }
        assert!(!saves.paused_dirty(Menu::Paused, true));
        assert!(!saves.needs_snapshot(true, Menu::Paused, true));
        drop(slot);
        let actor = Slot::open(path)?.0.info.explorer;
        assert_eq!(actor.journal.jumps, 3);
        assert_eq!(actor.pack.items.belt[0], None);
        assert_eq!(actor.pack.cursor, Some(Stack::one(17)));
        Ok(())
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
        assert!(saves.paused_dirty(Menu::Paused, true));
        assert!(!saves.needs_snapshot(false, Menu::Paused, true));
    }
}
