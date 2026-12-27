//! Keep the menu responsive even when the recovery copy is on slow storage.
use super::{Desktop, Slot, Tools, egui, heading};
use rustcraft_net::recovery::Phase;
use rustcraft_voxel::World;
use std::{
    path::PathBuf,
    sync::mpsc,
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

enum Completed {
    Opened(Box<(Slot, World)>),
    Report(String),
}

pub(super) struct Operation {
    started: Instant,
    message: &'static str,
    phases: mpsc::Receiver<Phase>,
    worker: JoinHandle<anyhow::Result<Completed>>,
}

impl Operation {
    fn finish(self) -> anyhow::Result<Completed> {
        self.worker.join().map_err(|_| {
            anyhow::anyhow!("World operation interrupted. Verify the checkpoint before retrying.")
        })?
    }
}

impl Tools {
    pub(in crate::game_app) fn finish_disk_operation(&mut self) {
        if let Some(job) = self.running.take()
            && let Err(error) = job.finish()
        {
            eprintln!("{error:#}");
        }
    }
}

impl Desktop {
    pub(in crate::game_app) fn begin_world_operation(
        &mut self,
        ctx: &egui::Context,
        operation: &'static str,
        path: PathBuf,
        destination: Option<PathBuf>,
    ) {
        let (progress, phases) = mpsc::channel();
        let report = move |phase| {
            let _ = progress.send(phase);
        };
        let worker = thread::Builder::new()
            .name("world tools".into())
            .spawn(move || {
                if operation == "open" {
                    let loaded = Slot::open_with_progress(path, report)?;
                    return Ok(Completed::Opened(Box::new(loaded)));
                }
                Slot::maintain_with_progress(operation, &path, destination.as_deref(), report)
                    .map(Completed::Report)
            });
        self.tools.message.clear();
        self.error.clear();
        match worker {
            Ok(worker) => {
                self.tools.running = Some(Operation {
                    worker,
                    phases,
                    started: Instant::now(),
                    message: match operation {
                        "restore" => "Verifying and restoring a separate copy…",
                        "dry-run" => "Checking the proposed upgrade in memory…",
                        _ => "Checking the saved world and its dimensions…",
                    },
                });
                ctx.request_repaint();
            }
            Err(e) => self.error = format!("Could not start world operation. {e}"),
        }
    }

    pub(in crate::game_app) fn poll_world_operation(&mut self, ui: &mut egui::Ui) -> bool {
        let Some(job) = &mut self.tools.running else {
            return false;
        };
        if job.worker.is_finished() {
            let completed = self.tools.running.take().unwrap().finish();
            match completed {
                Ok(Completed::Opened(loaded)) => self.enter(ui.ctx(), Ok(*loaded)),
                Ok(Completed::Report(message)) => {
                    self.tools.message = message;
                    self.refresh_worlds();
                    self.refresh_recovery();
                }
                Err(error) => self.error = format!("{error:#}"),
            }
            ui.ctx().request_repaint();
            return true;
        }
        for phase in job.phases.try_iter() {
            job.message = match phase {
                Phase::Copy => "Saving an independent recovery copy…",
                Phase::Recovered => "Recovery verified. Checking the new checkpoint…",
                Phase::Staged => "Confirming the original world is unchanged…",
                Phase::Ready => "Publishing the new checkpoint…",
                Phase::Published => "Finishing the save…",
            };
        }
        heading(ui, "World storage");
        ui.label(job.message);
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(format!(
                "{} s elapsed. Keep the game open.",
                job.started.elapsed().as_secs()
            ));
        });
        ui.ctx().request_repaint_after(Duration::from_millis(50));
        true
    }
}
