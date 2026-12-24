//! Drive the rendered inventory's hit targets with the same egui events
//! used by the desktop and browser clients.
use super::*;
use PointerButton::{Primary, Secondary};
use egui::{Event, Key, Modifiers, PointerButton, Pos2};

fn button(pos: Pos2, button: PointerButton, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

struct Screen {
    ctx: egui::Context,
    actor: Explorer,
    wardrobe: crate::skin::Wardrobe,
    state: Panel,
    centers: Vec<Pos2>,
    name_field: Option<Pos2>,
    storage: Option<[Option<Stack>; 9]>,
}

impl Screen {
    fn table() -> Self {
        let ctx = egui::Context::default();
        crate::item_art::install(&ctx, &crate::textures::original());
        let wardrobe = crate::skin::Wardrobe::new(&ctx, crate::skin::ranger());
        let mut actor = Explorer::default();
        actor.station = Station::Table([0, 110, 0]);
        actor.pack.grid.slots[0] = Some(Stack::one(17));
        let mut s = Self {
            ctx,
            actor,
            wardrobe,
            state: Panel::default(),
            centers: vec![],
            name_field: None,
            storage: None,
        };
        for _ in 0..3 {
            assert!(s.frame(vec![]).is_none());
        }
        // Nine grid positions, one result, bag, belt.
        assert_eq!(s.centers.len(), 46);
        s
    }
    fn frame(&mut self, events: Vec<Event>) -> Option<Command> {
        let mut cmd = None;
        let out = self.ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(960., 720.),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                cmd = panel(
                    ctx,
                    &self.actor,
                    &self.wardrobe,
                    0,
                    None,
                    self.storage.as_ref().map(|s| s.as_slice()),
                    &mut self.state,
                );
            },
        );
        self.name_field = out.shapes.iter().find_map(|shape| {
            if let egui::Shape::Text(t) = &shape.shape
                && t.galley.text() == "Name your mob"
            {
                return Some(t.pos + egui::vec2(2., 4.));
            }
            None
        });
        self.centers = out
            .shapes
            .into_iter()
            .filter_map(|shape| {
                if let egui::Shape::Rect(rect) = shape.shape
                    && rect.rect.size() == egui::Vec2::splat(side(&self.ctx))
                    && rect.stroke.width > 0.
                {
                    return Some(rect.rect.center());
                }
                None
            })
            .collect();
        cmd
    }
    fn press(&mut self, p: Pos2, button_id: PointerButton) {
        assert!(
            self.frame(vec![Event::PointerMoved(p), button(p, button_id, true)])
                .is_none()
        );
    }
    fn begin_drag(&mut self, src: Pos2, dest: Pos2) {
        self.press(src, Primary);
        assert!(self.frame(vec![Event::PointerMoved(dest)]).is_none());
        assert!(egui::DragAndDrop::has_payload_of_type::<DragStack>(
            &self.ctx
        ));
    }
}

#[test]
fn result_click_drag_number_and_right_sweep_emit_only_the_selected_operation() {
    let mut s = Screen::table();
    let result = s.centers[9];
    let bag = s.centers[10];
    s.press(result, Primary);
    assert!(matches!(
        s.frame(vec![button(result, Primary, false)]),
        Some(Command::TakeOutput(Slot::CraftResult))
    ));
    s.begin_drag(result, bag);
    assert!(matches!(
        s.frame(vec![button(bag, Primary, false)]),
        Some(Command::MoveStack(Slot::CraftResult, Slot::Bag(0)))
    ));
    let key = |repeat| Event::Key {
        key: Key::Num9,
        physical_key: None,
        pressed: true,
        repeat,
        modifiers: Modifiers::NONE,
    };
    assert!(matches!(
        s.frame(vec![Event::PointerMoved(result), key(false)]),
        Some(Command::SwapBelt(Slot::CraftResult, 8))
    ));
    assert!(s.frame(vec![key(true)]).is_none());
    s.actor.pack.cursor = Some(Stack {
        count: 3,
        ..Stack::one(5)
    });
    let start = s.centers[3];
    let end = s.centers[5];
    s.press(start, Secondary);
    let spread = s.frame(vec![
        Event::PointerMoved(end),
        button(end, Secondary, false),
    ]);
    assert!(matches!(spread, Some(Command::Spread(targets)) if targets.count() == 3));
}

