mod belt;
mod catalog;
mod guide;
mod inventory;
#[cfg(test)]
mod palette_tests;
mod sweep;
use eframe::egui::{self, Align2, Color32};
use rustcraft_survival::{
    Furnace, Slot, Stack, creative,
    labels::{durability, name},
    life::{Command, Explorer, Station},
};

fn side(ctx: &egui::Context) -> f32 {
    // Leave room for equipment, three bag rows and the belt in a short window.
    let screen = ctx.screen_rect();
    ((screen.width() - 86.) / 9.)
        .min((screen.height() - 112.) / 9.)
        .floor()
        .clamp(21., 40.)
}

pub(crate) fn touch() -> bool {
    #[cfg(target_arch = "wasm32")]
    return crate::web::touch_mode();
    #[cfg(not(target_arch = "wasm32"))]
    false
}

fn slot_sense() -> egui::Sense {
    if touch() {
        egui::Sense::click()
    } else {
        egui::Sense::click_and_drag()
    }
}

#[derive(Clone, Copy)]
struct DragStack {
    stack: Stack,
    source: DragSource,
}

#[derive(Clone, Copy)]
enum DragSource {
    Slot(Slot),
    Catalog(u16),
}

fn number(button: &egui::Response) -> Option<u8> {
    use egui::Key::*;
    if !button.hovered() || button.ctx.wants_keyboard_input() {
        return None;
    }
    button.ctx.input(|i| {
        [Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9]
            .into_iter()
            .position(|key| {
                i.events.iter().any(|event| {
                    matches!(event,
            egui::Event::Key{key:k,pressed:true,repeat:false,..} if *k==key)
                })
            })
            .map(|i| i as u8)
    })
}

fn grid_button(
    ui: &mut egui::Ui,
    value: Option<Stack>,
    index: Slot,
    selected: bool,
    grid: &mut sweep::Grid,
) {
    let side = side(ui.ctx());
    let (rect, button) = ui.allocate_exact_size(egui::Vec2::splat(side), slot_sense());
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        2.,
        if button.contains_pointer() {
            Color32::from_rgb(112, 74, 62)
        } else {
            Color32::from_rgb(43, 44, 61)
        },
    );
    painter.rect_stroke(
        rect,
        2.,
        egui::Stroke::new(
            if selected { 2. } else { 1_f32 },
            if selected {
                Color32::from_rgb(255, 211, 136)
            } else {
                Color32::from_rgb(91, 87, 103)
            },
        ),
        egui::StrokeKind::Inside,
    );
    paint_slot(painter, rect, index, value);
    grid.slots
        .push((index, rect.intersect(ui.clip_rect()), value));
    interact(button, value, index, &mut grid.cmd);
}

// Leave a visible mark even when the last point is narrower than a pixel.
fn wear_width(track: f32, remaining: f32) -> f32 {
    if remaining > 0. {
        (track * remaining).max(2.).min(track)
    } else {
        0.
    }
}

#[test]
fn first_and_last_points_are_visible_even_on_compact_slots() {
    for track in [15., 19., 34.] {
        assert_eq!(wear_width(track, 1.), track);
        assert!(wear_width(track, 1561. / 1562.) < track);
        assert_eq!(wear_width(track, 0.5), track / 2.);
        assert_eq!(wear_width(track, 1. / 1562.), 2.);
        assert_eq!(wear_width(track, 0.), 0.);
    }
}

pub(crate) fn paint_slot(
    painter: &egui::Painter,
    rect: egui::Rect,
    index: Slot,
    value: Option<Stack>,
) {
    let side = rect.width();
    if let Some(s) = value {
        crate::item_art::icon(painter, rect.shrink(side * 0.1), s);
        if s.count > 1 {
            let anchor = rect.right_bottom() - egui::vec2(3., 2.);
            let n = s.count.to_string();
            painter.text(
                anchor + egui::vec2(1., 1.),
                Align2::RIGHT_BOTTOM,
                &n,
                egui::FontId::monospace((side * 0.32).clamp(10., 21.)),
                Color32::BLACK,
            );
            painter.text(
                anchor,
                Align2::RIGHT_BOTTOM,
                n,
                egui::FontId::monospace((side * 0.32).clamp(10., 21.)),
                Color32::WHITE,
            );
        }
        if s.damage() > 0
            && let Some(points) = durability(s)
        {
            let remaining = f32::from(points.remaining) / f32::from(points.total);
            let fill = wear_width(side - 6., remaining);
            let base = rect.left_bottom() + egui::vec2(3., -4.);
            painter.rect_filled(
                egui::Rect::from_min_size(base, egui::vec2(side - 6., 2.)),
                0.,
                Color32::BLACK,
            );
            painter.rect_filled(
                egui::Rect::from_min_size(base, egui::vec2(fill, 2.)),
                0.,
                Color32::from_rgb(
                    (210. * (1. - remaining)) as u8,
                    (100. + 120. * remaining) as u8,
                    69,
                ),
            );
        }
    } else if let Slot::Armor(i) = index {
        crate::item_art::icon(painter, rect.shrink(5.), Stack::one(306 + u16::from(i)));
        painter.rect_filled(
            rect.shrink(2.),
            0.,
            Color32::from_rgba_unmultiplied(43, 44, 61, 181),
        );
    }
}

