//! Player statistics and achievement notifications.
use super::Desktop;
use eframe::egui::{self, Color32};
use rustcraft_survival::progress::{GOALS, Goal};
use web_time::Instant;

#[derive(Default)]
pub(super) struct Journal {
    pub open: bool,
    pub seen_goals: u32,
    pub seen_recipes: usize,
    pub(super) stats_page: bool,
}

impl Desktop {
    pub(super) fn check_goals(&mut self) {
        let learned = self.explorer.journal.learned_recipes();
        if learned > self.journal.seen_recipes {
            self.feedback = Some((Instant::now(), "New recipes in the recipe guide".into()));
        }
        self.journal.seen_recipes = learned;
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
        super::dialog(ctx, "Player journal", 470., |ui| {
            if super::pad_ui::navigation(ctx).section != 0 {
                self.journal.stats_page = !self.journal.stats_page;
            }
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.journal.stats_page, false, "Achievements");
                ui.selectable_value(&mut self.journal.stats_page, true, "Statistics");
                if ui.button("Done").clicked() {
                    self.journal.open = false;
                }
            });
            ui.separator();
            let j = &self.explorer.journal;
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
                        format!("Completed · {}", g.title())
                    } else if g == Goal::Diet {
                        let (eaten, total) = j.diet_count();
                        format!("{} · {eaten}/{total}", g.title())
                    } else {
                        g.title().into()
                    };
                    let color = if done {
                        Color32::LIGHT_GREEN
                    } else if accessible {
                        super::theme::PAPER
                    } else {
                        super::HINT
                    };
                    let achievement = ui.colored_label(color, label);
                    super::tooltip::show(&achievement, || {
                        if g == Goal::Diet {
                            if done {
                                return "All foods tried · 100 XP".into();
                            }
                            let names = j
                                .missing_foods()
                                .filter_map(rustcraft_survival::item)
                                .map(|i| i.name)
                                .collect::<Vec<_>>();
                            return format!("Still to try · {}", names.join(", "));
                        }
                        g.parent()
                            .map_or("Starting achievement", Goal::title)
                            .to_owned()
                    });
                }
            }
        });
    }
}
