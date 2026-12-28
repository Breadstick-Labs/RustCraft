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

fn replace_guest(state: &HostState) -> Result<Frame> {
    let mut host = state.game.try_write()?;
    host.connections.remove(&ID);
    host.operators.left(&ID);
    host.realm.leave(&ID);
    let (fresh, _) = watch::channel(());
    let (_, mut cursor) = host.join_player(&fresh, ID, "Player".into(), vec![])?;
    host.realm.frame(&ID, &mut cursor)
}

#[tokio::test]
async fn delayed_bucket_replies_and_lost_pickup_acknowledgments_never_repeat_a_press() -> Result<()>
{
    use rustcraft_survival::{Stack, life::ActionSound::*};
    use rustcraft_voxel::{
        Block::{Air, Lava, Obsidian, Water},
        World,
        machines::DeviceSound,
    };

    for (item, source, pour, draw, hot) in [
        (326, Water, PourWater, DrawWater, None),
        (327, Lava, PourLava, DrawLava, None),
        (326, Water, PourWater, DrawWater, Some([1, 116, -2])),
    ] {
        for disconnect in [None, Some(0), Some(2)] {
            // Each trial deliberately polls the reply exactly once before
            // advancing the world. Give it a fresh Tokio scheduling budget.
            tokio::task::yield_now().await;
            let (state, session, mut baseline, _dir) = world()?;
            let (site, settings, initial) = {
                let mut host = state.game.try_write()?;
                let site = host.realm.stage_bucket_pit(ID, item, hot);
                (
                    site,
                    host.realm.settings(),
                    host.realm.frame(&ID, &mut baseline)?,
                )
            };
            let terrain = || World::with_generator(settings.seed, settings.generator);
            let mut client = terrain();
            initial.deliver_vessel_view(&mut client)?;
            if let Some([x, y, z]) = hot {
                assert_eq!(client.get(x, y, z), Lava);
            }
            let mut previous = initial.simulation_clock;
            let (tx, rx) = mpsc::channel(8);
            let mut inputs = Inputs::new(rx);
            let (ticks, mut tick) = watch::channel(initial.tick);
            let presses = [
                (Command::Use, source, 325, Some(pour)),
                (Command::RepeatUse, source, 325, None),
                (Command::Use, Air, item, Some(draw)),
            ];
            for (index, (command, block, hand, cue)) in presses.into_iter().enumerate() {
                let press = Input {
                    pitch: -0.81,
                    edit: Some(Edit::Place(site)),
                    command: Some(command),
                    ..Default::default()
                };
                for sample in [Input::default(), Input::default(), press] {
                    tx.try_send(controls(sample)).unwrap();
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
                // The action lands immediately. Hold the reply across three
                // more ticks so the receiver must catch up from a single view.
                {
                    let mut host = state.game.try_write()?;
                    let step = host.realm.advance();
                    assert_eq!(
                        step.actions.len(),
                        1,
                        "{item} {hot:?} {disconnect:?} {index}"
                    );
                    assert_eq!(step.actions[0].sequence, 3 * (index as u64 + 1));
                    assert_eq!(step.actions[0].changed, cue.map(|_| site));
                    ticks.send_replace(step.tick);
                    for _ in 0..3 {
                        let next = host.realm.advance();
                        assert!(next.actions.is_empty());
                        ticks.send_replace(next.tick);
                    }
                }
                let rejoin = disconnect == Some(index);
                let frame = if rejoin {
                    let first = replace_guest(&state)?;
                    assert!(reply.await.is_err());
                    client = terrain();
                    previous = first.simulation_clock;
                    first
                } else {
                    let current = reply.await?;
                    assert_eq!(current.acknowledged, 3);
                    current
                };
                let frame = frame.deliver_vessel_view(&mut client)?;
                assert_eq!(client.get(site[0], site[1], site[2]), block);
                assert_eq!(frame.explorer.vitals.health, initial.explorer.vitals.health);
                let items = &frame.explorer.pack.items;
                assert_eq!(items.belt[0], Some(Stack::one(hand)));
                assert_eq!(items.belt.iter().chain(&items.bag).flatten().count(), 1);
                assert!(frame.entities.is_empty() && frame.placement.is_none());
                let now = frame.simulation_clock;
                if let Some(p @ [x, y, z]) = hot {
                    assert_eq!(client.get(x, y, z), Obsidian);
                    // The second reply still includes the first tick.
                    // A replacement connection starts from its own baseline.
                    let impacts: Vec<_> = frame
                        .devices
                        .iter()
                        .filter(|e| e.sound == DeviceSound::CoolLava && e.at == p)
                        .collect();
                    assert_eq!(impacts.len(), usize::from(index < 2));
                    assert_eq!(
                        impacts
                            .iter()
                            .filter(|e| e
                                .confirmed_gain(previous, now, frame.player.feet)
                                .is_some())
                            .count(),
                        usize::from(index == 0 && !rejoin)
                    );
                }
                let heard = frame.interaction.gesture(now).audible(previous, now, 0.);
                assert_eq!(heard.map(|(sound, _)| sound), cue.filter(|_| !rejoin));
                if rejoin {
                    break;
                }
                previous = now;
            }
        }
    }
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
