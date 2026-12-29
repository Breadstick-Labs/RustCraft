use super::*;
use rustcraft_net::{Edit, Input, InputBuffer};
use rustcraft_survival::Stack;

fn select(key: Key) -> egui::Event {
    key_event(key, true)
}

fn key_event(key: Key, pressed: bool) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Default::default(),
    }
}

fn sampled(events: Vec<egui::Event>, final_slot: u8) -> Vec<(&'static str, u8)> {
    let mut explorer = Explorer::default();
    for (slot, id) in [4, 1, 5].into_iter().enumerate() {
        explorer.pack.items.belt[slot] = Some(Stack::one(id));
    }
    let (mut input, frame) = sample(events, &mut explorer);
    // A slot-specific destination will expose a ray resolved using the final item.
    let aim = |slot: u8, intent| match intent {
        EditIntent::Use => Edit::Place([4, 11, i32::from(slot)]),
        EditIntent::Mine => Edit::Mine([4, 10, i32::from(slot)]),
    };
    let slot = frame.slot.unwrap_or(0) as u8;
    let request = Input {
        command: input.next_command(),
        slot,
        yaw: 1.,
        edit: frame.edit.map(|intent| aim(slot, intent)),
        ..Default::default()
    };
    let mut local = InputBuffer::default();
    let mut remote = InputBuffer::default();
    let earlier = frame.earlier_clicks(request, |press| Some(aim(press.slot, press.intent)));
    for click in earlier.into_iter().chain(frame.clicks(request)) {
        local.push(click);
        remote.push_remote(click);
    }
    assert!(input.next_command().is_none());
    let actions = drain(local, final_slot);
    assert_eq!(actions, drain(remote, final_slot));
    actions
}

fn drain(mut queue: InputBuffer, final_slot: u8) -> Vec<(&'static str, u8)> {
    let mut actions = Vec::new();
    while queue.has_edges() {
        let event = queue.sample();
        assert_eq!(event.yaw, 1.);
        match (event.command, event.edit) {
            (Some(Command::Use), Some(Edit::Place([4, 11, z]))) => {
                assert_eq!(z, i32::from(event.slot));
                actions.push(("use", event.slot))
            }
            (Some(Command::Attack), Some(Edit::Mine([4, 10, z]))) => {
                assert_eq!(z, i32::from(event.slot));
                actions.push(("hit", event.slot))
            }
            (None, None) => {}
            _ => panic!("unexpected click {event:?}"),
        }
    }
    let live = queue.sample();
    assert_eq!(live.slot, final_slot);
    assert!(live.command.is_none() && live.edit.is_none());
    actions
}

