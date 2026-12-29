//! Recipe buttons select a result. Only the input and
//! the selected preview participate in ordinary inventory gestures.
use super::{
    Command, Explorer, Slot, Stack, Station, classic, inventory, paint_slot, side, slot_at, sweep,
    tooltip,
};
use eframe::egui::{self, Align2, Color32, Rect};
use rustcraft_survival::{
    life::Cell,
    stonecutting::{Cut, INPUT, choices},
};

#[derive(Default)]
pub(super) struct Selection {
    selected: Option<(Cell, Stack, Stack)>,
}

impl super::Palette {
    pub(crate) fn selected_cut(&self, actor: &Explorer) -> Option<Stack> {
        self.panel.cutter.result(actor)
    }
}

impl Selection {
    // Retain a selection as the same pile is cut down or topped up.
    // Changing the material must clear it, even if both can make the slab.
    fn result(&self, actor: &Explorer) -> Option<Stack> {
        let (cell, source, output) = self.selected?;
        let live = actor.pack.grid.slots[0]?;
        (actor.station == Station::Stonecutter(cell)
            && source.matches(live)
            && choices(live).any(|choice| choice == output))
        .then_some(output)
    }

    /// Translate the validated pointer, number key or touch gesture. A
    /// plain grid command must never collect a cutter preview as a craft.
    pub(super) fn command(&self, actor: &Explorer, cmd: Command) -> Option<Command> {
        let Station::Stonecutter(station) = actor.station else {
            return Some(cmd);
        };
        inventory::result_command(cmd, |target| {
            Some(Command::Cut(Cut {
                station,
                input: actor.pack.grid.slots[0]?,
                result: self.result(actor)?,
                target,
            }))
        })
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui, actor: &Explorer, actions: &mut sweep::Grid) {
        let Station::Stonecutter(cell) = actor.station else {
            return;
        };
        if self.result(actor).is_none() {
            self.selected = None;
        }
        let input = actor.pack.grid.slots[0];
        let side = side(ui.ctx());
        let count = input.map_or(0, |s| choices(s).count());
        let columns = count.div_ceil(3).max(4);
        let layout = classic::Layout::new(ui, 54.);
        // Expand for long lists while keeping all 17 cuts accessible on touch.
        let left = if columns == 4 { 51. } else { 35. };
        let board = layout.rect(left, 0., 18. * columns as f32, 54.);
        let input_x = if columns == 4 { 19. } else { 10. };
        let result_x = if columns == 4 { 138. } else { 143. };
        slot_at(
            ui,
            layout.cell(input_x, 18.),
            input,
            INPUT,
            actions,
            Some("Block to cut"),
        );
        ui.painter().rect_filled(board, 0., classic::BOARD);
        if let Some(source) = input {
            for (i, output) in choices(source).enumerate() {
                let offset = egui::vec2((i % columns) as f32, (i / columns) as f32) * side;
                let rect = Rect::from_min_size(board.min + offset, egui::Vec2::splat(side));
                let id =
                    ui.make_persistent_id((cell, source.id, source.meta, output.id, output.meta));
                let button = ui.interact(rect, id, egui::Sense::click());
                if !tooltip::item(&button, output, "Select this cut", true) && button.clicked() {
                    self.selected = Some((cell, source, output));
                }
                let selected = self.selected.is_some_and(|(_, _, s)| s == output);
                classic::well(
                    ui.painter(),
                    rect,
                    button.hovered() || button.has_focus(),
                    selected,
                );
                paint_slot(ui.painter(), rect, Slot::CraftResult, Some(output));
            }
        }
        if count == 0 {
            ui.painter().text(
                board.center(),
                Align2::CENTER_CENTER,
                if input.is_some() {
                    "No cuts"
                } else {
                    "Add a block"
                },
                egui::FontId::proportional(14.),
                Color32::LIGHT_GRAY,
            );
        }
        slot_at(
            ui,
            layout.rect(result_x, 14., 26., 26.),
            self.result(actor),
            Slot::CraftResult,
            actions,
            Some("Cut result"),
        );
    }
}

#[cfg(test)]
mod tests;
