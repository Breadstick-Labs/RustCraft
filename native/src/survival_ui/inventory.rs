//! Survival stations share one bag, carried stack, and hotbar.
use super::*;
mod automation;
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
    // A pixel arrow is independent of the available UI font glyphs.
    let unit = (side / 13.).floor().max(1.);
    for (row, width) in [1., 2., 3., 4., 3., 2., 1.].into_iter().enumerate() {
        let left = if (2..=4).contains(&row) { -4. } else { 0. };
        let at = center + egui::vec2(left, row as f32 - 3.5) * unit;
        ui.painter().rect_filled(
            egui::Rect::from_min_size(at, egui::vec2((width - left) * unit, unit)),
            0.,
            crate::game_app::theme::GOLD,
        );
    }
}

fn crafting(ui: &mut egui::Ui, actor: &Explorer, actions: &mut sweep::Grid) {
    let table = matches!(actor.station, Station::Table(_));
    let n = if table { 3 } else { 2 };
    ui.horizontal(|ui| {
        if table {
            let width = 5.4 * side(ui.ctx()) + 12.;
            ui.add_space((ui.available_width() - width).max(0.) * 0.5);
        }
        ui.vertical(|ui| {
            for row in 0..n {
                ui.horizontal(|ui| {
                    for col in 0..n {
                        let i = row * 3 + col;
                        grid_button(
                            ui,
                            actor.pack.grid.slots[i],
                            Slot::Grid(i as u8),
                            false,
                            actions,
                        );
                    }
                });
            }
        });
        let side = side(ui.ctx());
        let (arrow, _) = ui.allocate_exact_size(
            egui::vec2(
                if table { 1.4 } else { 0.79 } * side,
                (side + 3.) * n as f32 - 3.,
            ),
            egui::Sense::hover(),
        );
        craft_arrow(ui, arrow.center(), if table { 1.45 * side } else { side });
        grid_button(
            ui,
            actor.pack.grid.result(table),
            Slot::CraftResult,
            false,
            actions,
        );
    });
}

pub(super) fn recipes(ui: &mut egui::Ui) -> bool {
    ui.scope(|ui| {
        ui.spacing_mut().button_padding = egui::vec2(4., 2.);
        let response = ui.add_sized(
            [74., 28.],
            egui::Button::new(
                egui::RichText::new("Recipes")
                    .strong()
                    .size(15.)
                    .color(crate::game_app::theme::GOLD),
            ),
        );
        crate::game_app::control_edges(&response, ui);
        response.clicked()
    })
    .inner
}

fn equipment(
    ui: &mut egui::Ui,
    wardrobe: &crate::skin::Wardrobe,
    actor: &Explorer,
    active: usize,
    actions: &mut sweep::Grid,
    guide: &mut Option<guide::Guide>,
    touch: bool,
) {
    let side = side(ui.ctx());
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            for (i, item) in actor.gear.armor.iter().enumerate() {
                grid_button(ui, *item, Slot::Armor(i as u8), false, actions);
            }
        });
        let armor = actor
            .gear
            .armor
            .map(|item| item.map_or(0, |s| s.worn_appearance()));
        wardrobe.inventory(
            ui,
            egui::vec2(2.5 * side - 3., 4. * side + 9.),
            armor,
            actor.pack.items.belt[active],
        );
        ui.vertical(|ui| {
            ui.add_space(3. * side + 9.);
            grid_button_named(
                ui,
                actor.gear.offhand,
                Slot::Offhand,
                false,
                actions,
                Some("Offhand"),
            );
        });
        ui.add_space(side * 0.10);
        ui.vertical(|ui| {
            if touch {
                ui.add_space((side * 0.46 - 6.).max(0.));
                if recipes(ui) {
                    *guide = Some(guide::Guide::new());
                }
            } else {
                ui.add_space(side * 0.46);
                ui.label("Crafting");
            }
            ui.add_space(2.);
            crafting(ui, actor, actions);
        });
    });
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