#[test]
fn completed_click_precedes_the_hotbar_change() {
    for (button, kind) in [
        (egui::PointerButton::Secondary, "use"),
        (egui::PointerButton::Primary, "hit"),
    ] {
        let click = |pressed| egui::Event::PointerButton {
            pos: egui::Pos2::ZERO,
            button,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let events = vec![click(true), click(false), select(Key::Num2)];
        assert_eq!(sampled(events, 1), [(kind, 0)]);
    }
}

#[test]
fn separate_clicks_in_one_draw_keep_each_selected_stack() {
    let events = vec![
        secondary(true),
        secondary(false),
        select(Key::Num2),
        secondary(true),
        secondary(false),
        select(Key::Num3),
        secondary(true),
        secondary(false),
    ];
    assert_eq!(sampled(events, 2), [("use", 0), ("use", 1), ("use", 2)]);
}

fn uses_in_one_draw(slot: usize, id: u16, stances: &[bool]) -> Vec<bool> {
    let mut explorer = Explorer::default();
    explorer.pack.items.belt[slot] = Some(Stack::one(id));
    let mut input = PlayInput::default();
    let ctx = egui::Context::default();
    let events = stances
        .iter()
        .flat_map(|&sneak| {
            let mut click = secondary(true);
            if let egui::Event::PointerButton { modifiers, .. } = &mut click {
                modifiers.shift = sneak;
            }
            [click, secondary(false)]
        })
        .collect();
    ctx.begin_pass(egui::RawInput {
        events,
        ..Default::default()
    });
    let frame = ctx.input(|i| input.sample(i, &Preferences::default(), &mut explorer, slot));
    let _ = ctx.end_pass();
    let (command, descend) = input.next_action();
    assert!(!input.descend);
    let request = Input {
        slot: slot as u8,
        command,
        descend,
        ..Default::default()
    };
    let mut queue = InputBuffer::default();
    for press in frame
        .earlier_clicks(request, |_| None)
        .into_iter()
        .chain(frame.clicks(request))
    {
        assert_eq!(press.slot, slot as u8);
        queue.push_remote(press);
    }
    assert!(input.next_command().is_none());
    queue.push_remote(Input {
        slot: slot as u8,
        ..Default::default()
    });
    let mut result = vec![];
    while queue.has_edges() {
        let edge = queue.sample();
        if matches!(edge.command, Some(Command::Use)) {
            result.push(edge.descend);
        }
    }
    assert!(!queue.sample().descend);
    result
}

#[test]
fn each_use_keeps_its_own_sneak_state_after_a_release() {
    assert_eq!(uses_in_one_draw(0, 4, &[true]), [true]);
    let presses = [true, false, false, true];
    assert_eq!(uses_in_one_draw(0, 4, &presses), presses);
}

#[test]
fn consecutive_armorer_clicks_keep_every_purchase_choice() {
    let presses = [false, true, false];
    assert_eq!(uses_in_one_draw(8, 388, &presses), presses);
    assert_eq!(uses_in_one_draw(8, 388, &[true, true]), [true, true]);
}

#[test]
fn released_buttons_are_separate_even_without_a_slot_change() {
    let primary = |pressed| egui::Event::PointerButton {
        pos: egui::Pos2::ZERO,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    let events = vec![
        secondary(true),
        secondary(false),
        primary(true),
        primary(false),
        secondary(true),
        secondary(false),
    ];
    assert_eq!(sampled(events, 0), [("use", 0), ("hit", 0), ("use", 0)]);
    let events = vec![
        primary(true),
        primary(false),
        secondary(true),
        secondary(false),
    ];
    assert_eq!(sampled(events, 0), [("hit", 0), ("use", 0)]);
    let mut overlap = vec![
        secondary(true),
        primary(true),
        secondary(false),
        primary(false),
    ];
    assert_eq!(sampled(overlap.clone(), 0), [("hit", 0)]);
    let mut combined = vec![secondary(true), secondary(false)];
    combined.extend(overlap.clone());
    combined.extend([secondary(true), secondary(false)]);
    assert_eq!(sampled(combined, 0), [("use", 0), ("hit", 0), ("use", 0)]);
    overlap.push(select(Key::Num2));
    assert_eq!(sampled(overlap, 1), [("hit", 0)]);
}

#[test]
fn wheel_and_repeated_presses_do_not_mint_a_second_click() {
    let wheel = |delta| egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0., delta),
        modifiers: Default::default(),
    };
    let events = vec![
        secondary(true),
        secondary(true),
        secondary(false),
        wheel(-1.),
        secondary(true),
        secondary(false),
        wheel(1.),
        secondary(true),
        secondary(false),
    ];
    assert_eq!(sampled(events, 0), [("use", 0), ("use", 1), ("use", 0)]);
}

#[test]
fn a_held_meal_is_still_cancelled_when_the_player_switches_stacks() {
    for item in [260, 261, 386, 679] {
        let mut explorer = Explorer::default();
        explorer.pack.items.belt[0] = Some(Stack::one(item));
        explorer.pack.items.belt[1] = Some(Stack::one(1));
        let (mut input, frame) = sample(vec![secondary(true), select(Key::Num2)], &mut explorer);
        assert!(frame.earlier.is_empty(), "{item}");
        assert!(input.next_command().is_none(), "{item}");
    }
}

#[test]
fn a_held_attack_does_not_transfer_its_first_hit_to_the_new_tool() {
    let mut explorer = Explorer::default();
    explorer.pack.items.belt[0] = Some(Stack::one(268));
    explorer.pack.items.belt[1] = Some(Stack::one(276));
    let events = vec![
        egui::Event::PointerButton {
            pos: egui::Pos2::ZERO,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
        select(Key::Num2),
    ];
    let (mut input, frame) = sample(events, &mut explorer);
    let request = Input {
        command: input.next_command(),
        edit: Some(Edit::Mine([1, 2, 3])),
        slot: frame.slot.unwrap() as u8,
        ..Input::default()
    };
    let earlier = frame.earlier_clicks(request, |_| None);
    assert_eq!(earlier.len(), 1);
    assert_eq!(earlier[0].slot, 0);
    assert!(matches!(earlier[0].command, Some(Command::Attack)));
    assert!(earlier[0].edit.is_none());
    assert!(input.mine_held);
    assert!(request.command.is_none());
    assert_eq!(request.slot, 1);
    assert_eq!(frame.edit, Some(EditIntent::Mine));
}

#[test]
fn wheel_bursts_share_the_click_bound_and_leave_the_final_slot_selected() {
    let events = (0..40)
        .flat_map(|_| {
            [
                secondary(true),
                secondary(false),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: egui::vec2(0., -1.),
                    modifiers: Default::default(),
                },
            ]
        })
        .collect();
    let calls = sampled(events, 4);
    assert_eq!(calls.len(), GESTURES);
    for (i, call) in calls.into_iter().enumerate() {
        assert_eq!(call, ("use", (i % 9) as u8));
    }
}

