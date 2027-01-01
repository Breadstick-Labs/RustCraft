//! Deterministic transport bursts. Only the test advances the world clock.
use super::*;
use crate::{Edit, Frame, Input, MAX_ACKNOWLEDGED, Simulation, operators::Operators, realm::Realm};
use rustcraft_survival::{
    life::{Command, Station},
    progress::Mode,
};
use rustcraft_voxel::Generator;
use std::task::{Context, Poll, Waker};

const ID: Id = [7; 32];

fn controls(input: Input) -> Packet {
    Packet::new(wire::Request { input, chat: None })
}

fn world() -> Result<(HostState, watch::Sender<()>, Baseline, tempfile::TempDir)> {
    let dir = tempfile::tempdir()?;
    let mut host = GameHost::new(
        Realm::open(dir.path(), "1", None)?,
        Operators::open(dir.path(), Default::default())?,
        Admissions::private(4, String::new()),
    );
    let (session, _) = watch::channel(());
    let (_, baseline) = host.join_player(&session, ID, "Player".into(), Vec::new())?;
    Ok((HostState::new(host), session, baseline, dir))
}

#[tokio::test]
async fn stalled_window_recovers_on_one_tick_and_each_click_runs_once() -> Result<()> {
    let (state, session, mut baseline, _dir) = world()?;
    let (tx, rx) = mpsc::channel(MAX_ACKNOWLEDGED.into());
    let mut inputs = Inputs::new(rx);
    let (ticks, mut tick) = watch::channel(0);
    // A stalled link still allows the simulation to advance. On resuming,
    // four obsolete directions precede four distinct button presses.
    for n in 1..=4 {
        state.game.try_write()?.realm.step();
        ticks.send_replace(n);
    }
    for direction in [1, -1, 1, -1] {
        tx.try_send(controls(Input {
            movement: [direction, 0],
            ..Default::default()
        }))
        .unwrap();
    }
    for (i, command) in [
        Command::Inventory,
        Command::Close,
        Command::Inventory,
        Command::Close,
    ]
    .into_iter()
    .enumerate()
    {
        tx.try_send(controls(Input {
            command: Some(command),
            yaw: i as f32,
            ..Default::default()
        }))
        .unwrap();
    }
    let mut total = 0;
    for step in 0..4 {
        inputs.begin().await?;
        let cx = &mut Context::from_waker(Waker::noop());
        let mut reply = std::pin::pin!(exchange(
            &state,
            ID,
            &session,
            &mut tick,
            &mut baseline,
            &mut inputs
        ));
        assert!(reply.as_mut().poll(cx).is_pending());
        {
            let mut host = state.game.try_write()?;
            let changes = host.realm.advance();
            assert_eq!(changes.actions.len(), 1);
            assert_eq!(changes.players[0].sequence, 5 + step);
            ticks.send_replace(5 + step);
        }
        let Poll::Ready(frame) = reply.as_mut().poll(cx) else {
            panic!("missed tick");
        };
        let frame = frame?;
        total += frame.acknowledged;
        assert_eq!(frame.acknowledged, if step == 0 { 5 } else { 1 });
        assert_eq!(
            matches!(frame.explorer.station, Station::Pack),
            step % 2 == 0
        );
        assert_eq!(frame.player.yaw, step as f32);
        assert_eq!(frame.tick, 5 + step);
    }
    assert_eq!(total, MAX_ACKNOWLEDGED);
    assert!(state.game.try_write()?.realm.advance().actions.is_empty());
    Ok(())
}

