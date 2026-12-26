use super::*;
use crate::preferences::Preferences;
use rustcraft_survival::{
    Stack,
    life::{Command, Explorer},
    progress::Mode,
};

#[test]
fn radial_deadzone_rescales_and_limits_diagonals() {
    assert_eq!(radial(Vec2::splat(0.1), 0.18), Vec2::ZERO);
    assert_eq!(radial(Vec2::splat(f32::NAN), 0.18), Vec2::ZERO);
    assert!((radial(Vec2::Y * 0.6, 0.2).y - 0.5).abs() < 1e-6);
    assert!((radial(Vec2::ONE, 0.2).length() - 1.).abs() < 1e-6);
}

#[test]
fn drift_handoff_blur_disconnect_and_menus_require_fresh_input() {
    let mut state = State::default();
    let settings = Settings::default();
    let idle = Some(Sample::default());
    let pressed = Sample {
        down: RT,
        walk: Vec2::X,
        look: -Vec2::Y,
        ..Default::default()
    };
    let held = Some(pressed);
    state.sample(idle, &settings, false, true);
    state.sample(
        Some(Sample {
            walk: Vec2::Y * 0.24,
            ..Default::default()
        }),
        &settings,
        false,
        true,
    );
    assert!(!state.active);
    for interruption in 0..5 {
        state.sample(idle, &settings, false, true);
        let press = state.sample(held, &settings, false, true);
        assert!(state.active && press.hit(RT));
        assert!(!state.sample(held, &settings, false, true).hit(RT));
        match interruption {
            0 => {
                state.sample(held, &settings, true, true);
            }
            1 => {
                state.sample(held, &settings, false, false);
            }
            2 => {
                state.sample(None, &settings, false, true);
            }
            3 => state.interrupt(),
            _ => {
                state.sample(Some(Sample { id: 1, ..pressed }), &settings, false, true);
            }
        }
        let blocked = state.sample(held, &settings, false, true);
        assert!(!blocked.held(RT) && !blocked.hit(RT));
        assert_eq!((blocked.walk, blocked.look), (Vec2::ZERO, Vec2::ZERO));
        assert_eq!(state.sample(idle, &settings, false, true).released, 0);
    }
}

#[test]
fn taps_and_toggles_last_for_their_own_lifetimes() {
    let mut state = State::default();
    let settings = Settings::default();
    let frame = state.sample(
        Some(Sample {
            taps: LS | RS | LT,
            ..Default::default()
        }),
        &settings,
        false,
        true,
    );
    assert!(frame.hit(LT) && frame.released & LT != 0 && !frame.held(LT));
    let first = state.play(frame, &settings);
    assert!(first.sprint && !first.sneak && first.dismount);
    let second = state.play(Frame::default(), &settings);
    assert!(second.sprint && !second.dismount);
    state.interrupt();
    assert!(!state.play(Frame::default(), &settings).sprint);
}

#[test]
fn quick_trigger_edges_survive_until_local_and_network_ticks() {
    let ctx = egui::Context::default();
    let prefs = Preferences::default();
    let mut actor = Explorer::default();
    actor.mode = Mode::Creative;
    actor.pack.items.belt[0] = Some(Stack::one(261));
    let mut controls = input::PlayInput::default();
    let mut sample = |input: &mut input::PlayInput, pressed, down, released| {
        input.pad = Frame {
            pressed,
            down,
            released,
            ..Default::default()
        };
        ctx.begin_pass(Default::default());
        let result = ctx.input(|i| input.sample(i, &prefs, &mut actor, 0));
        let _ = ctx.end_pass();
        result
    };
    let frame = sample(&mut controls, LT | A, 0, LT | A);
    assert_eq!(frame.jump_press, Some(true));
    assert!(!frame.jump);
    assert!(frame.tap(Default::default()).unwrap().jump);
    assert!(matches!(controls.next_command(), Some(Command::Use)));
    assert!(matches!(
        controls.next_command(),
        Some(Command::ReleaseWeapon)
    ));
    sample(&mut controls, A, A, 0);
    assert!(matches!(
        controls.next_command(),
        Some(Command::ToggleFlight)
    ));
    sample(&mut controls, LT, LT, 0);
    assert!(matches!(controls.next_command(), Some(Command::Use)));
    ctx.input(|i| controls.handoff(i));
    assert!(matches!(
        controls.next_command(),
        Some(Command::CancelWeapon)
    ));
    assert!(controls.next_command().is_none());
    sample(&mut controls, RT, RT, 0);
    assert!(controls.mine_held && matches!(controls.next_command(), Some(Command::Attack)));
    sample(&mut controls, 0, RT, 0);
    assert!(controls.mine_held && controls.next_command().is_none());
    sample(&mut controls, 0, 0, RT);
    assert!(!controls.mine_held);
    assert_eq!(sample(&mut controls, LB, 0, LB).slot, Some(8));
}