fn enchant_offer(
    ui: &mut egui::Ui,
    actor: &Explorer,
    at: [i32; 3],
    index: u8,
    actions: &mut sweep::Grid,
) -> egui::Rect {
    let cost = actor.gear.offers[usize::from(index)];
    let preview = actor.gear.enchant_preview(index, actor.pack.cursor);
    let affordable = actor.gear.levels >= u32::from(cost);
    let enabled = preview.is_some() && affordable;
    let label = format!("{cost} {}", if cost == 1 { "level" } else { "levels" });
    // Keep a press bound to its original offer even if a host update
    // replaces the station, cursor or prices before release.
    let quote = (
        at,
        index,
        actor.gear.nonce,
        actor.gear.offers,
        actor.pack.cursor.map(|s| (s.id, s.meta, s.count)),
        enabled,
    );
    let button = ui
        .push_id(quote, |ui| {
            ui.add(egui::Button::new(egui::RichText::new(&label).color(
                if enabled {
                    crate::game_app::GOLD
                } else {
                    crate::game_app::HINT
                },
            )))
        })
        .inner;
    let inspecting = if let Some(output) = preview {
        let hint = if affordable {
            format!("Costs {label}")
        } else {
            format!("Requires {label} · You have {}", actor.gear.levels)
        };
        tooltip::item(&button, output, &hint, enabled)
    } else {
        tooltip::hint(
            &button,
            "Pick up one unenchanted piece of eligible equipment",
            false,
        )
    };
    if enabled && !inspecting && button.clicked() {
        actions.cmd = Some(actor.gear.enchant_command(index, actor.pack.cursor));
    }
    button.rect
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
    let mut tap = panel.touch.then_some(&mut panel.tap);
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
        Station::Pack => "Inventory",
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
            let frame = crate::game_app::menu_frame().inner_margin(if compact { 10 } else { 16 });
            frame.show(ui, |ui| {
                crate::game_app::menu_style(ui);
                ui.set_width(side(ctx) * 9. + 24.);
                let pack = matches!(actor.station, Station::Pack);
                let table = matches!(actor.station, Station::Table(_));
                let cooking = matches!(actor.station, Station::Furnace(_))
                    && furnace
                        .is_some_and(|(block, _)| matches!(block.launch_id(), 61 | 62 | 4295));
                ui.horizontal(|ui| {
                    if pack && let Some(mode) = tap.as_deref_mut() {
                        // Reuse the title row to leave every slot in reach on a short screen.
                        ui.spacing_mut().item_spacing.x = 3.;
                        ui.horizontal(|ui| {
                            ui.set_width(ui.available_width() - 71.);
                            mode.controls(ui, actor.pack.cursor.is_some());
                        });
                    } else {
                        if cooking && ui.available_width() < 350. {
                            ui.label(egui::RichText::new(title).size(15.).strong());
                        } else if (pack || table) && ui.available_width() < 350. {
                            ui.label(
                                egui::RichText::new(if pack { "Pack" } else { "Table" }).size(18.),
                            );
                        } else if matches!(
                            actor.station,
                            Station::HopperCart(_) | Station::ChestCart(_) | Station::Horse(_)
                        ) && ui.available_width() < 350.
                        {
                            // Leave the entire Done target clear, even when the
                            // five-slot cart's name needs two lines.
                            let width = ui.available_width() - 68. - ui.spacing().item_spacing.x;
                            ui.add_sized(
                                [width, 30.],
                                egui::Label::new(
                                    egui::RichText::new(title)
                                        .size(18.)
                                        .strong()
                                        .color(crate::game_app::theme::PAPER),
                                )
                                .wrap(),
                            );
                        } else if matches!(actor.station, Station::Cartography(..))
                            && ui.available_width() < 310.
                        {
                            ui.label(egui::RichText::new("Cartography").size(17.).strong());
                        } else if matches!(actor.station, Station::Brew(_) | Station::Workshop(..))
                            && ui.available_width() < 280.
                        {
                            ui.label(
                                egui::RichText::new(title)
                                    .size(18.)
                                    .strong()
                                    .color(crate::game_app::theme::PAPER),
                            );
                        } else {
                            crate::game_app::heading(ui, title);
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let close = if matches!(actor.station, Station::Beacon(_)) {
                            "Cancel"
                        } else {
                            "Done"
                        };
                        let done = ui.add_sized([68., 30.], egui::Button::new(close));
                        crate::game_app::control_edges(&done, ui);
                        if done.clicked() {
                            actions.cmd = Some(Command::Close);
                        }
                        if cooking && recipes(ui) {
                            panel.guide = Some(guide::Guide::cooking());
                        } else if (table || pack && !panel.touch) && recipes(ui) {
                            panel.guide = Some(guide::Guide::new());
                        }
                    });
                });
                ui.separator();
                ui.spacing_mut().item_spacing = egui::vec2(3., 3.);
                if !pack && let Some(mode) = tap.as_deref_mut() {
                    ui.horizontal(|ui| mode.controls(ui, actor.pack.cursor.is_some()));
                }
                let mut station_contents = |ui: &mut egui::Ui| {
                    if let Station::Beacon(at) = actor.station {
                        panel
                            .beacon
                            .show(ui, at, actor.pack.grid.slots[0], &mut actions);
                    } else if let Station::Horse(id) = actor.station {
                        if let Some(slots) = chest {
                            ui.horizontal(|ui| {
                                station::horse(ui, id, panel.tack, &mut actions.cmd);
                                ui.add_space(side(ui.ctx()) * 0.4);
                                ui.vertical(|ui| {
                                    let columns = (slots.len() / 3).max(1);
                                    for (row, cells) in slots.chunks(columns).enumerate() {
                                        ui.horizontal(|ui| {
                                            for (col, item) in cells.iter().enumerate() {
                                                grid_button(
                                                    ui,
                                                    *item,
                                                    Slot::Chest((columns * row + col) as u8),
                                                    false,
                                                    &mut actions,
                                                );
                                            }
                                        });
                                    }
                                });
                            });
                        } else {
                            station::horse(ui, id, panel.tack, &mut actions.cmd);
                        }
                    } else if matches!(actor.station, Station::Loom(_) | Station::Cartography(..)) {
                        panel.stations.show(ui, actor, &mut actions);
                    } else if matches!(actor.station, Station::Stonecutter(_)) {
                        panel.cutter.show(ui, actor, &mut actions);
                    } else if let Station::Workshop(_, kind) = actor.station {
                        workshop::show(ui, actor, kind, &mut actions, &mut panel.workshop);
                    } else if matches!(actor.station, Station::Brew(_)) {
                        if let Some(b) = &actor.gear.stand {
                            // Reserve all three wells even on a short landscape
                            // screen. Headings share the slot row's fixed width.
                            let narrow = ui.available_width() < 260.;
                            let heading = |text| {
                                egui::RichText::new(text).size(if narrow { 13. } else { 15. })
                            };
                            let gap = if narrow { 7. } else { 14. };
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(heading(format!("Fuel {}/20", b.fuel.charges)))
                                        .on_hover_text("Each blaze powder powers 20 batches");
                                    grid_button(
                                        ui,
                                        b.fuel.powder,
                                        Slot::Brew(4),
                                        false,
                                        &mut actions,
                                    );
                                });
                                ui.add_space(gap);
                                ui.vertical(|ui| {
                                    ui.label(heading("Ingredient".to_owned()));
                                    grid_button(
                                        ui,
                                        b.ingredient,
                                        Slot::Brew(3),
                                        false,
                                        &mut actions,
                                    );
                                });
                                ui.add_space(gap);
                                ui.vertical(|ui| {
                                    ui.label(heading("Bottles".to_owned()));
                                    ui.horizontal(|ui| {
                                        for (i, bottle) in b.bottles.iter().enumerate() {
                                            grid_button(
                                                ui,
                                                *bottle,
                                                Slot::Brew(i as u8),
                                                false,
                                                &mut actions,
                                            );
                                        }
                                    });
                                });
                            });
                            station::brewing(ui, b);
                        }
                    } else if let Station::Enchant(at) = actor.station {
                        ui.label("Pick up equipment, then choose an enchantment cost.");
                        ui.horizontal(|ui| {
                            for i in 0..actor.gear.offers.len() {
                                enchant_offer(ui, actor, at, i as u8, &mut actions);
                            }
                        });
                    } else if machine {
                        automation::show(ui, actor, chest, &mut actions);
                    } else if let Some(chest) = chest {
                        for (row, slots) in chest.chunks(9).enumerate() {
                            ui.horizontal(|ui| {
                                if slots.len() == 5 {
                                    ui.add_space(2. * side(ctx));
                                }
                                for (col, slot) in slots.iter().enumerate() {
                                    grid_button(
                                        ui,
                                        *slot,
                                        Slot::Chest((row * 9 + col) as u8),
                                        false,
                                        &mut actions,
                                    );
                                }
                            });
                        }
                    } else if let Some((block, f)) = furnace {
                        ui.horizontal(|ui| {
                            let compact = ui.available_width() < 280.;
                            ui.spacing_mut().item_spacing.x = if compact { 6. } else { 12. };
                            for (label, slot, v) in [
                                ("Input", Slot::SmeltInput, f.input),
                                ("Fuel", Slot::Fuel, f.fuel),
                                ("Result", Slot::SmeltResult, f.output),
                            ] {
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new(label).size(if compact {
                                        14.
                                    } else {
                                        16.
                                    }));
                                    grid_button(ui, v, slot, false, &mut actions);
                                });
                            }
                            station::smelting(ui, block, f);
                        });
                    } else if matches!(actor.station, Station::Pack) {
                        equipment(
                            ui,
                            wardrobe,
                            actor,
                            active,
                            &mut actions,
                            &mut panel.guide,
                            panel.touch,
                        );
                    } else {
                        crafting(ui, actor, &mut actions);
                    }
                };
                // Only the station can scroll. The bag and hotbar always stay
                // in reach, including on a touch screen or with a double chest.
                if pack {
                    ui.scope(station_contents);
                } else {
                    let tools = if tap.is_none() {
                        0.
                    } else if compact {
                        33.
                    } else {
                        41.
                    };
                    let footer = if size.y >= 400. { 30. } else { 0. };
                    let chrome = if compact { 102. } else { 119. };
                    let space = size.y - 4. * side(ctx) - tools - footer - chrome;
                    ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
                    egui::ScrollArea::vertical()
                        .id_salt(std::mem::discriminant(&actor.station))
                        .max_height(space.max(48.))
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            station_contents(ui);
                            pad_ui::scroll(ui);
                        });
                }
                if table && size.y >= 520. {
                    ui.label(egui::RichText::new("Inventory").strong());
                } else {
                    ui.separator();
                }
                for (row, slots) in actor.pack.items.bag.as_chunks::<9>().0.iter().enumerate() {
                    ui.horizontal(|ui| {
                        for (col, s) in slots.iter().enumerate() {
                            grid_button_named(
                                ui,
                                *s,
                                Slot::Bag((row * 9 + col) as u8),
                                false,
                                &mut actions,
                                s.and_then(|stack| actor.books.tag_name(stack)),
                            );
                        }
                    });
                }
                ui.separator();
                ui.horizontal(|ui| {
                    for (i, s) in actor.pack.items.belt.iter().enumerate() {
                        grid_button_named(
                            ui,
                            *s,
                            Slot::Belt(i as u8),
                            i == active,
                            &mut actions,
                            s.and_then(|stack| actor.books.tag_name(stack)),
                        );
                    }
                });
                if size.y >= 400. {
                    ui.add_space(5.);
                    if actor.pack.cursor.is_some() {
                        ui.label(name(actor.pack.cursor));
                    } else if matches!(actor.station, Station::Horse(_)) && chest.is_none() {
                        ui.colored_label(crate::game_app::HINT, "Select a piece, then its slot");
                    } else if matches!(actor.station, Station::Crafter(..))
                        && tap.as_deref().is_none_or(|mode| *mode == Tap::Stack)
                    {
                        ui.colored_label(
                            crate::game_app::HINT,
                            egui::RichText::new("Select empty slots to lock or unlock").size(13.),
                        );
                    } else if let Some(mode) = tap.as_deref() {
                        ui.colored_label(
                            crate::game_app::HINT,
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
                        ui.colored_label(
                            crate::game_app::HINT,
                            egui::RichText::new(help).size(13.),
                        );
                    }
                }
            });
        });
    actions.switch_section(ctx);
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
    fn enchantment_release_must_match_the_entire_pressed_quote() {
        let mut actor = Explorer::default();
        actor.gear.levels = 50;
        actor.gear.offers = [10, 20, 30];
        actor.pack.cursor = Some(Stack::one(278));
        for change in 0..=5 {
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
                _ => target.pack.cursor = Some(Stack::one(276)),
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