#[tokio::test]
async fn click_arriving_during_tick_wait_shares_that_view() -> Result<()> {
    let (state, session, mut baseline, _dir) = world()?;
    let (ticks, mut tick) = watch::channel(0);
    let (tx, rx) = mpsc::channel(8);
    let mut inputs = Inputs::new(rx);
    tx.try_send(controls(Input::default())).unwrap();
    inputs.begin().await?;
    let mut reply = std::pin::pin!(exchange(
        &state,
        ID,
        &session,
        &mut tick,
        &mut baseline,
        &mut inputs
    ));
    let cx = &mut Context::from_waker(Waker::noop());
    assert!(reply.as_mut().poll(cx).is_pending());
    tx.try_send(controls(Input {
        command: Some(Command::Inventory),
        ..Default::default()
    }))
    .unwrap();
    assert!(reply.as_mut().poll(cx).is_pending());
    state.game.try_write()?.realm.step();
    ticks.send_replace(1);
    let frame = reply.await?;
    assert_eq!(frame.acknowledged, 2);
    assert!(matches!(frame.explorer.station, Station::Pack));
    Ok(())
}

#[tokio::test]
async fn tick_beating_the_submission_lock_defers_the_unapplied_input() -> Result<()> {
    let (state, session, mut baseline, _dir) = world()?;
    let (ticks, mut tick) = watch::channel(0);
    let (tx, rx) = mpsc::channel(8);
    let mut inputs = Inputs::new(rx);
    tx.try_send(controls(Input::default())).unwrap();
    inputs.begin().await?;
    let cx = &mut Context::from_waker(Waker::noop());
    {
        let mut reply = std::pin::pin!(exchange(
            &state,
            ID,
            &session,
            &mut tick,
            &mut baseline,
            &mut inputs
        ));
        assert!(reply.as_mut().poll(cx).is_pending());
        let mut host = state.game.try_write()?;
        tx.try_send(controls(Input {
            command: Some(Command::Inventory),
            ..Default::default()
        }))
        .unwrap();
        assert!(reply.as_mut().poll(cx).is_pending());
        host.realm.step();
        ticks.send_replace(1);
        drop(host);
        let frame = reply.await?;
        assert_eq!(frame.acknowledged, 1);
        assert!(matches!(frame.explorer.station, Station::Closed));
    }
    assert!(inputs.next.is_some());
    inputs.begin().await?;
    let mut reply = std::pin::pin!(exchange(
        &state,
        ID,
        &session,
        &mut tick,
        &mut baseline,
        &mut inputs
    ));
    assert!(reply.as_mut().poll(cx).is_pending());
    state.game.try_write()?.realm.step();
    ticks.send_replace(2);
    let frame = reply.await?;
    assert_eq!(frame.acknowledged, 1);
    assert!(matches!(frame.explorer.station, Station::Pack));
    Ok(())
}

#[tokio::test]
async fn lan_batch_stops_at_mining_taps_target_slot_placement_and_chat() -> Result<()> {
    let mut sim = Simulation::new(12, Generator::CURRENT, Mode::Survival)?;
    sim.join(ID, "Player".into(), 4)?;
    let (tx, rx) = mpsc::channel(8);
    let mut inputs = Inputs::new(rx);
    let mine = Input {
        edit: Some(Edit::Mine([2, 3, 4])),
        ..Default::default()
    };
    let target = Input {
        edit: Some(Edit::Mine([3, 3, 4])),
        ..mine
    };
    let slot = Input {
        slot: 2,
        ..Default::default()
    };
    let place = Input {
        edit: Some(Edit::Place([1, 2, 3])),
        descend: true,
        yaw: 1.25,
        ..slot
    };
    for input in [mine, mine, target, Input::default(), mine, slot, place] {
        tx.try_send(controls(input)).unwrap();
    }
    tx.try_send(Packet::new(wire::Request {
        input: slot,
        chat: Some("Hello".into()),
    }))
    .unwrap();
    for sequence in [1, 3, 4, 5, 6, 7, 8] {
        inputs.begin().await?;
        let chat = inputs.drain(&sim, &ID)?;
        assert_eq!(chat.as_deref(), (sequence == 8).then_some("Hello"));
        let step = sim.advance();
        assert_eq!(step.players[0].sequence, sequence);
        if sequence == 7 {
            assert_eq!(step.players[0].player.slot, 2);
            assert_eq!(step.players[0].player.yaw, 1.25);
        }
    }
    Ok(())
}

