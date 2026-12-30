//! Describe the current local or host snapshot. Reopening a menu isn't a completion event.
use super::*;
use rustcraft_survival::alchemy::{BREW_TICKS, BrewingStand, flask};

fn brew_status(b: &BrewingStand) -> String {
    let filled = b.bottles.iter().flatten().count();
    let eligible = b.brewable_bottles();
    if filled == 0 {
        "Add a bottle".into()
    } else if !b.bottles.iter().flatten().any(|&s| flask(s)) {
        "Add water or a potion".into()
    } else if b.ingredient.is_none() {
        "Add an ingredient".into()
    } else if eligible == 0 {
        "No match • Change ingredient".into()
    } else if b.remaining == 0 && !b.fuel.ready() {
        "Add blaze powder to Fuel".into()
    } else {
        let state = if b.remaining > 0 { "Brewing" } else { "Ready" };
        let mut label = if eligible == filled {
            state.to_owned()
        } else {
            format!("{state} {eligible} of {filled}")
        };
        if b.remaining > 0 {
            label.push_str(&format!(" • {}s", b.remaining.div_ceil(20)));
        }
        label
    }
}

fn label(ui: &egui::Ui, rect: egui::Rect, text: impl ToString) {
    let text = text.to_string();
    let size = (classic::scale(ui.ctx()) * 7.).clamp(12., 17.);
    let p = ui.painter();
    let font = egui::FontId::proportional(size);
    let galley = p.layout_no_wrap(text.clone(), font, classic::INK);
    let size = size.min(size * rect.width() / galley.size().x);
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(size),
        classic::INK,
    );
}

pub(super) fn brewing(ui: &mut egui::Ui, b: &BrewingStand, grid: &mut sweep::Grid) {
    let layout = classic::Layout::new(ui, 72.);
    let p = ui.painter().clone();
    let pipe = |x, y, w, h| {
        let r = layout.rect(x, y, w, h);
        p.rect_filled(r, 0., classic::WELL);
        classic::bevel(&p, r, 1., classic::INK, Color32::WHITE);
    };
    pipe(31., 12., 16., 4.);
    pipe(43., 12., 4., 19.);
    pipe(43., 28., 36., 4.);
    for x in [80., 85., 90.] {
        pipe(x, 15., 3., 29.);
    }
    pipe(64., 30., 18., 4.);
    pipe(91., 30., 19., 4.);
    let fill = (18. * f32::from(b.fuel.charges) / 20.).ceil();
    p.rect_filled(layout.rect(16., 21., 18., 3.), 0., classic::WELL);
    if fill > 0. {
        p.rect_filled(
            layout.rect(16., 21., fill, 3.),
            0.,
            Color32::from_rgb(226, 121, 17),
        );
    }
    let arrow = layout.rect(100., 1., 5., 25.);
    p.rect_filled(arrow, 0., classic::WELL);
    for i in 0..4 {
        p.rect_filled(
            layout.rect(98. + i as f32, 24. + i as f32, 9. - 2. * i as f32, 1.),
            0.,
            classic::WELL,
        );
    }
    if b.remaining > 0 {
        let progress = 1. - f32::from(b.remaining) / f32::from(BREW_TICKS);
        p.rect_filled(
            layout.rect(100., 1., 5., (25. * progress).ceil()),
            0.,
            Color32::WHITE,
        );
        for i in 0..4 {
            let y = (b.remaining / 2 + i * 6) % 24;
            let bubble = layout.rect(63. + f32::from(y % 5), y.into(), 3., 3.);
            p.rect_filled(bubble, 0., Color32::WHITE);
            p.rect_filled(bubble.shrink(layout.unit), 0., classic::WELL);
        }
    }
    label(
        ui,
        layout.rect(7., 36., 44., 10.),
        format!("Fuel {}/20", b.fuel.charges),
    );
    label(ui, layout.rect(109., 0., 56., 10.), "Ingredient");
    label(ui, layout.rect(121., 37., 45., 11.), "Bottles");
    label(ui, layout.rect(7., 60., 162., 12.), brew_status(b));
    slot_at(
        ui,
        layout.cell(16., 0.),
        b.fuel.powder,
        Slot::Brew(4),
        grid,
        None,
    );
    slot_at(
        ui,
        layout.cell(78., 0.),
        b.ingredient,
        Slot::Brew(3),
        grid,
        None,
    );
    for (i, (x, y)) in [(55., 34.), (78., 41.), (101., 34.)]
        .into_iter()
        .enumerate()
    {
        slot_at(
            ui,
            layout.cell(x, y),
            b.bottles[i],
            Slot::Brew(i as u8),
            grid,
            None,
        );
    }
}