#[test]
fn changing_the_result_or_table_during_a_drag_cannot_collect_a_new_recipe() {
    let mut stale = Vec::new();
    for change in [
        "recipe",
        "species",
        "ingredient",
        "table",
        "cursor",
        "focus",
        "gone",
        "other_button",
    ] {
        let mut s = Screen::table();
        if change == "ingredient" {
            // A mixed pair of boards still makes sticks.
            for slot in [0, 3] {
                s.actor.pack.grid.slots[slot] = Some(Stack::one(5));
            }
        }
        let result = s.centers[9];
        let bag = s.centers[10];
        s.begin_drag(result, bag);
        match change {
            "recipe" => s.actor.pack.grid.slots[0] = Some(Stack::one(42)),
            "species" | "ingredient" => {
                let before = s.actor.pack.grid.result(true).unwrap();
                s.actor.pack.grid.slots[0].as_mut().unwrap().meta = 1;
                let after = s.actor.pack.grid.result(true).unwrap();
                assert_eq!(before == after, change == "ingredient");
            }
            "table" => s.actor.station = Station::Table([1, 110, 0]),
            "cursor" => s.actor.pack.cursor = Some(Stack::one(5)),
            "focus" => {
                s.frame(vec![Event::WindowFocused(false)]);
            }
            "gone" => {
                s.frame(vec![Event::PointerGone]);
            }
            "other_button" => {
                s.frame(vec![button(bag, Secondary, true)]);
            }
            _ => unreachable!(),
        }
        let release = if change == "other_button" {
            Secondary
        } else {
            Primary
        };
        if let Some(cmd) = s.frame(vec![Event::PointerMoved(bag), button(bag, release, false)]) {
            stale.push((change, cmd));
        }
    }
    assert!(stale.is_empty(), "{stale:?}");
}

#[test]
fn a_cancelled_secondary_press_does_not_turn_into_a_click_on_release() {
    let mut stale = Vec::new();
    for change in ["empty", "different", "table", "slot", "gone"] {
        let mut s = Screen::table();
        s.actor.pack.cursor = Some(Stack {
            count: 4,
            ..Stack::one(5)
        });
        let pos = s.centers[4];
        s.press(pos, Secondary);
        match change {
            "empty" => s.actor.pack.cursor = None,
            "different" => s.actor.pack.cursor = Some(Stack::one(4)),
            "table" => s.actor.station = Station::Table([1, 110, 0]),
            "slot" => s.actor.pack.grid.slots[4] = Some(Stack::one(4)),
            "gone" => {
                s.frame(vec![Event::PointerGone]);
            }
            _ => unreachable!(),
        }
        if let Some(cmd) = s.frame(vec![button(pos, Secondary, false)]) {
            stale.push((change, cmd));
        }
    }
    assert!(stale.is_empty(), "{stale:?}");
}

#[test]
fn creative_table_sweeps_cross_all_cells_with_a_single_carried_item() {
    for mouse in [Secondary, Primary, PointerButton::Middle] {
        let mut s = Screen::table();
        s.actor.mode = rustcraft_survival::progress::Mode::Creative;
        s.actor.pack.cursor = Some(Stack::one(5));
        let (first, last) = (s.centers[3], s.centers[5]);
        s.press(first, mouse);
        assert!(s.frame(vec![Event::PointerMoved(last)]).is_none());
        let command = s.frame(vec![
            Event::PointerMoved(first),
            button(first, mouse, false),
        ]);
        assert!(
            matches!(command, Some(Command::Spread(targets)) if targets.count() == 3),
            "{mouse:?} {command:?}"
        );
    }
}

