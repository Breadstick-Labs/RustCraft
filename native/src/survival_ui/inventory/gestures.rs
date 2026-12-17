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
                    None,
                    &mut self.state,
                );
            },
        );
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