#[test]
fn a_click_and_a_step_in_one_draw_reach_the_sender_in_order() {
    use crate::connection::Controls;
    for key in [Key::W, Key::Space] {
        for release in [false, true] {
            for click_first in [false, true] {
                let mut explorer = Explorer::default();
                explorer.pack.items.belt[0] = Some(Stack::one(3));
                let mut step = vec![select(key)];
                if release {
                    step.push(key_event(key, false));
                }
                let click = vec![secondary(true), secondary(false)];
                let events = if click_first {
                    [click, step]
                } else {
                    [step, click]
                };
                let (mut input, frame) = sample(events.concat(), &mut explorer);
                let held = Input {
                    movement: [0, i8::from(frame.walk == Vec2::Y)],
                    jump: frame.jump,
                    command: input.next_command(),
                    edit: Some(Edit::Place([15, 119, -1])),
                    ..Default::default()
                };
                let mut keys = Controls::default();
                let tap = frame.tap(held).filter(|_| frame.walk_tap != Vec2::ZERO);
                for (sample, jump) in frame.ordered(held, tap, vec![]) {
                    keys.push_frame(sample, jump, false);
                }
                let now = Instant::now();
                let first = keys.sample(now, now).unwrap().input;
                assert!(first.is_use());
                if click_first {
                    assert_eq!((first.movement, first.jump), ([0, 0], false));
                    assert!(keys.urgent());
                }
                let motion = if click_first {
                    keys.sample(now, now).unwrap().input
                } else {
                    first
                };
                assert_eq!(motion.movement, [0, i8::from(key == Key::W)]);
                assert_eq!(motion.jump, key == Key::Space);
                assert_eq!(motion.is_use(), !click_first);
                let last = keys.sample(now, now).unwrap().input;
                assert_eq!((last.movement, last.jump), (held.movement, held.jump));
                assert!(!last.is_use());
            }
        }
    }
}

#[test]
fn a_jump_between_clicks_does_not_pull_forward_across_either_press() {
    use crate::connection::Controls;
    for held in [false, true] {
        let mut events = vec![secondary(true), secondary(false), select(Key::Space)];
        if !held {
            events.push(key_event(Key::Space, false));
        }
        events.extend([
            select(Key::Num2),
            secondary(true),
            secondary(false),
            select(Key::W),
        ]);
        let mut explorer = Explorer::default();
        explorer.pack.items.belt[0] = Some(Stack::one(3));
        explorer.pack.items.belt[1] = Some(Stack::one(4));
        let (mut input, frame) = sample(events, &mut explorer);
        let moving = Input {
            slot: 1,
            command: input.next_command(),
            edit: Some(Edit::Place([15, 119, -1])),
            movement: [0, 1],
            jump: frame.jump,
            ..Default::default()
        };
        let earlier = frame.earlier_clicks(moving, |_| moving.edit);
        let mut keys = Controls::default();
        for (sample, jump) in frame.ordered(moving, None, earlier) {
            keys.push_frame(sample, jump, false);
        }
        let now = Instant::now();
        for (slot, jump) in [(0, false), (1, true)] {
            let click = keys.sample(now, now).unwrap().input;
            assert!(click.is_use());
            assert_eq!(
                (click.slot, click.jump, click.movement),
                (slot, jump, [0, 0])
            );
        }
        let walk = keys.sample(now, now).unwrap().input;
        assert_eq!(
            (walk.is_use(), walk.jump, walk.movement),
            (false, held, [0, 1])
        );
        assert!(!keys.urgent());
    }
}

fn placement_wall() -> rustcraft_voxel::World {
    use rustcraft_voxel::{Block, World};
    let mut world = World::new(42);
    for z in 3..=9 {
        world.set(8, 119, z, Block::Stone);
        for y in 120..=123 {
            world.set(8, y, z, Block::Air);
        }
    }
    world.set(8, 120, 4, Block::Stone);
    world.set(8, 121, 4, Block::Stone);
    world
}