fn interact(button: egui::Response, value: Option<Stack>, index: Slot, cmd: &mut Option<Command>) {
    let label = match (value, index) {
        (None, Slot::Armor(i)) => {
            ["Helmet", "Chestplate", "Leggings", "Boots"][i as usize].to_owned()
        }
        (None, Slot::CraftResult) => "Crafted item".to_owned(),
        _ => name(value),
    };
    button.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            true,
            if label.is_empty() {
                "Empty slot"
            } else {
                &label
            },
        )
    });
    let response = button.on_hover_ui(|ui| {
        if !label.is_empty() {
            ui.label(label);
        }
        if let Some(s) = value
            && s.id != 373
        {
            if let Some(points) = durability(s) {
                ui.label(points.to_string());
            }
            for (name, level) in s.spells().names() {
                ui.label(format!("{name} {level}"));
            }
        }
    });
    if let Some(stack) = value
        && response.drag_started_by(egui::PointerButton::Primary)
    {
        response.dnd_set_drag_payload(DragStack {
            stack,
            source: DragSource::Slot(index),
        });
    }
    if let Some(payload) = response.dnd_release_payload::<DragStack>() {
        *cmd = match (payload.source, index) {
            (DragSource::Slot(from), _) => Some(Command::MoveStack(from, index)),
            (DragSource::Catalog(i), Slot::Belt(slot)) => Some(Command::CreativeAssign(i, slot)),
            _ => None,
        };
    } else if let Some(key) = number(&response) {
        *cmd = Some(Command::SwapBelt(index, key));
    } else if response.clicked() || response.secondary_clicked() {
        *cmd = Some(if response.ctx.input(|i| i.modifiers.shift) {
            Command::QuickMove(index)
        } else if matches!(index, Slot::CraftResult | Slot::SmeltResult) {
            Command::TakeOutput(index)
        } else {
            Command::Click(index, response.secondary_clicked())
        });
    }
}

/// The catalog and belt live in separate egui areas. A drag can still have
/// a payload after the originating button, slot or cursor has changed.
struct PalettePress {
    button: egui::PointerButton,
    origin: egui::Pos2,
    saw_touch: bool,
    cursor: Option<Stack>,
    belt: [Option<Stack>; 9],
}

#[derive(Default)]
pub struct Palette {
    press: Option<PalettePress>,
    query: String,
    pub typing: bool,
    entries: Vec<(u16, Stack, String)>,
    panel: inventory::Panel,
}
impl Palette {
    fn valid_gesture(&mut self, ctx: &egui::Context, actor: &Explorer) -> bool {
        use egui::{Event, PointerButton};
        if self
            .press
            .as_ref()
            .is_some_and(|p| p.cursor != actor.pack.cursor || p.belt != actor.pack.items.belt)
        {
            self.press = None;
        }
        let valid = ctx.input(|input| {
            if !input.focused {
                self.press = None;
                return false;
            }
            let mut released = false;
            for (index, event) in input.events.iter().enumerate() {
                match *event {
                    Event::PointerButton {
                        button,
                        pos,
                        pressed: true,
                        ..
                    } => {
                        // eframe sends pointerdown, then mirrors the primary
                        // press immediately before Touch::Start. Keep the
                        // original slot snapshot. A mirror cannot resurrect
                        // a cancelled or stale press.
                        if button == PointerButton::Primary
                            && let Some(Event::Touch {
                                phase: egui::TouchPhase::Start,
                                pos: finger,
                                ..
                            }) = input.events.get(index + 1)
                        {
                            if let Some(press) = self.press.as_mut()
                                && press.button == button
                                && !press.saw_touch
                                && press.origin == pos
                                && pos == *finger
                            {
                                press.saw_touch = true;
                            } else {
                                self.press = None;
                            }
                            continue;
                        }
                        if self.press.take().is_none()
                            && matches!(button, PointerButton::Primary | PointerButton::Secondary)
                        {
                            self.press = Some(PalettePress {
                                button,
                                origin: pos,
                                saw_touch: false,
                                cursor: actor.pack.cursor,
                                belt: actor.pack.items.belt,
                            });
                        }
                    }
                    Event::PointerButton {
                        button,
                        pressed: false,
                        ..
                    } => {
                        released = self.press.take().is_some_and(|p| p.button == button);
                    }
                    Event::PointerGone
                    | Event::Touch {
                        phase: egui::TouchPhase::Cancel,
                        ..
                    } => self.press = None,
                    Event::WindowFocused(false) => {
                        self.press = None;
                        return false;
                    }
                    _ => {}
                }
            }
            // Number keys and accessibility activation need no pointer release.
            !input.pointer.any_released() || released
        });
        if self.press.is_none() && egui::DragAndDrop::has_payload_of_type::<DragStack>(ctx) {
            egui::DragAndDrop::clear_payload(ctx);
        }
        valid
    }