#[test]
fn scene_rejects_zero_and_out_of_window_acknowledgements() -> Result<()> {
    let (state, _session, mut baseline, _dir) = world()?;
    let mut frame = state.game.try_read()?.realm.frame(&ID, &mut baseline)?;
    for count in [0, 1, MAX_ACKNOWLEDGED, MAX_ACKNOWLEDGED + 1] {
        frame.acknowledged = count;
        let bytes = postcard::to_allocvec(&frame.scene())?;
        let decoded = Frame::from_scene(postcard::from_bytes(&bytes)?);
        assert_eq!(decoded.is_some(), (1..=MAX_ACKNOWLEDGED).contains(&count));
    }
    Ok(())
}

#[tokio::test]
async fn a_fresh_reversal_gets_two_steps_then_the_release_stays_still() -> Result<()> {
    let (state, session, mut baseline, _dir) = world()?;
    let (ticks, mut tick) = watch::channel(0);
    let (tx, rx) = mpsc::channel(8);
    let mut inputs = Inputs::new(rx);
    let start = state
        .game
        .try_read()?
        .realm
        .frame(&ID, &mut baseline)?
        .player
        .feet;
    for direction in [1, -1] {
        tx.try_send(controls(Input {
            movement: [0, direction],
            ..Default::default()
        }))
        .unwrap();
    }
    for (step, acknowledgements) in [1, 2, 1].into_iter().enumerate() {
        if step == 2 {
            tx.try_send(controls(Input::default())).unwrap();
        }
        inputs.begin().await?;
        let mut reply = std::pin::pin!(exchange(
            &state,
            ID,
            &session,
            &mut tick,
            &mut baseline,
            &mut inputs
        ));
        let cx = &mut Context::from_waker(Waker::noop());
        assert!(reply.as_mut().poll(cx).is_pending());
        if step == 0 {
            // Release while the first host tick is still delayed. The
            // retained turn gets exactly one stride before the stop.
            tx.try_send(controls(Input::default())).unwrap();
            assert!(reply.as_mut().poll(cx).is_pending());
        }
        state.game.try_write()?.realm.step();
        ticks.send_replace(step as u64 + 1);
        let frame = reply.await?;
        assert_eq!(frame.acknowledged, acknowledgements);
        if step == 0 {
            assert!(frame.player.feet[2] < start[2]);
        } else {
            assert!((frame.player.feet[2] - start[2]).abs() < 0.0001);
        }
    }
    Ok(())
}

#[tokio::test]
async fn late_neutral_or_click_in_a_turn_backlog_never_waits_for_a_stale_stride() -> Result<()> {
    for click in [false, true] {
        let mut sim = Simulation::new(12, Generator::CURRENT, Mode::Survival)?;
        sim.join(ID, "Player".into(), 4)?;
        let (tx, rx) = mpsc::channel(8);
        let mut inputs = Inputs::new(rx);
        let moving = |z| Input {
            movement: [0, z],
            ..Default::default()
        };
        tx.try_send(controls(moving(1))).unwrap();
        if click {
            tx.try_send(controls(Input {
                command: Some(Command::Inventory),
                ..moving(-1)
            }))
            .unwrap();
        } else {
            for z in [-1, 1, -1, 0] {
                tx.try_send(controls(moving(z))).unwrap();
            }
        }
        inputs.begin().await?;
        inputs.drain(&sim, &ID)?;
        assert_eq!(inputs.count, if click { 2 } else { 5 });
        assert!(inputs.next.is_none());
        let first = sim.advance();
        assert_eq!(first.actions.len(), usize::from(click));
        tx.try_send(controls(Input::default())).unwrap();
        inputs.begin().await?;
        inputs.drain(&sim, &ID)?;
        let second = sim.advance();
        assert!(second.actions.is_empty());
        assert_eq!(
            second.players[0].player.feet[2],
            first.players[0].player.feet[2]
        );
    }
    Ok(())
}
