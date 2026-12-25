//! Studio's palette and type scale, shared by native and browser Play.
use eframe::egui::{self, Color32, FontFamily, FontId, Stroke, StrokeKind};

pub(crate) const NIGHT: Color32 = Color32::from_rgb(12, 20, 33);
pub(crate) const RIDGE: Color32 = Color32::from_rgb(20, 33, 50);
pub(crate) const LINE: Color32 = Color32::from_rgb(49, 67, 87);
pub(crate) const HINT: Color32 = Color32::from_rgb(186, 201, 217);
pub(crate) const GOLD: Color32 = Color32::from_rgb(255, 172, 110);
pub(crate) const PAPER: Color32 = Color32::from_rgb(255, 246, 230);
pub(crate) const SELECTED: Color32 = Color32::from_rgb(40, 57, 75);
const FOCUS: Color32 = Color32::from_rgb(255, 226, 139);
const FIELD: Color32 = Color32::from_rgb(8, 15, 25);
const OUTLINE: Color32 = Color32::from_rgb(81, 103, 125);

fn fonts() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    // Keep the existing Unicode and symbol fallback chains after the Latin faces.
    for (family, name, bytes) in [
        (
            FontFamily::Proportional,
            "Space",
            &include_bytes!("../../assets/fonts/space-grotesk-400.ttf")[..],
        ),
        (
            FontFamily::Monospace,
            "Plex",
            include_bytes!("../../assets/fonts/ibm-plex-mono.ttf"),
        ),
        (
            FontFamily::Name("Control".into()),
            "Control",
            include_bytes!("../../assets/fonts/space-grotesk-600.ttf"),
        ),
        (
            FontFamily::Name("Title".into()),
            "Title",
            include_bytes!("../../assets/fonts/space-grotesk-700.ttf"),
        ),
        (
            FontFamily::Name("Pixel".into()),
            "Pixel",
            include_bytes!("../../assets/fonts/silkscreen.ttf"),
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), egui::FontData::from_static(bytes).into());
        let mut chain = fonts
            .families
            .get(&family)
            .unwrap_or(&fonts.families[&FontFamily::Proportional])
            .clone();
        chain.insert(0, name.into());
        fonts.families.insert(family, chain);
    }
    // Put the CJK subset last to preserve the metrics of Studio and egui glyphs.
    fonts.font_data.insert(
        "Play CJK".into(),
        egui::FontData::from_static(include_bytes!("../../assets/fonts/play-cjk.ttf")).into(),
    );
    let symbols = fonts.families[&FontFamily::Monospace].clone();
    for chain in fonts.families.values_mut() {
        for face in &symbols {
            if !chain.contains(face) {
                chain.push(face.clone());
            }
        }
        chain.push("Play CJK".into());
    }
    fonts
}

