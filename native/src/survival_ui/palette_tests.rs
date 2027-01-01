//! Exercise both egui areas using their rendered hit rectangles.
use super::*;
use egui::{
    Event, Modifiers,
    PointerButton::{Primary, Secondary},
    Pos2, Vec2,
};

fn button(pos: Pos2, button: egui::PointerButton, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn creative_drag_requires_an_uninterrupted_press_on_the_same_inventory() {
    let ctx = egui::Context::default();
    crate::item_art::install(&ctx, &crate::textures::original());
    let wardrobe = crate::skin::Wardrobe::new(&ctx, crate::skin::ranger());
    for (size, belt_side, tile_side) in [
        (egui::vec2(480., 340.), 26., 43.),
        (egui::vec2(960., 720.), 56., 48.),
    ] {
        let mut palette = Palette::default();
        let mut active = 0;
        let mut actor = Explorer::default();
        actor.mode = rustcraft_survival::progress::Mode::Creative;
        actor.station = Station::Pack;
        let mut frame = |actor: &Explorer, events| {
            let mut cmd = None;
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, size)),
                    events,
                    ..Default::default()
                },
                |ctx| cmd = hud(ctx, actor, &mut active, &mut palette, &wardrobe, None, None),
            );
            (cmd, out.shapes)
        };
        for _ in 0..3 {
            frame(&actor, vec![]);
        }
        let shapes = frame(&actor, vec![]).1;
        let center = |side| {
            shapes
                .iter()
                .find_map(|shape| {
                    if let egui::Shape::Rect(r) = &shape.shape
                        && r.rect.size() == Vec2::splat(side)
                    {
                        Some(r.rect.center())
                    } else {
                        None
                    }
                })
                .unwrap()
        };
        // Use the actual painted cells. Computing the extra slot from
        // another rect can hide a layout error or select the hotbar.
        let mut cells: Vec<_> = shapes
            .iter()
            .filter_map(|shape| {
                let egui::Shape::Rect(r) = &shape.shape else {
                    return None;
                };
                ((r.rect.size() - Vec2::splat(belt_side)).length() < 0.01
                    && r.rect.center().y > size.y - belt_side)
                    .then_some(r.rect.center())
            })
            .collect();
        cells.sort_by(|a, b| a.x.total_cmp(&b.x));
        cells.dedup();
        assert_eq!(cells.len(), 10, "{cells:?}");
        let [left, belt] = [cells[0], cells[1]];
        let tile = center(tile_side);
        for changed in [false, true] {
            actor.gear.offhand = Some(Stack::one(700));
            frame(
                &actor,
                vec![Event::PointerMoved(tile), button(tile, Primary, true)],
            );
            frame(&actor, vec![Event::PointerMoved(left)]);
            if changed {
                actor.gear.offhand = None;
            }
            let result = frame(&actor, vec![button(left, Primary, false)]).0;
            if changed {
                assert!(result.is_none());
            } else {
                assert!(
                    matches!(result, Some(Command::CatalogSlot {slot: Slot::Offhand, index: Some(_), expected: Some(s)}) if s == Stack::one(700)),
                    "{size:?} {tile:?} to {left:?} with {cells:?} returned {result:?}"
                );
            }
        }
        for (src, dst) in [(belt, tile), (tile, belt)] {
            for case in [
                "normal", "changed", "cursor", "gone", "focus", "second", "closed",
            ] {
                actor.pack.cursor = None;
                actor.pack.items.belt[0] = Some(Stack::one(17));
                frame(&actor, vec![]);
                frame(
                    &actor,
                    vec![Event::PointerMoved(src), button(src, Primary, true)],
                );
                frame(&actor, vec![Event::PointerMoved(dst)]);
                assert!(egui::DragAndDrop::has_payload_of_type::<DragStack>(&ctx));
                match case {
                    "changed" => actor.pack.items.belt[0] = Some(Stack::one(264)),
                    "cursor" => actor.pack.cursor = Some(Stack::one(4)),
                    "gone" => {
                        frame(&actor, vec![Event::PointerGone]);
                    }
                    "focus" => {
                        frame(&actor, vec![Event::WindowFocused(false)]);
                    }
                    "second" => {
                        frame(&actor, vec![button(dst, Secondary, true)]);
                    }
                    "closed" => {
                        actor.station = Station::Closed;
                        frame(&actor, vec![]);
                        actor.station = Station::Pack;
                    }
                    _ => {}
                }
                let release = if case == "second" { Secondary } else { Primary };
                let cmd = frame(
                    &actor,
                    vec![Event::PointerMoved(dst), button(dst, release, false)],
                )
                .0;
                if case != "normal" {
                    assert!(cmd.is_none(), "{case} {cmd:?}");
                } else if src == belt {
                    assert!(
                        matches!(cmd, Some(Command::CatalogSlot {slot:Slot::Belt(0), index:None,expected:Some(s)}) if s == Stack::one(17))
                    );
                } else {
                    assert!(
                        matches!(cmd, Some(Command::CatalogSlot {slot:Slot::Belt(0),index:Some(_),expected:Some(s)}) if s == Stack::one(17))
                    );
                }
                if release == Secondary {
                    assert!(frame(&actor, vec![button(dst, Primary, false)]).0.is_none());
                }
                assert!(!egui::DragAndDrop::has_payload_of_type::<DragStack>(&ctx));
            }
        }
        for key in [Primary, Secondary] {
            let cmd = frame(
                &actor,
                vec![
                    Event::PointerMoved(tile),
                    button(tile, key, true),
                    button(tile, key, false),
                ],
            )
            .0;
            assert!(
                matches!(cmd, Some(Command::CreativePick(_, right)) if right == (key == Secondary)),
                "{cmd:?}"
            );
        }

        let assign = |pressed| Event::Key {
            key: egui::Key::Num9,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        assert!(matches!(
            frame(&actor, vec![Event::PointerMoved(tile), assign(true)]).0,
            Some(Command::CatalogSlot {
                slot: Slot::Belt(8),
                index: Some(_),
                expected: None
            })
        ));
        frame(&actor, vec![assign(false)]);
        let end = belt + egui::vec2(belt_side, 0.);
        frame(
            &actor,
            vec![Event::PointerMoved(belt), button(belt, Primary, true)],
        );
        frame(&actor, vec![Event::PointerMoved(end)]);
        assert!(matches!(
            frame(&actor, vec![button(end, Primary, false)]).0,
            Some(Command::MoveStack(Slot::Belt(0), Slot::Belt(1)))
        ));
    }
}

