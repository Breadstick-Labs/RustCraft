//! Only the final payment goes to the host. The preview belongs to one
//! location and the saved powers and pyramid that were visible there.
use super::*;
use egui::{Pos2, Rect, Vec2, vec2};
use rustcraft_survival::{
    alchemy::Effect,
    channel::{self, Beacon},
    life::Cell,
};

#[derive(Default)]
pub(super) struct Selection {
    source: Option<(Cell, Beacon)>,
    primary: u8,
    secondary: u8,
}

impl Palette {
    pub(crate) fn beacon(&mut self, actor: &Explorer, world: &rustcraft_voxel::World) {
        if let Station::Beacon(at) = actor.station {
            self.panel.guide = None;
            self.panel.beacon.refresh(at, channel::beacon(world, at));
        } else {
            self.panel.beacon = Selection::default();
        }
    }
}

// Original seven-pixel marks, shared with the active status display.
fn mark(p: &egui::Painter, center: Pos2, effect: Effect) {
    use Effect::*;
    let (rows, color): ([u8; 7], [u8; 3]) = match effect {
        Speed => ([0x48, 0x6c, 0x36, 0x1b, 0x36, 0x6c, 0x48], [133, 221, 255]),
        Haste => ([0x38, 0x1c, 0x0e, 0x1e, 0x33, 0x61, 0x40], [255, 219, 95]),
        Resistance => ([0x08, 0x7f, 0x49, 0x49, 0x2a, 0x1c, 0x08], [211, 180, 255]),
        JumpBoost => ([0x08, 0x1c, 0x3e, 0x08, 0x08, 0, 0x7f], [151, 241, 139]),
        Strength => ([0x03, 0x07, 0x0e, 0x2c, 0x18, 0x24, 0x40], [255, 162, 136]),
        Regeneration => ([0, 0x36, 0x7f, 0x7f, 0x3e, 0x1c, 0x08], [255, 156, 195]),
        ConduitPower => ([0x1c, 0x22, 0x49, 0x5d, 0x49, 0x22, 0x1c], [96, 240, 240]),
        _ => return,
    };
    let origin = (center - Vec2::splat(7.)).round();
    for (y, row) in rows.into_iter().enumerate() {
        for x in 0..7 {
            if row & (64 >> x) != 0 {
                let pos = origin + vec2(x as f32, y as f32) * 2.;
                p.rect_filled(
                    Rect::from_min_size(pos, Vec2::splat(2.)),
                    0.,
                    Color32::from_rgb(color[0], color[1], color[2]),
                );
            }
        }
    }
}

pub(super) fn status(ui: &mut egui::Ui, actor: &Explorer) {
    use Effect::*;
    let active = [
        Speed,
        Haste,
        Resistance,
        JumpBoost,
        Strength,
        Regeneration,
        ConduitPower,
    ]
    .into_iter()
    .filter(|&effect| {
        actor
            .gear
            .effects
            .iter()
            .any(|d| d.effect == effect && d.ticks > 0)
    });
    let count = active.clone().count();
    if count == 0 {
        return;
    }
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 23.), egui::Sense::hover());
    for (i, effect) in active.enumerate() {
        let center = r.center() + vec2((i as f32 - (count - 1) as f32 * 0.5) * 24., 0.);
        let tile = Rect::from_center_size(center, Vec2::splat(21.));
        ui.painter()
            .rect_filled(tile, 1., Color32::from_black_alpha(200));
        ui.painter().rect_stroke(
            tile,
            1.,
            (1., Color32::LIGHT_BLUE),
            egui::StrokeKind::Inside,
        );
        mark(ui.painter(), center, effect);
    }
}

fn power(
    ui: &mut egui::Ui,
    size: Vec2,
    label: &str,
    effect: Option<Effect>,
    enabled: bool,
    selected: bool,
) -> bool {
    let stacked = size.y > 34.;
    let button = ui.add_enabled(
        enabled,
        egui::Button::new("").min_size(size).selected(selected),
    );
    button.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    let r = button.rect;
    if enabled {
        crate::game_app::control_edges(&button, ui);
    }
    if selected {
        ui.painter().rect_stroke(
            r.shrink(1.),
            0.,
            (2., Color32::LIGHT_BLUE),
            egui::StrokeKind::Inside,
        );
    }
    let mut pos = r.center();
    if let Some(effect) = effect {
        let icon = if stacked {
            pos.y += 9.;
            r.center() - vec2(0., 8.)
        } else {
            pos.x += 10.;
            r.left_center() + vec2(14., 0.)
        };
        mark(ui.painter(), icon, effect);
    }
    ui.painter().text(
        pos,
        Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(if size.x < 92. { 12. } else { 14. }),
        Color32::WHITE,
    );
    if !enabled {
        ui.painter()
            .rect_filled(r, 0., Color32::from_black_alpha(103));
    }
    button.clicked()
}

