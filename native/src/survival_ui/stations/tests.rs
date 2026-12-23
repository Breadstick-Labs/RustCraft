use super::*;
use egui::{Event, Modifiers, PointerButton, Pos2};

fn actor() -> Explorer {
    let mut a = Explorer::default();
    a.station = Station::Loom([1, -54, 3]);
    a.pack.grid.slots[0] = Some(Stack::one(4257));
    a.pack.grid.slots[1] = Some(Stack {
        count: 7,
        ..Stack::one(351)
    });
    a
}

#[test]
fn loom_and_map_results_guard_every_gesture_and_cancel_on_close() {
    let mut a = actor();
    let mut selection = Selection {
        chosen: Some(([1, -54, 3], Stack::one(4257), 32)),
    };
    let out = Slot::CraftResult;
    for (gesture, target) in [
        (Command::TakeOutput(out), Target::Cursor),
        (Command::QuickMove(out), Target::Inventory),
        (Command::SwapBelt(out, 8), Target::Slot(Slot::Belt(8))),
        (
            Command::MoveStack(out, Slot::Bag(26)),
            Target::Slot(Slot::Bag(26)),
        ),
    ] {
        let Some(Command::Finish(finish)) = selection.command(&a, gesture) else {
            panic!()
        };
        assert_eq!(finish.station, [1, -54, 3]);
        assert_eq!(finish.target, target);
        assert_eq!(finish.pattern, 32);
        assert_eq!(finish.input.map(Some), a.pack.grid.slots[..2]);
    }
    for destination in [Slot::Grid(0), Slot::Armor(1), Slot::Bag(27)] {
        assert!(
            selection
                .command(&a, Command::MoveStack(out, destination))
                .is_none()
        );
    }
    let take = Command::TakeOutput(out);
    a.item_set = ItemSet::Chest;
    assert!(selection.command(&a, take).is_none());
    a.item_set = ItemSet::Current;
    a.station = Station::Loom([0; 3]);
    assert!(selection.command(&a, take).is_none());
    a = actor();
    a.pack.grid.slots[0] = Some(Stack::one(4258));
    assert!(selection.command(&a, take).is_none());
    assert!(matches!(
        selection.command(&a, Command::Close),
        Some(Command::Close)
    ));
    a = actor();
    assert!(selection.command(&a, take).is_none());
    for (info, material, valid) in [
        (None, 358, false),
        (Some((4, false)), 339, false),
        (Some((3, true)), 102, false),
        (Some((3, false)), 339, true),
        (Some((3, false)), 102, true),
        (Some((4, true)), 358, true),
    ] {
        a.station = Station::Cartography([4, 5, 6], info);
        a.pack.grid.slots[0] = Some(Stack {
            meta: 0x10001,
            ..Stack::one(358)
        });
        a.pack.grid.slots[1] = Some(Stack::one(material));
        let result = selection.command(&a, take);
        if valid {
            let Some(Command::Finish(f)) = result else {
                panic!()
            };
            assert_eq!(f.station, [4, 5, 6]);
            assert_eq!(f.input.map(Some), a.pack.grid.slots[..2]);
            assert_eq!(f.pattern, 0);
        } else {
            assert!(result.is_none())
        }
    }
}

