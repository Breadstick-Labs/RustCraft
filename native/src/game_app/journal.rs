//! Player statistics and achievement notifications.
mod badge;

use super::Desktop;
use crate::audio::JournalCue;
use eframe::egui::{self, Color32};
use rustcraft_survival::progress::{AchievementKind, Completed, GOALS, Goal, Progress};
use std::{collections::VecDeque, time::Duration};
use web_time::Instant;

#[derive(Default)]
pub(super) struct Journal {
    pub open: bool,
    pub seen_recipes: usize,
    pub(super) stats_page: bool,
    remaining_only: bool,
    paths: bool,
    from_play: bool,
    seen: Completed,
    pending: VecDeque<Notice>,
    visible: usize,
    recipe_elapsed: Option<Duration>,
    recipe_visible: bool,
    last_visible: Option<Instant>,
}

struct Notice {
    goal: Goal,
    label: String,
    elapsed: Duration,
    shown: bool,
}

impl Journal {
    pub(super) fn open_from_play(&mut self) {
        self.open = true;
        self.stats_page = false;
        self.from_play = true;
    }

    pub(super) fn shortcut_pressed(
        &self,
        ctx: &egui::Context,
        prefs: &crate::preferences::Preferences,
    ) -> bool {
        use crate::preferences::{Binding, Button};
        self.open
            && !super::pad_ui::navigation(ctx).active
            && ctx.input(|input| {
                !super::input::lost_focus(input)
                    && input
                        .events
                        .iter()
                        .filter_map(Button::edge)
                        .any(|(button, pressed)| {
                            pressed && prefs.action(button) == Some(Binding::Achievements)
                        })
            })
    }

    fn close(&mut self) -> bool {
        self.open = false;
        std::mem::take(&mut self.from_play)
    }

    /// Capture the save or server welcome before the first playable tick.
    pub(super) fn start(seen: Completed) -> Self {
        Self {
            seen,
            ..Self::default()
        }
    }

    pub(super) fn observe(&mut self, progress: &Progress) {
        self.observe_each(progress, |_| {});
    }

    pub(super) fn observe_local(
        &mut self,
        actor: &rustcraft_survival::life::Explorer,
        mut chat: Option<&mut super::chat::Chat>,
    ) {
        self.observe_each(&actor.journal, |goal| {
            if let Some(chat) = &mut chat
                && actor.public_achievements().has(goal)
                && let Some(line) = goal.announcement("Owner")
            {
                chat.receive(&[line]);
            }
        });
    }

    fn observe_each(&mut self, progress: &Progress, mut earned: impl FnMut(Goal)) {
        let learned = progress.learned_recipes();
        if learned > self.seen_recipes {
            // One discovery banner shares spare slots with the journal.
            // A burst of lessons must never delay the first award.
            self.recipe_elapsed = Some(Duration::ZERO);
            self.recipe_visible = false;
            self.seen_recipes = learned;
        }
        let now = progress.completed();
        let Some(old) = progress.notice_baseline(self.seen) else {
            return;
        };
        if old != self.seen {
            self.pending
                .retain(|notice| !progress.notice_reset_since(notice.goal, self.seen));
            self.visible = 0;
            self.seen = old;
        }
        if old != now {
            self.seen = old.union(now);
            for g in now.since(old).filter(|g| g.show_toast()) {
                earned(g);
                self.pending.push_back(Notice {
                    goal: g,
                    label: format!("{} · {}", g.kind().notice(), g.title()),
                    elapsed: Duration::ZERO,
                    shown: false,
                });
            }
        }
    }

    /// Pause the display clock while a menu, hidden HUD or another notice
    /// owns the screen. Keep every queued notice until it has had its turn.
    pub(super) fn update_notices(
        &mut self,
        slots: usize,
        now: Instant,
        lifetime: Duration,
    ) -> Option<JournalCue> {
        if slots == 0 {
            self.visible = 0;
            self.recipe_visible = false;
            self.last_visible = None;
            return None;
        }
        let mut cue = None;
        // Charge only notices that were actually on screen last frame.
        // A batch can have different ages, especially after a resize.
        if let Some(previous) = self.last_visible.replace(now) {
            let elapsed = now.saturating_duration_since(previous);
            for notice in self.pending.iter_mut().take(self.visible) {
                notice.elapsed += elapsed;
            }
            if self.recipe_visible
                && let Some(age) = &mut self.recipe_elapsed
            {
                *age += elapsed;
                if *age >= lifetime {
                    self.recipe_elapsed = None;
                }
            }
            while self.pending.front().is_some_and(|n| n.elapsed >= lifetime) {
                self.pending.pop_front();
                cue = Some(JournalCue::Hide);
            }
        }
        self.visible = slots.min(self.pending.len());
        self.recipe_visible = self.visible < slots && self.recipe_elapsed.is_some();
        // Sound only on first display, even when the HUD is hidden and
        // restored at the same instant. Prefer one challenge cue per batch.
        for notice in self.pending.iter_mut().take(self.visible) {
            if !notice.shown {
                notice.shown = true;
                if notice.goal.kind() == AchievementKind::Challenge {
                    cue = Some(JournalCue::Challenge);
                } else if cue != Some(JournalCue::Challenge) {
                    cue = Some(JournalCue::Show);
                }
            }
        }
        cue
    }