fn furnace_status(block: Block, f: &Furnace) -> &'static str {
    let Some(input) = f.input else {
        return if f.output.is_some() {
            "Take result"
        } else {
            "Add input"
        };
    };
    if Furnace::result_at(block, input).is_none() {
        "No recipe"
    } else if f.product_at(block).is_none() {
        "Take result"
    } else if f.cook_ticks > 0 && f.burn_left > 0 {
        match block.launch_id() {
            4294 => "Blasting",
            4295 => "Smoking",
            _ => "Smelting",
        }
    } else if f.burn_left > 0 || f.fuel.is_some_and(|s| s.fuel_ticks() > 0) {
        "Ready"
    } else if f.fuel.is_some() {
        "Swap fuel"
    } else {
        "Add fuel"
    }
}

fn cook_progress(block: Block, f: &Furnace) -> f32 {
    f32::from(f.cook_ticks) / f32::from(f.recipe_ticks(block))
}

// The flame fills from the bottom. Older saves lack a total for the
// current burn, so use Horizon's 200-tick fallback until the next ignition.
fn flame_rows(f: &Furnace) -> usize {
    if f.burn_left == 0 {
        return 0;
    }
    let total = if f.burn_total == 0 { 200 } else { f.burn_total };
    1 + (usize::from(f.burn_left.min(total)) * 13).div_ceil(usize::from(total))
}

pub(super) fn smelting(ui: &mut egui::Ui, block: Block, f: &Furnace, grid: &mut sweep::Grid) {
    let layout = classic::Layout::new(ui, 54.);
    layout.arrow(ui, 80., 18., cook_progress(block, f));
    let lit = flame_rows(f);
    let phase = if lit > 0 {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(125));
        ui.input(|i| (i.time * 8.) as usize % 4)
    } else {
        0
    };
    // Snap shared edges together so fractional UI scales leave no gaps between rows.
    let flame_rect = |x: f32, y: f32, w: f32, h: f32| {
        let corner = |x, y| layout.origin + (egui::vec2(x, y) * layout.unit).round();
        egui::Rect::from_min_max(corner(x, y), corner(x + w, y + h))
    };
    // Flicker within the gauge without moving its fill line.
    for (i, x) in [57., 61., 65.].into_iter().enumerate() {
        let height = [[10, 14, 11], [14, 11, 9], [11, 10, 14], [9, 14, 10]][phase][i];
        for row in 0..height {
            let bend = [1., 0., 1., 2., 1.][row / 3];
            let y = 32. - row as f32;
            if row >= lit {
                let steam = flame_rect(x + bend, y, 2., 1.);
                ui.painter().rect_filled(steam, 0., classic::WELL);
                ui.painter()
                    .rect_filled(flame_rect(x + bend + 2., y, 1., 1.), 0., Color32::WHITE);
                continue;
            }
            let (offset, width) = if row < 5 {
                (0., 4.)
            } else if row < 8 {
                (bend - 1., 3.)
            } else {
                (bend, 2.)
            };
            ui.painter().rect_filled(
                flame_rect(x + offset, y, width, 1.),
                0.,
                Color32::from_rgb(239, 88, 12),
            );
            if row < height / 2 {
                ui.painter().rect_filled(
                    flame_rect(x + bend, y, 2., 1.),
                    0.,
                    Color32::from_rgb(255, 197, 30),
                );
            }
        }
    }
    if lit > 0 {
        let base = lit.min(3) as f32;
        ui.painter().rect_filled(
            flame_rect(58., 33. - base, 10., base),
            0.,
            Color32::from_rgb(255, 231, 100),
        );
    }
    label(ui, layout.rect(8., 3., 42., 12.), "Input");
    label(ui, layout.rect(8., 39., 42., 12.), "Fuel");
    label(ui, layout.rect(139., 21., 30., 12.), "Result");
    label(ui, layout.rect(77., 1., 74., 11.), furnace_status(block, f));
    slot_at(
        ui,
        layout.cell(55., 0.),
        f.input,
        Slot::SmeltInput,
        grid,
        None,
    );
    slot_at(ui, layout.cell(55., 36.), f.fuel, Slot::Fuel, grid, None);
    slot_at(
        ui,
        layout.rect(111., 14., 26., 26.),
        f.output,
        Slot::SmeltResult,
        grid,
        None,
    );
}