#[test]
fn a_browser_touch_echo_preserves_the_original_catalog_press() {
    // eframe dispatches pointerdown now, then a second primary press
    // alongside touchstart. Only the real pointerup should commit.
    let ctx = egui::Context::default();
    let mut palette = Palette::default();
    let mut actor = Explorer::default();
    let start = Pos2::new(218., 123.);
    let touch = |pos, phase| Event::Touch {
        device_id: egui::TouchDeviceId(0),
        id: egui::TouchId(1),
        phase,
        pos,
        force: None,
    };
    let mut frame = |actor: &Explorer, events| {
        let mut released = false;
        let _ = ctx.run(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                released = palette.valid_gesture(ctx, actor);
            },
        );
        released
    };
    for scenario in ["single", "changed", "second", "cancelled", "mouse"] {
        actor.pack.items.belt[0] = None;
        frame(&actor, vec![button(start, Primary, true)]);
        let point = if scenario == "second" {
            start + Vec2::X * 48.
        } else {
            start
        };
        let mut echo = vec![button(point, Primary, true)];
        if scenario != "mouse" {
            echo.push(touch(point, egui::TouchPhase::Start));
        }
        frame(&actor, echo);
        if scenario == "changed" {
            actor.pack.items.belt[0] = Some(Stack::one(17));
        }
        if scenario == "cancelled" {
            frame(&actor, vec![touch(start, egui::TouchPhase::Cancel)]);
        }
        let accepted = frame(&actor, vec![button(point, Primary, false)]);
        assert_eq!(accepted, scenario == "single", "{scenario}");
        // A trailing touchend from the same finger cannot assign twice.
        assert!(!frame(
            &actor,
            vec![
                button(point, Primary, false),
                Event::PointerGone,
                touch(point, egui::TouchPhase::End),
            ]
        ));
    }
}