    pub(super) fn messages(&self) -> impl Iterator<Item = &str> {
        self.pending
            .iter()
            .take(self.visible)
            .map(|notice| notice.label.as_str())
            .chain(
                self.recipe_visible
                    .then_some("New recipes in the recipe guide"),
            )
    }

    /// Small touch notices share a narrow gap with the action prompt.
    /// Only full size award rows have room for their journal icon.
    pub(super) fn message_row(
        &self,
        ui: &mut egui::Ui,
        index: usize,
        label: egui::RichText,
        compact: bool,
    ) {
        if !compact && index < self.visible && ui.available_width() >= 260. {
            ui.horizontal_top(|ui| {
                badge::show(ui, self.pending[index].goal, true);
                ui.add(egui::Label::new(label).wrap());
            });
        } else {
            ui.label(label);
        }
    }
}

fn goal_row(ui: &mut egui::Ui, j: &Progress, g: Goal, section: &str) -> egui::Rect {
    ui.horizontal_top(|ui| {
        let badge = badge::show(ui, g, j.has(g));
        super::tooltip::show(&badge, || {
            let kind = match g.kind() {
                AchievementKind::Task => "Task",
                AchievementKind::Goal => "Goal",
                AchievementKind::Challenge => "Challenge",
            };
            format!("{kind} · {section}")
        });
        ui.vertical(|ui| goal_text(ui, j, g, section));
        badge.rect
    })
    .inner
}

fn goal_text(ui: &mut egui::Ui, j: &Progress, g: Goal, section: &str) {
    let done = j.has(g);
    let color = if done {
        Color32::LIGHT_GREEN
    } else {
        super::theme::PAPER
    };
    let mut label = if done {
        format!("Completed · {}", g.title())
    } else {
        g.title().to_owned()
    };
    if !done && g.required() > 1 {
        label.push_str(&format!(" · {}/{}", j.count(g), g.required()));
    }
    if !done && matches!(g, Goal::UneasyAlliance | Goal::StriderLava) {
        label.push_str(" · Use a Creative spawn egg");
    }
    if g.xp() != 0 {
        label.push_str(&format!(" · {} XP", g.xp()));
    }
    if !done && g.required() > 1 {
        // CollapsingHeader forces single-line text. Let the title, progress
        // and reward wrap as a single clickable control on narrow displays.
        let id = ui.make_persistent_id(("checklist", g.key()));
        let state =
            egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
        let mut clicked = false;
        let mut header = state.show_header(ui, |ui| {
            clicked = ui
                .add(
                    egui::Button::new(egui::RichText::new(label).color(color))
                        .frame(false)
                        .wrap(),
                )
                .clicked();
        });
        if clicked {
            header.toggle();
        }
        header.body(|ui| {
            let names = j.remaining(g).collect::<Vec<_>>().join(", ");
            ui.label(format!("Remaining · {names}"));
        });
        return;
    }
    let result = ui.colored_label(color, label);
    super::tooltip::show(&result, || {
        g.path_parent()
            .filter(|p| !p.secret() || j.has(*p))
            .map_or_else(
                || section.to_owned(),
                |p| format!("Related · {}", p.title()),
            )
    });
}

impl Desktop {
    pub(super) fn journal_window(&mut self, ctx: &egui::Context) {
        self.journal.window(ctx, &self.explorer.journal);
        if !self.journal.open {
            self.close_journal(ctx);
        }
    }

    pub(super) fn close_journal(&mut self, ctx: &egui::Context) {
        if self.journal.close() && self.menu == super::Menu::Paused && !self.saves.leaving {
            self.resume(ctx);
        }
    }
}

