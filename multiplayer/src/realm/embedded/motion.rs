//! Sample each local physics stride once, even on displays faster than 60 Hz.
use super::{Embedded, Explorer, Input, OWNER, Player, World};
use crate::InputBuffer;
use rustcraft_survival::life::PHYSICS_HZ;

struct Phase {
    count: usize,
    fraction: f32,
}

impl Phase {
    fn at(elapsed: f32) -> Option<Self> {
        if elapsed <= 1e-7 {
            return None;
        }
        let steps = (elapsed * PHYSICS_HZ).min(3.);
        // Round-off at a stride boundary must not lock in the next
        // stride's controls before its input arrives.
        let count = (steps - 1e-5).ceil().clamp(1., 3.) as usize;
        Some(Self {
            count,
            fraction: (steps - (count - 1) as f32).clamp(0., 1.),
        })
    }

    fn position(&self, path: [[f32; 3]; 4]) -> Option<[f32; 3]> {
        // Reject a discontinuity in any step shown so far. A Creative
        // sprint can legitimately cover more than a block in a whole tick.
        for pair in path[..=self.count].windows(2) {
            let dist: f32 = (0..3).map(|i| (pair[1][i] - pair[0][i]).powi(2)).sum();
            if dist >= 1. {
                return None;
            }
        }
        let from = path[self.count - 1];
        let to = path[self.count];
        Some(std::array::from_fn(|i| {
            from[i] + (to[i] - from[i]) * self.fraction
        }))
    }
}

impl Embedded {
    /// Retain the controls for any newly visible strides in the input
    /// buffer. World time, actions and effort still advance only on a tick.
    pub fn frame_feet(
        &mut self,
        world: &mut World,
        player: Player,
        actor: &Explorer,
        elapsed: f32,
    ) -> Option<[f32; 3]> {
        self.frame_player(world, player, actor, elapsed)
            .map(|p| p.feet)
    }

    /// The eye and the feet must come from the same visible stride. This
    /// interpolated copy is for presentation only, never the next simulation.
    pub fn frame_player(
        &mut self,
        world: &mut World,
        player: Player,
        actor: &Explorer,
        elapsed: f32,
    ) -> Option<Player> {
        let phase = Phase::at(elapsed)?;
        if !Input::can_stride(actor) {
            return None;
        }
        let owner = self.local.simulation.online.get_mut(&OWNER)?;
        let pending = &mut owner.inbox.get_mut().expect("player inbox").pending;
        pending.record_strides(phase.count);
        let path = preview_path(pending, world, player, actor)?;
        let feet = phase.position(path.map(|p| p.feet))?;
        let mut shown = path[phase.count];
        let previous = path[phase.count - 1];
        if previous.prone()
            && !shown.prone()
            && !rustcraft_voxel::player::can_occupy_loaded(world, feet)
        {
            shown = previous;
        }
        shown.feet = feet;
        Some(shown)
    }

    /// Inspect the entire pending tick without recording or consuming input.
    pub fn preview_feet(
        &self,
        world: &mut World,
        player: Player,
        actor: &Explorer,
    ) -> Option<[f32; 3]> {
        let inbox = self.local.simulation.online[&OWNER]
            .inbox
            .lock()
            .expect("player inbox");
        Some(preview_path(&inbox.pending, world, player, actor)?[3].feet)
    }
}

// Collision queries can warm terrain. Only a copy of the player moves.
fn preview_path(
    pending: &InputBuffer,
    world: &mut World,
    mut player: Player,
    actor: &Explorer,
) -> Option<[Player; 4]> {
    let mut path = [player; 4];
    pending.preview().player_strides(
        world,
        &mut player,
        actor,
        &pending.strides(true),
        |i, _, p, _| path[i + 1] = *p,
    )?;
    Some(path)
}

#[test]
fn preview_rejects_a_discontinuity_even_after_the_first_step() {
    let start = [0.5, 117., 0.5];
    let far = [0.; 3];
    assert_eq!(
        Phase::at(0.025).unwrap().position([start, far, far, far]),
        None
    );
    assert_eq!(
        Phase::at(0.025).unwrap().position([start, start, far, far]),
        None
    );
    let flight = [0., 0.36, 0.72, 1.08].map(|x| [x, 117., 0.]);
    assert_eq!(Phase::at(0.05).unwrap().position(flight), Some(flight[3]));
}

