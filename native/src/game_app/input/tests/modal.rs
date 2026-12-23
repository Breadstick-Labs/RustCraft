// Simulate complete egui passes. Releases, keyboard repeats and held modifiers
// survive a change of screen even if the overlay consumed every event.
use super::*;
use egui::{Event, Modifiers, PointerButton, RawInput};
use rustcraft_survival::Stack;

fn key(key: Key, pressed: bool) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed,
        repeat: false,
        modifiers: Modifiers::SHIFT,
    }
}

fn controls(pressed: bool) -> Vec<Event> {
    vec![
        key(Key::W, pressed),
        key(Key::Space, pressed),
        key(Key::Num5, pressed),
        key(Key::Q, pressed),
        Event::PointerButton {
            pos: egui::Pos2::ZERO,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::SHIFT,
        },
        secondary(pressed),
    ]
}

fn frame(
    ctx: &egui::Context,
    input: &mut PlayInput,
    explorer: &mut Explorer,
    online: bool,
    raw: RawInput,
) -> FrameInput {
    let shift = raw.modifiers.shift;
    ctx.begin_pass(raw);
    let frame = ctx.input(|i| {
        let frame = input.sample(i, &Preferences::default(), explorer, 0, online);
        assert_eq!(i.modifiers.shift, shift, "inventory still sees Shift");
        frame
    });
    let _ = ctx.end_pass();
    frame
}

fn assert_idle(input: &mut PlayInput, frame: FrameInput) {
    assert!(!input.descend && !input.sprint && !input.mine_held);
    assert_eq!(
        input.physics_input(frame.walk, frame.jump),
        (Vec2::ZERO, false)
    );
    assert_ne!(frame.jump_press, Some(true));
    assert_eq!(frame.look, egui::Vec2::ZERO);
    assert!(frame.edit.is_none() && frame.slot.is_none());
    assert!(input.next_command().is_none());
}

fn held(events: Vec<Event>) -> RawInput {
    RawInput {
        events,
        modifiers: Modifiers::SHIFT | Modifiers::CTRL,
        ..Default::default()
    }
}

#[test]
fn station_or_overlay_owns_actions_until_release_on_both_routes() {
    let p = [1, 2, 3];
    for online in [false, true] {
        for station in [
            Station::Pack,
            Station::Table(p),
            Station::Chest(p),
            Station::Dropper(p),
            Station::Crafter(p, 0x101),
            Station::Furnace(p),
            Station::Brew(p),
            Station::Enchant(p),
            Station::Beacon(p),
            Station::Sign(p),
            Station::Closed,
        ] {
            for before in [false, true] {
                let ctx = egui::Context::default();
                let mut input = PlayInput::default();
                let mut actor = Explorer::default();
                actor.pack.items.belt.fill(Some(Stack::one(261)));
                if before {
                    let active = frame(&ctx, &mut input, &mut actor, online, held(controls(true)));
                    assert!(active.jump && input.descend && input.sprint && input.mine_held);
                    assert_eq!(active.walk, Vec2::Y);
                }
                actor.station = station.clone();
                if actor.station == Station::Closed {
                    if before {
                        actor.journey.ending = Ending::Reading;
                    } else {
                        actor.vitals.health = 0;
                    }
                }
                let mut events = if before { vec![] } else { controls(true) };
                events.push(Event::MouseMoved(egui::vec2(8., -6.)));
                let blocked = frame(&ctx, &mut input, &mut actor, online, held(events));
                assert_eq!(blocked.jump_press, None);
                assert_idle(&mut input, blocked);

                actor = Explorer::default();
                actor.pack.items.belt.fill(Some(Stack::one(261)));
                for raw in [
                    held(vec![]),
                    held(vec![key(Key::W, true), key(Key::Num5, true)]),
                    RawInput {
                        events: controls(false),
                        ..Default::default()
                    },
                ] {
                    let released = frame(&ctx, &mut input, &mut actor, online, raw);
                    assert_idle(&mut input, released);
                }
                let active = frame(&ctx, &mut input, &mut actor, online, held(controls(true)));
                assert!(active.jump && input.descend && input.sprint && input.mine_held);
                assert_eq!(active.slot, Some(4));
                assert_eq!(active.walk, Vec2::Y);
                assert!(matches!(input.next_command(), Some(Command::Attack)));
                assert!(matches!(input.next_command(), Some(Command::Use)));
            }
        }
    }
}

