//! Survival stations share one bag, carried stack, and hotbar.
use super::*;
mod automation;
mod pack;
mod station;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tap {
    #[default]
    Stack,
    Single,
    Quick,
}

impl Tap {
    // Use exactly the same host-validated operations as mouse and keyboard.
    fn command(self, cmd: Command) -> Command {
        match (self, cmd) {
            (Self::Single, Command::Click(slot, _)) => Command::Click(slot, true),
            (Self::Quick, Command::Click(slot, false) | Command::TakeOutput(slot)) => {
                Command::QuickMove(slot)
            }
            (_, cmd) => cmd,
        }
    }

    fn controls(&mut self, ui: &mut egui::Ui, carrying: bool) {
        if carrying && *self == Self::Quick {
            *self = Self::Stack;
        }
        let width = (ui.available_width() - 6.) / 3.;
        let short = width < 62.;
        let height = if ui.ctx().screen_rect().height() < 520. {
            30.
        } else {
            38.
        };
        ui.spacing_mut().button_padding = egui::vec2(2., 3.);
        for (mode, label) in [
            (Self::Stack, "Stack"),
            (
                Self::Single,
                if !carrying {
                    "Split"
                } else if short {
                    "One"
                } else {
                    "Place 1"
                },
            ),
            (Self::Quick, "Quick"),
        ] {
            let button =
                egui::Button::new(egui::RichText::new(label).size(if short { 14. } else { 16. }))
                    .min_size(egui::vec2(width, height))
                    .selected(*self == mode);
            if ui
                .add_enabled(!carrying || mode != Self::Quick, button)
                .clicked()
            {
                *self = mode;
            }
        }
    }
}

pub(super) fn craft_arrow(ui: &egui::Ui, center: egui::Pos2, side: f32) {
    classic::arrow(
        ui.painter(),
        egui::Rect::from_center_size(center, egui::vec2(0.70, 0.51) * side),
        0.,
    );
}

fn crafting(ui: &mut egui::Ui, actor: &Explorer, actions: &mut sweep::Grid) {
    let layout = classic::Layout::new(ui, 54.);
    for (i, &value) in actor.pack.grid.slots.iter().enumerate() {
        let cell = layout.cell(29. + (i % 3) as f32 * 18., (i / 3) as f32 * 18.);
        slot_at(ui, cell, value, Slot::Grid(i as u8), actions, None);
    }
    layout.arrow(ui, 90., 18., 0.);
    slot_at(
        ui,
        layout.rect(119., 14., 26., 26.),
        actor
            .books
            .paper_result
            .or_else(|| actor.pack.grid.result(true)),
        Slot::CraftResult,
        actions,
        Some(actor.pack.grid.shield_hint().unwrap_or("Crafting result")),
    );
}

fn equipment(
    ui: &mut egui::Ui,
    wardrobe: &crate::skin::Wardrobe,
    actor: &Explorer,
    active: usize,
    actions: &mut sweep::Grid,
) -> classic::Layout {
    let layout = classic::Layout::new(ui, 72.);
    for (i, &item) in actor.gear.armor.iter().enumerate() {
        slot_at(
            ui,
            layout.cell(7., 18. * i as f32),
            item,
            Slot::Armor(i as u8),
            actions,
            None,
        );
    }
    let portrait = layout.rect(25., 0., 50., 72.);
    ui.scope_builder(egui::UiBuilder::new().max_rect(portrait), |ui| {
        let armor = actor
            .gear
            .armor
            .map(|item| item.map_or(0, |s| s.worn_appearance()));
        wardrobe.inventory(
            ui,
            portrait.size(),
            armor,
            actor.pack.items.belt[active],
            actor.offhand_view(),
        );
    });
    slot_at(
        ui,
        layout.cell(76., 54.),
        actor.gear.offhand,
        Slot::Offhand,
        actions,
        Some(
            actor
                .gear
                .offhand
                .and_then(|s| actor.books.tag_name(s))
                .unwrap_or("Offhand"),
        ),
    );
    for i in [0, 1, 3, 4] {
        let cell = layout.cell(97. + (i % 3) as f32 * 18., 10. + (i / 3) as f32 * 18.);
        slot_at(
            ui,
            cell,
            actor.pack.grid.slots[i],
            Slot::Grid(i as u8),
            actions,
            None,
        );
    }
    classic::arrow(ui.painter(), layout.rect(134., 21., 16., 13.), 0.);
    slot_at(
        ui,
        layout.cell(153., 20.),
        actor
            .books
            .paper_result
            .or_else(|| actor.pack.grid.result(false)),
        Slot::CraftResult,
        actions,
        Some(actor.pack.grid.shield_hint().unwrap_or("Crafting result")),
    );
    layout
}

