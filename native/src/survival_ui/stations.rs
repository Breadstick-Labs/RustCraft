//! The input wells are real inventory slots. Only a guarded Finish
//! may leave the result well, even for a drag or a number-key swap.
use super::{Command, Explorer, Slot, Stack, Station, classic, side, slot_at, sweep, tooltip};
use crate::item_art::banners::cloth;
use eframe::egui::{self, Align2, Color32, Rect, Sense, Vec2, vec2};
use rustcraft_survival::{
    life::Cell,
    stations::{Finish, PATTERNS, map_action, pattern_name, preview, stencil_pattern, weave},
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
        if input
            .iter()
            .enumerate()
            .any(|(i, &s)| actor.station.input_slot(s) != Some(Slot::Grid(i as u8)))
        {
            return None;
        }
        let (station, pattern, icon) = match actor.station {
            Station::Loom(p) => {
                if let Some(stencil) = slots[2] {
                    let id = stencil_pattern(stencil)?;
                    return Some((
                        Finish {
                            station: p,
                            input,
                            pattern: id,
                            target,
                        },
                        weave(input, id, Some(stencil))?,
                    ));
                }
                let (site, source, id) = self.chosen?;
                if site != p || source != input[0] {
                    return None;
                }
                (p, id, preview(input, id)?)
            }
            Station::Cartography(p, info) => {
                let action = map_action(info, Some(input[0]), Some(input[1]))?;
                // This is only an icon. A new sheet number belongs to the host.
                (
                    p,
                    0,
                    if action == "Clone" {
                        Stack {
                            count: 2,
                            ..input[0]
                        }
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
        let loom = matches!(actor.station, Station::Loom(_));
        let layout = classic::Layout::new(ui, if loom { 72. } else { 60. });
        let inputs: &[(f32, f32, &str, u16)] = if loom {
            let frame = layout.rect(7., 5., 46., 54.);
            ui.painter().rect_filled(frame, 0., classic::WELL);
            for i in 0..12 {
                ui.painter().rect_filled(
                    layout.rect(9. + 3.5 * i as f32, 6., 1., 52.),
                    0.,
                    classic::FACE,
                );
            }
            &[
                (12., 11., "Banner", 4257),
                (32., 11., "Dye", 351),
                (22., 33., "Banner pattern (optional)", 769),
            ]
        } else {
            layout.plus(ui, 16., 22.);
            layout.arrow(ui, 38., 20., 0.);
            &[
                (14., 0., "Filled map", 358),
                (14., 37., "Paper, blank map or glass pane", 339),
            ]
        };
        for (i, &(x, y, hint, item)) in inputs.iter().enumerate() {
            let rect = layout.cell(x, y);
            slot_at(ui, rect, slots[i], Slot::Grid(i as u8), grid, Some(hint));
            if slots[i].is_none() {
                crate::item_art::icon(
                    ui.painter(),
                    rect.shrink(rect.width() * 0.13),
                    Stack::one(item),
                );
                ui.painter()
                    .rect_filled(rect.shrink(2.), 0., Color32::from_black_alpha(64));
            }
        }
        let (board, output) = if loom {
            (
                layout.rect(56., 0., 78., 72.),
                layout.rect(138., 45., 26., 26.),
            )
        } else {
            (
                layout.rect(63., 0., 72., 54.),
                layout.rect(140., 20., 26., 26.),
            )
        };
        ui.painter().rect_filled(board, 0., classic::BOARD);
        let (caption, hint) = match actor.station {
            Station::Loom(site) => {
                let caption = self.loom(ui, actor, site, board);
                let result = self.result(actor, Target::Cursor).map(|(_, s)| s);
                if let Some(banner) = result
                    .or(slots[0])
                    .filter(|s| (4257..=4272).contains(&s.id))
                {
                    cloth(ui.painter(), layout.rect(141., 0., 20., 40.), banner);
                }
                (caption, "Woven banner")
            }
            Station::Cartography(_, info) => {
                self.chosen = None;
                chart(ui, board, actor, info)
            }
            _ => return,
        };
        slot_at(
            ui,
            output,
            self.result(actor, Target::Cursor).map(|(_, s)| s),
            Slot::CraftResult,
            grid,
            Some(hint),
        );
        ui.add(egui::Label::new(egui::RichText::new(caption).size(13.).color(classic::INK)).wrap());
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
        if let Some(stencil) = slots[2] {
            self.chosen = None;
            let Some(id) = stencil_pattern(stencil) else {
                return "Insert a banner pattern".into();
            };
            let sample = weave([Stack::one(4257), Stack::one(351)], id, Some(stencil)).unwrap();
            let h = (board.height() - 6.).min(board.width() * 1.8);
            cloth(
                ui.painter(),
                Rect::from_center_size(board.center(), vec2(h * 0.5, h)),
                sample,
            );
            let name = pattern_name(id).unwrap();
            return if slots[1].is_none() {
                format!("{name} · add dye")
            } else {
                name.into()
            };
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
            classic::well(ui.painter(), rect, active, selected);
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

fn chart(
    ui: &egui::Ui,
    area: Rect,
    actor: &Explorer,
    info: Option<(u8, bool)>,
) -> (String, &'static str) {
    use rustcraft_voxel::maps::WINDOW;
    let [source, extra, ..] = actor.pack.grid.slots;
    let action = map_action(info, source, extra);
    if let Some(route) = source.filter(|s| s.marked_route()) {
        let size = area.height().min(area.width() * 0.5);
        crate::item_art::icon(
            ui.painter(),
            Rect::from_center_size(area.center(), Vec2::splat(size)),
            route,
        );
        super::inventory::craft_arrow(ui, area.right_center() - vec2(11., 0.), 22.);
        return if action == Some("Clone") {
            ("Clone ×2 · keep the destination".into(), "Clone marked map")
        } else {
            ("Add a blank map to copy this route".into(), "Map result")
        };
    }
    let Some((level, locked)) = info else {
        super::inventory::craft_arrow(ui, area.center(), 22.);
        return ("Insert a filled map from this world".into(), "Map result");
    };
    let width = WINDOW as usize;
    let cell = (area.height() / width as f32).floor();
    let sheet = Rect::from_center_size(
        area.center() + vec2(area.width() * 0.085, 0.),
        Vec2::splat(cell * width as f32),
    );
    let paper = Color32::from_rgb(225, 207, 162);
    if action == Some("Clone") {
        ui.painter().rect_filled(
            sheet.translate(vec2(5., 4.)).expand(2.),
            0.,
            paper.gamma_multiply(0.7),
        );
    }
    ui.painter().rect_filled(sheet.expand(2.), 0., paper);
    crate::navigation::draw_chart(ui, sheet, &actor.chart);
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

    (caption, hint)
}

#[cfg(test)]
mod tests;