/// A 12 cm difference in eye height puts this ray on opposite sides of
/// the boundary between the two stones. The player is standing by tick time.
#[test]
fn the_host_uses_the_pressed_eye_for_placement_and_live_stance_for_movement() -> anyhow::Result<()>
{
    use rustcraft_net::SlotState;
    use rustcraft_survival::life::Life;
    use rustcraft_voxel::{Block, player::Player};
    for (sneak, y) in [(true, 120), (false, 121)] {
        let mut slot = SlotState {
            world: &mut placement_wall(),
            player: &mut Player::from_pose([8.5, 120., 8.5], 0., -0.15, 0),
            explorer: &mut Explorer::default(),
            life: &mut Life::default(),
            parked: &mut Default::default(),
            other_life: &mut Default::default(),
        };
        slot.explorer.pack.items.belt[0] = Some(Stack::one(3));
        let mut driver = slot.open()?;
        let view = slot.explorer.action_view(*slot.player, Some(sneak));
        let hand = slot.explorer.pack.items.belt[0];
        let target = placement::target(slot.world, &view, hand).unwrap();
        assert_eq!(target.destination, [8, y, 5]);
        let live = Input {
            pitch: slot.player.pitch,
            ..Default::default()
        };
        driver.submit(Input {
            command: Some(Command::Use),
            descend: sneak,
            edit: Some(Edit::Place(target.destination)),
            ..live
        })?;
        driver.submit(live)?;
        let step = slot.advance(&mut driver);
        assert_eq!(step.effects.owner_placement.unwrap().cell, [8, y, 5]);
        assert!(!slot.player.sneaking);
        assert_eq!(slot.world.loaded_cell([8, y, 5]), Some(Block::Dirt));
        assert_eq!(slot.explorer.pack.items.belt[0], None);
    }
    Ok(())
}

/// Both gestures share one sampled ray. Once the first block lands the second
/// request must be denied, even though the new hand can still place a block.
#[test]
fn a_second_stack_cannot_extend_the_first_placement_in_the_same_draw() -> anyhow::Result<()> {
    use rustcraft_net::SlotState;
    use rustcraft_survival::life::Life;
    use rustcraft_voxel::{Block, player::Player};

    let mut slot = SlotState {
        world: &mut placement_wall(),
        player: &mut Player::from_pose([8.5, 120., 8.5], 0., 0., 0),
        explorer: &mut Explorer::default(),
        life: &mut Life::default(),
        parked: &mut Default::default(),
        other_life: &mut Default::default(),
    };
    slot.explorer.pack.items.belt[0] = Some(Stack::one(3));
    slot.explorer.pack.items.belt[1] = Some(Stack::one(4));
    let mut driver = slot.open()?;
    let (mut input, frame) = sample(
        vec![
            secondary(true),
            secondary(false),
            select(Key::Num2),
            secondary(true),
            secondary(false),
        ],
        slot.explorer,
    );
    let (yaw, pitch) = (slot.player.yaw, slot.player.pitch);
    let mut ray = |index: u8, intent| {
        assert_eq!(intent, EditIntent::Use);
        let mut player = slot.explorer.aiming_player(slot.player);
        player.slot = usize::from(index);
        let hand = slot.explorer.pack.items.belt[player.slot];
        placement::target(slot.world, &player, hand).map(|target| Edit::Place(target.destination))
    };
    let selected = frame.slot.unwrap() as u8;
    let latest = Input {
        slot: selected,
        yaw,
        pitch,
        command: input.next_command(),
        edit: frame.edit.and_then(|intent| ray(selected, intent)),
        ..Input::default()
    };
    let previous = frame.earlier_clicks(latest, |press| ray(press.slot, press.intent));
    let requests = previous.into_iter().chain(frame.clicks(latest));
    let mut controls = crate::connection::Controls::default();
    for request in requests {
        assert!(matches!(request.edit, Some(Edit::Place([8, 121, 5]))));
        controls.push_frame(request, Some(false), false);
    }
    let now = Instant::now();
    let first = driver.submit(controls.sample(now, now).unwrap().input)?;
    let second = driver.submit(controls.sample(now, now).unwrap().input)?;
    assert!(!controls.urgent());
    let winner = slot.advance(&mut driver);
    assert_eq!(winner.effects.owner_resolution.through, first);
    assert_eq!(winner.effects.owner_placement.unwrap().cell, [8, 121, 5]);
    let retry = slot.advance(&mut driver);
    assert_eq!(retry.effects.owner_resolution.through, second);
    assert_eq!(retry.effects.owner_placement, None);
    assert_eq!(slot.world.loaded_cell([8, 121, 5]), Some(Block::Dirt));
    assert_eq!(slot.world.loaded_cell([8, 121, 6]), Some(Block::Air));
    assert_eq!(slot.explorer.pack.items.belt[0], None);
    assert_eq!(slot.explorer.pack.items.belt[1], Some(Stack::one(4)));
    assert_eq!(slot.player.slot, 1);
    Ok(())
}