#[test]
fn station_controls_survive_small_windows_mouse_touch_and_pad() {
    for (size, touch) in [
        (vec2(480., 340.), true),
        (vec2(320., 568.), false),
        (vec2(960., 720.), false),
    ] {
        let ctx = egui::Context::default();
        crate::item_art::install(&ctx, &crate::textures::original());
        let wardrobe = crate::skin::Wardrobe::new(&ctx, crate::skin::ranger());
        let mut panel = super::super::inventory::Panel::default();
        panel.touch = touch;
        let mut a = actor();
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        let mut frame = |actor: &Explorer, events: Vec<Event>| {
            let mut command = None;
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    command = super::super::inventory::panel(
                        ctx, actor, &wardrobe, 0, None, None, &mut panel,
                    );
                },
            );
            let wells: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|s| {
                    if let egui::Shape::Rect(r) = &s.shape
                        && r.stroke.width > 0.
                        && r.rect.width() > 12.
                        && s.clip_rect.contains_rect(r.rect)
                        && screen.contains_rect(r.rect)
                        && r.rect.width() <= side(&ctx) + 0.1
                        && (r.rect.height() - side(&ctx)).abs() <= 1.1
                    {
                        Some(r.rect.center())
                    } else {
                        None
                    }
                })
                .collect();
            if let Station::Cartography(..) = actor.station
                && let Some(caption) = output.shapes.iter().find_map(|shape| match &shape.shape {
                    egui::Shape::Text(t) if t.galley.text().starts_with("Zoom out ·") => Some(t),
                    _ => None,
                })
                && let Some(result) = wells.get(2)
            {
                assert!(caption.pos.y >= result.y + side(&ctx) * 1.5);
            }
            (command, wells)
        };
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        for _ in 0..3 {
            frame(&a, vec![]);
        }
        let (_, slots) = frame(&a, vec![]);
        assert_eq!(slots.len(), 2 + 32 + 1 + 36, "{size:?} {slots:?}");
        let last = slots[33];
        let output = slots[34];
        for pos in [output, last] {
            assert!(
                frame(&a, vec![Event::PointerMoved(pos), button(pos, true)])
                    .0
                    .is_none()
            );
            assert!(frame(&a, vec![button(pos, false)]).0.is_none());
        }
        assert!(
            frame(&a, vec![Event::PointerMoved(output), button(output, true)])
                .0
                .is_none()
        );
        a.pack.grid.slots[1] = Some(Stack::one(351));
        assert!(frame(&a, vec![button(output, false)]).0.is_none());
        frame(&a, vec![button(output, true)]);
        if touch {
            let echo = |phase| Event::Touch {
                device_id: egui::TouchDeviceId(0),
                id: egui::TouchId(1),
                phase,
                pos: output,
                force: None,
            };
            frame(
                &a,
                vec![button(output, true), echo(egui::TouchPhase::Start)],
            );
            frame(&a, vec![echo(egui::TouchPhase::Cancel)]);
            assert!(frame(&a, vec![button(output, false)]).0.is_none());
            frame(&a, vec![button(output, true)]);
            frame(
                &a,
                vec![button(output, true), echo(egui::TouchPhase::Start)],
            );
        }
        assert!(
            matches!(frame(&a,vec![button(output,false)]).0,Some(Command::Finish(f)) if f.pattern==32 && f.input[1].count==1)
        );
        use crate::game_app::pad_ui;
        for _ in 0..80 {
            let tab = |pressed| Event::Key {
                key: egui::Key::Tab,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            };
            frame(&a, vec![tab(true), tab(false)]);
            if pad_ui::target(&ctx)
                .is_some_and(|r| r.sense.senses_click() && r.rect.center().distance(output) < 1.)
            {
                break;
            }
        }
        let focused = pad_ui::target(&ctx).unwrap();
        assert!(
            focused.rect.center().distance(output) < 1.,
            "{size:?} expected {output:?}, got {focused:?}"
        );
        ctx.data_mut(|d| {
            d.insert_temp(
                pad_ui::id(),
                pad_ui::Navigation {
                    active: true,
                    quick: true,
                    ..Default::default()
                },
            )
        });
        assert!(
            matches!(frame(&a,vec![]).0,Some(Command::Finish(f)) if f.target==Target::Inventory && f.pattern==32)
        );
        ctx.data_mut(|d| d.insert_temp(pad_ui::id(), pad_ui::Navigation::default()));
        a.station = Station::Cartography([1, 2, 3], Some((3, false)));
        a.chart = vec![1; 31 * 31];
        a.pack.grid.slots[0] = Some(Stack {
            meta: 0x10001,
            ..Stack::one(358)
        });
        a.pack.grid.slots[1] = Some(Stack::one(339));
        for _ in 0..2 {
            frame(&a, vec![]);
        }
        let (_, slots) = frame(&a, vec![]);
        assert_eq!(slots.len(), 39);
        let pos = slots[2];
        frame(&a, vec![Event::PointerMoved(pos), button(pos, true)]);
        assert!(
            matches!(frame(&a,vec![button(pos,false)]).0,Some(Command::Finish(f)) if f.pattern==0 && f.input[1].id==339)
        );
    }
}

#[test]
fn six_weaves_cycle_through_the_belt_then_reopen_without_losing_the_design() {
    use rustcraft_survival::life::{Aim, Life};
    use rustcraft_voxel::{Block, World};
    let mut l = Life::default();
    let mut world = World::new(109);
    let mut actor = Explorer::default();
    let site = [0, 116, -2];
    world.set(0, 116, -2, Block::Loom);
    let aim = Aim {
        feet: [0.5, 116., 0.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some((site, [0, 116, -1])),
        can_place: true,
    };
    let mut act = |a: &mut Explorer, cmd| {
        l.act(&mut world, a, aim, false, Some(cmd));
    };
    act(&mut actor, Command::Use);
    let mut selection = Selection::default();
    actor.pack.items.belt[0] = Some(Stack::one(4257));
    for pattern in [1, 2, 3, 4, 5, 32] {
        let source = actor.pack.items.belt[0].unwrap();
        let dye = Stack {
            meta: u64::from(pattern % 16),
            ..Stack::one(351)
        };
        actor.pack.items.belt[1] = Some(dye);
        for i in 0..2 {
            act(&mut actor, Command::QuickMove(Slot::Belt(i)));
        }
        selection.chosen = Some((site, source, pattern));
        let cmd = selection
            .command(&actor, Command::SwapBelt(Slot::CraftResult, 0))
            .unwrap();
        act(&mut actor, cmd);
        assert_eq!(actor.pack.items.belt[0], preview([source, dye], pattern));
        assert_eq!(actor.pack.grid.slots, [None; 9]);
    }
    act(&mut actor, Command::Close);
    act(&mut actor, Command::Use);
    act(&mut actor, Command::QuickMove(Slot::Belt(0)));
    let restored = actor.pack.grid.slots[0].unwrap();
    assert_eq!(restored.banner_layers().count(), 6);
    let bolt = crate::textures::pennants::masks::colors(restored);
    assert_eq!(bolt[31 * 16 + 7], 15);
    assert_eq!(bolt[5], 13);
}
