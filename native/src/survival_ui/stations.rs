//! The two input wells are real inventory slots. Only a guarded Finish
//! may leave the result well, even for a drag or a number-key swap.
use super::{
    Command, Explorer, ItemSet, Slot, Stack, Station, grid_button_named, side, sweep, tooltip,
};
use crate::item_art::banners::cloth;
use eframe::egui::{self, Align2, Color32, Rect, Sense, Vec2, vec2};
use rustcraft_survival::{
    life::Cell,
    stations::{Finish, PATTERNS, map_action, preview},
    stonecutting::Target,
};

#[derive(Default)]
pub(super) struct Selection {
    chosen: Option<(Cell, Stack, u8)>,
}

impl Selection {
    fn result(&self, actor: &Explorer, target: Target) -> Option<(Finish, Stack)> {
        let slots = &actor.pack.grid.slots;
        let input = [slots[0]?, slots[1]?];
        if actor.item_set != ItemSet::Current
            || input
                .iter()
                .enumerate()
                .any(|(i, &s)| actor.station.input_slot(s) != Some(Slot::Grid(i as u8)))
        {
            return None;
        }
        let (station, pattern, icon) = match actor.station {
            Station::Loom(p) => {
                let (site, source, id) = self.chosen?;
                if site != p || source != input[0] {
                    return None;
                }
                (p, id, preview(input, id)?)
            }
            Station::Cartography(p, info) => {
                let action = map_action(info, Some(input[1]))?;
                // This is only an icon. A new sheet number belongs to the host.
                (
                    p,
                    0,
                    if action == "Clone" {
                        input[0]
                    } else {
                        Stack::one(358)
                    },
                )
            }
            _ => return None,
        };
        Some((
            Finish {
                station,
                input,
                pattern,
                target,
            },
            icon,
        ))
    }

    pub(super) fn command(&mut self, actor: &Explorer, cmd: Command) -> Option<Command> {
        if !matches!(actor.station, Station::Loom(_) | Station::Cartography(..))
            || matches!(cmd, Command::Close)
        {
            self.chosen = None;
            return Some(cmd);
        }
        let target = match cmd {
            Command::TakeOutput(Slot::CraftResult) => Target::Cursor,
            Command::QuickMove(Slot::CraftResult) => Target::Inventory,
            Command::SwapBelt(Slot::CraftResult, i @ 0..=8) => Target::Slot(Slot::Belt(i)),
            Command::MoveStack(
                Slot::CraftResult,
                slot @ (Slot::Belt(0..=8) | Slot::Bag(0..=26)),
            ) => Target::Slot(slot),
            Command::MoveStack(Slot::CraftResult, _)
            | Command::MoveStack(_, Slot::CraftResult)
            | Command::Click(Slot::CraftResult, _)
            | Command::SwapBelt(Slot::CraftResult, _) => return None,
            _ => return Some(cmd),
        };
        Some(Command::Finish(self.result(actor, target)?.0))
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui, actor: &Explorer, grid: &mut sweep::Grid) {
        let slots = &actor.pack.grid.slots;
        let size = side(ui.ctx());
        let loom = matches!(actor.station, Station::Loom(_));
        let h = if loom { size * 4. } else { size * 3. };
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
        let left = area.left_center() - vec2(0., size + 2.);
        let hints = if loom {
            ["Banner", "Dye"]
        } else {
            ["Filled map", "Paper, blank map or glass pane"]
        };
        for (i, hint) in hints.into_iter().enumerate() {
            let slot = Slot::Grid(i as u8);
            let rect =
                Rect::from_min_size(left + vec2(0., (size + 4.) * i as f32), Vec2::splat(size));
            well(ui, grid, rect, slot, slots[i], hint);
            if slots[i].is_none() {
                let item = if loom { [4257, 351] } else { [358, 339] };
                crate::item_art::icon(ui.painter(), rect.shrink(size * 0.13), Stack::one(item[i]));
                ui.painter().rect_filled(
                    rect.shrink(2.),
                    0.,
                    Color32::from_rgba_unmultiplied(43, 44, 61, 157),
                );
            }
        }
        let board = area.shrink2(vec2(size + 6., 0.));
        let mut output = Rect::from_center_size(
            area.right_center() - vec2(size * 0.5, 0.),
            Vec2::splat(size),
        );
        let (caption, hint) = match actor.station {
            Station::Loom(site) => {
                output = output.translate(vec2(0., (h - size) * 0.5));
                let caption = self.loom(ui, actor, site, board);
                let result = self.result(actor, Target::Cursor).map(|(_, s)| s);
                if let Some(banner) = result
                    .or(slots[0])
                    .filter(|s| (4257..=4272).contains(&s.id))
                {
                    let center = area.right_top() + vec2(-size * 0.5, (h - size) * 0.5);
                    cloth(
                        ui.painter(),
                        Rect::from_center_size(center, vec2(size, size * 2.)),
                        banner,
                    );
                }
                (caption, "Woven banner")
            }
            Station::Cartography(_, info) => {
                self.chosen = None;
                chart(ui, board, actor, info)
            }
            _ => return,
        };
        well(
            ui,
            grid,
            output,
            Slot::CraftResult,
            self.result(actor, Target::Cursor).map(|(_, s)| s),
            hint,
        );
        if let Station::Cartography(_, info) = actor.station
            && map_action(info, slots[1]) == Some("Clone")
            && self.result(actor, Target::Cursor).is_some()
        {
            // Two separate unstackable sheets, never a two-count stack.
            ui.painter().text(
                output.center_bottom() + vec2(0., 2.),
                Align2::CENTER_TOP,
                "×2",
                egui::FontId::proportional(13.),
                Color32::WHITE,
            );
        }
        // The result well's child scope leaves the cursor at its lower
        // edge. The survey and the input pair extend below that edge.
        ui.advance_cursor_after_rect(area);
        ui.add(
            egui::Label::new(
                egui::RichText::new(caption)
                    .size(13.)
                    .color(crate::game_app::HINT),
            )
            .wrap(),
        );
    }

