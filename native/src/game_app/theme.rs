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

const INK: Color32 = Color32::from_rgb(16, 16, 25);
const PANEL: Color32 = Color32::from_rgb(40, 43, 60);
const CLAY: Color32 = Color32::from_rgb(155, 70, 38);
pub(crate) const HINT: Color32 = Color32::from_rgb(197, 198, 210);
pub(crate) const GOLD: Color32 = Color32::from_rgb(255, 211, 136);

/// A stepped lip around the player interface. Keep the decorations outside
/// the layout calculation so the hit targets still match their painted faces.
pub(crate) struct MenuFrame(egui::Frame);

pub(crate) fn menu_frame() -> MenuFrame {
    MenuFrame(
        egui::Frame::new()
            .inner_margin(16)
            .fill(PANEL)
            .stroke(egui::Stroke::new(2_f32, INK))
            .shadow(egui::epaint::Shadow {
                offset: [1, 5],
                blur: 0,
                spread: 1,
                color: Color32::from_black_alpha(105),
            }),
    )
}

impl MenuFrame {
    pub(crate) fn inner_margin(mut self, margin: i8) -> Self {
        self.0 = self.0.inner_margin(margin);
        self
    }

    pub(crate) fn show<T>(
        self,
        ui: &mut egui::Ui,
        content: impl FnOnce(&mut egui::Ui) -> T,
    ) -> egui::InnerResponse<T> {
        let response = self.0.show(ui, content);
        let p = ui.painter();
        let rim = response.response.rect.shrink(2.);
        p.rect_stroke(
            rim,
            0.,
            (4., Color32::from_rgb(156, 99, 65)),
            egui::StrokeKind::Inside,
        );
        bevel(
            p,
            rim,
            2.,
            Color32::from_rgb(246, 188, 119),
            Color32::from_rgb(87, 51, 47),
        );
        bevel(p, rim.shrink(4.), 2., INK, Color32::from_rgb(78, 75, 91));
        response
    }
}

/// Top and left meet at the lit corner. Swap the two colors to recess a well.
fn bevel(p: &egui::Painter, r: egui::Rect, width: f32, lit: Color32, shade: Color32) {
    let r = r.shrink(width * 0.5);
    p.line_segment([r.left_bottom(), r.left_top()], (width, lit));
    p.line_segment([r.left_top(), r.right_top()], (width, lit));
    p.line_segment([r.right_top(), r.right_bottom()], (width, shade));
    p.line_segment([r.right_bottom(), r.left_bottom()], (width, shade));
}

pub(crate) fn slot_well(p: &egui::Painter, rect: egui::Rect, active: bool, selected: bool) {
    if !p.clip_rect().intersects(rect) {
        return;
    }
    let edge = if rect.width() < 33. { 1. } else { 2. };
    p.rect_filled(
        rect,
        0.,
        if active {
            Color32::from_rgb(137, 112, 95)
        } else {
            Color32::from_rgb(86, 91, 110)
        },
    );
    let outline = if selected {
        (2., GOLD)
    } else if active {
        (2., Color32::WHITE)
    } else {
        (1., INK)
    };
    p.rect_stroke(rect, 0., outline, egui::StrokeKind::Inside);
    bevel(
        p,
        rect.shrink(outline.0),
        edge,
        Color32::from_black_alpha(112),
        Color32::from_white_alpha(96),
    );
}

/// Use the label's own layout and accessibility geometry for both layers.
/// This keeps long headings wrapped inside the panel at larger UI scales.
pub(crate) fn heading(ui: &mut egui::Ui, title: &str) {
    let (pos, galley, response) = egui::Label::new(
        egui::RichText::new(title)
            .heading()
            .strong()
            .color(Color32::from_rgb(255, 229, 179)),
    )
    .selectable(false)
    .layout_in_ui(ui);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, title));
    let p = ui.painter();
    p.galley_with_override_text_color(pos + egui::vec2(1., 2.), galley.clone(), INK);
    p.galley(pos, galley, GOLD);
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
    style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(94, 99, 120);
    style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(146, 109, 74);
    style.visuals.widgets.active.bg_fill = CLAY;
    style.visuals.faint_bg_color = Color32::from_rgb(53, 57, 76);
    style.visuals.widgets.noninteractive.bg_stroke =
        egui::Stroke::new(1_f32, Color32::from_rgb(90, 91, 109));
    style.visuals.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(210, 210, 219);
    let widgets = &mut style.visuals.widgets;
    widgets.inactive.weak_bg_fill = Color32::from_rgb(67, 72, 94);
    widgets.hovered.weak_bg_fill = Color32::from_rgb(87, 94, 113);
    widgets.hovered.bg_stroke = egui::Stroke::new(1_f32, Color32::from_rgb(255, 211, 136));
    widgets.active.weak_bg_fill = Color32::from_rgb(115, 69, 59);
    for widget in [
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
        &mut widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::ZERO;
        widget.expansion = 0.;
    }
    style.visuals.override_text_color = Some(Color32::from_rgb(255, 241, 216));
    style.visuals.extreme_bg_color = Color32::from_rgb(21, 22, 34);
    style.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1_f32, INK);
    style.visuals.widgets.active.bg_stroke = egui::Stroke::new(2_f32, GOLD);
    style.visuals.selection.bg_fill = CLAY;
    style.visuals.selection.stroke = egui::Stroke::new(1_f32, GOLD);
}

/// Secondary windows use the same frame and type scale as the title,
/// with their own scroll state and a height bound on small displays.
pub(crate) fn dialog(
    ctx: &egui::Context,
    title: &str,
    width: f32,
    body: impl FnOnce(&mut egui::Ui),
) {
    let screen = ctx.screen_rect();
    ctx.layer_painter(egui::LayerId::background()).rect_filled(
        screen,
        0.,
        Color32::from_black_alpha(90),
    );
    egui::Area::new(egui::Id::new(("dialog", title)))
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .movable(false)
        .show(ctx, |ui| {
            menu_frame().show(ui, |ui| {
                menu_style(ui);
                ui.set_width((screen.width() - 52.).clamp(160., width));
                ui.set_max_height((screen.height() - 52.).max(112.));
                heading(ui, title);
                ui.separator();
                ui.spacing_mut().button_padding = egui::vec2(7., 5.);
                ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
                egui::ScrollArea::vertical()
                    .max_height((screen.height() - 106.).max(90.))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        body(ui);
                        super::pad_ui::scroll(ui);
                    });
            });
        });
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
    action_button(ui, label, true)
}

pub(super) fn action(ui: &mut egui::Ui, label: &str) -> bool {
    action_button(ui, label, false)
}

fn action_button(ui: &mut egui::Ui, label: &str, main: bool) -> bool {
    let mut button = egui::Button::new(egui::RichText::new(label).strong()).corner_radius(0);
    if main {
        button = button.fill(CLAY);
    }
    let response = ui.add_sized([ui.available_width(), 36.], button);
    control_edges(&response, ui);
    response.clicked()
}

pub(crate) fn control_edges(response: &egui::Response, ui: &egui::Ui) {
    let (lit, shade) = (Color32::from_white_alpha(56), Color32::from_black_alpha(76));
    let r = response.rect;
    let p = ui.painter();
    if response.is_pointer_button_down_on() {
        bevel(p, r.shrink(1.), 2., shade, lit);
    } else {
        bevel(p, r.shrink(1.), 2., lit, shade);
    }
    if response.hovered() || response.has_focus() {
        p.rect_stroke(r, 0., (2., GOLD), egui::StrokeKind::Inside);
    }
}