#[test]
fn creative_carried_sweeps_cancel_on_interrupt_or_mode_change() {
    use rustcraft_survival::progress::Mode;
    for mouse in [Primary, Secondary, PointerButton::Middle] {
        for cancel in [
            "focus", "outside", "cursor", "station", "mode", "other", "gone",
        ] {
            let mut s = Screen::table();
            s.actor.mode = Mode::Creative;
            s.actor.pack.cursor = Some(Stack::one(5));
            let (start, end) = (s.centers[3], s.centers[5]);
            s.press(start, mouse);
            assert!(s.frame(vec![Event::PointerMoved(end)]).is_none());
            let mut release = end;
            match cancel {
                "focus" => {
                    s.frame(vec![Event::WindowFocused(false)]);
                }
                "outside" => release = Pos2::ZERO,
                "cursor" => s.actor.pack.cursor = Some(Stack::one(1)),
                "station" => s.actor.station = Station::Table([1, 110, 0]),
                "mode" => s.actor.mode = Mode::Survival,
                "other" => {
                    let other = if mouse == Secondary {
                        Primary
                    } else {
                        Secondary
                    };
                    s.press(end, other);
                    assert!(s.frame(vec![button(end, other, false)]).is_none());
                }
                "gone" => {
                    s.frame(vec![Event::PointerGone]);
                }
                _ => unreachable!(),
            }
            let command = s.frame(vec![
                Event::PointerMoved(release),
                button(release, mouse, false),
            ]);
            assert!(command.is_none(), "{mouse:?} {cancel} {command:?}");
            assert!(s.state.drag.is_none());
        }
    }
}

#[test]
fn creative_single_clicks_stay_finite_and_modified_drags_do_not_copy() {
    let mut s = Screen::table();
    s.actor.mode = rustcraft_survival::progress::Mode::Creative;
    s.actor.pack.cursor = Some(Stack::one(5));
    let (first, last) = (s.centers[3], s.centers[5]);
    for mouse in [Primary, Secondary, PointerButton::Middle] {
        if mouse != PointerButton::Middle {
            s.press(first, mouse);
            let click = s.frame(vec![button(first, mouse, false)]);
            assert!(
                matches!(click, Some(Command::Click(Slot::Grid(3), right)) if right == (mouse == Secondary)),
                "{click:?}"
            );
        }
        for modifier in [
            Modifiers::SHIFT,
            Modifiers::ALT,
            Modifiers::CTRL,
            Modifiers::COMMAND,
        ] {
            let modified = |pos, pressed| Event::PointerButton {
                pos,
                button: mouse,
                pressed,
                modifiers: modifier,
            };
            assert!(
                s.frame(vec![Event::PointerMoved(first), modified(first, true)])
                    .is_none()
            );
            assert!(
                s.frame(vec![Event::PointerMoved(last), modified(last, false)])
                    .is_none()
            );
        }
    }
}

fn key(key: Key, pressed: bool) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn anvil_typing_and_taking_submit_only_the_current_tag() {
    use rustcraft_survival::{stonecutting::Target, workshop::Kind};
    for touch in [false, true] {
        let mut s = Screen::table();
        s.actor.station = Station::Workshop([0, 110, 0], Kind::Anvil);
        s.actor.pack.grid.slots[0] = Some(Stack::one(421));
        s.state.touch = touch;
        s.state.tap = if touch { Tap::Quick } else { Tap::Stack };
        for _ in 0..3 {
            s.frame(vec![]);
        }
        let field = s.name_field.expect("visible anvil text input");
        s.press(field, Primary);
        s.frame(vec![button(field, Primary, false)]);
        assert!(s.ctx.wants_keyboard_input());
        assert!(s.frame(vec![Event::Text("Mist 7 海".into())]).is_none());
        let result = s.centers[2];
        s.press(result, Primary);
        assert!(s.frame(vec![button(result, Primary, false)]).is_none());
        s.actor.gear.levels = 3;
        s.frame(vec![]);
        let expected = s.actor.tag_offer("Mist 7 海").unwrap();
        let target = if touch {
            Target::Inventory
        } else {
            Target::Cursor
        };
        s.press(result, Primary);
        assert!(matches!(s.frame(vec![button(result, Primary, false)]),
            Some(Command::NameTag(q, dest)) if q == expected && dest == target));
        // A press started before a station refresh must not buy the new result.
        s.press(result, Primary);
        s.actor.gear.nonce += 1;
        assert!(s.frame(vec![button(result, Primary, false)]).is_none());
        s.frame(vec![]);
        assert!(s.name_field.is_some());
    }
}