#[test]
fn creative_search_keeps_the_cutter_and_all_wall_variants() {
    for (query, item, total) in [("stonecutter", 149, 1), ("wall", 150, 9)] {
        let mut palette = Palette {
            query: query.into(),
            ..Default::default()
        };
        palette.refresh();
        assert_eq!(
            palette
                .entries
                .iter()
                .filter(|(_, s, _)| s.id == item)
                .count(),
            total
        );
        for (i, stack, _) in &palette.entries {
            assert_eq!(creative::stack(usize::from(*i)), Some(*stack));
        }
    }
}

#[test]
fn gamepad_moves_between_sections_and_only_operates_on_focused_slot() {
    let ctx = egui::Context::default();
    let run = |section, split, quick, confirm| {
        let mut raw = egui::RawInput::default();
        if confirm {
            raw.events.push(Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            });
        }
        ctx.data_mut(|d| {
            d.insert_temp(
                pad_ui::id(),
                pad_ui::Navigation {
                    active: true,
                    section,
                    split,
                    quick,
                    ..Default::default()
                },
            )
        });
        let mut grid = sweep::Grid::default();
        let _ = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                for slot in [Slot::CraftResult, Slot::Bag(0), Slot::Belt(0)] {
                    let (_, r) = ui.allocate_exact_size(Vec2::splat(28.), slot_sense());
                    grid.focus_cell(&r, slot);
                    interact(r, None, slot, &mut grid.cmd);
                }
                grid.switch_section(ctx);
            });
        });
        grid.cmd
    };
    assert!(run(1, false, false, false).is_none());
    assert!(matches!(
        run(0, true, false, false),
        Some(Command::TakeOutput(Slot::CraftResult))
    ));
    run(1, false, false, false);
    assert!(matches!(
        run(0, true, false, false),
        Some(Command::Click(Slot::Bag(0), true))
    ));
    run(1, false, false, false);
    assert!(matches!(
        run(0, false, true, false),
        Some(Command::QuickMove(Slot::Belt(0)))
    ));
    run(-1, false, false, false);
    assert!(matches!(
        run(0, false, false, true),
        Some(Command::Click(Slot::Bag(0), false))
    ));
}

#[test]
fn book_toggles_leave_the_catalog_search_and_crafting_grid_in_place() {
    for creative in [true, false] {
        let ctx = egui::Context::default();
        crate::game_app::theme::configure_theme(&ctx);
        crate::item_art::install(&ctx, &crate::textures::original());
        let wardrobe = crate::skin::Wardrobe::new(&ctx, crate::skin::ranger());
        let mut actor = Explorer::default();
        if creative {
            actor.mode = rustcraft_survival::progress::Mode::Creative;
            actor.station = Station::Pack;
        } else {
            actor.station = Station::Table([0; 3]);
            actor.pack.grid.slots[0] = Some(Stack::one(17));
        }
        let mut palette = Palette {
            query: "stone".into(),
            ..Default::default()
        };
        palette.refresh();
        let screen = egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(1280., 720.));
        let frame = |palette: &mut Palette, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    assert!(hud(ctx, &actor, &mut 0, palette, &wardrobe, None, None).is_none());
                },
            )
        };
        for open in [true, false] {
            for _ in 0..3 {
                let _ = frame(&mut palette, vec![]);
            }
            let out = frame(&mut palette, vec![]);
            assert!(out.shapes.iter().all(|s| !matches!(&s.shape, egui::Shape::Text(t) if matches!(t.galley.text(), "Recipes" | "Done"))));
            let pos = out
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Rect(r) if r.rect.size() == egui::vec2(menu_icon::WIDTH, 30.) => {
                        assert!(shape.clip_rect.intersect(screen).contains_rect(r.rect));
                        Some(r.rect.center())
                    }
                    _ => None,
                })
                .expect("recipe book");
            for pressed in [true, false] {
                let _ = frame(
                    &mut palette,
                    vec![Event::PointerMoved(pos), button(pos, Primary, pressed)],
                );
            }
            assert_eq!(palette.guide_depth(), open.then_some(0));
        }
        assert_eq!(palette.query, "stone");
        if !creative {
            assert_eq!(actor.pack.grid.slots[0], Some(Stack::one(17)));
        }
    }
}
