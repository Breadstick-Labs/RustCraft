//! Player statistics and achievement notifications.
use super::Desktop;
use eframe::egui::{self, Color32};
use rustcraft_survival::progress::{GOALS, Goal};
use web_time::Instant;

#[derive(Default)]
pub(super) struct Journal {
    pub open: bool,
    pub seen_goals: u32,
    stats_page: bool,
}

impl Desktop {
    pub(super) fn check_goals(&mut self) {
        let earned = self.explorer.journal.bits();
        let new = earned & !self.journal.seen_goals;
        if new != 0
            && let Some(g) = GOALS
                .iter()
                .rev()
                .find(|g| new & (1u32 << (**g as u8)) != 0)
        {
            self.feedback = Some((
                Instant::now(),
                format!("Achievement unlocked · {}", g.title()),
            ));
        }
        self.journal.seen_goals = earned;
    }

    pub(super) fn journal_window(&mut self, ctx: &egui::Context) {
        egui::Window::new("Player journal")
            .anchor(egui::Align2::CENTER_CENTER, [0., 0.])
            .open(&mut self.journal.open)
            .default_width(470.)
            .max_height(ctx.screen_rect().height() * 0.8)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.journal.stats_page, false, "Achievements");
                    ui.selectable_value(&mut self.journal.stats_page, true, "Statistics");
                });
                let j = &self.explorer.journal;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if self.journal.stats_page {
                        ui.label(format!("Time played   {:.1} min", j.ticks as f64 / 1200.));
                        ui.label(format!(
                            "Distance travelled   {:.1} m",
                            j.travel_cm as f64 / 100.
                        ));
                        ui.label(format!(
                            "Jumps   {}   ·   Defeated creatures   {}   ·   Deaths   {}",
                            j.jumps, j.kills, j.deaths
                        ));
                        for (category, counts) in
                            [("Mined", &j.mined), ("Crafted", &j.made), ("Used", &j.used)]
                        {
                            ui.collapsing(category, |ui| {
                                for (id, count) in counts {
                                    ui.label(format!(
                                        "{}   {count}",
                                        rustcraft_survival::item(*id).map_or("Block", |i| i.name)
                                    ));
                                }
                            });
                        }
                    } else {
                        for &g in GOALS {
                            let done = j.has(g);
                            let accessible = g.parent().is_none_or(|p| j.has(p));
                            let label = if done {
                                format!("✓  {}", g.title())
                            } else {
                                g.title().into()
                            };
                            let color = if done {
                                Color32::LIGHT_GREEN
                            } else if accessible {
                                Color32::WHITE
                            } else {
                                Color32::GRAY
                            };
                            let achievement = ui.colored_label(color, label);
                            super::tooltip::show(&achievement, || {
                                g.parent()
                                    .map_or("Starting achievement", Goal::title)
                                    .to_owned()
                            });
                        }
                    }
                });
            });
    }
}