#[test]
fn workshop_results_use_the_rendered_quote_and_reject_changed_inputs() {
    use rustcraft_survival::{stonecutting::Target, workshop::Kind};
    for (kind, ids, product) in [
        (Kind::Anvil, [276, 264, 0], 276),
        (Kind::Grindstone, [276, 276, 0], 276),
        (Kind::Smithing, [662, 276, 644], 663),
    ] {
        let mut s = Screen::table();
        s.actor.station = Station::Workshop([0, 110, 0], kind);
        s.actor.gear.levels = 3;
        for (dest, id) in s.actor.pack.grid.slots.iter_mut().zip(ids) {
            *dest = (id != 0).then_some(Stack {
                meta: if id == 276 { 100 } else { 0 },
                ..Stack::one(id)
            });
        }
        let quote = s.actor.workshop().unwrap();
        assert_eq!(quote.result.id, product);
        for touch in [false, true] {
            s.state.touch = touch;
            s.state.tap = Tap::Stack;
            for _ in 0..3 {
                s.frame(vec![]);
            }
            let n = usize::from(kind.inputs());
            assert_eq!(s.centers.len(), n + 37);
            let result = s.centers[n];
            s.press(result, Primary);
            assert!(matches!(s.frame(vec![button(result, Primary, false)]),
                Some(Command::Workshop(q, Target::Cursor)) if q == quote));
            if touch {
                s.state.tap = Tap::Quick;
                s.press(result, Primary);
                assert!(matches!(s.frame(vec![button(result, Primary, false)]),
                    Some(Command::Workshop(q, Target::Inventory)) if q == quote));
            } else {
                let bag = s.centers[n + 1];
                s.begin_drag(result, bag);
                assert!(matches!(s.frame(vec![button(bag, Primary, false)]),
                    Some(Command::Workshop(q, Target::Slot(Slot::Bag(0)))) if q == quote));
            }
            s.press(result, Primary);
            s.actor.station = Station::Workshop([1, 110, 0], kind);
            assert!(s.frame(vec![button(result, Primary, false)]).is_none());
            s.actor.station = Station::Workshop([0, 110, 0], kind);
            s.press(result, Primary);
            // A different input count can produce the same item.
            let old = s.actor.pack.grid.slots;
            s.actor.pack.grid.slots[1].as_mut().unwrap().count += 1;
            assert!(s.frame(vec![button(result, Primary, false)]).is_none());
            s.actor.pack.grid.slots = old;
            if kind == Kind::Anvil {
                s.actor.gear.levels = 0;
                s.press(result, Primary);
                s.actor.gear.levels = 3;
                assert!(s.frame(vec![button(result, Primary, false)]).is_none());
            }
        }
    }
}

#[test]
fn machines_preserve_row_order_and_skip_locks_and_preview_during_transfers() {
    let mut s = Screen::table();
    let p = [0, 110, 0];
    for crafter in [false, true] {
        s.actor.station = if crafter {
            Station::Crafter(p, 2)
        } else {
            Station::Dropper(p)
        };
        s.actor.pack.cursor = None;
        let mut slots = [None; 9];
        slots[8] = Some(Stack::one(17));
        s.storage = Some(slots);
        for _ in 0..3 {
            s.frame(vec![]);
        }
        let wells = s.centers.clone();
        let bag = 9 + usize::from(crafter);
        assert_eq!(wells.len(), bag + 36);
        for (i, &pos) in wells[..9].iter().enumerate() {
            assert_eq!(pos.x, wells[i % 3].x);
            assert_eq!(pos.y, wells[i / 3 * 3].y);
            s.press(pos, Primary);
            assert!(matches!(
                s.frame(vec![button(pos, Primary, false)]),
                Some(Command::Click(Slot::Chest(j), false)) if j as usize == i
            ));
        }
        assert!(wells[0].x < wells[1].x && wells[0].y < wells[3].y);
        assert!(matches!(
            s.frame(vec![Event::PointerMoved(wells[8]), key(Key::Num5, true)]),
            Some(Command::SwapBelt(Slot::Chest(8), 4))
        ));
        assert!(s.frame(vec![key(Key::Num5, false)]).is_none());
        s.begin_drag(wells[8], wells[bag]);
        assert!(matches!(
            s.frame(vec![button(wells[bag], Primary, false)]),
            Some(Command::MoveStack(Slot::Chest(8), Slot::Bag(0)))
        ));
        if crafter {
            let preview = wells[9];
            s.press(preview, Primary);
            assert!(s.frame(vec![button(preview, Primary, false)]).is_none());
            assert!(s.frame(vec![key(Key::Num9, true)]).is_none());
            s.begin_drag(wells[8], wells[1]);
            assert!(s.frame(vec![button(wells[1], Primary, false)]).is_none());
            assert!(s.frame(vec![key(Key::Num1, true)]).is_none());
        }
        s.actor.pack.cursor = Some(Stack {
            count: 3,
            ..Stack::one(5)
        });
        s.press(wells[0], Secondary);
        let cmd = s.frame(vec![
            Event::PointerMoved(wells[2]),
            button(wells[2], Secondary, false),
        ]);
        let expected = if crafter { 2 } else { 3 };
        assert!(matches!(cmd, Some(Command::Spread(t)) if t.count() == expected));
    }
}