#[test]
fn a_short_stick_click_dismounts_once_even_with_sneak_unbound() {
    let prefs: Preferences = serde_json::from_str(r#"{"bindings":{"sneak":null}}"#).unwrap();
    let settings = Settings::default();
    let mut state = State::default();
    let mut actor = Explorer::default();
    let ctx = egui::Context::default();
    let mut controls = input::PlayInput::default();
    for mount in [
        rustcraft_survival::life::Ride::Craft(7),
        rustcraft_survival::life::Ride::Pig(8),
    ] {
        actor.mount = Some(mount);
        for taps in [RS, 0, 0] {
            let raw = state.sample(
                Some(Sample {
                    taps,
                    ..Default::default()
                }),
                &settings,
                false,
                true,
            );
            controls.pad = state.play(raw, &settings);
            ctx.begin_pass(Default::default());
            ctx.input(|i| controls.sample(i, &prefs, &mut actor, 0));
            let _ = ctx.end_pass();
        }
        assert!(matches!(controls.next_command(), Some(Command::Dismount)));
        assert!(controls.next_command().is_none());
    }
}

#[test]
fn a_native_trigger_repress_ends_the_previous_meal_before_reusing() {
    let prefs = Preferences::default();
    let mut state = State::default();
    let ctx = egui::Context::default();
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(Stack::one(366));
    let mut controls = input::PlayInput::default();
    let mut poll = |down, taps| {
        let sample = Sample {
            down,
            taps,
            ..Default::default()
        };
        let frame = state.sample(Some(sample), &prefs.controller, false, true);
        controls.pad = state.play(frame, &prefs.controller);
        ctx.begin_pass(Default::default());
        ctx.input(|i| controls.sample(i, &prefs, &mut actor, 0));
        let _ = ctx.end_pass();
        (controls.next_command(), controls.next_command())
    };
    assert!(matches!(poll(LT, LT), (Some(Command::Use), None)));
    assert!(matches!(poll(LT, 0), (None, None)));
    // Native poll saw another press between two samples with LT down.
    assert!(matches!(
        poll(LT, LT),
        (Some(Command::EndMeal), Some(Command::Use))
    ));
    assert!(matches!(poll(0, 0), (Some(Command::EndMeal), None)));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn native_button_repeats_do_not_restart_use_after_remapping() {
    let settings: Settings =
        serde_json::from_str(r#"{"bindings":[6,1,2,3,4,5,0,7,8,9,10,11,12,13,14,15]}"#).unwrap();
    let mut state = State::default();
    let mut sample = Sample::default();
    let mut poll = |events: &[(u16, bool)]| {
        sample.taps = 0;
        for &(bit, pressed) in events {
            sample.button(bit, pressed);
        }
        let frame = state.sample(Some(sample), &settings, false, true);
        let frame = state.play(frame, &settings);
        (frame.pressed, frame.down, frame.released)
    };
    assert_eq!(poll(&[(A, true)]), (LT, LT, 0));
    assert_eq!(poll(&[(A, true), (RT, false), (A, true)]), (0, LT, 0));
    assert_eq!(poll(&[(A, false), (A, true)]), (LT, LT, 0));
    assert_eq!(poll(&[(A, true), (A, false)]), (0, 0, LT));
    assert_eq!(poll(&[(A, false)]), (0, 0, 0));
    assert_eq!(poll(&[(A, true), (A, false)]), (LT, 0, LT));
}

#[test]
fn armorer_trigger_keeps_press_stance_and_switching_slots_cancels_it() {
    let ctx = egui::Context::default();
    let prefs = Preferences::default();
    let mut actor = Explorer::default();
    actor.pack.items.belt[8] = Some(Stack::one(388));
    let mut sample = |input: &mut input::PlayInput, pressed, sneak| {
        input.pad = Frame {
            pressed,
            released: pressed,
            sneak,
            ..Default::default()
        };
        ctx.begin_pass(Default::default());
        let result = ctx.input(|i| input.sample(i, &prefs, &mut actor, 8));
        let _ = ctx.end_pass();
        result
    };
    for stance in [false, true] {
        let mut controls = input::PlayInput::default();
        sample(&mut controls, LT, stance);
        sample(&mut controls, 0, !stance);
        let (command, sneak) = controls.next_action();
        assert!(matches!(command, Some(Command::Use)));
        assert_eq!(stance, sneak);
        assert_eq!(controls.descend, !stance);
        assert!(controls.next_command().is_none());
        sample(&mut controls, LT, stance);
        assert_eq!(sample(&mut controls, LB, !stance).slot, Some(7));
        assert!(controls.next_command().is_none());
    }
}
