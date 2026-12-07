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
