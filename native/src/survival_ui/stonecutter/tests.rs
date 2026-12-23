use super::*;
use egui::{Event, Modifiers, PointerButton, Pos2};
use rustcraft_survival::stonecutting::Target;

#[test]
fn a_cut_selected_on_a_newer_host_cannot_be_sent_to_an_older_host() {
    let mut a = Explorer::default();
    a.station = Station::Stonecutter([0; 3]);
    let input = Stack::one(4);
    a.pack.grid.slots[0] = Some(input);
    for output in choices(input) {
        let selection = Selection {
            selected: Some(([0; 3], input, output)),
        };
        let click = Command::QuickMove(Slot::CraftResult);
        a.item_set = rustcraft_survival::ItemSet::Current;
        assert!(selection.command(&a, click).is_some());
        a.item_set = rustcraft_survival::ItemSet::Cutters;
        assert_eq!(selection.command(&a, click).is_some(), output.id != 150);
        assert_eq!(available(&a, input).any(|s| s == output), output.id != 150);
        a.item_set = rustcraft_survival::ItemSet::Horses;
        assert!(available(&a, input).next().is_none());
        assert!(selection.command(&a, click).is_none());
    }
}

#[test]
fn changing_the_bench_or_ingredient_invalidates_a_shared_result() {
    let mut a = Explorer::default();
    a.station = Station::Stonecutter([0; 3]);
    let stone = Stack::one(1);
    let result = Stack::one(67);
    a.pack.grid.slots[0] = Some(stone);
    let selection = Selection {
        selected: Some(([0; 3], stone, result)),
    };
    a.pack.grid.slots[0] = Some(Stack { count: 12, ..stone });
    for (gesture, target) in [
        (Command::QuickMove(Slot::CraftResult), Target::Inventory),
        (Command::TakeOutput(Slot::CraftResult), Target::Cursor),
        (
            Command::SwapBelt(Slot::CraftResult, 8),
            Target::Slot(Slot::Belt(8)),
        ),
        (
            Command::MoveStack(Slot::CraftResult, Slot::Bag(7)),
            Target::Slot(Slot::Bag(7)),
        ),
    ] {
        let Some(Command::Cut(cut)) = selection.command(&a, gesture) else {
            panic!("missing cut")
        };
        assert_eq!(cut.target, target);
        assert_eq!(cut.input.count, 12);
        assert_eq!(cut.result, result);
    }
    assert!(
        selection
            .command(&a, Command::MoveStack(Slot::CraftResult, INPUT))
            .is_none()
    );
    a.pack.grid.slots[0] = Some(Stack::one(4));
    assert!(choices(Stack::one(4)).any(|s| s == result));
    assert!(
        selection
            .command(&a, Command::TakeOutput(Slot::CraftResult))
            .is_none()
    );
    a.pack.grid.slots[0] = Some(stone);
    a.station = Station::Stonecutter([1; 3]);
    assert!(selection.result(&a).is_none());
}

#[test]
fn selecting_a_slab_and_taking_two_works_on_compact_and_wide_panels() {
    let rock = Stack::one(167);
    assert_eq!(choices(rock).count(), 17);
    for (source, choice, expected) in [
        (
            Stack::one(1),
            2,
            Stack {
                count: 2,
                ..Stack::one(44)
            },
        ),
        (rock, 17, choices(rock).last().unwrap()),
    ] {
        check_panel(source, choice, expected);
    }
}

fn check_panel(source: Stack, choice: usize, expected: Stack) {
    let result = 1 + choices(source).count();
    for (size, touch) in [
        (egui::vec2(480., 340.), false),
        (egui::vec2(480., 340.), true),
        (egui::vec2(375., 667.), true),
        (egui::vec2(960., 720.), false),
    ] {
        let ctx = egui::Context::default();
        crate::item_art::install(&ctx, &crate::textures::original());
        let wardrobe = crate::skin::Wardrobe::new(&ctx, crate::skin::ranger());
        let mut a = Explorer::default();
        a.station = Station::Stonecutter([2, 63, -2]);
        a.pack.grid.slots[0] = Some(source);
        let mut panel = inventory::Panel::default();
        panel.touch = touch;
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        let mut frame = |events: Vec<Event>| {
            let mut command = None;
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    modifiers: events
                        .iter()
                        .find_map(|e| match e {
                            Event::PointerButton { modifiers, .. } => Some(*modifiers),
                            _ => None,
                        })
                        .unwrap_or_default(),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    command = inventory::panel(ctx, &a, &wardrobe, 0, None, None, &mut panel);
                },
            );
            let quick = output.shapes.iter().find_map(|s| {
                if let egui::Shape::Text(t) = &s.shape
                    && t.galley.text() == "Quick"
                {
                    return Some(t.pos + t.galley.size() * 0.5);
                }
                None
            });
            let slots: Vec<_> = output
                .shapes
                .into_iter()
                .filter_map(|s| {
                    if let egui::Shape::Rect(r) = s.shape
                        && r.rect.size() == egui::Vec2::splat(side(&ctx))
                        && r.stroke.width > 0.
                        && s.clip_rect.contains_rect(r.rect)
                        && screen.contains_rect(r.rect)
                    {
                        return Some(r.rect.center());
                    }
                    None
                })
                .collect();
            (command, slots, quick)
        };
        for _ in 0..2 {
            frame(Vec::new());
        }
        let (_, slots, quick) = frame(Vec::new());
        assert_eq!(slots.len(), result + 1 + 36, "view {size:?}");
        let mut click = |pos, modifiers| {
            let button = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers,
            };
            assert!(
                frame(vec![Event::PointerMoved(pos), button(true)])
                    .0
                    .is_none()
            );
            frame(vec![button(false)]).0
        };
        assert!(click(slots[result], Modifiers::NONE).is_none());
        assert!(click(slots[choice], Modifiers::NONE).is_none());
        let Some(Command::Cut(cut)) = click(slots[result], Modifiers::NONE) else {
            panic!("no result for {size:?}")
        };
        assert_eq!(cut.station, [2, 63, -2]);
        assert_eq!(cut.input, source);
        assert_eq!(cut.result, expected);
        assert_eq!(cut.target, Target::Cursor);
        let bulk = if touch {
            assert!(click(quick.unwrap(), Modifiers::NONE).is_none());
            click(slots[result], Modifiers::NONE)
        } else {
            click(slots[result], Modifiers::SHIFT)
        };
        assert!(
            matches!(bulk,Some(Command::Cut(c)) if c.target==Target::Inventory && c.result==cut.result)
        );
        if !touch {
            let key = Event::Key {
                key: egui::Key::Num9,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            };
            let by_key = frame(vec![Event::PointerMoved(slots[result]), key]).0;
            assert!(
                matches!(by_key,Some(Command::Cut(c)) if c.target==Target::Slot(Slot::Belt(8)))
            );
            let drag = |i: usize, pressed| Event::PointerButton {
                pos: slots[i],
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(vec![drag(result, true)]);
            frame(vec![Event::PointerMoved(slots[result + 1])]);
            let by_drag = frame(vec![drag(result + 1, false)]).0;
            assert!(
                matches!(by_drag,Some(Command::Cut(c)) if c.target==Target::Slot(Slot::Bag(0)))
            );
        }
    }
}