#[test]
fn open_request_before_a_tick_suppresses_actions_but_keeps_inventory_order() {
    let ctx = egui::Context::default();
    let mut input = PlayInput::default();
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(Stack::one(366));
    input.inventory_action(Command::Inventory);
    for events in [
        vec![key(Key::W, true), secondary(true), f_key(true)],
        vec![],
    ] {
        input.touch_meal(&actor, 0, true);
        let blocked = frame(&ctx, &mut input, &mut actor, false, held(events));
        assert_eq!(blocked.walk, Vec2::ZERO);
        assert!(!input.descend && !input.sprint);
    }
    assert!(matches!(input.next_command(), Some(Command::Inventory)));
    actor.station = Station::Pack;
    input.inventory_action(Command::QuickMove(rustcraft_survival::Slot::Belt(0)));
    input.inventory_action(Command::Close);
    frame(&ctx, &mut input, &mut actor, false, held(vec![]));
    assert!(matches!(input.next_command(), Some(Command::QuickMove(_))));
    assert!(matches!(input.next_command(), Some(Command::Close)));
    actor.station = Station::Closed;
    let released = frame(
        &ctx,
        &mut input,
        &mut actor,
        false,
        RawInput {
            events: vec![key(Key::W, false), secondary(false), f_key(false)],
            ..Default::default()
        },
    );
    assert_idle(&mut input, released);
}

#[test]
fn lost_focus_clears_pending_taps_and_allows_a_fresh_press_in_the_release_frame() {
    let ctx = egui::Context::default();
    let mut input = PlayInput::default();
    let mut actor = Explorer::default();
    frame(&ctx, &mut input, &mut actor, false, held(controls(true)));
    let lost = frame(
        &ctx,
        &mut input,
        &mut actor,
        false,
        RawInput {
            focused: false,
            ..held(vec![Event::WindowFocused(false)])
        },
    );
    assert_idle(&mut input, lost);
    let regained = frame(
        &ctx,
        &mut input,
        &mut actor,
        false,
        held(vec![Event::WindowFocused(true)]),
    );
    assert_idle(&mut input, regained);
    let fresh = frame(
        &ctx,
        &mut input,
        &mut actor,
        false,
        held(vec![key(Key::W, false), key(Key::W, true)]),
    );
    assert_eq!(fresh.walk, Vec2::Y);
    assert!(!fresh.jump && !input.descend && !input.sprint);
}

#[test]
fn a_brief_blur_cancels_use_even_when_focus_is_back_before_the_next_draw() {
    let ctx = egui::Context::default();
    let mut input = PlayInput::default();
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(Stack::one(366));
    frame(
        &ctx,
        &mut input,
        &mut actor,
        true,
        held(vec![secondary(true)]),
    );
    assert!(matches!(input.next_command(), Some(Command::Use)));
    let interrupted = frame(
        &ctx,
        &mut input,
        &mut actor,
        true,
        held(vec![
            Event::WindowFocused(false),
            Event::WindowFocused(true),
        ]),
    );
    assert!(matches!(input.next_command(), Some(Command::CancelWeapon)));
    assert_idle(&mut input, interrupted);
    let released = frame(
        &ctx,
        &mut input,
        &mut actor,
        true,
        held(vec![secondary(false)]),
    );
    assert_idle(&mut input, released);
}