#[test]
fn solo_preview_lowers_the_eye_on_takeoff_and_keeps_it_low_until_clear() -> anyhow::Result<()> {
    use super::SlotState;
    use rustcraft_survival::{Stack, life::Life};
    use rustcraft_voxel::{Block, Generator, player::PRONE_EYE};
    let mut slot = SlotState {
        player: &mut Player::from_pose([8.5, 121.22, 12.5], 0., 0., 0),
        explorer: &mut Explorer::default(),
        life: &mut Life::default(),
        world: &mut World::with_generator(77, Generator::Void),
        parked: &mut Default::default(),
        other_life: &mut Default::default(),
    };
    for z in 8..=13 {
        slot.world.set(8, 120, z, Block::Stone);
    }
    slot.world.set(8, 122, 11, Block::Stone);
    slot.world.set(8, 121, 9, Block::Log);
    slot.explorer.gear.armor[1] = Some(Stack::one(842));
    slot.player.reconcile_launch(Some([0., -2., -20.]));
    let mut driver = slot.open()?;
    driver.submit(Input {
        jump: true,
        ..Input::default()
    })?;
    let shown = driver
        .frame_player(slot.world, *slot.player, slot.explorer, 0.045)
        .unwrap();
    assert!(shown.gliding() && shown.feet[2] < 12.);
    assert_eq!(shown.eye().y, shown.feet[1] + PRONE_EYE);
    assert_eq!(
        shown.target(slot.world).unwrap().cell.to_array(),
        [8, 121, 9]
    );
    assert!(!slot.player.prone() && slot.player.feet[2] == 12.5);
    slot.advance(&mut driver);
    assert!(slot.player.gliding());

    // The very next stride will stand up. Its first quarter still
    // overlaps the last edge of the ceiling with a full-height body.
    slot.player.relocate([8.5, 121.01, 10.72]);
    slot.player.reconcile_launch(Some([0., -2., 0.]));
    slot.player
        .glide_step(slot.world, true, false, false)
        .unwrap();
    assert!(slot.player.prone() && !slot.player.gliding());
    slot.explorer.gear.armor[1] = None;
    driver.submit(Input {
        movement: [0, 1],
        ..Default::default()
    })?;
    for (stride, low) in [(0.25, true), (1., false)] {
        let view = driver
            .frame_player(slot.world, *slot.player, slot.explorer, stride / PHYSICS_HZ)
            .unwrap();
        assert_eq!(view.prone(), low);
        assert!(view.can_occupy_loaded_at(slot.world, view.feet));
        assert!(slot.player.prone());
    }
    slot.advance(&mut driver);
    assert!(!slot.player.prone());
    Ok(())
}

#[test]
fn visible_steps_commit_in_order_and_a_late_tap_survives_once() -> anyhow::Result<()> {
    use super::SlotState;
    use rustcraft_survival::life::{Command, Life};
    use rustcraft_voxel::Block;
    let mut slot = SlotState {
        player: &mut Player::new(77),
        explorer: &mut Explorer::default(),
        life: &mut Life::default(),
        world: &mut World::new(77),
        parked: &mut Default::default(),
        other_life: &mut Default::default(),
    };
    let start = [0.5, 117., 0.5];
    slot.player.relocate(start);
    for x in -2..=2 {
        for z in -2..=2 {
            slot.world.set(x, 116, z, Block::Stone);
            for y in 117..=121 {
                slot.world.set(x, y, z, Block::Air);
            }
        }
    }
    let mut driver = slot.open()?;
    let right = Input {
        movement: [1, 0],
        ..Default::default()
    };
    let forward = Input {
        movement: [0, 1],
        ..Default::default()
    };
    let rest = Input::default();
    let draw = |d: &mut Embedded, s: &mut SlotState<'_>, t| {
        d.frame_feet(s.world, *s.player, s.explorer, t).unwrap()
    };
    driver.submit(right)?;
    let a = draw(&mut driver, &mut slot, 1. / PHYSICS_HZ);
    driver.submit(forward)?;
    let b = draw(&mut driver, &mut slot, 2. / PHYSICS_HZ);
    driver.submit(rest)?;
    let c = draw(&mut driver, &mut slot, 0.042);
    assert!(a[0] > start[0] && a[2] == start[2]);
    assert!(b[0] == a[0] && b[2] < a[2]);
    assert_eq!(c, b);
    assert_eq!(slot.player.feet, start);

    // The final stride has started. The command is due now, the tap at
    // the next available stride. Drawing again must consume neither.
    let sequence = driver.submit(Input {
        command: Some(Command::CancelWeapon),
        jump: true,
        ..right
    })?;
    driver.submit(rest)?;
    assert_eq!(draw(&mut driver, &mut slot, 0.049), c);
    let tick = slot.advance(&mut driver);
    assert_eq!(tick.actions.len(), 1);
    assert_eq!(tick.actions[0].sequence, sequence);
    assert_eq!(slot.player.feet, c);
    assert_eq!(slot.explorer.journal.jumps, 0);
    let first = draw(&mut driver, &mut slot, 1. / PHYSICS_HZ);
    assert!(first[0] > c[0] && first[1] > c[1]);
    let end = driver
        .preview_feet(slot.world, *slot.player, slot.explorer)
        .unwrap();
    assert_eq!(first[0], end[0]);
    assert_eq!(slot.explorer.journal.jumps, 0);
    assert!(slot.advance(&mut driver).actions.is_empty());
    assert_eq!(slot.player.feet, end);
    assert_eq!(slot.explorer.journal.jumps, 1);

    driver.submit(right)?;
    let moving = draw(&mut driver, &mut slot, 0.03);
    assert!(
        moving[0] > end[0],
        "lost input before suspend: {end:?} -> {moving:?}"
    );
    driver.suspend();
    assert!(slot.advance(&mut driver).actions.is_empty());
    assert_eq!(slot.player.feet[0], end[0]);
    assert_eq!(slot.explorer.journal.jumps, 1);
    Ok(())
}

