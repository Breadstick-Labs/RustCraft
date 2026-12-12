use eframe::egui::{self, Align2, Color32};
use rustcraft_survival::{
    Furnace, Slot, Stack, item,
    life::{Command, Explorer, Station},
};

fn variant_name(s: Stack) -> String {
    let base = item(s.id).map_or("?", |it| it.name);
    let meta = s.meta as usize & 15;
    let dyes = [
        "White",
        "Orange",
        "Magenta",
        "Light blue",
        "Yellow",
        "Lime",
        "Pink",
        "Gray",
        "Light gray",
        "Cyan",
        "Purple",
        "Blue",
        "Brown",
        "Green",
        "Red",
        "Black",
    ];
    let prefix = match s.id {
        35 => dyes[meta],
        351 => dyes[15 - meta],
        44 | 43 => [
            "Stone",
            "Sandstone",
            "Wood",
            "Cobblestone",
            "Brick",
            "Stone brick",
        ]
        .get(meta)
        .copied()
        .unwrap_or(""),
        6 | 17 | 18 => ["Oak", "Spruce", "Birch"].get(meta).copied().unwrap_or(""),
        98 if meta == 1 => "Mossy",
        98 if meta == 2 => "Cracked",
        263 if meta == 1 => return "Charcoal".into(),
        _ => "",
    };
    if prefix.is_empty() {
        base.to_owned()
    } else {
        format!("{prefix} {base}")
    }
}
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
            variant_name(s)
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
#[derive(Default)]
pub struct Palette {
    query: String,
    pub typing: bool,
    entries: Vec<(u16, Stack, String)>,
}
impl Palette {
    fn refresh(&mut self) {
        let query = self.query.trim().to_lowercase();
        self.entries = rustcraft_survival::creative::PALETTE
            .iter()
            .enumerate()
            .filter_map(|(i, _)| {
                let stack = rustcraft_survival::creative::stack(i)?;
                let label = variant_name(stack);
                (label.to_lowercase().contains(&query) || stack.id.to_string() == query)
                    .then_some((i as u16, stack, label))
            })
            .collect();
    }
    fn show(&mut self, ctx: &egui::Context, active: usize) -> Option<Command> {
        let mut cmd = None;
        let width = (ctx.screen_rect().width() - 62.).clamp(200., 462.);
        egui::Area::new("creative".into())
            .movable(false)
            .anchor(Align2::CENTER_CENTER, [0., -24.])
            .show(ctx, |ui| {
                crate::game_app::menu_frame().show(ui, |ui| {
                    ui.set_width(width);
                    crate::game_app::menu_style(ui);
                    ui.heading("Creative inventory");
                    let input = ui.add(
                        egui::TextEdit::singleline(&mut self.query)
                            .hint_text("Find a block or item")
                            .desired_width(f32::INFINITY)
                            .margin(egui::Margin::symmetric(8, 6)),
                    );
                    self.typing = input.has_focus();
                    let update = input.changed();
                    if update || (self.entries.is_empty() && self.query.is_empty()) {
                        self.refresh();
                    }
                    let cols = 9usize;
                    let side = ((width - 28.) / cols as f32).floor();
                    let mut scroll = egui::ScrollArea::vertical()
                        .max_height((ctx.screen_rect().height() - 315.).clamp(56., side * 6. + 10.))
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
                                    let (r, response) = ui.allocate_exact_size(
                                        egui::Vec2::splat(side),
                                        egui::Sense::click(),
                                    );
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
                                    if response.on_hover_text(label).clicked() {
                                        cmd = Some(Command::CreativeSlot(*index));
                                    }
                                }
                            });
                        }
                    });
                    ui.add_space(8.);
                    ui.label(format!(
                        "Choose a stack for slot {} or click another hotbar slot.",
                        active + 1
                    ));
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
                            grid_button(ui, *s, Slot::Belt(i as u8), i == *active, &mut cmd);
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
        if let Some(Command::Click(Slot::Belt(index), _)) = cmd {
            *active = index as usize;
        }
        return palette.show(ctx, *active);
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
