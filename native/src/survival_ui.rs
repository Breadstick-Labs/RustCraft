use eframe::egui::{self, Align2, Color32};
use rustcraft_survival::{
    Furnace, Slot, Stack, item,
    life::{Command, Explorer, Station},
};

fn name(stack: Option<Stack>) -> String {
    stack.map_or_else(String::new, |s| {
        let base = item(s.id).map_or("?", |it| it.name);
        let label = if s.id == 373 {
            rustcraft_survival::alchemy::dose(s.meta as u16).map_or_else(
                || {
                    if s.meta == 0 {
                        "Water bottle".into()
                    } else {
                        "Base potion".into()
                    }
                },
                |d| {
                    format!(
                        "{:?} {}{}",
                        d.effect,
                        d.amplifier + 1,
                        if d.splash { " splash" } else { "" }
                    )
                },
            )
        } else if s.spells().0 != 0 {
            format!("✦ {base}")
        } else {
            base.to_owned()
        };
        if s.count == 1 {
            label
        } else {
            format!("{label} ×{}", s.count)
        }
    })
}
fn grid_button(
    ui: &mut egui::Ui,
    value: Option<Stack>,
    index: Slot,
    selected: bool,
    cmd: &mut Option<Command>,
) {
    let label = name(value);
    let side = ((ui.ctx().screen_rect().width() - 52.) / 9. - 2.).clamp(23., 35.);
    let (rect, button) = ui.allocate_exact_size(egui::Vec2::splat(side), egui::Sense::click());
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        2.,
        if button.hovered() {
            Color32::from_rgb(78, 87, 77)
        } else {
            Color32::from_rgb(43, 49, 45)
        },
    );
    painter.rect_stroke(
        rect,
        2.,
        egui::Stroke::new(
            if selected { 2. } else { 1_f32 },
            if selected {
                Color32::from_rgb(232, 224, 183)
            } else {
                Color32::from_rgb(94, 104, 92)
            },
        ),
        egui::StrokeKind::Inside,
    );
    if let Some(s) = value {
        crate::item_art::icon(painter, rect.shrink(4.), s);
        if s.count > 1 {
            let anchor = rect.right_bottom() - egui::vec2(3., 2.);
            let n = s.count.to_string();
            painter.text(
                anchor + egui::vec2(1., 1.),
                Align2::RIGHT_BOTTOM,
                &n,
                egui::FontId::monospace(12.),
                Color32::BLACK,
            );
            painter.text(
                anchor,
                Align2::RIGHT_BOTTOM,
                n,
                egui::FontId::monospace(12.),
                Color32::WHITE,
            );
        }
        if let Some(def) = item(s.id)
            && def.wear > 0
            && s.damage() > 0
        {
            let remaining = (1. - f32::from(s.damage()) / f32::from(def.wear)).clamp(0., 1.);
            let base = rect.left_bottom() + egui::vec2(3., -4.);
            painter.rect_filled(
                egui::Rect::from_min_size(base, egui::vec2(side - 6., 2.)),
                0.,
                Color32::BLACK,
            );
            painter.rect_filled(
                egui::Rect::from_min_size(base, egui::vec2((side - 6.) * remaining, 2.)),
                0.,
                Color32::from_rgb(
                    (210. * (1. - remaining)) as u8,
                    (100. + 120. * remaining) as u8,
                    69,
                ),
            );
        }
    }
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
        ui.label(label);
        if let Some(s) = value
            && s.id != 373
        {
            for (name, level) in s.spells().names() {
                ui.label(format!("{name} {level}"));
            }
        }
    });
    if response.clicked() || response.secondary_clicked() {
        *cmd = Some(Command::Click(index, response.secondary_clicked()));
    }
}
pub fn hud(
    ctx: &egui::Context,
    actor: &Explorer,
    active: usize,
    furnace: Option<&Furnace>,
    chest: Option<&[Option<Stack>]>,
) -> Option<Command> {
    let mut cmd = None;
    egui::Area::new("survival_belt".into())
        .anchor(Align2::CENTER_BOTTOM, [0., -10.])
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_black_alpha(205))
                .inner_margin(6)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 2.;
                    if actor.mode != rustcraft_survival::progress::Mode::Creative {
                        crate::vital_hud::draw(ui, actor);
                    }
                    ui.horizontal(|ui| {
                        if actor.journey.dimension
                            != rustcraft_survival::travel::Dimension::Overworld
                        {
                            ui.label(format!("{:?}", actor.journey.dimension));
                        }
                        if actor.progress > 0. {
                            ui.add(
                                egui::ProgressBar::new(actor.progress)
                                    .desired_width(90.)
                                    .text("Mining"),
                            );
                        }
                    });
                    ui.horizontal(|ui| {
                        for (i, s) in actor.pack.items.belt.iter().enumerate() {
                            grid_button(ui, *s, Slot::Belt(i as u8), i == active, &mut cmd);
                        }
                    });
                });
        });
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
    if matches!(actor.station, Station::Pack)
        && actor.mode == rustcraft_survival::progress::Mode::Creative
    {
        egui::Window::new("Creative inventory")
            .anchor(Align2::CENTER_CENTER, [0., -15.])
            .default_width(510.)
            .show(ctx, |ui| {
                ui.label(format!("Select a stack for hotbar slot {}", active + 1));
                egui::ScrollArea::vertical()
                    .max_height(ctx.screen_rect().height() * 0.55)
                    .show(ui, |ui| {
                        for (row, stacks) in
                            rustcraft_survival::creative::PALETTE.chunks(6).enumerate()
                        {
                            ui.horizontal_wrapped(|ui| {
                                for (col, &(id, meta)) in stacks.iter().enumerate() {
                                    let base = item(id).map_or("Item", |i| i.name);
                                    let label = if meta == 0 {
                                        base.into()
                                    } else {
                                        format!("{base} · {meta}")
                                    };
                                    if ui.button(label).clicked() {
                                        cmd = Some(Command::CreativeSlot((row * 6 + col) as u16));
                                    }
                                }
                            });
                        }
                    });
                if ui.button("Done").clicked() {
                    cmd = Some(Command::Close);
                }
            });
        return cmd;
    }
    let title = match actor.station {
        Station::Chest(_) if chest.is_some_and(|slots| slots.len() > 27) => "Large chest",
        Station::Brew(_) => "Brewing stand",
        Station::Enchant(_) => "Enchanting table",
        Station::Chest(_) => "Chest",
        Station::Pack => "Inventory",
        Station::Table(_) => "Crafting table",
        Station::Furnace(_) => "Furnace",
        _ => unreachable!(),
    };
    egui::Window::new(title)
        .anchor(Align2::CENTER_CENTER, [0., -16.])
        .resizable(false)
        .collapsible(false)
        .show(ctx, |ui| {
            if matches!(actor.station, Station::Pack) {
                ui.horizontal(|ui| {
                    for (i, label) in ["Helmet", "Chestplate", "Leggings", "Boots"]
                        .iter()
                        .enumerate()
                    {
                        ui.vertical(|ui| {
                            ui.label(*label);
                            grid_button(
                                ui,
                                actor.gear.armor[i],
                                Slot::Armor(i as u8),
                                false,
                                &mut cmd,
                            );
                        });
                    }
                });
            }
            if matches!(actor.station, Station::Brew(_)) {
                if let Some(b) = &actor.gear.stand {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label("Ingredient");
                            grid_button(ui, b.ingredient, Slot::Brew(3), false, &mut cmd);
                        });
                        for (i, bottle) in b.bottles.iter().enumerate() {
                            ui.vertical(|ui| {
                                ui.label("Bottle");
                                grid_button(ui, *bottle, Slot::Brew(i as u8), false, &mut cmd);
                            });
                        }
                    });
                    if b.remaining > 0 {
                        ui.add(
                            egui::ProgressBar::new(1. - f32::from(b.remaining) / 400.)
                                .text("Brewing"),
                        );
                    }
                }
            } else if matches!(actor.station, Station::Enchant(_)) {
                ui.label("Pick up equipment, then choose an enchantment cost.");
                ui.horizontal(|ui| {
                    for (i, cost) in actor.gear.offers.iter().enumerate() {
                        if ui
                            .add_enabled(
                                actor.pack.cursor.is_some()
                                    && actor.gear.levels >= u32::from(*cost),
                                egui::Button::new(format!("{cost} levels")),
                            )
                            .clicked()
                        {
                            cmd = Some(Command::Enchant(i as u8));
                        }
                    }
                });
            } else if let Some(chest) = chest {
                for (row, slots) in chest.as_chunks::<9>().0.iter().enumerate() {
                    ui.horizontal(|ui| {
                        for (col, slot) in slots.iter().enumerate() {
                            grid_button(
                                ui,
                                *slot,
                                Slot::Chest((row * 9 + col) as u8),
                                false,
                                &mut cmd,
                            );
                        }
                    });
                }
            } else if let Some(f) = furnace {
                ui.horizontal(|ui| {
                    for (label, slot, v) in [
                        ("Input", Slot::SmeltInput, f.input),
                        ("Fuel", Slot::Fuel, f.fuel),
                        ("Result", Slot::SmeltResult, f.output),
                    ] {
                        ui.vertical(|ui| {
                            ui.label(label);
                            grid_button(ui, v, slot, false, &mut cmd);
                        });
                    }
                    ui.add(
                        egui::ProgressBar::new(f32::from(f.cook_ticks) / 200.)
                            .desired_width(90.)
                            .text("Smelting"),
                    );
                });
            } else {
                let table = matches!(actor.station, Station::Table(_));
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        let n = if table { 3 } else { 2 };
                        for row in 0..n {
                            ui.horizontal(|ui| {
                                for col in 0..n {
                                    let i = row * 3 + col;
                                    grid_button(
                                        ui,
                                        actor.pack.grid.slots[i],
                                        Slot::Grid(i as u8),
                                        false,
                                        &mut cmd,
                                    );
                                }
                            });
                        }
                    });
                    ui.label("→");
                    grid_button(
                        ui,
                        actor.pack.grid.result(table),
                        Slot::CraftResult,
                        false,
                        &mut cmd,
                    );
                });
            }
            ui.separator();
            for (row, slots) in actor.pack.items.bag.as_chunks::<9>().0.iter().enumerate() {
                ui.horizontal(|ui| {
                    for (col, s) in slots.iter().enumerate() {
                        grid_button(ui, *s, Slot::Bag((row * 9 + col) as u8), false, &mut cmd);
                    }
                });
            }
            ui.separator();
            ui.horizontal(|ui| {
                for (i, s) in actor.pack.items.belt.iter().enumerate() {
                    grid_button(ui, *s, Slot::Belt(i as u8), false, &mut cmd);
                }
            });
            if actor.pack.cursor.is_some() {
                ui.label(format!("Holding {}", name(actor.pack.cursor)));
            }
            ui.horizontal(|ui| {
                ui.weak("Right-click to split or place one");
                if ui.button("Done").clicked() {
                    cmd = Some(Command::Close);
                }
            });
        });
    cmd
}
