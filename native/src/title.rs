//! Keyboard-focusable title controls over the Copper Ridge panorama.
use crate::panorama::{self, rgb};
use eframe::egui::{
    self, Align, Align2, FontId, Layout, Margin, Rect, RichText, Stroke, UiBuilder, vec2,
};
pub enum Action {
    Solo,
    Host,
    Join,
    Quit,
}

fn button(ui: &mut egui::Ui, label: &str, width: f32, primary: bool) -> bool {
    let button = egui::Button::new(
        RichText::new(label)
            .strong()
            .size(16.)
            .color(rgb(if primary { 0x2e3434 } else { 0xffe7c4 })),
    )
    .fill(rgb(if primary { 0xe8b275 } else { 0x2a4146 }))
    .stroke(Stroke::new(
        1.0_f32,
        rgb(if primary { 0xffd7a5 } else { 0x7d8d88 }),
    ))
    .corner_radius(1.);
    ui.add_sized([width, 34.], button).clicked()
}
pub fn show(ctx: &egui::Context) -> Option<Action> {
    let mut action = None;
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| {
            panorama::paint(ui);
            let rect = ui.max_rect();
            let width = (rect.width() * 0.46)
                .clamp(238., 510.)
                .min(rect.width() - 28.);
            let margin = (rect.width() * 0.07).min(83.);
            let left = rect.left() + margin;
            let top = (rect.center().y - 132.).max(rect.top() + 9.);
            let area = Rect::from_min_size(egui::pos2(left, top), vec2(width, rect.height()));
            ui.scope_builder(
                UiBuilder::new()
                    .max_rect(area)
                    .layout(Layout::top_down(Align::Min)),
                |ui| {
                    panorama::wordmark(ui, width);
                    ui.add_space(9.);
                    let panel_width = (width * 0.74).clamp(210., 320.);
                    egui::Frame::new()
                        .fill(egui::Color32::from_rgba_unmultiplied(24, 42, 47, 231))
                        .inner_margin(Margin::same(9))
                        .stroke(Stroke::new(1.0_f32, rgb(0x82928b)))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 5.;
                            for (label, a, primary) in [
                                ("Single Player", Action::Solo, true),
                                ("Host Game", Action::Host, false),
                                ("Join Game", Action::Join, false),
                            ] {
                                if button(ui, label, panel_width, primary) {
                                    action = Some(a);
                                }
                            }
                            if ui
                                .add_sized(
                                    [panel_width, 22.],
                                    egui::Button::new(RichText::new("Quit").color(rgb(0xdec8a6)))
                                        .frame(false),
                                )
                                .clicked()
                            {
                                action = Some(Action::Quit);
                            }
                        });
                },
            );
            if rect.height() > 390. {
                ui.painter().text(
                    rect.left_bottom() + vec2(margin, -16.),
                    Align2::LEFT_BOTTOM,
                    "BREADSTICK LABS",
                    FontId::monospace(12.),
                    rgb(0xd1cbb7),
                );
                ui.painter().text(
                    rect.right_bottom() - vec2(20., 16.),
                    Align2::RIGHT_BOTTOM,
                    concat!("v", env!("CARGO_PKG_VERSION")),
                    FontId::monospace(11.),
                    rgb(0xd1cbb7),
                );
            }
        });
    action
}

pub fn style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.window_fill = rgb(0x20343b);
    v.panel_fill = rgb(0x1f3137);
    v.extreme_bg_color = rgb(0x17282e);
    v.override_text_color = Some(rgb(0xf8e8cd));
    v.window_corner_radius = egui::CornerRadius::same(2);
    v.widgets.inactive.bg_fill = rgb(0x354c50);
    v.widgets.inactive.weak_bg_fill = rgb(0x354c50);
    v.widgets.hovered.bg_fill = rgb(0x53665d);
    v.widgets.hovered.weak_bg_fill = rgb(0x53665d);
    v.selection.bg_fill = rgb(0x856245);
    v.hyperlink_color = rgb(0xe7b276);
    ctx.set_visuals(v);
}