impl Journal {
    fn window(&mut self, ctx: &egui::Context, j: &Progress) {
        super::theme::dialog_frame(ctx, "Player journal", 470., |ui| {
            if super::pad_ui::navigation(ctx).section != 0 {
                self.stats_page = !self.stats_page;
            }
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.stats_page, false, "Achievements");
                ui.selectable_value(&mut self.stats_page, true, "Statistics");
                if ui.button("Done").clicked() {
                    self.open = false;
                }
            });
            ui.separator();
            if !self.stats_page {
                let complete = GOALS.iter().filter(|&&g| j.has(g)).count();
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{complete} of {} completed", GOALS.len()));
                    ui.checkbox(&mut self.remaining_only, "Hide completed");
                    ui.checkbox(&mut self.paths, "Paths").on_hover_text(
                        "Group related goals into branches. You can earn them in any order.",
                    );
                });
            }
            egui::ScrollArea::vertical()
                .id_salt(("journal", self.stats_page, self.remaining_only, self.paths))
                .max_height(ui.available_height().max(40.))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    if self.stats_page {
                        Self::statistics(ui, j);
                    } else {
                        self.goals(ui, j);
                    }
                    super::pad_ui::scroll(ui);
                });
        });
    }

    fn statistics(ui: &mut egui::Ui, j: &Progress) {
        ui.label(format!("Time played   {:.1} min", j.ticks as f64 / 1200.));
        ui.label(format!(
            "Distance travelled   {:.1} m",
            j.travel_cm as f64 / 100.
        ));
        ui.label(format!(
            "Jumps   {}   ·   Defeated creatures   {}   ·   Deaths   {}",
            j.jumps, j.kills, j.deaths
        ));
        for (category, counts) in [("Mined", &j.mined), ("Crafted", &j.made), ("Used", &j.used)] {
            ui.collapsing(category, |ui| {
                for (id, count) in counts {
                    ui.label(format!(
                        "{}   {count}",
                        rustcraft_survival::item(*id).map_or("Block", |i| i.name)
                    ));
                }
            });
        }
    }

    fn section(&self, goal: Goal) -> &'static str {
        if self.paths {
            path_section(goal)
        } else {
            goal.section()
        }
    }

    fn goals(&self, ui: &mut egui::Ui, j: &Progress) {
        for section in Goal::SECTIONS {
            let goals = GOALS
                .iter()
                .copied()
                .filter(|&g| self.section(g) == section);
            let total = goals.clone().count();
            let done = goals.filter(|&g| j.has(g)).count();
            if total == 0 || (self.remaining_only && done == total) {
                continue;
            }
            egui::CollapsingHeader::new(format!("{section}   {done}/{total}"))
                .id_salt(("journal", self.paths, section))
                .default_open(section == Goal::SECTIONS[0])
                .show(ui, |ui| self.section_rows(ui, j, section));
        }
    }

    fn section_rows(&self, ui: &mut egui::Ui, j: &Progress, section: &str) {
        let goals = || {
            GOALS
                .iter()
                .copied()
                .filter(|&g| self.section(g) == section)
        };
        let secret = |g: Goal| g.secret() && !j.has(g);
        let visible = goals().filter(|&g| !secret(g) && (!self.remaining_only || !j.has(g)));
        if self.paths {
            // The arrival belongs to the main story. Name it at the start
            // of its dimension branch without adding a second completion.
            if let Some(entry) = [Goal::Nether, Goal::End]
                .into_iter()
                .find(|g| g.section() == section)
                && !(self.remaining_only && j.has(entry))
            {
                ui.label(format!(
                    "Related · {} ({})",
                    entry.title(),
                    path_section(entry)
                ));
            }
            let rows = branches(&visible.collect::<Vec<_>>());
            ui.scope(|ui| {
                // Leave room for eight levels and a wrapping caption on phones.
                ui.spacing_mut().indent = if ui.available_width() < 330. {
                    14.
                } else {
                    20.
                };
                ui.visuals_mut().indent_has_left_vline = false;
                draw_branch(ui, j, &rows, None);
            });
        } else {
            for g in visible {
                goal_row(ui, j, g, section);
            }
        }
        let secrets = || goals().filter(|&g| secret(g));
        let count = secrets().count();
        if count > 0 {
            let title = if count == 1 {
                "1 secret".to_owned()
            } else {
                format!("{count} secrets")
            };
            egui::CollapsingHeader::new(title)
                .id_salt(("secrets", section))
                .show(ui, |ui| {
                    for g in secrets() {
                        goal_row(ui, j, g, section);
                    }
                });
        }
    }
}

// The ordinary list groups by subject. Paths keeps the full chain together
// even when, for example, the iron pick is filed under Equipment. An
// arrival opens its dimension branch as well as continuing the main story.
fn path_section(mut goal: Goal) -> &'static str {
    while let Some(parent) = goal.path_parent() {
        if matches!(parent, Goal::Nether | Goal::End) && goal.section() == parent.section() {
            return parent.section();
        }
        goal = parent;
    }
    goal.section()
}

// Rows already belong to the same branch. Skip hidden parents without
// disclosing a secret or dropping any of the remaining children.
fn branches(visible: &[Goal]) -> Vec<(Goal, Option<Goal>)> {
    visible
        .iter()
        .map(|&goal| {
            let parent = std::iter::successors(goal.path_parent(), |p| p.path_parent())
                .find(|p| visible.contains(p));
            (goal, parent)
        })
        .collect()
}

fn draw_branch(
    ui: &mut egui::Ui,
    j: &Progress,
    rows: &[(Goal, Option<Goal>)],
    parent: Option<(Goal, egui::Pos2)>,
) {
    let (parent, mut from) = parent.unzip();
    for &(goal, _) in rows.iter().filter(|(_, p)| *p == parent) {
        let icon = goal_row(ui, j, goal, path_section(goal));
        if let Some(start) = from {
            let end = icon.left_center();
            let elbow = egui::pos2(start.x, end.y);
            let edge = egui::Stroke::new(2_f32, Color32::from_gray(110));
            ui.painter().line_segment([start, elbow], edge);
            ui.painter().line_segment([elbow, end], edge);
            from = Some(elbow);
        }
        if rows.iter().any(|(_, p)| *p == Some(goal)) {
            ui.indent(goal.key(), |ui| {
                draw_branch(ui, j, rows, Some((goal, icon.center_bottom())))
            });
        }
    }
}

#[cfg(test)]
mod tests;