#[derive(Default)]
pub(super) struct Panel {
    pub shulker: bool,
    pub touch: bool,
    pub beacon: beacon::Selection,
    pub tack: Option<MountGear>,
    pub cutter: stonecutter::Selection,
    pub stations: stations::Selection,
    workshop: workshop::Feedback,
    pub guide: Option<guide::Guide>,
    pub drag: Option<sweep::Drag>,
    pub press: Option<sweep::Press>,
    tap: Tap,
}

fn waiting(ui: &mut egui::Ui) {
    let area = classic::Layout::new(ui, 54.);
    ui.painter().text(
        area.rect(7., 0., 162., 54.).center(),
        Align2::CENTER_CENTER,
        "Waiting for inventory…",
        egui::FontId::proportional(14.),
        classic::INK,
    );
}

fn enchanting(ui: &mut egui::Ui, actor: &Explorer, at: [i32; 3], actions: &mut sweep::Grid) {
    let layout = classic::Layout::new(ui, 58.);
    // The offer uses the carried item, levels and any required lapis in the pack.
    let held = layout.cell(14., 32.);
    classic::well(ui.painter(), held, false, false);
    paint_slot(ui.painter(), held, Slot::Grid(0), actor.pack.cursor);
    let hint = ui.interact(held, ui.id().with("enchant_target"), egui::Sense::hover());
    let prompt = if actor.gear.can_enchant_books() {
        "Pick up one book or piece of equipment to enchant it"
    } else {
        "Pick up equipment to enchant it"
    };
    let description = if actor.enchant_lapis_costs()[0] > 0 {
        format!(
            "{prompt} · {} lapis lazuli in inventory",
            actor.lapis_count()
        )
    } else {
        prompt.to_owned()
    };
    tooltip::hint(&hint, &description, false);
    ui.painter().text(
        layout.rect(33., 32., 23., 18.).center(),
        Align2::CENTER_CENTER,
        format!("{} XP", actor.gear.levels),
        egui::FontId::proportional((layout.unit * 7.).clamp(11., 16.)),
        classic::INK,
    );
    crate::item_art::icon(
        ui.painter(),
        layout.rect(20., 0., 26., 26.),
        Stack::one(340),
    );
    for i in 0..3 {
        let rect = layout.rect(59., 19. * i as f32, 108., 19.);
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            enchant_offer(ui, actor, at, i, actions);
        });
    }
}

