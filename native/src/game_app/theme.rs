//! Shared colors, typography and controls for native menus.
use eframe::egui::{self, Color32};

pub(super) fn configure_theme(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut(|style| {
        style.spacing.button_padding = egui::vec2(14., 9.);
        style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(48, 63, 52);
        style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(75, 96, 69);
    });
}

#[test]
fn system_light_appearance_preserves_dark_game_theme() {
    let ctx = egui::Context::default();
    configure_theme(&ctx);
    let input = egui::RawInput {
        system_theme: Some(egui::Theme::Light),
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| assert!(ctx.style().visuals.dark_mode));
}

pub(crate) fn menu_frame() -> egui::Frame {
    egui::Frame::new()
        .inner_margin(16)
        .fill(Color32::from_rgb(31, 32, 48))
        .stroke(egui::Stroke::new(2_f32, Color32::from_rgb(165, 113, 80)))
}

pub(crate) fn menu_style(ui: &mut egui::Ui) {
    let compact = ui.ctx().screen_rect().height() < 520.;
    let style = ui.style_mut();
    if compact {
        style.spacing.button_padding = egui::vec2(8., 5.);
    }
    for (kind, size) in [
        (egui::TextStyle::Body, 17.),
        (egui::TextStyle::Button, 17.),
        (egui::TextStyle::Heading, if compact { 22. } else { 28. }),
    ] {
        style
            .text_styles
            .insert(kind, egui::FontId::proportional(size));
    }
    let widgets = &mut style.visuals.widgets;
    widgets.inactive.weak_bg_fill = Color32::from_rgb(54, 55, 77);
    widgets.hovered.weak_bg_fill = Color32::from_rgb(88, 78, 94);
    widgets.hovered.bg_stroke = egui::Stroke::new(1_f32, Color32::from_rgb(255, 211, 136));
    widgets.active.weak_bg_fill = Color32::from_rgb(115, 69, 59);
    for widget in [
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
    ] {
        widget.corner_radius = egui::CornerRadius::ZERO;
    }
    style.visuals.override_text_color = Some(Color32::from_rgb(255, 241, 216));
    style.visuals.extreme_bg_color = Color32::from_rgb(21, 22, 34);
    style.visuals.widgets.inactive.bg_stroke =
        egui::Stroke::new(1_f32, Color32::from_rgb(97, 89, 104));
    style.visuals.selection.bg_fill = Color32::from_rgb(139, 68, 45);
    style.visuals.selection.stroke = egui::Stroke::new(1_f32, Color32::from_rgb(255, 211, 136));
}

pub(super) fn title_button(ui: &mut egui::Ui, label: &str, main: bool) -> bool {
    title_control(ui, label, main, None)
}

pub(super) fn character_button(ui: &mut egui::Ui, skin: egui::TextureId) -> bool {
    title_control(ui, "Character", false, Some(skin))
}

fn title_control(
    ui: &mut egui::Ui,
    label: &str,
    main: bool,
    skin: Option<egui::TextureId>,
) -> bool {
    let compact = ui.ctx().screen_rect().height() < 480.;
    let width = ui.available_width();
    let text = egui::RichText::new(label)
        .strong()
        .size(if compact || width < 154. { 17. } else { 20. })
        .color(Color32::from_rgb(255, 245, 220));
    let width = if skin.is_some() {
        width.min(180.)
    } else {
        width
    };
    let response = ui.add_sized(
        [width, if compact { 32. } else { 44. }],
        egui::Button::new(text)
            .corner_radius(0)
            .fill(if main {
                Color32::from_rgb(159, 74, 42)
            } else {
                Color32::from_rgb(55, 60, 78)
            })
            .stroke((2., Color32::from_rgb(12, 13, 23))),
    );
    let r = response.rect.shrink(2.);
    let p = ui.painter();
    if let Some(texture) = skin {
        // The front of the player's face plus the transparent outer layer.
        let size = if compact { 16. } else { 24. };
        let destination = egui::Rect::from_center_size(
            r.left_center() + egui::vec2(size * 0.5 + 9., 0.),
            egui::Vec2::splat(size),
        );
        for x in [8., 40.] {
            let uv = egui::Rect::from_min_size(
                egui::pos2(x / 64., 8. / 64.),
                egui::Vec2::splat(8. / 64.),
            );
            p.image(texture, destination, uv, Color32::WHITE);
        }
    }
    let active = response.hovered() || response.has_focus();
    if active {
        p.rect_filled(
            r,
            0.,
            if response.is_pointer_button_down_on() {
                Color32::from_black_alpha(32)
            } else {
                Color32::from_white_alpha(6)
            },
        );
        p.rect_stroke(
            response.rect.expand(1.),
            0.,
            (2., Color32::from_rgb(255, 218, 140)),
            egui::StrokeKind::Outside,
        );
    }

    p.line_segment(
        [
            r.left_bottom() + egui::vec2(1., -2.),
            r.left_top() + egui::vec2(1., 0.),
        ],
        (2., Color32::from_white_alpha(55)),
    );
    p.line_segment(
        [
            r.right_top() + egui::vec2(-1., 2.),
            r.right_bottom() - egui::vec2(1., 0.),
        ],
        (2., Color32::from_black_alpha(55)),
    );
    p.line_segment(
        [
            r.left_top() + egui::vec2(0., 1.),
            r.right_top() + egui::vec2(0., 1.),
        ],
        (2., Color32::from_white_alpha(69)),
    );
    p.line_segment(
        [
            r.left_bottom() - egui::vec2(0., 2.),
            r.right_bottom() - egui::vec2(0., 2.),
        ],
        (4., Color32::from_black_alpha(69)),
    );
    response.clicked()
}

pub(super) fn panel() -> egui::Frame {
    egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(20, 32, 29, 235))
        .inner_margin(16)
        .corner_radius(4)
}

pub(crate) fn primary(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add_sized(
        [ui.available_width(), 36.],
        egui::Button::new(egui::RichText::new(label).strong().color(Color32::WHITE))
            .fill(Color32::from_rgb(153, 71, 43)),
    )
    .clicked()
}

pub(super) fn action(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add_sized([ui.available_width(), 36.], egui::Button::new(label))
        .clicked()
}
