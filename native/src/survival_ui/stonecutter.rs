//! Recipe buttons select a result. Only the input and
//! the selected preview participate in ordinary inventory gestures.
use super::{
    Command, Explorer, Slot, Stack, Station, grid_button, inventory, name, paint_slot, side, sweep,
    tooltip,
};
use eframe::egui::{self, Align, Align2, Color32, Rect};
use rustcraft_survival::{
    life::Cell,
    stonecutting::{Cut, INPUT, Target, choices},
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

fn available(actor: &Explorer, input: Stack) -> impl Iterator<Item = Stack> {
    let items = actor.item_set;
    choices(input).filter(move |&output| {
        items.allows(Stack::one(149)) && items.allows(input) && items.allows(output)
    })
}

impl Selection {
    // Retain a selection as the same pile is cut down or topped up.
    // Changing the material must clear it, even if both can make the slab.
    fn result(&self, actor: &Explorer) -> Option<Stack> {
        let (cell, source, output) = self.selected?;
        let live = actor.pack.grid.slots[0]?;
        (actor.station == Station::Stonecutter(cell)
            && source.id == live.id
            && source.meta == live.meta
            && available(actor, live).any(|choice| choice == output))
        .then_some(output)
    }

    /// Translate the validated pointer, number key or touch gesture. A
    /// plain grid command must never collect a cutter preview as a craft.
    pub(super) fn command(&self, actor: &Explorer, cmd: Command) -> Option<Command> {
        let Station::Stonecutter(station) = actor.station else {
            return Some(cmd);
        };
        let target = match cmd {
            Command::TakeOutput(Slot::CraftResult) => Target::Cursor,
            Command::QuickMove(Slot::CraftResult) => Target::Inventory,
            Command::SwapBelt(Slot::CraftResult, i) => Target::Slot(Slot::Belt(i)),
            Command::MoveStack(Slot::CraftResult, slot @ (Slot::Belt(_) | Slot::Bag(_))) => {
                Target::Slot(slot)
            }
            Command::MoveStack(Slot::CraftResult, _)
            | Command::MoveStack(_, Slot::CraftResult)
            | Command::Click(Slot::CraftResult, _) => return None,
            _ => return Some(cmd),
        };
        Some(Command::Cut(Cut {
            station,
            input: actor.pack.grid.slots[0]?,
            result: self.result(actor)?,
            target,
        }))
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
        // Three rows at inventory-slot size, including deep rock's 17 choices.
        // The widest layout shares the nine-slot panel's 24 px spacing budget.
        let count = input.map_or(0, |s| available(actor, s).count());
        let columns = count.div_ceil(3).max(4);
        let gap = if columns > 5 { 2. } else { 3. };
        let board = egui::vec2((side + gap) * columns as f32 - gap, side * 3. + gap * 2.);
        let width = board.x + 3. * side + gap * 4.;
        let (area, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), board.y),
            egui::Sense::hover(),
        );
        let layout = egui::Layout::left_to_right(Align::Center);
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(Rect::from_center_size(
                    area.center(),
                    egui::vec2(width, board.y),
                ))
                .layout(layout),
            |ui| {
                ui.spacing_mut().item_spacing.x = gap;
                grid_button(ui, input, INPUT, false, actions);
                ui.add_space(side * 0.4);
                let (board, _) = ui.allocate_exact_size(board, egui::Sense::hover());
                if let Some(source) = input {
                    for (i, output) in available(actor, source).enumerate() {
                        let offset =
                            egui::vec2((i % columns) as f32, (i / columns) as f32) * (side + gap);
                        let rect = Rect::from_min_size(board.min + offset, egui::Vec2::splat(side));
                        let id = ui.make_persistent_id((
                            cell,
                            source.id,
                            source.meta,
                            output.id,
                            output.meta,
                        ));
                        let button = ui.interact(rect, id, egui::Sense::click());
                        let label = || name(Some(output));
                        button.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label())
                        });
                        tooltip::show(&button, label);
                        if button.clicked() {
                            self.selected = Some((cell, source, output));
                        }
                        let selected = self.selected.is_some_and(|(_, _, s)| s == output);
                        crate::game_app::slot_well(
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
                let (arrow, _) =
                    ui.allocate_exact_size(egui::vec2(side * 0.6, side), egui::Sense::hover());
                inventory::craft_arrow(ui, arrow.center(), side);
                grid_button(ui, self.result(actor), Slot::CraftResult, false, actions);
            },
        );
    }
}

#[cfg(test)]
mod tests;