pub(crate) fn configure_theme(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.set_fonts(fonts());
    ctx.style_mut(|style| {
        style.spacing.button_padding = egui::vec2(12., 8.);
        for (kind, size, family) in [
            (egui::TextStyle::Button, 15., "Control"),
            (egui::TextStyle::Heading, 22., "Title"),
            (egui::TextStyle::Name("Accent".into()), 13., "Pixel"),
        ] {
            style
                .text_styles
                .insert(kind, FontId::new(size, FontFamily::Name(family.into())));
        }
        let v = &mut style.visuals;
        v.window_fill = NIGHT;
        v.panel_fill = NIGHT;
        v.faint_bg_color = RIDGE;
        v.extreme_bg_color = FIELD;
        v.window_stroke = Stroke::new(1_f32, LINE);
        v.window_corner_radius = egui::CornerRadius::ZERO;
        v.menu_corner_radius = egui::CornerRadius::ZERO;
        v.selection.bg_fill = SELECTED;
        v.selection.stroke = Stroke::new(2_f32, GOLD);
        v.text_cursor.stroke = Stroke::new(2_f32, GOLD);
        v.slider_trailing_fill = true;
        v.hyperlink_color = GOLD;
        v.error_fg_color = Color32::from_rgb(255, 150, 142);
        let w = &mut v.widgets;
        for (widget, fill, border, ink) in [
            (&mut w.noninteractive, RIDGE, LINE, PAPER),
            (&mut w.inactive, NIGHT, OUTLINE, PAPER),
            (&mut w.hovered, RIDGE, GOLD, GOLD),
            (&mut w.active, SELECTED, FOCUS, PAPER),
            (&mut w.open, SELECTED, GOLD, PAPER),
        ] {
            widget.corner_radius = egui::CornerRadius::ZERO;
            widget.expansion = 0.;
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.bg_stroke = Stroke::new(1_f32, border);
            widget.fg_stroke.color = ink;
        }
        w.active.bg_stroke.width = 2.;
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
        .inner_margin(17)
        .fill(RIDGE)
        .stroke(Stroke::new(1_f32, LINE))
        .shadow(egui::epaint::Shadow {
            offset: [0, 5],
            blur: 12,
            spread: 1,
            color: Color32::from_black_alpha(105),
        })
}

pub(crate) fn slot_well(p: &egui::Painter, rect: egui::Rect, active: bool, selected: bool) {
    if !p.clip_rect().intersects(rect) {
        return;
    }
    p.rect_filled(rect, 0., if active || selected { SELECTED } else { NIGHT });
    let stroke = if active {
        (2., FOCUS)
    } else if selected {
        (2., GOLD)
    } else {
        (1., OUTLINE)
    };
    p.rect_stroke(rect, 0., stroke, StrokeKind::Inside);
}

pub(crate) fn heading(ui: &mut egui::Ui, title: &str) {
    ui.add(
        egui::Label::new(egui::RichText::new(title).heading().color(PAPER))
            .selectable(false)
            .wrap(),
    );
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
        (egui::TextStyle::Monospace, 15.),
        (egui::TextStyle::Heading, if compact { 22. } else { 28. }),
    ] {
        if let Some(font) = style.text_styles.get_mut(&kind) {
            font.size = size;
        }
    }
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

    let width = if skin.is_some() {
        width.min(180.)
    } else {
        width
    };
    let size = egui::vec2(width, if compact { 32. } else { 44. });
    control(ui, label, main, size, skin).clicked()
}

pub(super) fn panel() -> egui::Frame {
    menu_frame().inner_margin(15)
}

pub(crate) fn primary(ui: &mut egui::Ui, label: &str) -> bool {
    action_button(ui, label, true).clicked()
}

pub(super) fn action(ui: &mut egui::Ui, label: &str) -> bool {
    action_button(ui, label, false).clicked()
}

pub(super) fn action_button(ui: &mut egui::Ui, label: &str, main: bool) -> egui::Response {
    control(ui, label, main, egui::vec2(ui.available_width(), 36.), None)
}

fn control(
    ui: &mut egui::Ui,
    label: &str,
    main: bool,
    mut size: egui::Vec2,
    skin: Option<egui::TextureId>,
) -> egui::Response {
    let mut font = egui::TextStyle::Button.resolve(ui.style());
    font.size = if size.y >= 44. { 19. } else { 16. };
    let icon = if skin.is_some() { size.y - 18. } else { 0. };
    let galley = ui
        .painter()
        .layout(label.to_owned(), font, PAPER, (size.x - 20. - icon).max(1.));
    size.y = size.y.max(galley.size().y + 10.);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    let p = ui.painter();
    let pressed = response.is_pointer_button_down_on();
    let r = if pressed {
        rect.translate(egui::vec2(0., 2.))
    } else {
        rect
    };
    let ink = if main {
        orange(p, r, response.hovered(), pressed);
        Color32::from_rgb(40, 26, 23)
    } else {
        let state = ui.style().interact(&response);
        p.rect(
            r,
            0.,
            state.weak_bg_fill,
            state.bg_stroke,
            StrokeKind::Inside,
        );
        state.fg_stroke.color
    };
    if response.has_focus() {
        p.rect_stroke(r.expand(2.), 0., (2., FOCUS), StrokeKind::Inside);
    }
    let pos = r.center() - galley.size() * 0.5 + egui::vec2(icon * 0.5, 0.);
    p.galley_with_override_text_color(pos, galley, ink);
    if let Some(texture) = skin {
        let destination = egui::Rect::from_center_size(
            r.left_center() + egui::vec2(icon * 0.5 + 9., 0.),
            egui::Vec2::splat(icon),
        );
        for x in [8., 40.] {
            let uv = egui::Rect::from_min_size(
                egui::pos2(x / 64., 8. / 64.),
                egui::Vec2::splat(8. / 64.),
            );
            p.image(texture, destination, uv, Color32::WHITE);
        }
    }
    response
}

// Two intersecting bars reproduce Studio's five-pixel steps without a texture.
fn orange(p: &egui::Painter, r: egui::Rect, hover: bool, pressed: bool) {
    let copper = if hover {
        Color32::from_rgb(255, 171, 94)
    } else {
        Color32::from_rgb(255, 153, 84)
    };
    let sides = Color32::from_rgb(220, 112, 54);
    let band = |inset: f32, y: f32, h: f32, color: Color32| {
        p.rect_filled(
            egui::Rect::from_min_size(
                r.min + egui::vec2(inset, y),
                egui::vec2(r.width() - 2. * inset, h),
            ),
            0.,
            color,
        );
    };
    band(0., 5., r.height() - 10., sides);
    band(5., 0., r.height(), sides);
    band(5., 0., 2., Color32::from_rgb(255, 185, 117));
    band(5., r.height() - 2., 2., Color32::from_rgb(179, 78, 35));
    band(2., 7., r.height() - 14., copper);
    band(7., 2., r.height() - 4., copper);
    if !pressed {
        band(7., 2., 3., Color32::from_white_alpha(37));
        band(7., r.height() - 6., 4., Color32::from_black_alpha(68));
    }
}

pub(crate) fn control_edges(response: &egui::Response, ui: &egui::Ui) {
    let stroke = if response.has_focus() {
        (2., FOCUS)
    } else if response.hovered() {
        (1., GOLD)
    } else {
        (1., LINE)
    };
    ui.painter()
        .rect_stroke(response.rect, 0., stroke, StrokeKind::Inside);
}

pub(crate) fn tab_edges(response: &egui::Response, ui: &egui::Ui, selected: bool) {
    control_edges(response, ui);
    if selected {
        let r = response.rect;
        ui.painter().rect_filled(
            egui::Rect::from_min_max(r.left_bottom() - egui::vec2(0., 3.), r.right_bottom()),
            0.,
            GOLD,
        );
    }
}

#[test]
fn studio_palette_and_type_are_shared_by_play() {
    let css = include_str!("../../../site/src/theme.css");
    for (name, c) in [
        ("night", NIGHT),
        ("ridge", RIDGE),
        ("line", LINE),
        ("copper", GOLD),
        ("mist", HINT),
        ("parchment", PAPER),
    ] {
        assert!(css.contains(&format!(
            "--color-{name}: #{:02x}{:02x}{:02x}",
            c.r(),
            c.g(),
            c.b()
        )));
    }
    let ctx = egui::Context::default();
    configure_theme(&ctx);
    let _ = ctx.run(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            menu_style(ui);
            for style in [
                egui::TextStyle::Body,
                egui::TextStyle::Button,
                egui::TextStyle::Heading,
                egui::TextStyle::Monospace,
            ] {
                let font = style.resolve(ui.style());
                assert!(ui.fonts(|f| {
                    f.has_glyphs(&font, "°²³·¹Ä×éøλЖ–’“”•…↑→⏷▶☀你好世界茶日本語かな한글")
                }));
            }
            assert!(!primary(ui, "Create world"));
        });
    });
}