#[test]
fn rebound_press_repeat_release_and_double_forward_drive_gameplay() {
    let prefs: Preferences = serde_json::from_str(
        r#"{"bindings":{"forward":"J","jump":"Mouse 4","use":"K","sneak":"L","attack":"Right-click","slot_6":"Y","perspective":"Wheel up"}}"#
    ).unwrap();
    let ctx = egui::Context::default();
    let mut input = PlayInput::default();
    let mut explorer = Explorer::default();
    explorer.pack.items.belt[0] = Some(Stack::one(261));
    let mut play = |events: Vec<Event>, input: &mut PlayInput| {
        ctx.begin_pass(RawInput {
            events,
            ..Default::default()
        });
        let output = ctx.input(|i| input.sample(i, &prefs, &mut explorer, 0, false));
        let _ = ctx.end_pass();
        output
    };
    let first = play(
        vec![key(Key::J, true), key(Key::K, true), key(Key::L, true)],
        &mut input,
    );
    assert_eq!(first.walk, Vec2::Y);
    assert!(!input.sprint && input.descend);
    assert!(matches!(input.next_command(), Some(Command::Use)));
    play(vec![key(Key::J, false), key(Key::K, true)], &mut input);
    assert!(input.next_command().is_none());
    let next = play(
        vec![key(Key::J, true), key(Key::K, false), key(Key::L, false)],
        &mut input,
    );
    assert_eq!(next.walk, Vec2::Y);
    assert!(input.sprint && !input.descend);
    assert!(matches!(input.next_command(), Some(Command::ReleaseWeapon)));
    let hit = play(
        vec![
            secondary(true),
            key(Key::Y, true),
            Event::PointerButton {
                pos: egui::Pos2::ZERO,
                button: PointerButton::Extra1,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
        &mut input,
    );
    assert_eq!(hit.slot, Some(5));
    assert!(hit.jump && input.mine_held);
    assert!(matches!(input.next_command(), Some(Command::Attack)));
    ctx.begin_pass(RawInput {
        events: vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0., 2.),
            modifiers: Modifiers::NONE,
        }],
        ..Default::default()
    });
    let actions = ctx.input(|i| input.actions(i, &prefs));
    assert!(actions.pressed(Binding::Perspective) && !actions.held(Binding::Perspective));
    assert_eq!(input.hotbar(&actions, 1), None);
}

#[test]
fn remapped_inventory_chat_and_window_actions_fire_once() {
    let prefs: Preferences = serde_json::from_str(
        r#"{"bindings":{"inventory":"I","chat":"J","command":"K","hud":"L","debug":"N","fullscreen":"O","screenshot":"Y","perspective":"U"}}"#
    ).unwrap();
    let ctx = egui::Context::default();
    let mut input = PlayInput::default();
    let mut dispatch = |events: Vec<Event>| {
        ctx.begin_pass(RawInput {
            events,
            ..Default::default()
        });
        let a = ctx.input(|i| input.actions(i, &prefs));
        let _ = ctx.end_pass();
        a
    };
    for (original, rebound, binding) in [
        (Key::E, Key::I, Binding::Inventory),
        (Key::T, Key::J, Binding::Chat),
        (Key::Slash, Key::K, Binding::Command),
        (Key::F1, Key::L, Binding::Hud),
        (Key::F3, Key::N, Binding::Debug),
        (Key::F11, Key::O, Binding::Fullscreen),
        (Key::F2, Key::Y, Binding::Screenshot),
        (Key::F5, Key::U, Binding::Perspective),
    ] {
        assert!(!dispatch(vec![key(original, true), key(original, false)]).pressed(binding));
        assert!(dispatch(vec![key(rebound, true)]).pressed(binding));
        assert!(!dispatch(vec![key(rebound, true)]).pressed(binding));
        let released = dispatch(vec![key(rebound, false)]);
        assert!(!released.pressed(binding) && !released.held(binding));
    }
}

#[test]
fn wheel_bindings_can_move_or_look_for_one_sample() {
    let prefs =
        serde_json::from_str(r#"{"bindings":{"forward":"Wheel up","look_left":"Wheel down"}}"#)
            .unwrap();
    let ctx = egui::Context::default();
    let mut input = PlayInput::default();
    let mut actor = Explorer::default();
    for online in [false, true] {
        let mut play = |events| {
            ctx.begin_pass(RawInput {
                events,
                ..Default::default()
            });
            let result = ctx.input(|i| input.sample(i, &prefs, &mut actor, 0, online));
            let _ = ctx.end_pass();
            result
        };
        let wheel = |y| Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0., y),
            modifiers: Modifiers::NONE,
        };
        let f = play(vec![wheel(1.), wheel(-1.)]);
        assert_eq!(f.walk, Vec2::Y);
        assert!(f.look.x < 0.);
        let next = play(vec![]);
        assert_eq!(next.walk, Vec2::ZERO);
        assert_eq!(next.look, egui::Vec2::ZERO);
    }
}
