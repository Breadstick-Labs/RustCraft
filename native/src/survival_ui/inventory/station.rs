//! Describe the current local or host snapshot. Reopening a menu isn't a completion event.
use super::*;
use rustcraft_survival::alchemy::BrewingStand;

fn brew_status(b: &BrewingStand) -> String {
    let filled = b.bottles.iter().flatten().count();
    let eligible = b.brewable_bottles();
    if filled == 0 {
        "Add a bottle".into()
    } else if b.ingredient.is_none() {
        "Add an ingredient".into()
    } else if eligible == 0 {
        "No match • Change ingredient".into()
    } else {
        let state = if b.remaining > 0 { "Brewing" } else { "Ready" };
        if eligible == filled {
            state.into()
        } else {
            format!("{state} {eligible} of {filled}")
        }
    }
}

pub(super) fn brewing(ui: &mut egui::Ui, b: &BrewingStand) {
    // Reserve the same row while idle so that finishing a batch never shifts the bag.
    let progress = if b.remaining == 0 {
        0.
    } else {
        1. - f32::from(b.remaining) / 400.
    };
    ui.add(meter(progress).text(egui::RichText::new(brew_status(b)).size(15.)));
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

fn furnace_status(f: &Furnace) -> &'static str {
    let Some(input) = f.input else {
        return if f.output.is_some() {
            "Take result"
        } else {
            "Add input"
        };
    };
    if Furnace::result_for(input).is_none() {
        "No recipe"
    } else if f.product().is_none() {
        "Take result"
    } else if f.cook_ticks > 0 && f.burn_left > 0 {
        "Smelting"
    } else if f.burn_left > 0 || f.fuel.is_some_and(|s| s.fuel_ticks() > 0) {
        "Ready"
    } else if f.fuel.is_some() {
        "Swap fuel"
    } else {
        "Add fuel"
    }
}

pub(super) fn smelting(ui: &mut egui::Ui, f: &Furnace) {
    let width = ui.available_width().min(110.);
    ui.vertical(|ui| {
        ui.add(
            meter(f32::from(f.cook_ticks) / 200.)
                .desired_width(width)
                .text(egui::RichText::new(furnace_status(f)).size(14.)),
        );
        ui.label(egui::RichText::new(format!("Fuel {}s", f.burn_left.div_ceil(20))).size(14.));
    });
}

pub(super) fn horse(
    ui: &mut egui::Ui,
    id: u64,
    tack: Option<rustcraft_survival::life::horses::Tack>,
    cmd: &mut Option<Command>,
) {
    use rustcraft_survival::life::horses::TackSlot;
    let Some(tack) = tack else {
        ui.label("Waiting for the horse…");
        return;
    };
    ui.horizontal(|ui| {
        for (slot, caption, ghost) in [
            (TackSlot::Saddle, "Saddle", 329),
            (TackSlot::Armor, "Armor", 417),
        ] {
            let stack = tack.get(slot);
            let label = if stack.is_some() {
                name(stack)
            } else {
                caption.to_owned()
            };
            ui.push_id((id, ghost), |ui| {
                let size = side(ui.ctx());
                let (rect, response) =
                    ui.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::click());
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &label)
                });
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
                tooltip::show(&response, || label);
                if response.clicked() || response.secondary_clicked() {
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
    fn work_needs_the_right_recipe_space_and_heat() {
        let mut f = Furnace::default();
        assert_eq!(furnace_status(&f), "Add input");
        f.input = Some(Stack::one(265));
        assert_eq!(furnace_status(&f), "No recipe");
        f.input = Some(Stack::one(15));
        assert_eq!(furnace_status(&f), "Add fuel");
        f.fuel = Some(Stack::one(325));
        assert_eq!(furnace_status(&f), "Swap fuel");
        f.fuel = Some(Stack::one(263));
        assert_eq!(furnace_status(&f), "Ready");
        f.tick();
        assert_eq!(furnace_status(&f), "Smelting");
        for _ in 1..200 {
            f.tick();
        }
        assert_eq!(furnace_status(&f), "Take result");
        f.input = Some(Stack::one(15));
        assert_eq!(furnace_status(&f), "Ready");
        f.output.as_mut().unwrap().count = 64;
        assert_eq!(furnace_status(&f), "Take result");
        f.output = Some(Stack::one(266));
        assert_eq!(furnace_status(&f), "Take result");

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
        assert_eq!(brew_status(&b), "Ready 1 of 2");
        b.tick();
        assert_eq!(brew_status(&b), "Brewing 1 of 2");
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
                    assert_eq!(t.galley.rows.len(), 1);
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
        ] {
            let mut actor = Explorer::default();
            actor.station = station;
            actor.gear.stand = Some(Default::default());
            actor.gear.offers = [1, 3, 6];
            let chest = matches!(actor.station, Station::Chest(_)).then_some(chest.as_slice());
            let furnace = matches!(actor.station, Station::Furnace(_)).then_some(&furnace);
            for touch in [false, true] {
                let mut state = Panel {
                    touch,
                    ..Default::default()
                };
                for [w, h] in [
                    [1280., 720.],
                    [480., 340.],
                    [810., 304.],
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
                    // Station controls paint first. The last 36 wells must always
                    // be outside the collapsed or scrolled station viewport.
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
                        .take(36)
                        .collect();
                    assert_eq!(slots.len(), 36);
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
                            assert!(panel(ctx, a, &wardrobe, 0, f, None, &mut state).is_none());
                        },
                    )
                };
                let mut actor = Explorer::default();
                actor.station = Station::Brew([0; 3]);
                let b = actor.gear.stand.get_or_insert_default();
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
                    &["Ingredient", "Bottles", "Brewing"],
                );
                assert!(before.len() >= 4);
                for _ in 0..400 {
                    actor.gear.stand.as_mut().unwrap().tick();
                }
                for _ in 0..3 {
                    assert_eq!(
                        check_frame(
                            &ctx,
                            screen,
                            frame(&actor, None),
                            &["Ingredient", "Bottles", "No match • Change ingredient"]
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