fn enchant_offer(
    ui: &mut egui::Ui,
    actor: &Explorer,
    at: [i32; 3],
    index: u8,
    actions: &mut sweep::Grid,
) -> egui::Rect {
    let cost = actor.gear.offers[usize::from(index)];
    let preview = actor.gear.enchant_preview(index, actor.pack.cursor);
    let lapis = actor.enchant_lapis_costs()[usize::from(index)];
    let available = actor.lapis_count();
    let affordable = actor.gear.levels >= u32::from(cost) && available >= u16::from(lapis);
    let enabled = preview.is_some() && affordable;
    let levels = format!("{cost} {}", if cost == 1 { "level" } else { "levels" });
    // Keep all three prices visible on the narrowest nine-slot panel.
    let label = if lapis > 0 {
        format!("{levels} + {lapis} lapis")
    } else {
        levels
    };
    // Keep a press bound to its original offer even if a host update
    // replaces the station, cursor or prices before release.
    let quote = (
        at,
        index,
        actor.gear.nonce,
        actor.gear.offers,
        lapis,
        actor.pack.cursor.map(|s| (s.id, s.meta, s.count)),
        enabled,
    );
    let button = ui
        .push_id(quote, |ui| {
            let size = egui::vec2(
                ui.available_width().min(324.),
                (classic::scale(ui.ctx()) * 19.).round(),
            );
            let button = ui.add_sized(
                size,
                egui::Button::new(egui::RichText::new(&label).size(15.).color(if enabled {
                    Color32::WHITE
                } else {
                    classic::INK
                }))
                .fill(if enabled {
                    classic::BOARD
                } else {
                    Color32::from_rgb(180, 166, 137)
                }),
            );
            classic::bevel(
                ui.painter(),
                button.rect,
                2.,
                Color32::from_gray(229),
                classic::BOARD,
            );
            button
        })
        .inner;
    let inspecting = if let Some(output) = preview {
        let hint = if affordable {
            format!("Costs {label}")
        } else if lapis > 0 {
            format!(
                "Requires {label} · You have {} levels and {available} lapis",
                actor.gear.levels
            )
        } else {
            format!("Requires {label} · You have {}", actor.gear.levels)
        };
        tooltip::item(&button, output, &hint, enabled)
    } else {
        tooltip::hint(
            &button,
            if actor.gear.can_enchant_books() {
                "No offer here. Try another price, a plain book or unenchanted equipment."
            } else {
                "Pick up one unenchanted piece of eligible equipment"
            },
            false,
        )
    };
    if enabled && !inspecting && button.clicked() {
        actions.cmd = Some(actor.gear.enchant_command(index, actor.pack.cursor));
    }
    button.rect
}

fn station_header(
    ui: &mut egui::Ui,
    title: &str,
    station: &Station,
    kiln: Option<Block>,
    touch: bool,
    guide: &mut Option<guide::Guide>,
    actions: &mut sweep::Grid,
) {
    let table = matches!(station, Station::Table(_));
    let beacon = matches!(station, Station::Beacon(_));
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 30.),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            let small = ui.available_width() < 300.;
            let font = if small {
                13.
            } else {
                (9. * classic::scale(ui.ctx())).clamp(16., 22.)
            };
            ui.label(
                egui::RichText::new(title)
                    .size(font)
                    .strong()
                    .color(classic::INK),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if beacon {
                    ui.spacing_mut().button_padding.x = 3.;
                    let cancel = ui.add_sized(
                        [58., 30.],
                        egui::Button::new(egui::RichText::new("Cancel").size(15.)),
                    );
                    crate::game_app::control_edges(&cancel, ui);
                    if cancel.clicked() {
                        actions.cmd = Some(Command::Close);
                    }
                } else if touch && menu_icon::close(ui, "Close station") {
                    actions.cmd = Some(Command::Close);
                }
                if (table || kiln.is_some()) && menu_icon::book(ui, "Recipes") {
                    *guide = Some(match kiln {
                        Some(block) => guide::Guide::kiln(block),
                        None => guide::Guide::new(),
                    });
                }
            });
        },
    );
}

