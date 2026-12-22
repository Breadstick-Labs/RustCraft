use rustcraft_net::{Input, InputBuffer};
use rustcraft_survival::life::Command;

#[test]
fn press_release_and_slot_changes_survive_multiple_frames_before_a_tick() {
    let mut pending = InputBuffer::default();
    pending.push(Input {
        command: Some(Command::Use),
        ..Default::default()
    });
    pending.push(Input::default());
    pending.push(Input {
        command: Some(Command::ReleaseWeapon),
        ..Default::default()
    });
    pending.push(Input {
        slot: 1,
        ..Default::default()
    });
    pending.push(Input::default());
    assert!(matches!(pending.sample().command, Some(Command::Use)));
    assert!(matches!(
        pending.sample().command,
        Some(Command::ReleaseWeapon)
    ));
    assert_eq!(pending.sample().slot, 1);
    assert_eq!(pending.sample().slot, 0);
    assert!(pending.sample().command.is_none());
}

#[test]
fn sixty_four_edges_keep_aim_and_order_and_overflow_cancels_every_edit() {
    use rustcraft_net::Edit;
    let mut queue = InputBuffer::default();
    let sample = |i: u8| Input {
        command: Some(Command::Use),
        edit: Some(Edit::Place([0, 1, 2])),
        yaw: f32::from(i),
        slot: i % 9,
        movement: [1, 1],
        jump: true,
        ..Default::default()
    };
    for i in 0..64 {
        queue.push(sample(i));
    }
    queue.push(Input {
        slot: 0,
        movement: [-1, 0],
        ..Default::default()
    });
    for i in 0..64 {
        let next = queue.sample();
        assert!(matches!(next.command, Some(Command::Use)));
        assert_eq!((next.yaw, next.slot), (f32::from(i), i % 9));
        assert_eq!(next.movement, [-1, 0]);
    }
    assert!(queue.sample().command.is_none());
    for i in 0..65 {
        queue.push(sample(i));
    }
    let cancelled = queue.sample();
    assert!(matches!(cancelled.command, Some(Command::CancelWeapon)));
    assert!(cancelled.edit.is_none() && !cancelled.jump);
    assert_eq!(cancelled.movement, [0, 0]);
    assert!(queue.sample().command.is_none());
}

#[test]
fn movement_jump_and_mine_taps_reach_one_tick_only() {
    use rustcraft_net::Edit;
    let mut queue = InputBuffer::default();
    queue.push(Input {
        movement: [0, 1],
        jump: true,
        edit: Some(Edit::Mine([2, 3, 4])),
        yaw: 2.,
        ..Default::default()
    });
    queue.push(Input::default());
    let next = queue.sample();
    assert!(next.jump && next.yaw == 2. && matches!(next.edit, Some(Edit::Mine([2, 3, 4]))));
    assert_eq!(next.movement, [0, 1]);
    let idle = queue.sample();
    assert!(!idle.jump && idle.edit.is_none());
    assert_eq!(idle.movement, [0, 0]);
}
