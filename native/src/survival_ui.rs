use crate::game_app::pad_ui;
use crate::preferences::Button;
use crate::{game_app::tooltip, item_art::paint_slot};
mod beacon;
mod belt;
mod catalog;
mod classic;
mod guide;
mod inventory;
pub(crate) mod menu_icon;
#[cfg(test)]
mod palette_tests;
mod stations;
mod stonecutter;
mod sweep;
mod tabs;
#[cfg(test)]
mod tooltip_tests;
mod workshop;
use eframe::egui::{self, Align2, Color32};
use rustcraft_survival::{
    Furnace, Slot, Stack, creative,
    labels::name,
    life::{Command, Explorer, Station},
};
use rustcraft_voxel::Block;

type MountGear = (
    rustcraft_survival::life::Creature,
    rustcraft_survival::life::horses::Tack,
);

fn side(ctx: &egui::Context) -> f32 {
    // Leave room for equipment, three bag rows and the belt in a short window.
    let screen = ctx.screen_rect();
    ((screen.width() - 16.) / 10.)
        .min((screen.height() - 110.) / 9.)
        .floor()
        .clamp(21., 54.)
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

fn quick_button(ctx: &egui::Context) -> Option<Button> {
    ctx.data(|d| d.get_temp(egui::Id::new("quick_move")))
        .unwrap_or(Some(Button::Shift))
}
fn quick_click(ctx: &egui::Context) -> bool {
    quick_button(ctx).is_some_and(|button| ctx.input(|i| i.focused && button.down(i)))
}
fn quick_hint(ctx: &egui::Context) -> String {
    match quick_button(ctx) {
        None => "Bind Quick move".to_owned(),
        Some(Button::Shift) => "Shift-click".to_owned(),
        Some(button) => format!("{} + click", button.name()),
    }
}

fn number(button: &egui::Response) -> Option<u8> {
    use egui::Key::*;
    if !button.hovered() || button.ctx.wants_keyboard_input() {
        return None;
    }
    if let Some(slot) = button
        .ctx
        .data(|d| d.get_temp::<Option<u8>>(egui::Id::new("inventory_slot")))
    {
        return slot;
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
    grid_button_named(ui, value, index, selected, grid, None);
}

fn grid_button_named(
    ui: &mut egui::Ui,
    value: Option<Stack>,
    index: Slot,
    selected: bool,
    grid: &mut sweep::Grid,
    hint: Option<&str>,
) {
    let button = slot_button(ui, value, index, selected, grid);
    interact_hint(button, value, index, &mut grid.cmd, hint);
}

fn slot_button(
    ui: &mut egui::Ui,
    value: Option<Stack>,
    index: Slot,
    selected: bool,
    grid: &mut sweep::Grid,
) -> egui::Response {
    let side = side(ui.ctx());
    let (rect, button) = ui.allocate_exact_size(egui::Vec2::splat(side), slot_sense());
    draw_button(ui, button, rect, value, index, selected, grid)
}

fn button_at(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    value: Option<Stack>,
    index: Slot,
    grid: &mut sweep::Grid,
) -> egui::Response {
    let response = ui.interact(rect, ui.id().with(index), slot_sense());
    draw_button(ui, response, rect, value, index, false, grid)
}

fn slot_at(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    value: Option<Stack>,
    index: Slot,
    grid: &mut sweep::Grid,
    hint: Option<&str>,
) {
    let response = button_at(ui, rect, value, index, grid);
    interact_hint(response, value, index, &mut grid.cmd, hint);
}

fn draw_button(
    ui: &egui::Ui,
    button: egui::Response,
    rect: egui::Rect,
    value: Option<Stack>,
    index: Slot,
    selected: bool,
    grid: &mut sweep::Grid,
) -> egui::Response {
    let painter = ui.painter();
    classic::well(
        painter,
        rect,
        button.contains_pointer() || button.has_focus(),
        selected,
    );
    // Large output wells keep the same icon and count scale as their inputs.
    let icon = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(side(ui.ctx())));
    paint_slot(painter, icon, index, value);
    grid.slots
        .push((index, rect.intersect(ui.clip_rect()), value));
    if pad_ui::navigation(ui.ctx()).active {
        grid.focus_cell(&button, index);
    }
    button
}

#[cfg(test)]
fn interact(
    response: egui::Response,
    value: Option<Stack>,
    index: Slot,
    cmd: &mut Option<Command>,
) {
    interact_hint(response, value, index, cmd, None)
}

fn interact_hint(
    response: egui::Response,
    value: Option<Stack>,
    index: Slot,
    cmd: &mut Option<Command>,
    hint: Option<&str>,
) {
    let label = hint
        .unwrap_or_else(|| match (value, index) {
            (None, Slot::Armor(i)) => ["Helmet", "Chestplate", "Leggings", "Boots"][i as usize],
            (None, Slot::Offhand) => "Offhand",
            (None, Slot::CraftResult) => "",
            (None, Slot::SmeltInput) => "Add an item to smelt",
            (None, Slot::Fuel) => "Add fuel or one empty bucket",
            (None, Slot::SmeltResult) => "Smelting result",
            (_, Slot::Brew(i @ 0..=4)) => [
                "Left bottle",
                "Middle bottle",
                "Right bottle",
                "Ingredient",
                "Blaze powder fuel",
            ][usize::from(i)],
            _ => "",
        })
        .to_owned();
    interact_named(response, value, index, cmd, label, true);
}

fn interact_named(
    response: egui::Response,
    value: Option<Stack>,
    index: Slot,
    cmd: &mut Option<Command>,
    label: String,
    enabled: bool,
) {
    if let Some(stack) = value {
        if tooltip::item(&response, stack, &label, enabled) {
            return;
        }
        if enabled && response.drag_started_by(egui::PointerButton::Primary) {
            response.dnd_set_drag_payload(DragStack {
                stack,
                source: DragSource::Slot(index),
            });
        }
    } else {
        // An empty cell has no item to inspect. Keep egui's long-touch
        // secondary click so a carried stack can place one into the grid.
        tooltip::hint(&response, &label, enabled);
    }
    if !enabled {
        return;
    }
    let nav = pad_ui::navigation(&response.ctx);
    if response.has_focus() && (nav.split || nav.quick) {
        *cmd = Some(if nav.quick {
            Command::QuickMove(index)
        } else if matches!(index, Slot::CraftResult | Slot::SmeltResult) {
            Command::TakeOutput(index)
        } else {
            Command::Click(index, true)
        });
    } else if let Some(payload) = response.dnd_release_payload::<DragStack>() {
        *cmd = match (payload.source, index) {
            (DragSource::Slot(from), _) => Some(Command::MoveStack(from, index)),
            (DragSource::Catalog(i), Slot::Belt(slot)) => Some(Command::CreativeAssign(i, slot)),
            (DragSource::Catalog(i), Slot::Offhand) => Some(Command::CatalogSlot {
                slot: Slot::Offhand,
                expected: value,
                index: Some(i),
            }),
            _ => None,
        };
    } else if let Some(key) = number(&response) {
        *cmd = Some(Command::SwapBelt(index, key));
    } else if response.clicked() || response.secondary_clicked() {
        *cmd = Some(if quick_click(&response.ctx) {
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
    offhand: Option<Stack>,
}

#[derive(Default)]
pub struct Palette {
    pub crafting_requested: bool,
    pub(crate) preview_belt: Option<[Option<Stack>; 9]>,
    press: Option<PalettePress>,
    query: String,
    tab: tabs::Tab,
    pub typing: bool,
    entries: Vec<(u16, Stack, String)>,
    panel: inventory::Panel,
}
impl Palette {
    fn valid_gesture(&mut self, ctx: &egui::Context, actor: &Explorer) -> bool {
        use egui::{Event, PointerButton};
        if self.press.as_ref().is_some_and(|p| {
            p.cursor != actor.pack.cursor
                || p.belt != actor.pack.items.belt
                || p.offhand != actor.gear.offhand
        }) {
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
                            && matches!(
                                button,
                                PointerButton::Primary
                                    | PointerButton::Secondary
                                    | PointerButton::Middle
                            )
                        {
                            self.press = Some(PalettePress {
                                button,
                                origin: pos,
                                saw_touch: false,
                                cursor: actor.pack.cursor,
                                belt: actor.pack.items.belt,
                                offhand: actor.gear.offhand,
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

    pub fn shulker(&mut self, open: bool) {
        self.panel.shulker = open;
    }
    pub fn horse(&mut self, tack: Option<MountGear>) {
        self.panel.tack = tack;
    }
    pub fn cancel_drag(&mut self) {
        self.press = None;
        self.panel.drag = None;
        self.panel.press = None;
    }

    pub fn guide_depth(&self) -> Option<usize> {
        self.panel.guide.as_ref().map(guide::Guide::depth)
    }

    pub fn back(&mut self, ctx: &egui::Context) -> bool {
        // Escape has always closed the entire guide. Controller B follows
        // the same route as the on-screen Back button while browsing.
        (pad_ui::navigation(ctx).active
            && self.panel.guide.as_mut().is_some_and(guide::Guide::back))
            || self.close_guide()
    }

    pub fn close_guide(&mut self) -> bool {
        if self.panel.guide.take().is_some() {
            self.typing = false;
            return true;
        }
        false
    }

    fn refresh(&mut self) {
        self.entries = creative::search(&self.query)
            .filter(|(_, stack, _)| self.tab.accepts(*stack))
            .collect();
    }
    fn show(&mut self, ctx: &egui::Context, active: usize, carrying: bool) -> Option<Command> {
        let mut cmd = None;
        let width = (ctx.screen_rect().width() - 62.).clamp(200., 462.);
        let height = ctx.screen_rect().height();
        let compact = height < 520.;
        ctx.layer_painter(egui::LayerId::background()).rect_filled(
            ctx.screen_rect(),
            0.,
            Color32::from_black_alpha(85),
        );
        let bias = if compact {
            0.
        } else {
            (height - 520.).clamp(0., 100.) * 0.2
        };
        // The catalog has its own cell size and independent HUD belt.
        let offset = ((ctx.screen_rect().width() - 86.) / 9.)
            .min((height - 112.) / 9.)
            .floor()
            .clamp(21., 40.);
        egui::Area::new("creative".into())
            .movable(false)
            .anchor(Align2::CENTER_CENTER, [0., -(offset + 12.) / 2. - bias])
            .show(ctx, |ui| {
                let frame =
                    crate::game_app::menu_frame().inner_margin(if compact { 10 } else { 16 });
                frame.show(ui, |ui| {
                    ui.set_width(width);
                    crate::game_app::menu_style(ui);
                    let switched = self.tab.show(ui, compact);
                    if switched {
                        // Switching to a category should reveal its first row even
                        // when the last search matched nothing.
                        self.query.clear();
                    }
                    let touch_close = touch();
                    let input = ui
                        .horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.;
                            let available = ui.available_width();
                            if available >= 332. {
                                ui.label(egui::RichText::new(self.tab.label()).strong().size(17.));
                            }
                            let input = ui.add(
                                egui::TextEdit::singleline(&mut self.query)
                                    .hint_text(if available < 332. {
                                        self.tab.label()
                                    } else {
                                        "Find a block or item"
                                    })
                                    .desired_width(
                                        (ui.available_width()
                                            - 12.
                                            - (menu_icon::WIDTH + ui.spacing().item_spacing.x)
                                                * if touch_close { 2. } else { 1. })
                                        .max(50.),
                                    )
                                    .margin(egui::Margin::symmetric(6, 5)),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if touch_close && menu_icon::close(ui, "Close inventory") {
                                        cmd = Some(Command::Close);
                                    }
                                    if menu_icon::book(ui, "Recipes") {
                                        self.panel.guide = Some(guide::Guide::new());
                                    }
                                },
                            );
                            input
                        })
                        .inner;
                    self.typing = input.has_focus();
                    let update = input.changed() || switched;
                    if update {
                        self.press = None;
                    }
                    if update || (self.entries.is_empty() && self.query.is_empty()) {
                        self.refresh();
                    }
                    let cols = 9usize;
                    let side = ((width - 28.) / cols as f32).floor();
                    // End the viewport on a whole row. Reserve separate space for the belt.
                    let help_height = if pad_ui::navigation(ctx).active {
                        24.
                    } else {
                        0.
                    };
                    let available =
                        height - help_height - if compact { 170. } else { 246. + bias * 2. };
                    let rows = (available / (side + 2.)).floor().clamp(1., 6.);
                    ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
                    let mut scroll = egui::ScrollArea::vertical()
                        .max_height(rows * (side + 2.) - 2.)
                        .auto_shrink([false, false]);
                    if update {
                        scroll = scroll.vertical_scroll_offset(0.);
                    }
                    ui.spacing_mut().item_spacing = egui::vec2(2., 2.);
                    let count = self.entries.len().div_ceil(cols).max(1);
                    scroll.show_rows(ui, side, count, |ui, rows| {
                        if self.entries.is_empty() {
                            ui.label("No matches in this tab");
                            return;
                        }
                        for row in rows {
                            ui.horizontal(|ui| {
                                for (index, stack, _) in
                                    self.entries.iter().skip(row * cols).take(cols)
                                {
                                    let (r, response) = ui
                                        .allocate_exact_size(egui::Vec2::splat(side), slot_sense());
                                    classic::well(
                                        ui.painter(),
                                        r,
                                        response.hovered() || response.has_focus(),
                                        false,
                                    );
                                    crate::item_art::icon(
                                        ui.painter(),
                                        r.shrink(side * 0.12),
                                        *stack,
                                    );
                                    let category = if self.query.trim().is_empty() {
                                        ""
                                    } else {
                                        tabs::category(*stack).label()
                                    };
                                    if tooltip::item(&response, *stack, category, true) {
                                        continue;
                                    }
                                    if response.drag_started_by(egui::PointerButton::Primary) {
                                        response.dnd_set_drag_payload(DragStack {
                                            stack: *stack,
                                            source: DragSource::Catalog(*index),
                                        });
                                    }
                                    if let Some(payload) =
                                        response.dnd_release_payload::<DragStack>()
                                        && let DragSource::Slot(
                                            slot @ (Slot::Belt(_) | Slot::Offhand),
                                        ) = payload.source
                                    {
                                        cmd = Some(Command::QuickMove(slot));
                                    } else if let Some(key) = number(&response) {
                                        cmd = Some(Command::CreativeAssign(*index, key));
                                    } else if response.has_focus() && pad_ui::navigation(ctx).quick
                                    {
                                        cmd = Some(Command::CreativeAssign(*index, active as u8));
                                    } else if response.has_focus() && pad_ui::navigation(ctx).split
                                    {
                                        cmd = Some(Command::CreativePick(*index, true));
                                    } else if response.clicked() || response.secondary_clicked() {
                                        cmd = Some(if touch() || quick_click(&response.ctx) {
                                            Command::CreativeAssign(*index, active as u8)
                                        } else {
                                            Command::CreativePick(
                                                *index,
                                                response.secondary_clicked(),
                                            )
                                        });
                                    }
                                }
                            });
                        }
                        pad_ui::scroll(ui);
                    });
                    ui.add_space(8.);
                    if pad_ui::navigation(ctx).active {
                        ui.label("A  Pick    X  Split    Y  Assign    B  Back");
                        ui.label("LB / RB  Slot    LT / RT  Category");
                    } else if touch() {
                        ui.label(format!("Tap for slot {} · Hold to inspect", active + 1));
                    } else if carrying {
                        ui.label("Drag • Left shares • Right adds 1 • Middle fills");
                    } else if compact {
                        ui.label("Drag or use hotbar keys to assign");
                    } else {
                        ui.label(format!(
                            "Drag to the hotbar • Hotbar keys to assign • {} for slot {}",
                            quick_hint(ctx),
                            active + 1
                        ));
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
    assert_eq!(palette.entries.len(), 3);
    for ((i, stack, _), id) in palette.entries.iter().zip([35, 147, 148]) {
        assert_eq!((stack.id, stack.meta), (id, 14));
        assert_eq!(
            Some(*stack),
            rustcraft_survival::creative::stack(*i as usize)
        );
    }
}

pub fn hud(
    ctx: &egui::Context,
    actor: &Explorer,
    active: &mut usize,
    palette: &mut Palette,
    wardrobe: &crate::skin::Wardrobe,
    furnace: Option<(Block, &Furnace)>,
    chest: Option<&[Option<Stack>]>,
) -> Option<Command> {
    tooltip::set_creative(
        ctx,
        actor.mode == rustcraft_survival::progress::Mode::Creative,
    );
    let mut belt = sweep::Grid::default();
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
    if matches!(actor.station, Station::Loom(_) | Station::Cartography(..)) {
        palette.panel.guide = None;
    } else {
        palette.panel.stations = Default::default();
    }
    if !matches!(actor.station, Station::Stonecutter(_)) {
        palette.panel.cutter = Default::default();
    }
    if matches!(
        actor.station,
        Station::Stonecutter(_) | Station::Workshop(..)
    ) {
        palette.panel.guide = None;
    }
    if matches!(actor.station, Station::Pack) && std::mem::take(&mut palette.crafting_requested) {
        palette.panel.guide = Some(guide::Guide::new());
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
        belt::draw(
            ctx,
            actor,
            *active,
            &mut belt,
            palette.preview_belt.as_ref(),
        );
    }
    if actor.vitals.health == 0 {
        let mut cmd = None;
        crate::game_app::dialog(ctx, actor.vitals.death_message(), 340., |ui| {
            if actor.mode != rustcraft_survival::progress::Mode::Hardcore
                && crate::game_app::primary(ui, "Respawn")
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
        let section = pad_ui::navigation(ctx).section;
        *active = (*active as i8 + section).rem_euclid(9) as usize;
        let preview = belt.update(ctx, actor, &mut palette.panel.drag);
        let mut action = palette
            .show(ctx, *active, actor.pack.cursor.is_some())
            .or(belt.cmd);
        if !palette.valid_gesture(ctx, actor) && !matches!(action, Some(Command::Close)) {
            action = None;
        }
        if palette.press.is_none() {
            palette.panel.drag = None;
        }
        inventory::carried(ctx, preview);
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
                slot: Slot::Belt(slot),
                index: Some(index),
                expected: *actor.pack.items.belt.get(usize::from(slot))?,
            }),
            Some(Command::QuickMove(Slot::Offhand)) => Some(Command::CatalogSlot {
                slot: Slot::Offhand,
                expected: actor.gear.offhand,
                index: None,
            }),
            Some(Command::QuickMove(Slot::Belt(slot))) => Some(Command::CatalogSlot {
                slot: Slot::Belt(slot),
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