#[test]
fn primary_face_tracks_focus_press_release_and_disable() {
    use egui::{Event, PointerButton, Pos2, Rect, pos2};
    let ctx = egui::Context::default();
    configure_theme(&ctx);
    let draw = |events: Vec<Event>, enabled: bool| {
        let mut activated = false;
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(320., 160.))),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    menu_style(ui);
                    ui.add_enabled_ui(enabled, |ui| {
                        activated |= primary(ui, "Generate world");
                    });
                });
            },
        );
        let text = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(t) if t.galley.text() == "Generate world" => {
                    Some(t.visual_bounding_rect())
                }
                _ => None,
            })
            .unwrap();
        let focus = output
            .shapes
            .iter()
            .any(|shape| matches!(&shape.shape, egui::Shape::Rect(r) if r.stroke.color == FOCUS));
        (text, activated, focus)
    };
    let (rest, _, _) = draw(vec![], true);
    let pos = rest.center();
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let (hover, clicked, _) = draw(vec![Event::PointerMoved(pos)], true);
    assert!(!clicked);
    assert_eq!(hover, rest);
    let (held, clicked, _) = draw(vec![button(pos, true)], true);
    assert!(!clicked);
    assert_eq!(held.min, rest.min + egui::vec2(0., 2.));
    assert!(draw(vec![button(pos, false)], true).1);
    let tab = Event::Key {
        key: egui::Key::Tab,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    let _ = draw(vec![Event::PointerMoved(pos2(70., 100.)), tab], true);
    assert!(draw(vec![], true).2);
    let _ = draw(vec![Event::PointerMoved(pos)], false);
    assert!(!draw(vec![button(pos, true), button(pos, false)], false).1);
}