#[test]
fn crafter_refresh_cancels_stale_taps_and_gamepad_can_unlock() {
    let mut s = Screen::table();
    let p = [0, 110, 0];
    s.actor.station = Station::Crafter(p, 0);
    s.storage = Some([None; 9]);
    s.state.touch = true;
    for _ in 0..3 {
        s.frame(vec![]);
    }
    let pos = s.centers[0];
    let tap = |pressed| {
        vec![
            Event::PointerMoved(pos),
            button(pos, Primary, pressed),
            Event::Touch {
                device_id: egui::TouchDeviceId(1),
                id: egui::TouchId(1),
                phase: if pressed {
                    egui::TouchPhase::Start
                } else {
                    egui::TouchPhase::End
                },
                pos,
                force: None,
            },
        ]
    };
    // The browser sends the pointer press first, then echoes it with touchstart.
    s.press(pos, Primary);
    assert!(s.frame(tap(true)).is_none());
    s.actor.station = Station::Crafter(p, 1);
    assert!(s.frame(tap(false)).is_none());
    s.press(pos, Primary);
    assert!(s.frame(tap(true)).is_none());
    assert!(matches!(
        s.frame(tap(false)),
        Some(Command::Click(Slot::Chest(0), false))
    ));
    s.state.touch = false;
    s.ctx.data_mut(|d| {
        d.insert_temp(
            pad_ui::id(),
            pad_ui::Navigation {
                active: true,
                section: 1,
                ..Default::default()
            },
        )
    });
    s.frame(vec![]);
    assert!(matches!(
        s.frame(vec![key(Key::Enter, true)]),
        Some(Command::Click(Slot::Chest(0), false))
    ));
    s.storage = None;
    s.frame(vec![]);
    assert_eq!(s.centers.len(), 36);
}

#[test]
fn controller_can_focus_the_workshop_result_and_quick_move_it() {
    use rustcraft_survival::{stonecutting::Target, workshop::Kind};
    let mut screen = Screen::table();
    screen.actor.station = Station::Workshop([1, 110, 0], Kind::Smithing);
    screen.actor.pack.grid.slots[..3]
        .copy_from_slice(&[662, 276, 644].map(|id| Some(Stack::one(id))));
    for _ in 0..3 {
        screen.frame(vec![]);
    }
    let nav = |ctx: &egui::Context, section, quick| {
        ctx.data_mut(|d| {
            d.insert_temp(
                pad_ui::id(),
                pad_ui::Navigation {
                    active: true,
                    section,
                    quick,
                    ..Default::default()
                },
            )
        });
    };
    nav(&screen.ctx, 1, false);
    screen.frame(vec![]);
    nav(&screen.ctx, 0, false);
    for _ in 0..3 {
        screen.frame(vec![Event::Key {
            key: Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
    }
    nav(&screen.ctx, 0, true);
    let command = screen.frame(vec![]);
    assert!(
        matches!(command, Some(Command::Workshop(q, Target::Inventory)) if q.result == Stack::one(663)),
        "{command:?}"
    );
}

#[test]
fn a_custom_quick_move_modifier_runs_only_while_held() {
    let mut s = Screen::table();
    s.ctx
        .data_mut(|d| d.insert_temp(egui::Id::new("quick_move"), Some(Button::Key(Key::W))));
    let result = s.centers[9];
    for pressed in [true, false] {
        assert!(s.frame(vec![key(Key::W, pressed)]).is_none());
        s.press(result, Primary);
        let command = s.frame(vec![button(result, Primary, false)]);
        if pressed {
            assert!(matches!(
                command,
                Some(Command::QuickMove(Slot::CraftResult))
            ));
        } else {
            assert!(matches!(
                command,
                Some(Command::TakeOutput(Slot::CraftResult))
            ));
        }
    }
}