#[test]
fn a_queued_spear_action_cannot_leave_a_pose_on_the_new_slot() -> anyhow::Result<()> {
    use super::SlotState;
    use rustcraft_survival::{
        Stack,
        life::{Command, Life},
        progress::Mode,
    };
    use rustcraft_voxel::{Block, Generator};
    for edge in [
        Command::Attack,
        Command::RepeatUse,
        Command::Toss,
        Command::ReleaseWeapon,
    ] {
        let mut slot = SlotState {
            player: &mut Player::new(77),
            explorer: &mut Explorer::default(),
            life: &mut Life::default(),
            world: &mut World::with_generator(77, Generator::Void),
            parked: &mut Default::default(),
            other_life: &mut Default::default(),
        };
        slot.world.set(7, 111, 4, Block::Stone);
        slot.player.relocate([7.5, 112., 4.5]);
        slot.explorer.mode = Mode::Creative;
        slot.explorer.pack.items.belt[0] = Some(Stack::one(536));
        let mut driver = slot.open()?;
        for t in 0..63 {
            driver.submit(Input {
                command: (t == 0).then_some(Command::Use),
                ..Default::default()
            })?;
            slot.advance(&mut driver);
        }
        assert!(slot.explorer.charging_spear(0));
        assert!(slot.explorer.main_pose().is_some());
        driver.submit(Input {
            command: Some(edge),
            ..Default::default()
        })?;
        driver.submit(Input {
            slot: 1,
            ..Default::default()
        })?;
        slot.advance(&mut driver);
        assert_eq!(slot.player.slot, 1);
        assert!(slot.explorer.pack.items.belt[1].is_none());
        assert_eq!(slot.explorer.main_pose(), None);
        assert!(!slot.explorer.charging_spear(0));
    }
    Ok(())
}

#[test]
fn idle_draws_do_not_feed_old_hotbar_edges_back_into_the_session() -> anyhow::Result<()> {
    use super::SlotState;
    use rustcraft_survival::{
        Stack,
        life::{Command, Life},
    };
    let mut slot = SlotState {
        player: &mut Player::new(77),
        explorer: &mut Explorer::default(),
        life: &mut Life::default(),
        world: &mut World::new(77),
        parked: &mut Default::default(),
        other_life: &mut Default::default(),
    };
    let mut driver = slot.open()?;
    // Several redraws before the first tick, including wraparound and a
    // final number key. A queued drop still belongs to its original slot.
    slot.explorer.pack.items.belt[8] = Some(Stack::one(264));
    slot.explorer.pack.items.belt[2] = Some(Stack::one(12));
    for selected in [8, 0, 1, 2] {
        slot.player.slot = selected;
        driver.submit(Input {
            slot: selected as u8,
            command: (selected == 8).then_some(Command::Toss),
            ..Default::default()
        })?;
    }
    for _ in 0..8 {
        slot.advance(&mut driver);
        // The next idle frame submits the displayed selection.
        driver.submit(Input {
            slot: slot.player.slot as u8,
            ..Default::default()
        })?;
        assert_eq!(slot.player.slot, 2);
        assert_eq!(slot.explorer.pack.items.belt[2], Some(Stack::one(12)));
        assert_eq!(slot.explorer.pack.items.belt[8], None);
    }
    driver.suspend();
    slot.advance(&mut driver);
    assert_eq!(slot.player.slot, 2);
    Ok(())
}
