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

pub(super) fn brewing(ui: &mut egui::Ui, b: &BrewingStand) {
    // Reserve the same row while idle so that finishing a batch never shifts the bag.
    let progress = if b.remaining == 0 {
        0.
    } else {
        1. - f32::from(b.remaining) / f32::from(BREW_TICKS)
    };
    let font = if ui.available_width() < 240. {
        13.
    } else {
        15.
    };
    ui.add(meter(progress).text(egui::RichText::new(brew_status(b)).size(font)));
}

// egui paints a round cap even at 0%. Keep an idle track empty.
fn meter(progress: f32) -> egui::ProgressBar {
    let bar = egui::ProgressBar::new(progress);
    if progress > 0. {
        bar
    } else {
        bar.fill(Color32::TRANSPARENT)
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

pub(super) fn smelting(ui: &mut egui::Ui, block: Block, f: &Furnace) {
    let width = ui.available_width().min(110.);
    ui.vertical(|ui| {
        ui.add(
            meter(cook_progress(block, f))
                .desired_width(width)
                .text(egui::RichText::new(furnace_status(block, f)).size(14.)),
        );
        ui.label(egui::RichText::new(format!("Fuel {}s", f.burn_left.div_ceil(20))).size(14.));
    });
}

pub(super) fn horse(
    ui: &mut egui::Ui,
    id: u64,
    tack: Option<MountGear>,
    cmd: &mut Option<Command>,
) {
    use rustcraft_survival::life::horses::TackSlot;
    let Some((kind, tack)) = tack else {
        ui.label("Waiting for the mount…");
        return;
    };
    ui.horizontal(|ui| {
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
            ui.push_id((id, ghost), |ui| {
                let size = side(ui.ctx());
                let (rect, response) =
                    ui.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::click());
                let p = ui.painter();
                crate::game_app::slot_well(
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
                    *cmd = Some(Command::HorseSlot {
                        id,
                        slot,
                        expected: stack,
                    });
                }
            });
            ui.label(egui::RichText::new(caption).size(14.));
        }
    });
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
                0.25,
            ),
            (
                Block::LitBlastFurnaceEast,
                Block::Smoker,
                722,
                "Blasting",
                0.25,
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
                egui::Shape::Rect(r)
                    if r.rect.size() == egui::Vec2::splat(side(ctx)) && r.stroke.width > 0. =>
                {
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
                        let done = text("Done");
                        assert!(
                            title.right() + 16. <= done.left(),
                            "{screen:?} {touch} {title:?} {done:?}"
                        );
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
                                if r.rect.size() == egui::Vec2::splat(side(&ctx))
                                    && r.stroke.width > 0. =>
                            {
                                Some((r.rect, s.clip_rect.intersect(screen)))
                            }
                            _ => None,
                        })
                        .take(expected)
                        .collect();
                    assert_eq!(slots.len(), expected);
                    for (i, (r, clip)) in slots.into_iter().enumerate() {
                        assert!(
                            clip.contains_rect(r),
                            "{:?} {screen:?} touch {touch} cell {i} at {r:?} clipped to {clip:?}",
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
                            if r.rect.size() == egui::Vec2::splat(side(&ctx))
                                && r.stroke.width > 0.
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
                    &["Input", "Fuel", "Result", "Smelting", "Fuel 1000s"],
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
                            &["Input", "Fuel", "Result", "Take result", "Fuel 991s"]
                        ),
                        before
                    );
                }
            }
        }
    }
}