pub(super) fn horse(
    ui: &mut egui::Ui,
    id: u64,
    tack: Option<MountGear>,
    cargo: Option<&[Option<Stack>]>,
    grid: &mut sweep::Grid,
) {
    use rustcraft_survival::life::horses::TackSlot;
    let Some((kind, tack)) = tack else {
        ui.colored_label(classic::INK, "Waiting for the mount…");
        return;
    };
    let layout = classic::Layout::new(ui, 54.);
    let mut y = 0.;
    for (slot, caption, ghost) in [
        (TackSlot::Saddle, "Saddle", 329),
        (
            TackSlot::Armor,
            "Armor",
            if kind.nautilus() { 527 } else { 417 },
        ),
    ] {
        let (caption, ghost) = if slot == TackSlot::Armor && TackSlot::can_decorate(kind) {
            ("Carpet", 171)
        } else if slot.allowed(kind) {
            (caption, ghost)
        } else {
            continue;
        };
        let stack = tack.get(slot);
        let rect = layout.cell(7., y);
        let response = ui.interact(rect, ui.id().with((id, ghost)), egui::Sense::click());
        let size = rect.width();
        let p = ui.painter();
        classic::well(
            p,
            rect,
            response.contains_pointer() || response.has_focus(),
            false,
        );
        crate::item_art::icon(
            p,
            rect.shrink(size * 0.1),
            stack.unwrap_or(Stack::one(ghost)),
        );
        if stack.is_none() {
            p.rect_filled(rect.shrink(2.), 0., Color32::from_black_alpha(152));
        }
        let inspecting = match stack {
            Some(item) => tooltip::item(&response, item, "", true),
            None => tooltip::hint(&response, caption, true),
        };
        if !inspecting && (response.clicked() || response.secondary_clicked()) {
            grid.cmd = Some(Command::HorseSlot {
                id,
                slot,
                expected: stack,
            });
        }
        label(ui, layout.rect(26., y, 47., 18.), caption);
        y += 18.;
    }
    if let Some(slots) = cargo {
        let columns = (slots.len() / 3).max(1);
        for (i, &value) in slots.iter().enumerate() {
            let rect = layout.cell(79. + 18. * (i % columns) as f32, 18. * (i / columns) as f32);
            slot_at(ui, rect, value, Slot::Chest(i as u8), grid, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kilns_use_the_open_stations_recipes_and_duration() {
        for (block, wrong, input, label, progress) in [
            (
                Block::LitBlastFurnaceEast,
                Block::Smoker,
                256,
                "Blasting",
                0.5,
            ),
            (
                Block::LitBlastFurnaceEast,
                Block::Smoker,
                722,
                "Blasting",
                0.5,
            ),
            (
                Block::LitBlastFurnaceEast,
                Block::Smoker,
                604,
                "Blasting",
                0.5,
            ),
            (
                Block::LitSmokerWest,
                Block::BlastFurnace,
                365,
                "Smoking",
                0.5,
            ),
        ] {
            let mut f = Furnace {
                input: Some(Stack::one(input)),
                fuel: Some(Stack::one(263)),
                ..Default::default()
            };
            assert_eq!(furnace_status(wrong, &f), "No recipe");
            assert_eq!(furnace_status(block, &f), "Ready");
            for _ in 0..50 {
                f.tick_at(block);
            }
            assert_eq!(furnace_status(block, &f), label);
            assert_eq!(cook_progress(block, &f), progress);
            assert_eq!(cook_progress(Block::Furnace, &f), 0.25);
            if matches!(input, 256 | 722) {
                f.cook_ticks = 150;
                assert_eq!(cook_progress(block, &f), 0.75);
            }
            f.output = Some(Stack::one(1));
            assert_eq!(furnace_status(block, &f), "Take result");
        }
    }

    #[test]
    fn work_needs_the_right_recipe_space_and_heat() {
        let mut f = Furnace::default();
        assert_eq!(furnace_status(Block::Furnace, &f), "Add input");
        f.input = Some(Stack::one(265));
        assert_eq!(furnace_status(Block::Furnace, &f), "No recipe");
        f.input = Some(Stack::one(15));
        assert_eq!(furnace_status(Block::Furnace, &f), "Add fuel");
        f.fuel = Some(Stack::one(325));
        assert_eq!(furnace_status(Block::Furnace, &f), "Swap fuel");
        f.fuel = Some(Stack::one(263));
        assert_eq!(furnace_status(Block::Furnace, &f), "Ready");
        f.tick();
        assert_eq!(furnace_status(Block::Furnace, &f), "Smelting");
        for _ in 1..200 {
            f.tick();
        }
        assert_eq!(furnace_status(Block::Furnace, &f), "Take result");
        f.input = Some(Stack::one(15));
        assert_eq!(furnace_status(Block::Furnace, &f), "Ready");
        f.output.as_mut().unwrap().count = 64;
        assert_eq!(furnace_status(Block::Furnace, &f), "Take result");
        f.output = Some(Stack::one(266));
        assert_eq!(furnace_status(Block::Furnace, &f), "Take result");

        let mut b = BrewingStand::default();
        assert_eq!(brew_status(&b), "Add a bottle");
        b.bottles[0] = Some(Stack::one(373));
        assert_eq!(brew_status(&b), "Add an ingredient");
        b.bottles[1] = Some(Stack {
            meta: 16,
            ..Stack::one(373)
        });
        b.ingredient = Some(Stack {
            count: 2,
            ..Stack::one(372)
        });
        assert_eq!(brew_status(&b), "Add blaze powder to Fuel");
        b.fuel.powder = Some(Stack::one(377));
        assert_eq!(brew_status(&b), "Ready 1 of 2");
        b.tick();
        assert_eq!(brew_status(&b), "Brewing 1 of 2 • 20s");
        for _ in 0..400 {
            b.tick();
        }
        assert_eq!(brew_status(&b), "No match • Change ingredient");
    }

    fn check_frame(
        ctx: &egui::Context,
        screen: egui::Rect,
        output: egui::FullOutput,
        labels: &[&str],
    ) -> Vec<egui::Rect> {
        let mut found = vec![];
        let mut slots = vec![];
        for shape in output.shapes {
            let visible = shape.clip_rect.intersect(screen).expand(1.);
            match shape.shape {
                egui::Shape::Text(t) if labels.contains(&t.galley.text()) => {
                    let bounds = egui::Rect::from_min_size(t.pos, t.galley.size());
                    assert!(
                        visible.contains_rect(bounds),
                        "{} clipped at {screen:?}",
                        t.galley.text()
                    );
                    assert_eq!(
                        t.galley.rows.len(),
                        1,
                        "{} wrapped at {screen:?}",
                        t.galley.text()
                    );
                    found.push(t.galley.text().to_owned());
                }
                egui::Shape::Rect(r) if crate::survival_ui::classic::is_slot(ctx, &r) => {
                    slots.push(r.rect)
                }
                _ => {}
            }
        }
        assert_eq!(found, labels);
        slots
    }

    #[test]
    fn stations_keep_the_entire_bag_and_hotbar_in_view() {
        let ctx = egui::Context::default();
        crate::item_art::install(&ctx, &crate::textures::original());
        let wardrobe = crate::skin::Wardrobe::new(&ctx, crate::skin::ranger());
        let chest = [None; 54];
        let furnace = Furnace::default();
        for station in [
            Station::Table([0; 3]),
            Station::Brew([0; 3]),
            Station::Furnace([0; 3]),
            Station::Enchant([0; 3]),
            Station::Chest([0; 3]),
            Station::Dropper([0; 3]),
            Station::Crafter([0; 3], 0x101),
            Station::Hopper([0; 3]),
            Station::HopperCart(1),
            Station::ChestCart(1),
            Station::Workshop([0; 3], rustcraft_survival::workshop::Kind::Anvil),
            Station::Workshop([0; 3], rustcraft_survival::workshop::Kind::Grindstone),
            Station::Workshop([0; 3], rustcraft_survival::workshop::Kind::Smithing),
        ] {
            let mut actor = Explorer::default();
            actor.station = station;
            actor.gear.stand = Some(Default::default());
            actor.gear.offers = [1, 3, 6];
            let chest = match actor.station {
                Station::Chest(_) => Some(chest.as_slice()),
                Station::ChestCart(_) => Some(&chest[..27]),
                Station::Dropper(_) | Station::Crafter(..) => Some(&chest[..9]),
                Station::Hopper(_) | Station::HopperCart(_) => Some(&chest[..5]),
                _ => None,
            };
            let furnace =
                matches!(actor.station, Station::Furnace(_)).then_some((Block::Furnace, &furnace));
            for touch in [false, true] {
                let mut state = Panel {
                    touch,
                    ..Default::default()
                };
                for [w, h] in [
                    [1280., 720.],
                    [480., 340.],
                    [810., 304.],
                    [832., 304.],
                    [320., 568.],
                    [390., 700.],
                    [520., 400.],
                    [635., 520.],
                ] {
                    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h));
                    let mut frame = || {
                        ctx.run(
                            egui::RawInput {
                                screen_rect: Some(screen),
                                ..Default::default()
                            },
                            |ctx| {
                                assert!(
                                    panel(ctx, &actor, &wardrobe, 0, furnace, chest, &mut state)
                                        .is_none()
                                );
                            },
                        )
                    };
                    for _ in 0..3 {
                        let _ = frame();
                    }
                    let out = frame();
                    let buttons: Vec<_> = out
                        .shapes
                        .iter()
                        .filter_map(|shape| match &shape.shape {
                            egui::Shape::Rect(r)
                                if r.rect.size() == egui::vec2(menu_icon::WIDTH, 30.) =>
                            {
                                assert!(shape.clip_rect.intersect(screen).contains_rect(r.rect));
                                Some(r.rect)
                            }
                            _ => None,
                        })
                        .collect();
                    let book = matches!(actor.station, Station::Table(_) | Station::Furnace(_));
                    assert_eq!(
                        buttons.len(),
                        usize::from(touch) + usize::from(book),
                        "{:?} {screen:?}",
                        actor.station
                    );
                    if buttons.len() == 2 {
                        assert!(!buttons[0].intersects(buttons[1]));
                    }
                    if let Some(title) = match actor.station {
                        Station::HopperCart(_) => Some("Minecart with Hopper"),
                        Station::ChestCart(_) => Some("Minecart with Chest"),
                        Station::Crafter(..) => Some("Crafter"),
                        Station::Dropper(_) => Some("Dropper"),
                        _ => None,
                    } {
                        let text = |name: &str| {
                            out.shapes
                                .iter()
                                .find_map(|s| {
                                    let egui::Shape::Text(t) = &s.shape else {
                                        return None;
                                    };
                                    if t.galley.text() != name {
                                        return None;
                                    }
                                    let box_ = egui::Rect::from_min_size(t.pos, t.galley.size());
                                    assert!(
                                        s.clip_rect
                                            .intersect(screen)
                                            .expand(1.)
                                            .contains_rect(box_),
                                        "{name} {screen:?}"
                                    );
                                    assert!(t.galley.rows.len() <= 2);
                                    Some(box_)
                                })
                                .unwrap()
                        };
                        if matches!(actor.station, Station::Crafter(..)) {
                            text("Preview");
                            text("No recipe");
                        }
                        let title = text(title);
                        assert!(buttons.iter().all(|b| title.right() < b.left()));
                    }
                    for shape in &out.shapes {
                        if let egui::Shape::Text(t) = &shape.shape {
                            let label = t.galley.text();
                            assert!(!matches!(label, "Done" | "Recipes"));
                            if matches!(actor.station, Station::Furnace(_)) {
                                assert!(!label.starts_with("Fuel "));
                            }
                        }
                    }
                    // Station controls paint first. The last 36 wells must always
                    // be outside the collapsed or scrolled station viewport.
                    let expected = match actor.station {
                        Station::Workshop(_, kind) => 37 + usize::from(kind.inputs()),
                        Station::Crafter(..) => 46,
                        Station::Dropper(_) => 45,
                        _ => 36,
                    };
                    let slots: Vec<_> = out
                        .shapes
                        .iter()
                        .rev()
                        .filter_map(|s| match &s.shape {
                            egui::Shape::Rect(r)
                                if crate::survival_ui::classic::is_slot(&ctx, r) =>
                            {
                                Some((r.rect, s.clip_rect.intersect(screen)))
                            }
                            _ => None,
                        })
                        .take(expected)
                        .collect();
                    assert_eq!(
                        slots.len(),
                        expected,
                        "{:?} {screen:?} {touch}",
                        actor.station
                    );
                    if matches!(actor.station, Station::Workshop(..)) && h >= 500. {
                        let hint = out
                            .shapes
                            .iter()
                            .find_map(|s| match &s.shape {
                                egui::Shape::Text(t) if t.galley.text().starts_with("Add ") => {
                                    let rect = t.visual_bounding_rect();
                                    assert!(s.clip_rect.intersect(screen).contains_rect(rect));
                                    Some(rect)
                                }
                                _ => None,
                            })
                            .expect("workshop input hint");
                        // The result and inputs precede the bag in paint order.
                        assert!(
                            slots[36..].iter().all(|(r, _)| r.bottom() < hint.top()),
                            "{:?} {screen:?} hint overlaps the diagram",
                            actor.station
                        );
                        assert!(slots[..36].iter().all(|(r, _)| r.top() > hint.bottom()));
                    }
                    for (i, (r, clip)) in slots.into_iter().enumerate() {
                        assert!(
                            clip.contains_rect(r),
                            "{:?} {screen:?} touch {touch} cell {i} at {r:?} clipped to {clip:?}",
                            actor.station
                        );
                    }
                    if touch {
                        let pos = buttons
                            .iter()
                            .max_by(|a, b| a.left().total_cmp(&b.left()))
                            .unwrap()
                            .center();
                        let mut cmd = None;
                        let _ = ctx.run(
                            egui::RawInput {
                                screen_rect: Some(screen),
                                events: [true, false]
                                    .map(|pressed| egui::Event::PointerButton {
                                        pos,
                                        button: egui::PointerButton::Primary,
                                        pressed,
                                        modifiers: egui::Modifiers::NONE,
                                    })
                                    .into(),
                                ..Default::default()
                            },
                            |ctx| {
                                cmd = panel(ctx, &actor, &wardrobe, 0, furnace, chest, &mut state);
                            },
                        );
                        assert!(
                            matches!(cmd, Some(Command::Close)),
                            "{:?} {screen:?}",
                            actor.station
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn stand_and_container_slots_dispatch_pointer_key_and_touch_commands() {
        use egui::{Event, Modifiers, PointerButton, Pos2, Rect};
        use rustcraft_survival::life::{Creature, horses::TackSlot};
        for (size, touch) in [
            (egui::vec2(810., 304.), false),
            (egui::vec2(320., 568.), true),
            (egui::vec2(480., 340.), true),
            (egui::vec2(1280., 720.), false),
        ] {
            for station in [
                Station::Hopper([-12, 114, 4]),
                Station::HopperCart(7),
                Station::ChestCart(7),
                Station::Horse(7),
                Station::Horse(8),
                Station::Horse(9),
                Station::Brew([-12, 114, 4]),
            ] {
                let chest = matches!(station, Station::ChestCart(_));
                let mount = match station {
                    Station::Horse(7) => Some((Creature::Donkey, 15)),
                    Station::Horse(8) => Some((Creature::Llama, 3)),
                    Station::Horse(9) => Some((Creature::TraderLlama, 12)),
                    _ => None,
                };
                if (mount.is_some() || chest) && size.y < 500. {
                    // Short screens scroll the container rows.
                    continue;
                }
                let storage = !matches!(station, Station::Brew(_));
                let ctx = egui::Context::default();
                crate::item_art::install(&ctx, &crate::textures::original());
                let wardrobe = crate::skin::Wardrobe::new(&ctx, crate::skin::ranger());
                let mut actor = Explorer::default();
                let contents = [4, 210, 264, 265, 263]
                    .into_iter()
                    .cycle()
                    .take(mount.map_or(if chest { 27 } else { 5 }, |(_, n)| n))
                    .map(|id| Some(Stack::one(id)))
                    .collect::<Vec<_>>();
                let target = |index| {
                    if storage {
                        Slot::Chest(index)
                    } else {
                        Slot::Brew(index)
                    }
                };
                actor.station = station;
                if !storage {
                    let b = actor.gear.stand.get_or_insert_default();
                    b.bottles = [Some(Stack::one(373)); 3];
                    b.ingredient = Some(Stack::one(372));
                    b.fuel.powder = Some(Stack::one(377));
                }
                let mut state = Panel {
                    touch,
                    tack: mount.map(|(kind, _)| (kind, Default::default())),
                    ..Default::default()
                };
                let screen = Rect::from_min_size(Pos2::ZERO, size);
                let mut frame = |events: Vec<Event>, modifiers| {
                    let mut command = None;
                    let output = ctx.run(
                        egui::RawInput {
                            screen_rect: Some(screen),
                            events,
                            modifiers,
                            ..Default::default()
                        },
                        |ctx| {
                            command = panel(
                                ctx,
                                &actor,
                                &wardrobe,
                                0,
                                None,
                                storage.then_some(&contents[..]),
                                &mut state,
                            );
                        },
                    );
                    (command, output)
                };
                for _ in 0..3 {
                    frame(vec![], Modifiers::NONE);
                }
                let (_, settled) = frame(vec![], Modifiers::NONE);
                let mut slots = vec![];
                let mut quick = None;
                let mut split = None;
                for s in settled.shapes {
                    match s.shape {
                        egui::Shape::Rect(r)
                            if crate::survival_ui::classic::is_slot(&ctx, &r)
                                && s.clip_rect.contains_rect(r.rect)
                                && screen.contains_rect(r.rect) =>
                        {
                            slots.push(r.rect.center())
                        }
                        egui::Shape::Text(t) if t.galley.text() == "Split" => {
                            split = Some(t.pos + t.galley.size() * 0.5);
                        }
                        egui::Shape::Text(t) if t.galley.text() == "Quick" => {
                            quick = Some(t.pos + t.galley.size() * 0.5);
                        }
                        _ => {}
                    }
                }
                let order = (0..contents.len() as u8).collect::<Vec<_>>();
                let indices: &[u8] = if storage { &order } else { &[4, 3, 0, 1, 2] };
                assert_eq!(
                    slots.len(),
                    indices.len() + 36 + usize::from(mount.is_some()),
                    "{:?} {size:?}",
                    actor.station
                );
                let mut click = |pos, button, modifiers| {
                    let events = |pressed| {
                        let mut events = vec![
                            Event::PointerMoved(pos),
                            Event::PointerButton {
                                pos,
                                button,
                                pressed,
                                modifiers,
                            },
                        ];
                        if touch {
                            events.push(Event::Touch {
                                device_id: egui::TouchDeviceId(1),
                                id: egui::TouchId(1),
                                phase: if pressed {
                                    egui::TouchPhase::Start
                                } else {
                                    egui::TouchPhase::End
                                },
                                pos,
                                force: None,
                            });
                        }
                        events
                    };
                    assert!(frame(events(true), modifiers).0.is_none());
                    frame(events(false), modifiers).0
                };
                if let Some((kind, n)) = mount {
                    let gear = slots.remove(0);
                    let expected = if kind == Creature::Donkey {
                        TackSlot::Saddle
                    } else {
                        TackSlot::Armor
                    };
                    assert!(matches!(
                        click(gear, PointerButton::Primary, Modifiers::NONE),
                        Some(Command::HorseSlot { id, slot, expected: None })
                            if Station::Horse(id) == actor.station && slot == expected
                    ));
                    let columns = n / 3;
                    for row in slots[..n].chunks_exact(columns) {
                        assert!(row.iter().all(|p| p.y == row[0].y));
                    }
                    assert!(
                        slots[0].y < slots[columns].y && slots[columns].y < slots[2 * columns].y
                    );
                }
                for (&pos, &i) in slots.iter().zip(indices) {
                    assert!(
                        matches!(click(pos, PointerButton::Primary, Modifiers::NONE),
                        Some(Command::Click(address,false)) if address==target(i))
                    );
                }
                let secondary = if touch {
                    assert!(
                        click(split.unwrap(), PointerButton::Primary, Modifiers::NONE).is_none()
                    );
                    PointerButton::Primary
                } else {
                    PointerButton::Secondary
                };
                for (&pos, &i) in slots.iter().zip(indices) {
                    assert!(matches!(click(pos, secondary, Modifiers::NONE),
                        Some(Command::Click(address, true)) if address == target(i)
                    ));
                }
                let mods = if touch {
                    assert!(
                        click(quick.unwrap(), PointerButton::Primary, Modifiers::NONE).is_none()
                    );
                    Modifiers::NONE
                } else {
                    Modifiers::SHIFT
                };
                for (&pos, &i) in slots.iter().zip(indices) {
                    assert!(
                        matches!(click(pos, PointerButton::Primary, mods),Some(Command::QuickMove(address)) if address==target(i))
                    );
                }
                if !touch {
                    for (&pos, &i) in slots.iter().zip(indices) {
                        use egui::Key;
                        let keys = [
                            Key::Num1,
                            Key::Num2,
                            Key::Num3,
                            Key::Num4,
                            Key::Num5,
                            Key::Num6,
                            Key::Num7,
                            Key::Num8,
                            Key::Num9,
                        ];
                        for (belt, number) in (0..9).zip(keys) {
                            let key = |pressed| Event::Key {
                                key: number,
                                physical_key: None,
                                pressed,
                                repeat: false,
                                modifiers: Modifiers::NONE,
                            };
                            let (cmd, _) =
                                frame(vec![Event::PointerMoved(pos), key(true)], Modifiers::NONE);
                            assert!(
                                matches!(cmd, Some(Command::SwapBelt(address, dst)) if address == target(i) && dst == belt)
                            );
                            assert!(frame(vec![key(false)], Modifiers::NONE).0.is_none());
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn progress_and_prompts_fit_without_shifting_slots() {
        let ctx = egui::Context::default();
        crate::item_art::install(&ctx, &crate::textures::original());
        let wardrobe = crate::skin::Wardrobe::new(&ctx, crate::skin::ranger());
        for (w, h) in [(810., 304.), (320., 568.), (390., 700.), (1280., 720.)] {
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h));
            for touch in [false, true] {
                let mut state = Panel {
                    touch,
                    ..Default::default()
                };
                let mut frame = |a: &Explorer, f: Option<&Furnace>| {
                    ctx.run(
                        egui::RawInput {
                            screen_rect: Some(screen),
                            ..Default::default()
                        },
                        |ctx| {
                            assert!(
                                panel(
                                    ctx,
                                    a,
                                    &wardrobe,
                                    0,
                                    f.map(|f| (Block::Furnace, f)),
                                    None,
                                    &mut state
                                )
                                .is_none()
                            );
                        },
                    )
                };
                let mut actor = Explorer::default();
                actor.station = Station::Brew([0; 3]);
                let b = actor.gear.stand.get_or_insert_default();
                b.fuel.powder = Some(Stack::one(377));
                b.bottles[0] = Some(Stack::one(373));
                b.ingredient = Some(Stack {
                    count: 2,
                    ..Stack::one(372)
                });
                b.tick();
                // Let egui settle area and scroll bounds after resizing, then
                // check consecutive frames across a real recipe completion.
                for _ in 0..4 {
                    let _ = frame(&actor, None);
                }
                let before = check_frame(
                    &ctx,
                    screen,
                    frame(&actor, None),
                    &["Fuel 19/20", "Ingredient", "Bottles", "Brewing • 20s"],
                );
                assert!(before.len() >= 5);
                for _ in 0..400 {
                    actor.gear.stand.as_mut().unwrap().tick();
                }
                for _ in 0..3 {
                    assert_eq!(
                        check_frame(
                            &ctx,
                            screen,
                            frame(&actor, None),
                            &[
                                "Fuel 19/20",
                                "Ingredient",
                                "Bottles",
                                "No match • Change ingredient"
                            ]
                        ),
                        before
                    );
                }

                actor.station = Station::Furnace([0; 3]);
                let mut f = Furnace {
                    input: Some(Stack::one(15)),
                    fuel: Some(Stack::one(327)),
                    ..Default::default()
                };
                f.tick();
                for _ in 0..4 {
                    let _ = frame(&actor, Some(&f));
                }
                let before = check_frame(
                    &ctx,
                    screen,
                    frame(&actor, Some(&f)),
                    &["Input", "Fuel", "Result", "Smelting"],
                );
                assert!(before.len() >= 3);
                for _ in 1..200 {
                    f.tick();
                }
                for _ in 0..3 {
                    assert_eq!(
                        check_frame(
                            &ctx,
                            screen,
                            frame(&actor, Some(&f)),
                            &["Input", "Fuel", "Result", "Take result"]
                        ),
                        before
                    );
                }
            }
        }
    }
}