    fn loom(&mut self, ui: &mut egui::Ui, actor: &Explorer, site: Cell, board: Rect) -> String {
        let slots = &actor.pack.grid.slots;
        if self
            .chosen
            .is_some_and(|(p, s, _)| site != p || Some(s) != slots[0])
        {
            self.chosen = None;
        }
        let Some(source) = slots[0].filter(|&s| actor.station.input_slot(s) == Some(Slot::Grid(0)))
        else {
            super::inventory::craft_arrow(ui, board.center(), side(ui.ctx()));
            return "Add a banner, then dye".into();
        };
        match source.banner_layers().count() {
            6 => return "Six layers · banner complete".into(),
            7.. => return "Wash the banner down to five layers".into(),
            _ => {}
        }
        let cell = board.size() / vec2(8., 4.);
        let mut focus = None;
        for (i, &label) in PATTERNS.iter().enumerate() {
            let id = (i + 1) as u8;
            let origin = board.min + cell * vec2((i % 8) as f32, (i / 8) as f32);
            let rect = Rect::from_min_size(origin, cell).shrink(0.5);
            let key = ui.make_persistent_id(("loom", site, source.id, source.meta, id));
            let button = ui.interact(rect, key, Sense::click());
            if button.clicked() {
                self.chosen = Some((site, source, id));
            }
            let selected = self.chosen.is_some_and(|(_, _, n)| n == id);
            let active = button.hovered() || button.has_focus();
            if active {
                focus = Some(label)
            }
            button.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, label)
            });
            tooltip::show(&button, || label.to_owned());
            crate::game_app::slot_well(ui.painter(), rect, active, selected);
            // Keep the choices legible even for black dye on black fabric.
            let sample = preview([Stack::one(4257), Stack::one(351)], id).unwrap();
            let h = rect.height() - 5.;
            cloth(
                ui.painter(),
                Rect::from_center_size(rect.center(), vec2(h * 0.58, h)),
                sample,
            );
        }
        let label = focus
            .or_else(|| self.chosen.map(|(_, _, id)| PATTERNS[usize::from(id - 1)]))
            .unwrap_or("Choose a pattern");
        if slots[1].is_none() {
            format!("{label} · add dye")
        } else {
            label.to_owned()
        }
    }
}

fn well(
    ui: &mut egui::Ui,
    grid: &mut sweep::Grid,
    rect: Rect,
    slot: Slot,
    value: Option<Stack>,
    hint: &str,
) {
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        grid_button_named(ui, value, slot, false, grid, Some(hint));
    });
}

fn chart(
    ui: &egui::Ui,
    area: Rect,
    actor: &Explorer,
    info: Option<(u8, bool)>,
) -> (String, &'static str) {
    use rustcraft_voxel::maps::{WINDOW, ink};
    let Some((level, locked)) = info else {
        super::inventory::craft_arrow(ui, area.center(), 22.);
        return ("Insert a filled map from this world".into(), "Map result");
    };
    let width = WINDOW as usize;
    let cell = (area.height() / width as f32).floor();
    let sheet = Rect::from_center_size(area.center(), Vec2::splat(cell * width as f32));
    let paper = Color32::from_rgb(225, 207, 162);
    let action = map_action(info, actor.pack.grid.slots[1]);
    if action == Some("Clone") {
        ui.painter().rect_filled(
            sheet.translate(vec2(5., 4.)).expand(2.),
            0.,
            paper.gamma_multiply(0.7),
        );
    }
    ui.painter().rect_filled(sheet.expand(2.), 0., paper);
    for (i, &id) in actor.chart.iter().take(width * width).enumerate() {
        if let Some([r, g, b]) = ink(id) {
            let p = sheet.min + vec2((i % width) as f32, (i / width) as f32) * cell;
            ui.painter().rect_filled(
                Rect::from_min_size(p, Vec2::splat(cell)),
                0.,
                Color32::from_rgb(r, g, b),
            );
        }
    }
    let status = if locked { "Locked" } else { "Map" };
    let (caption, hint) = match action {
        Some("Clone") => (
            "Clone ×2 · keep an extra slot free".to_owned(),
            "Clone two maps",
        ),
        Some("Zoom out") => (
            format!("Zoom out · new level {} sheet", level + 1),
            "Zoom out",
        ),
        Some("Lock") => ("Lock this survey".to_owned(), "Lock map"),
        _ if locked => ("Add a blank map to clone".into(), "Map result"),
        _ if level >= 4 => ("Max zoom · blank map or pane".into(), "Map result"),
        _ => ("Add paper, a blank map or a pane".into(), "Map result"),
    };
    ui.painter().text(
        area.left_center(),
        Align2::LEFT_CENTER,
        format!("{status}\n{level}/4"),
        egui::FontId::proportional(12.),
        Color32::WHITE,
    );
    super::inventory::craft_arrow(ui, area.right_center() - vec2(11., 0.), 22.);
    (caption, hint)
}

#[cfg(test)]
mod tests;