impl Selection {
    fn refresh(&mut self, at: Cell, live: Beacon) {
        if self.source != Some((at, live)) {
            self.source = Some((at, live));
            self.primary = live.primary;
            self.secondary = live.secondary;
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        at: Cell,
        payment: Option<Stack>,
        actions: &mut sweep::Grid,
    ) {
        use Effect::*;
        let live = self
            .source
            .filter(|(cell, _)| *cell == at)
            .map_or(Beacon::default(), |(_, info)| info);
        let width = ui.available_width();
        let step = (width - 6.) / 3.;
        let height = if step < 106. { 42. } else { 34. };
        ui.horizontal(|ui| {
            let heading = if live.tier == 0 {
                "Inactive".to_owned()
            } else {
                format!("Primary · Tier {}", live.tier)
            };
            ui.add_sized(
                [step * 2. + 3., 18.],
                egui::Label::new(
                    egui::RichText::new(heading)
                        .color(classic::INK)
                        .size(14.)
                        .strong(),
                ),
            );
            ui.add_sized(
                [step, 18.],
                egui::Label::new(
                    egui::RichText::new("Secondary")
                        .color(classic::INK)
                        .size(13.)
                        .strong(),
                ),
            );
        });
        let board = Rect::from_min_size(ui.cursor().min, vec2(width, height * 3. + 6.));
        ui.painter()
            .rect_filled(board.expand(2.), 0., Color32::from_gray(34));
        classic::bevel(
            ui.painter(),
            board.expand(2.),
            2.,
            classic::INK,
            Color32::WHITE,
        );
        let powers = [
            (Speed, "Speed"),
            (Haste, "Haste"),
            (Resistance, "Resistance"),
            (JumpBoost, "Jump Boost"),
            (Strength, "Strength"),
        ];
        for (row, (pair, (secondary, label, effect))) in powers
            .chunks(2)
            .zip([
                (1, "Level II", None),
                (2, "Regen", Some(Regeneration)),
                (0, "None", None),
            ])
            .enumerate()
        {
            ui.horizontal(|ui| {
                for (offset, &(symbol, text)) in pair.iter().enumerate() {
                    let id = (row * 2 + offset + 1) as u8;
                    let w = if row == 2 { step * 2. + 3. } else { step };
                    if power(
                        ui,
                        vec2(w, height),
                        text,
                        Some(symbol),
                        live.permits(id, 0),
                        self.primary == id,
                    ) {
                        self.primary = id;
                        if !live.permits(id, self.secondary) {
                            self.secondary = 0;
                        }
                    }
                }
                let effect = if secondary == 1 && self.primary != 0 {
                    powers.get(usize::from(self.primary - 1)).map(|p| p.0)
                } else {
                    effect
                };
                if power(
                    ui,
                    vec2(step, height),
                    label,
                    effect,
                    live.permits(self.primary, secondary),
                    self.primary != 0 && self.secondary == secondary,
                ) {
                    self.secondary = secondary;
                }
            });
        }
        ui.horizontal(|ui| {
            let slot = side(ui.ctx());
            ui.set_min_height(slot.max(30.));
            let tile = (2. * step - slot - 12.) / 5.;
            for id in [265, 266, 388, 264, 644] {
                let (r, response) = ui.allocate_exact_size(Vec2::splat(tile), egui::Sense::click());
                let stack = Stack::one(id);
                crate::item_art::icon(ui.painter(), r, stack);
                tooltip::item(&response, stack, "Accepted beacon payment", false);
            }
            grid_button(ui, payment, Slot::Grid(0), false, actions);
            let ready =
                payment.is_some_and(channel::payment) && live.permits(self.primary, self.secondary);
            // Do not accept a pointer release over a new quote after the
            // server changes a deposit or another player edits the beacon.
            let quote = (
                at,
                live.tier,
                live.primary,
                live.secondary,
                self.primary,
                self.secondary,
                payment.map(|s| (s.id, s.meta, s.count)),
            );
            let pay = ui
                .push_id(quote, |ui| {
                    ui.add_enabled(
                        ready,
                        egui::Button::new("Pay 1")
                            .min_size(vec2(step, slot.max(30.)))
                            .fill(Color32::from_rgb(38, 110, 80)),
                    )
                })
                .inner;
            crate::game_app::control_edges(&pay, ui);
            if !ready {
                tooltip::show(&pay, || {
                    if payment.is_some_and(channel::payment) {
                        "Choose an available power".into()
                    } else {
                        "Add one of the listed payments".into()
                    }
                });
            }
            if pay.clicked()
                && let Some(expected) = payment
            {
                actions.cmd = Some(Command::Beacon {
                    at,
                    expected,
                    primary: self.primary,
                    secondary: self.secondary,
                });
            }
        });
    }
}

#[cfg(test)]
mod tests;