    pub fn cancel_drag(&mut self) {
        self.press = None;
        self.panel.drag = None;
        self.panel.press = None;
    }

    pub fn close_guide(&mut self) -> bool {
        if self.panel.guide.take().is_some() {
            self.typing = false;
            return true;
        }
        false
    }

    fn refresh(&mut self) {
        self.entries = creative::search(&self.query).collect();
    }
    fn show(&mut self, ctx: &egui::Context, active: usize) -> Option<Command> {
        let mut cmd = None;
        let width = (ctx.screen_rect().width() - 62.).clamp(200., 462.);
        let height = ctx.screen_rect().height();
        let compact = height < 520.;
        egui::Area::new("creative".into())
            .movable(false)
            .anchor(Align2::CENTER_CENTER, [0., -(side(ctx) + 12.) / 2.])
            .show(ctx, |ui| {
                let frame =
                    crate::game_app::menu_frame().inner_margin(if compact { 10 } else { 16 });
                frame.show(ui, |ui| {
                    ui.set_width(width);
                    crate::game_app::menu_style(ui);
                    ui.horizontal(|ui| {
                        ui.heading(if width < 365. {
                            "Creative"
                        } else {
                            "Creative inventory"
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if inventory::recipes(ui) {
                                self.panel.guide = Some(guide::Guide::new());
                            }
                        });
                    });
                    let input = ui.add(
                        egui::TextEdit::singleline(&mut self.query)
                            .hint_text("Find a block or item")
                            .desired_width(f32::INFINITY)
                            .margin(egui::Margin::symmetric(8, 6)),
                    );
                    self.typing = input.has_focus();
                    let update = input.changed();
                    if update {
                        self.press = None;
                    }
                    if update || (self.entries.is_empty() && self.query.is_empty()) {
                        self.refresh();
                    }
                    let cols = 9usize;
                    let side = ((width - 28.) / cols as f32).floor();
                    // End the viewport on a whole row. Reserve separate space for the belt.
                    let available = height - if compact { 211. } else { 268. };
                    let rows = (available / (side + 2.)).floor().clamp(1., 6.);
                    ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
                    let mut scroll = egui::ScrollArea::vertical()
                        .max_height(rows * (side + 2.) - 2.)
                        .auto_shrink([false, false]);
                    if update {
                        scroll = scroll.vertical_scroll_offset(0.);
                    }
                    ui.spacing_mut().item_spacing = egui::vec2(2., 2.);
                    if self.entries.is_empty() {
                        ui.label("No matches");
                    }
                    scroll.show_rows(ui, side, self.entries.len().div_ceil(cols), |ui, rows| {
                        for row in rows {
                            ui.horizontal(|ui| {
                                for (index, stack, label) in
                                    self.entries.iter().skip(row * cols).take(cols)
                                {
                                    let (r, response) = ui
                                        .allocate_exact_size(egui::Vec2::splat(side), slot_sense());
                                    let color = if response.hovered() || response.has_focus() {
                                        Color32::from_rgb(119, 78, 64)
                                    } else {
                                        Color32::from_rgb(48, 49, 69)
                                    };
                                    ui.painter().rect_filled(r, 0., color);
                                    crate::item_art::icon(
                                        ui.painter(),
                                        r.shrink(side * 0.12),
                                        *stack,
                                    );
                                    response.widget_info(|| {
                                        egui::WidgetInfo::labeled(
                                            egui::WidgetType::Button,
                                            true,
                                            label,
                                        )
                                    });
                                    let response = response.on_hover_text(label);
                                    if response.drag_started_by(egui::PointerButton::Primary) {
                                        response.dnd_set_drag_payload(DragStack {
                                            stack: *stack,
                                            source: DragSource::Catalog(*index),
                                        });
                                    }
                                    if let Some(payload) =
                                        response.dnd_release_payload::<DragStack>()
                                        && let DragSource::Slot(slot @ Slot::Belt(_)) =
                                            payload.source
                                    {
                                        cmd = Some(Command::QuickMove(slot));
                                    } else if let Some(key) = number(&response) {
                                        cmd = Some(Command::CreativeAssign(*index, key));
                                    } else if response.clicked() || response.secondary_clicked() {
                                        cmd = Some(
                                            if touch() || response.ctx.input(|i| i.modifiers.shift)
                                            {
                                                Command::CreativeAssign(*index, active as u8)
                                            } else {
                                                Command::CreativePick(
                                                    *index,
                                                    response.secondary_clicked(),
                                                )
                                            },
                                        );
                                    }
                                }
                            });
                        }
                    });
                    ui.add_space(8.);
                    if touch() {
                        ui.label(format!("Tap a stack for slot {}", active + 1));
                    } else if compact {
                        ui.label("Click or drag to the hotbar • 1–9 for a stack");
                    } else {
                        ui.label(format!(
                            "Drag to the hotbar • 1–9 to assign • Shift-click for slot {}",
                            active + 1
                        ));
                    }
                    if crate::game_app::primary(ui, "Done") {
                        cmd = Some(Command::Close);
                    }
                });
            });
        cmd
    }
}
#[test]
fn filtered_items_keep_their_server_palette_indices() {
    let mut palette = Palette {
        query: "red wool".into(),
        ..Default::default()
    };
    palette.refresh();
    assert_eq!(palette.entries.len(), 1);
    let (i, stack, _) = &palette.entries[0];
    assert_eq!((stack.id, stack.meta), (35, 14));
    assert_eq!(
        Some(*stack),
        rustcraft_survival::creative::stack(*i as usize)
    );
}