pub(super) fn panel(
    ctx: &egui::Context,
    actor: &Explorer,
    wardrobe: &crate::skin::Wardrobe,
    active: usize,
    furnace: Option<(Block, &Furnace)>,
    chest: Option<&[Option<Stack>]>,
    panel: &mut Panel,
) -> Option<Command> {
    let touch = panel.touch;
    let mut tap = touch.then_some(&mut panel.tap);
    let mut actions = sweep::Grid::default();
    let title = match actor.station {
        Station::Chest(_) if panel.shulker => "Shulker Box",
        Station::Chest(_) if chest.is_some_and(|slots| slots.len() > 27) => "Large chest",
        Station::Brew(_) => "Brewing Stand",
        Station::Enchant(_) => "Enchanting table",
        Station::Chest(_) => "Chest",
        Station::Dropper(_) => {
            rustcraft_survival::item(rustcraft_voxel::Block::Dropper.launch_id())
                .unwrap()
                .name
        }
        Station::Crafter(..) => {
            rustcraft_survival::item(rustcraft_voxel::Block::Crafter.launch_id())
                .unwrap()
                .name
        }
        Station::Hopper(_) => "Item Hopper",
        Station::HopperCart(_) if chest.is_some_and(|s| s.len() == 27) => "Chest boat",
        Station::HopperCart(_) => "Minecart with Hopper",
        Station::ChestCart(_) => "Minecart with Chest",
        Station::Pack => "",
        Station::Horse(_) if chest.is_some() => "Gear and chest",
        Station::Horse(_) => "Mount gear",
        Station::Table(_) => "Crafting table",
        Station::Beacon(_) => "Beacon",
        Station::Loom(_) => "Loom",
        Station::Cartography(..) => "Cartography Table",
        Station::Stonecutter(_) => "Stonecutter",
        Station::Workshop(_, kind) => kind.title(),
        Station::Furnace(_) => match furnace.map(|(block, _)| block.launch_id()) {
            Some(4294) => "Blast Furnace",
            Some(4295) => "Smoker",
            _ => "Furnace",
        },
        _ => unreachable!(),
    };
    let size = ctx.screen_rect().size();
    let machine = matches!(actor.station, Station::Crafter(..) | Station::Dropper(_));
    let compact = size.y < 520.;
    ctx.layer_painter(egui::LayerId::background()).rect_filled(
        ctx.screen_rect(),
        0.,
        Color32::from_black_alpha(98),
    );
    egui::Area::new("inventory_panel".into())
        .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .movable(false)
        .show(ctx, |ui| {
            let unit = classic::scale(ctx);
            let rim = (7. * unit).round() as i8;
            let frame = egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(rim, if compact { 7 } else { 12 }))
                .fill(classic::FACE)
                .stroke((unit.round(), Color32::BLACK));
            let response = frame.show(ui, |ui| {
                crate::game_app::menu_style(ui);
                ui.set_width(side(ctx) * 9.);
                ui.spacing_mut().item_spacing = egui::vec2(3., 3.);
                let pack = matches!(actor.station, Station::Pack);
                let table = matches!(actor.station, Station::Table(_));
                if !pack {
                    let kiln = furnace
                        .filter(|_| matches!(actor.station, Station::Furnace(_)))
                        .map(|(block, _)| block);
                    station_header(
                        ui,
                        title,
                        &actor.station,
                        kiln,
                        touch,
                        &mut panel.guide,
                        &mut actions,
                    );
                }
                if let Some(mode) = tap.as_deref_mut() {
                    ui.horizontal(|ui| mode.controls(ui, actor.pack.cursor.is_some()));
                }
                if !pack || touch {
                    ui.add_space(2.);
                }
                let mut station_contents = |ui: &mut egui::Ui| {
                    if let Station::Beacon(at) = actor.station {
                        panel
                            .beacon
                            .show(ui, at, actor.pack.grid.slots[0], &mut actions);
                    } else if let Station::Horse(id) = actor.station {
                        station::horse(ui, id, panel.tack, chest, &mut actions);
                    } else if matches!(actor.station, Station::Loom(_) | Station::Cartography(..)) {
                        panel.stations.show(ui, actor, &mut actions);
                    } else if matches!(actor.station, Station::Stonecutter(_)) {
                        panel.cutter.show(ui, actor, &mut actions);
                    } else if let Station::Workshop(_, kind) = actor.station {
                        workshop::show(ui, actor, kind, &mut actions, &mut panel.workshop);
                    } else if matches!(actor.station, Station::Brew(_)) {
                        if let Some(stand) = &actor.gear.stand {
                            station::brewing(ui, stand, &mut actions);
                        } else {
                            waiting(ui);
                        }
                    } else if let Station::Enchant(at) = actor.station {
                        enchanting(ui, actor, at, &mut actions);
                    } else if machine {
                        automation::show(ui, actor, chest, &mut actions);
                    } else if matches!(actor.station, Station::Furnace(_)) {
                        if let Some((block, f)) = furnace {
                            station::smelting(ui, block, f, &mut actions);
                        } else {
                            waiting(ui);
                        }
                    } else if pack {
                        let layout = equipment(ui, wardrobe, actor, active, &mut actions);
                        pack::controls(ui, layout, touch, &mut panel.guide, &mut actions);
                    } else if table {
                        crafting(ui, actor, &mut actions);
                    } else if let Some(slots) = chest {
                        let layout = classic::Layout::new(ui, 18. * slots.len().div_ceil(9) as f32);
                        let left = if slots.len() == 5 { 43. } else { 7. };
                        for (i, &value) in slots.iter().enumerate() {
                            let cell =
                                layout.cell(left + (i % 9) as f32 * 18., (i / 9) as f32 * 18.);
                            slot_at(ui, cell, value, Slot::Chest(i as u8), &mut actions, None);
                        }
                    } else {
                        waiting(ui);
                    }
                };
                // Scroll only the station. Reserve the bag and belt even on
                // landscape phones, including the touch gesture toolbar.
                let footer = if size.y >= 400. { 28. } else { 0. };
                let available = size.y
                    - (ui.cursor().top() - ui.min_rect().top())
                    - 80. * unit
                    - footer
                    - if compact { 26. } else { 40. };
                if pack {
                    ui.scope(station_contents);
                } else {
                    ui.spacing_mut().scroll = egui::style::ScrollStyle::floating();
                    egui::ScrollArea::vertical()
                        .id_salt(std::mem::discriminant(&actor.station))
                        .max_height(available.max(3. * side(ctx)))
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            station_contents(ui);
                            pad_ui::scroll(ui);
                        });
                }
                let gap = if pack {
                    4.
                } else if size.y >= 500. {
                    13.
                } else {
                    6.
                };
                ui.spacing_mut().item_spacing.y = 0.;
                let layout = classic::Layout::new(ui, gap + 76.);
                if gap >= 13. {
                    ui.painter().text(
                        layout.origin + egui::vec2(7., 6.) * unit,
                        Align2::LEFT_CENTER,
                        "Inventory",
                        egui::FontId::proportional((unit * 8.).clamp(13., 19.)),
                        classic::INK,
                    );
                }
                for (i, &value) in actor.pack.items.bag.iter().enumerate() {
                    let cell = layout.cell(7. + (i % 9) as f32 * 18., gap + (i / 9) as f32 * 18.);
                    slot_at(
                        ui,
                        cell,
                        value,
                        Slot::Bag(i as u8),
                        &mut actions,
                        value.and_then(|s| actor.books.tag_name(s)),
                    );
                }
                for (i, &value) in actor.pack.items.belt.iter().enumerate() {
                    let cell = layout.cell(7. + i as f32 * 18., gap + 58.);
                    let index = Slot::Belt(i as u8);
                    let response = ui.interact(cell, ui.id().with(index), slot_sense());
                    let button =
                        draw_button(ui, response, cell, value, index, i == active, &mut actions);
                    interact_hint(
                        button,
                        value,
                        index,
                        &mut actions.cmd,
                        value.and_then(|s| actor.books.tag_name(s)),
                    );
                }
                if size.y >= 400. && (!pack || touch) {
                    ui.add_space(5.);
                    ui.visuals_mut().override_text_color = Some(classic::INK);
                    ui.style_mut().override_font_id = Some(egui::FontId::proportional(13.));
                    if actor.pack.cursor.is_some() {
                        ui.add(egui::Label::new(name(actor.pack.cursor)).truncate());
                    } else if matches!(actor.station, Station::Horse(_)) && chest.is_none() {
                        ui.colored_label(classic::INK, "Select a piece, then its slot");
                    } else if matches!(actor.station, Station::Crafter(..))
                        && tap.as_deref().is_none_or(|mode| *mode == Tap::Stack)
                    {
                        ui.colored_label(
                            classic::INK,
                            egui::RichText::new("Select empty slots to lock or unlock").size(13.),
                        );
                    } else if let Some(mode) = tap.as_deref() {
                        ui.colored_label(
                            classic::INK,
                            match mode {
                                Tap::Stack => "Tap to move • Hold to inspect",
                                Tap::Single => "Take half • Place one per tap",
                                Tap::Quick => "Transfer stacks • Take all results",
                            },
                        );
                    } else if pad_ui::navigation(ctx).active {
                        ui.label("LB / RB  Switch section");
                    } else {
                        let mut help =
                            format!("Right-drag to spread • {} to move", quick_hint(ctx));
                        if ui.available_width() >= 355. {
                            help.push_str(" • Hotbar keys to swap");
                        }
                        ui.colored_label(classic::INK, egui::RichText::new(help).size(13.));
                    }
                }
            });
            classic::bevel(
                ui.painter(),
                response.response.rect.shrink(unit.round()),
                (2. * unit).round(),
                Color32::WHITE,
                Color32::from_gray(85),
            );
        });
    actions.switch_section(ctx);
    // Never preview a sweep into a cell that the station refuses. Keep
    // occupied cells in the hit list for ordinary pickup and swap commands.
    actions.shulker = panel.shulker;
    let preview = actions.update(ctx, actor, &mut panel.drag);
    if !panel.touch
        || machine
        || panel.press.is_some()
        || matches!(
            actor.station,
            Station::Loom(_)
                | Station::Cartography(..)
                | Station::Workshop(..)
                | Station::Beacon(_)
        )
    {
        actions.check_press(ctx, actor, &mut panel.press);
        if panel.press.is_none() {
            panel.drag = None;
        }
    }
    carried(ctx, preview);
    actions
        .cmd
        .map(|c| tap.map_or(Tap::Stack, |mode| *mode).command(c))
        .and_then(|command| match actor.station {
            Station::Workshop(..) => panel.workshop.command(actor, command),
            _ => panel.cutter.command(actor, command),
        })
        .and_then(|command| panel.stations.command(actor, command))
}

