//! Run in the native suite and inside the browser slot_trace fixture.
use glam::Vec3;
use rustcraft_net::{Input, SlotState, frame_ticks};
use rustcraft_survival::{
    life::{Explorer, Life},
    progress::Mode,
};
use rustcraft_voxel::{Block, World, player::Player};

#[cfg_attr(test, test)]
pub fn quick_turns_and_releases_never_rewrite_travel_already_shown() -> anyhow::Result<()> {
    let mut world = World::new(77);
    for x in -5..=5 {
        for z in -5..=5 {
            world.set(x, 116, z, Block::Stone);
            for y in 117..=120 {
                world.set(x, y, z, Block::Air);
            }
        }
    }
    let mut worst = 0_f32;
    for flying in [false, true] {
        for hz in [30, 60, 90, 120, 144, 240] {
            let mut slot = SlotState {
                player: &mut Player::new(77),
                explorer: &mut Explorer::default(),
                life: &mut Life::default(),
                world: &mut world,
                parked: &mut Default::default(),
                other_life: &mut Default::default(),
            };
            slot.player.relocate([0.5, 117., 0.5]);
            if flying {
                slot.explorer.mode = Mode::Creative;
                slot.explorer.flying = true;
            }
            let mut driver = slot.open()?;
            let mut elapsed = 0.;
            let dt = 1. / hz as f32;
            let speed = if flying { 21.6 } else { 4.317 };
            let mut shown = Vec3::from(slot.player.feet);
            let mut peak = 0_f32;
            let mut rollback = 0_f32;
            let mut steady = 0;
            let mut belt = 0;
            // Sweep the release and reversal across the clock, including the
            // draw just before an authoritative 50 ms tick.
            for i in 0..2 * hz {
                let phase = i % (hz / 5 + 1);
                let sign = if phase < hz / 10 { 1 } else { -1 };
                let moving = phase < hz / 5;
                // A slot edge pins action aim. It must not turn the player
                // back after the mouse has already pointed the other way.
                if flying && phase + 1 == hz / 10 {
                    belt ^= 1;
                }
                let input = Input {
                    slot: belt,
                    movement: if !moving {
                        [0, 0]
                    } else if flying {
                        [0, 1]
                    } else {
                        [sign, 0]
                    },
                    yaw: if flying && sign == -1 {
                        std::f32::consts::PI
                    } else {
                        0.
                    },
                    pitch: if flying && sign == -1 { 0.2 } else { 0. },
                    sprint: flying,
                    ..Default::default()
                };
                let steps = frame_ticks(&mut elapsed, dt);
                driver.submit(input)?;
                for _ in 0..steps {
                    slot.advance(&mut driver);
                    assert_eq!(slot.player.yaw, input.yaw, "{hz} Hz frame {i}, stale aim");
                    assert_eq!(slot.player.pitch, input.pitch);
                }
                let eye = Vec3::from(
                    driver
                        .frame_feet(slot.world, *slot.player, slot.explorer, elapsed)
                        .unwrap_or(slot.player.feet),
                );
                let delta = if flying {
                    shown.z - eye.z
                } else {
                    eye.x - shown.x
                };
                peak = peak.max(delta.abs() / (speed * dt));
                // A partly drawn 60 Hz stride may finish before a turn.
                // After that the view must move at full speed in the new direction.
                let since_turn = phase % (hz / 10);
                if moving && since_turn * 60 >= hz {
                    let ratio = delta * f32::from(sign) / (speed * dt);
                    assert!((ratio - 1.).abs() < 0.001, "{hz} Hz frame {i}: {ratio}");
                    steady += 1;
                }
                if !moving {
                    rollback = rollback.max(delta);
                }
                shown = eye;
            }
            eprintln!("flying={flying} {hz} Hz peak={peak:.4}x rollback={rollback:.5}");
            assert!(steady >= hz);
            assert!(rollback < 1e-5, "{hz} Hz release rolled back {rollback}");
            worst = worst.max(peak);
        }
    }
    assert!(worst < 1.001, "turns accelerated the camera to {worst}x");
    Ok(())
}