pub fn hud(
    ctx: &egui::Context,
    actor: &Explorer,
    active: &mut usize,
    palette: &mut Palette,
    wardrobe: &crate::skin::Wardrobe,
    furnace: Option<&Furnace>,
    chest: Option<&[Option<Stack>]>,
) -> Option<Command> {
    let mut cmd = None;
    let catalog_open = matches!(actor.station, Station::Pack)
        && actor.mode == rustcraft_survival::progress::Mode::Creative;
    if matches!(actor.station, Station::Closed)
        || actor.vitals.health == 0
        || palette.panel.guide.is_some()
        || !catalog_open && palette.press.is_some()
        || catalog_open && palette.panel.press.is_some()
    {
        palette.cancel_drag();
        if egui::DragAndDrop::has_payload_of_type::<DragStack>(ctx) {
            egui::DragAndDrop::clear_payload(ctx);
        }
    }
    if matches!(actor.station, Station::Closed) || actor.vitals.health == 0 {
        palette.panel = Default::default();
    }
    if let Some(guide) = &mut palette.panel.guide {
        if guide.show(ctx, actor) {
            palette.close_guide();
        } else {
            palette.typing = guide.typing;
        }
        return None;
    }
    if matches!(actor.station, Station::Closed) || catalog_open {
        belt::draw(ctx, actor, *active, &mut cmd);
    }
    if actor.vitals.health == 0 {
        egui::Window::new("You died")
            .anchor(Align2::CENTER_CENTER, [0., 0.])
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                if actor.mode != rustcraft_survival::progress::Mode::Hardcore
                    && ui.button("Respawn").clicked()
                {
                    cmd = Some(Command::Respawn);
                }
            });
        return cmd;
    }
    if matches!(actor.station, Station::Closed) {
        return None;
    }
    if catalog_open {
        let mut action = palette.show(ctx, *active).or(cmd);
        if !palette.valid_gesture(ctx, actor) && !matches!(action, Some(Command::Close)) {
            action = None;
        }
        inventory::carried(ctx, actor.pack.cursor);
        match action {
            Some(Command::Click(Slot::Belt(index), _)) if touch() => {
                *active = index as usize;
                return None;
            }
            Some(Command::CreativeAssign(_, index))
            | Some(Command::Click(Slot::Belt(index), _)) => *active = index as usize,
            _ => {}
        }
        // The host can receive another change after the last rendered
        // frame. Bind destructive catalog actions to the displayed stack.
        return match action {
            Some(Command::CreativeAssign(index, slot)) => Some(Command::CatalogSlot {
                slot,
                index: Some(index),
                expected: *actor.pack.items.belt.get(usize::from(slot))?,
            }),
            Some(Command::QuickMove(Slot::Belt(slot))) => Some(Command::CatalogSlot {
                slot,
                index: None,
                expected: *actor.pack.items.belt.get(usize::from(slot))?,
            }),
            other => other,
        };
    }
    palette.panel.touch = touch();
    inventory::panel(
        ctx,
        actor,
        wardrobe,
        *active,
        furnace,
        chest,
        &mut palette.panel,
    )
}