// Both quoted stations use the regular result well and inventory gestures.
// Never forward a gesture on that well as an ordinary crafting command.
pub(super) fn result_command(
    cmd: Command,
    take: impl FnOnce(rustcraft_survival::stonecutting::Target) -> Option<Command>,
) -> Option<Command> {
    use rustcraft_survival::stonecutting::Target;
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
    take(target)
}

pub(super) fn carried(ctx: &egui::Context, cursor: Option<Stack>) {
    if let Some(stack) =
        cursor.or_else(|| egui::DragAndDrop::payload::<super::DragStack>(ctx).map(|v| v.stack))
        && let Some(pos) = (if pad_ui::navigation(ctx).active {
            pad_ui::target(ctx).map(|r| r.rect.right_top())
        } else {
            ctx.pointer_hover_pos()
        })
    {
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            "carried_stack".into(),
        ));
        let extent = egui::Vec2::splat(side(ctx) * 0.77);
        let rect = egui::Rect::from_center_size(pos - egui::vec2(5., 6.), extent);
        crate::item_art::icon(&painter, rect, stack);
        if stack.is_bundle() {
            crate::item_art::slot::paint_bar(&painter, rect, stack);
        }
        if stack.count > 1 {
            for (delta, color) in [
                (egui::vec2(1., 1.), Color32::BLACK),
                (egui::Vec2::ZERO, Color32::WHITE),
            ] {
                painter.text(
                    rect.right_bottom() + delta,
                    Align2::RIGHT_BOTTOM,
                    stack.count.to_string(),
                    egui::FontId::monospace(13.),
                    color,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offhand_tooltips_follow_the_current_tag_in_the_pack_and_creative_palette() {
        for creative in [false, true] {
            let ctx = egui::Context::default();
            crate::item_art::install(&ctx, &crate::textures::original());
            let wardrobe = crate::skin::Wardrobe::new(&ctx, crate::skin::ranger());
            let mut actor = Explorer::default();
            actor.station = Station::Pack;
            if creative {
                actor.mode = rustcraft_survival::progress::Mode::Creative;
            }
            actor.gear.offhand = Stack::checked(421, 8, 1);
            actor.books.tags.push((8, "Otto".into()));
            let frame = |actor: &Explorer, pointer: Option<egui::Pos2>| {
                let mut actions = sweep::Grid::default();
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(960., 720.),
                        )),
                        time: Some(ctx.cumulative_pass_nr() as f64 * 0.2),
                        events: pointer.into_iter().map(egui::Event::PointerMoved).collect(),
                        ..Default::default()
                    },
                    |ctx| {
                        if creative {
                            crate::survival_ui::belt::draw(ctx, actor, 0, &mut actions, None);
                        } else {
                            egui::CentralPanel::default().show(ctx, |ui| {
                                equipment(ui, &wardrobe, actor, 0, &mut actions);
                            });
                        }
                    },
                );
                let pos = actions
                    .slots
                    .iter()
                    .find(|v| v.0 == Slot::Offhand)
                    .unwrap()
                    .1
                    .center();
                let named = output.shapes.iter().any(|s| {
                    matches!(&s.shape,
                    egui::Shape::Text(t) if t.galley.text().contains("Otto"))
                });
                (pos, named)
            };
            for _ in 0..3 {
                frame(&actor, None);
            }
            let pos = frame(&actor, None).0;
            frame(&actor, Some(pos));
            for _ in 0..3 {
                frame(&actor, None);
            }
            assert!(frame(&actor, None).1, "creative={creative}");
            actor.gear.offhand = Some(Stack::one(421));
            assert!(!frame(&actor, None).1);
        }
    }

    #[test]
    fn enchantment_release_must_match_the_entire_pressed_quote() {
        let mut actor = Explorer::default();
        // Exercise the host menu as received by a remote player.
        actor.gear = serde_json::from_value(serde_json::json!({
            "levels": 50, "offers": [10, 20, 30], "lapis_required": true,
        }))
        .unwrap();
        actor.pack.cursor = Some(Stack::one(278));
        actor.pack.items.bag[0] = Some(Stack::one(775));
        for change in 0..=7 {
            let ctx = egui::Context::default();
            let mut at = [1, 2, 3];
            let mut target = actor.clone();
            let mut pos = egui::Pos2::ZERO;
            let frame = |actor: &Explorer, at, pos, pressed: Option<bool>| {
                let mut input = egui::RawInput::default();
                if let Some(pressed) = pressed {
                    input.events.push(egui::Event::PointerMoved(pos));
                    input.events.push(egui::Event::PointerButton {
                        pos,
                        pressed,
                        button: egui::PointerButton::Primary,
                        modifiers: egui::Modifiers::NONE,
                    });
                }
                let mut actions = sweep::Grid::default();
                let mut center = pos;
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        center = enchant_offer(ui, actor, at, 0, &mut actions).center();
                    });
                });
                (center, actions.cmd)
            };
            pos = frame(&actor, at, pos, None).0;
            assert!(frame(&actor, at, pos, Some(true)).1.is_none());
            match change {
                0 => (),
                1 => at[0] += 1,
                2 => target.gear.nonce += 1,
                3 => target.gear.offers[2] += 1,
                4 => target.pack.cursor.as_mut().unwrap().meta = 1,
                5 => target.pack.cursor = Some(Stack::one(276)),
                6 => target.pack.items.bag[0] = None,
                _ => target.mode = rustcraft_survival::progress::Mode::Creative,
            }
            assert!(target.gear.enchant_preview(0, target.pack.cursor).is_some());
            let command = frame(&target, at, pos, Some(false)).1;
            assert_eq!(command.is_some(), change == 0, "case {change}");
        }
    }

    #[test]
    fn touch_stack_split_and_quick_preserve_hold_and_output_behavior() {
        let from = Slot::Bag(5);
        let tap = Command::Click(from, false);
        let hold = Command::Click(from, true);
        assert!(matches!(
            Tap::Stack.command(tap),
            Command::Click(Slot::Bag(5), false)
        ));
        assert!(matches!(
            Tap::Single.command(tap),
            Command::Click(Slot::Bag(5), true)
        ));
        assert!(matches!(
            Tap::Quick.command(tap),
            Command::QuickMove(Slot::Bag(5))
        ));
        for mode in [Tap::Stack, Tap::Single, Tap::Quick] {
            assert!(matches!(
                mode.command(hold),
                Command::Click(Slot::Bag(5), true)
            ));
            assert!(matches!(mode.command(Command::Close), Command::Close));
        }
        for slot in [Slot::CraftResult, Slot::SmeltResult] {
            let take = Command::TakeOutput(slot);
            assert!(matches!(Tap::Single.command(take), Command::TakeOutput(s) if s == slot));
            assert!(matches!(Tap::Quick.command(take), Command::QuickMove(s) if s == slot));
        }
    }

    #[test]
    fn inventory_projects_the_selected_skin_with_and_without_equipment() {
        let ctx = egui::Context::default();
        crate::item_art::install(&ctx, &crate::textures::original());
        let wardrobe = crate::skin::Wardrobe::new(&ctx, crate::skin::ranger());
        let mut actor = Explorer::default();
        actor.station = Station::Pack;
        actor.pack.grid.slots[0] = Some(Stack::one(17));
        for size in [
            egui::vec2(810., 304.),
            egui::vec2(320., 568.),
            egui::vec2(390., 700.),
            egui::vec2(1024., 768.),
            egui::vec2(480., 340.),
            egui::vec2(568., 365.),
            egui::vec2(622., 391.),
            egui::vec2(640., 400.),
            egui::vec2(688., 421.),
            egui::vec2(704., 439.),
            egui::vec2(800., 472.),
            egui::vec2(854., 480.),
            egui::vec2(836., 500.),
            egui::vec2(912., 520.),
            egui::vec2(1280., 720.),
            egui::vec2(480., 340.),
        ] {
            for (equipped, touch) in [(false, false), (true, false), (false, true), (true, true)] {
                actor.gear.armor =
                    [306, 307, 300, 301].map(|id| equipped.then_some(Stack::one(id)));
                actor.gear.offhand = equipped.then_some(Stack::one(700));
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                let draw = || {
                    ctx.run(
                        egui::RawInput {
                            screen_rect: Some(screen),
                            events: vec![egui::Event::PointerMoved(screen.center())],
                            ..Default::default()
                        },
                        |ctx| {
                            let mut state = Panel {
                                touch,
                                tap: Tap::Single,
                                ..Default::default()
                            };
                            assert!(
                                panel(ctx, &actor, &wardrobe, 0, None, None, &mut state).is_none()
                            );
                        },
                    )
                };
                // egui measures the area and then centers it on the next pass.
                let _ = draw();
                let output = draw();
                let mut count = 0;
                let mut slots = Vec::new();
                for shape in &output.shapes {
                    if let egui::Shape::Rect(r) = &shape.shape
                        && r.rect.size() == egui::Vec2::splat(side(&ctx))
                        && r.stroke.width > 0.
                    {
                        assert!(
                            shape.clip_rect.intersect(screen).contains_rect(r.rect),
                            "{size:?} clips slot {} at {:?} to {:?}",
                            slots.len(),
                            r.rect,
                            shape.clip_rect
                        );
                        assert!(slots.iter().all(|&s| !r.rect.shrink(0.5).intersects(s)));
                        slots.push(r.rect);
                    }
                    if let egui::Shape::Mesh(mesh) = &shape.shape
                        && mesh.texture_id == wardrobe.texture.id()
                    {
                        assert!(mesh.vertices.iter().all(|v| screen.contains(v.pos)));
                        count += mesh.vertices.len();
                    }
                }
                // Four armor, offhand, five crafting, 27 bag, nine hotbar.
                assert_eq!(slots.len(), 46, "inventory at {size:?}");
                assert!(count >= 48);
            }
        }
    }
}

#[cfg(test)]
mod gestures;

#[test]
fn a_worktable_previews_a_stonecutter_and_six_walls() {
    let ctx = egui::Context::default();
    crate::item_art::install(&ctx, &crate::textures::original());
    let preview = |actor: &Explorer| {
        let mut actions = sweep::Grid::default();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| crafting(ui, actor, &mut actions));
        });
        actions
            .slots
            .iter()
            .find(|s| s.0 == Slot::CraftResult)
            .unwrap()
            .2
    };
    let mut actor = Explorer::default();
    actor.station = Station::Table([0; 3]);
    actor.pack.grid.slots[1] = Some(Stack::one(265));
    actor.pack.grid.slots[3..6].fill(Some(Stack::one(1)));
    assert_eq!(preview(&actor), Some(Stack::one(149)));
    actor.pack.grid.slots[..6].fill(Some(Stack::one(45)));
    assert_eq!(
        preview(&actor),
        Some(Stack {
            count: 6,
            ..Stack::one(150)
        })
    );
}

#[cfg(test)]
mod journeys;
