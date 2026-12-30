//! Two players use real server rays. Observe state through serialized frames.
use super::{Baseline, Command, Dimension, Frame, Id, Input, Realm};
use anyhow::Result;
use rustcraft_survival::Stack;
use rustcraft_survival::life::{ActionSound, Feedback};
use rustcraft_voxel::Block;
const A: Id = [1; 32];
const B: Id = [2; 32];

pub(super) fn setup(root: &std::path::Path) -> Result<Realm> {
    prepare(Realm::open(root, "BedTest", None)?)
}
pub(super) fn prepare<S>(mut r: super::Simulation<S>) -> Result<super::Simulation<S>> {
    r.join(A, "First".into(), 2)?;
    r.join(B, "Second".into(), 2)?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    layer.life.set_world_time(15000);
    for x in -2..=6 {
        for z in -5..=2 {
            for y in 115..=119 {
                layer
                    .world
                    .set(x, y, z, if y == 115 { Block::Stone } else { Block::Air });
            }
        }
    }
    for x in [0, 4] {
        layer.world.set(x, 116, -2, Block::BedFootNorth);
        layer.world.set(x, 116, -3, Block::BedHeadNorth);
    }
    for id in [A, B] {
        r.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([0.5, 116., 0.5]);
    }
    Ok(r)
}
fn use_bed(r: &mut Realm, id: Id) -> Result<()> {
    r.input(
        &id,
        Input {
            pitch: -0.55,
            command: Some(Command::Use),
            ..Default::default()
        },
    )
}
pub(super) fn snapshot(r: &Realm, id: Id) -> Result<Frame> {
    let f = r.frame(&id, &mut Baseline::default())?;
    Ok(postcard::from_bytes(&postcard::to_allocvec(&f)?)?)
}

pub(super) fn received(r: &Realm, id: &Id, baseline: &mut Baseline) -> Result<Frame> {
    let f = r.frame(id, baseline)?;
    // Clients receive the scene envelope. Serializing the bare frame first
    // would lose the home market and the player's private side tables.
    Ok(Frame::from_scene(f.decode_scene()?).expect("valid client scene"))
}

#[test]
fn spyglass_peers_see_only_the_raised_hand_until_release_or_input_timeout() -> Result<()> {
    use rustcraft_survival::life::combat::SPYGLASS;

    fn client_view(r: &Realm, id: Id) -> Result<Frame> {
        received(r, &id, &mut Baseline::default())
    }

    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    for left in [false, true] {
        let actor = r.explorers.get_mut(&A).unwrap();
        actor.pack.items.belt[0] = (!left).then_some(Stack::one(SPYGLASS));
        actor.gear.offhand = left.then_some(Stack::one(SPYGLASS));
        for command in [
            Some(Command::Use),
            None,
            Some(Command::ReleaseWeapon),
            Some(Command::Use),
        ] {
            r.input(
                &A,
                Input {
                    command,
                    ..Default::default()
                },
            )?;
            r.step();
            let up = !matches!(command, Some(Command::ReleaseWeapon));
            assert_eq!(client_view(&r, A)?.explorer.using_spyglass(0), up);
            let frame = client_view(&r, B)?;
            let peer = &frame.peers[0];
            assert_eq!(peer.weapon_pose, (up && !left).then_some(0));
            assert_eq!(peer.offhand.and_then(|s| s.pose), (up && left).then_some(0));
            assert_eq!(
                peer.offhand.map(|s| s.stack),
                left.then_some(Stack::one(SPYGLASS))
            );
        }
        for _ in 0..7 {
            r.step();
        }
        assert!(!client_view(&r, A)?.explorer.using_spyglass(0));
        let frame = client_view(&r, B)?;
        let peer = &frame.peers[0];
        assert!(peer.weapon_pose.is_none() && peer.offhand.is_none_or(|s| s.pose.is_none()));
    }
    Ok(())
}

#[test]
fn only_the_owner_receives_placement_hints_and_the_peer_sees_the_actual_rest() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.world.set(0, 116, -2, Block::Air);
    layer.world.set(0, 116, -3, Block::Air);
    layer.world.set(0, 115, -3, Block::Air);
    r.explorers.get_mut(&A).unwrap().pack.items.belt[0] = Some(Stack::one(355));
    for (note, hand) in [
        (Some(Feedback::BedSite), Some(Stack::one(355))),
        (None, None),
        (Some(Feedback::AimBed), None),
    ] {
        r.input(
            &A,
            Input {
                pitch: -0.78,
                command: Some(Command::Use),
                ..Default::default()
            },
        )?;
        r.step();
        let a = snapshot(&r, A)?;
        let b = snapshot(&r, B)?;
        assert_eq!(a.interaction.message(a.simulation_clock), note);
        assert_eq!(a.explorer.pack.items.belt[0], hand);
        assert_eq!(a.explorer.bed, None);
        assert!(!a.interaction.resting());
        assert_eq!(b.interaction.message(b.simulation_clock), None);
        assert_eq!(b.peers[0].gesture.bed, None);
        assert_eq!(b.peers[0].gesture.sound, None);
        if note == Some(Feedback::BedSite) {
            r.layers
                .get_mut(&Dimension::Overworld)
                .unwrap()
                .world
                .set(0, 115, -3, Block::Stone);
        }
    }
    use_bed(&mut r, A)?;
    r.step();
    let a = snapshot(&r, A)?;
    assert_eq!(a.interaction.message(a.simulation_clock), None);
    assert!(a.interaction.resting());
    assert_eq!(
        snapshot(&r, B)?.peers[0].gesture.bed,
        Some(([0, 116, -3], [0, 116, -2]))
    );
    Ok(())
}

#[test]
fn straw_is_consumed_on_disconnect_or_teleport_before_another_tick() -> Result<()> {
    for disconnect in [true, false] {
        let dir = tempfile::tempdir()?;
        let mut r = setup(dir.path())?;
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        layer.world.set(0, 116, -2, Block::StrawBedFootNorth);
        layer.world.set(0, 116, -3, Block::StrawBedHeadNorth);
        let previous = [4, 116, -3];
        r.explorers.get_mut(&A).unwrap().bed = Some(previous);
        use_bed(&mut r, A)?;
        r.step();
        assert!(snapshot(&r, A)?.interaction.resting());
        if disconnect {
            r.leave(&A);
        } else {
            r.teleport_to(A, B)?;
        }
        assert_eq!(r.explorers[&A].bed, Some(previous));
        assert!(!r.explorers[&A].interaction.resting());
        let source = &r.layers[&Dimension::Overworld].world;
        for z in [-2, -3] {
            assert_eq!(source.loaded_block([0, 116, z]), Some(Block::Air));
        }
        assert_eq!(source.loaded_block(previous), Some(Block::BedHeadNorth));
    }
    Ok(())
}

#[test]
fn same_bed_has_one_occupant_and_last_sleeper_advances_one_dawn() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    use_bed(&mut r, B)?;
    use_bed(&mut r, A)?;
    r.step();
    let a = snapshot(&r, A)?;
    let b = snapshot(&r, B)?;
    assert!(a.interaction.resting());
    assert_eq!(a.explorer.bed, Some([0, 116, -3]));
    assert_eq!(
        b.interaction.message(b.simulation_clock),
        Some(Feedback::Occupied)
    );
    assert_eq!(b.peers[0].gesture.bed, Some(([0, 116, -3], [0, 116, -2])));
    assert_eq!(b.explorer.bed, None);
    for _ in 0..101 {
        r.step();
    }
    let waiting = snapshot(&r, A)?;
    assert_eq!(waiting.clock, 15102);
    assert_eq!(
        waiting.interaction.message(waiting.simulation_clock),
        Some(Feedback::Waiting(1, 2))
    );
    r.online
        .get_mut(&B)
        .unwrap()
        .player
        .relocate([4.5, 116., 0.5]);
    use_bed(&mut r, B)?;
    r.step();
    for _ in 0..100 {
        r.step();
    }
    assert_eq!(snapshot(&r, A)?.clock, 15203);
    r.step();
    for id in [A, B] {
        let f = snapshot(&r, id)?;
        assert_eq!(f.clock, 24000);
        assert!(!f.interaction.resting());
        assert_eq!(f.peers[0].gesture.bed, None);
        assert_eq!(
            f.interaction.message(f.simulation_clock),
            Some(Feedback::Morning)
        );
        assert_eq!(f.player.feet[1], 116.);
        assert_eq!(f.player.feet[2], -2.5);
    }
    r.step();
    assert_eq!(snapshot(&r, B)?.clock, 24001);
    Ok(())
}

#[test]
fn percentage_pause_and_disconnect_resolve_only_online_players() -> Result<()> {
    for (pct, advance, leave, expected) in [
        (50, true, false, 24000),
        (51, true, true, 24000),
        (0, true, false, 24000),
        (100, false, false, 15000),
        (101, true, false, 15102),
    ] {
        let dir = tempfile::tempdir()?;
        let mut r = setup(dir.path())?;
        r.configure(crate::host::RuleOptions {
            sleep_percentage: Some(pct),
            advance_time: Some(advance),
            ..Default::default()
        });
        use_bed(&mut r, A)?;
        r.step();
        for _ in 0..100 {
            r.step();
        }
        assert!(snapshot(&r, A)?.interaction.resting());
        if leave {
            r.leave(&B);
        }
        r.step();
        let f = snapshot(&r, A)?;
        assert_eq!(f.clock, expected);
        assert!(!f.interaction.resting());
    }
    Ok(())
}

#[test]
fn an_interruption_on_the_final_tick_prevents_a_shared_skip() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    r.online
        .get_mut(&B)
        .unwrap()
        .player
        .relocate([4.5, 116., 0.5]);
    use_bed(&mut r, A)?;
    use_bed(&mut r, B)?;
    for _ in 0..101 {
        r.step();
    }
    use_bed(&mut r, B)?;
    r.step();
    assert_eq!(snapshot(&r, A)?.clock, 15102);
    assert!(snapshot(&r, A)?.interaction.resting());
    assert!(!snapshot(&r, B)?.interaction.resting());
    r.leave(&A);
    r.join(A, "Back".into(), 2)?;
    assert!(!snapshot(&r, A)?.interaction.resting());
    r.online
        .get_mut(&B)
        .unwrap()
        .player
        .relocate([0.5, 116., 0.5]);
    use_bed(&mut r, B)?;
    r.step();
    assert!(snapshot(&r, B)?.interaction.resting());
    Ok(())
}

#[test]
fn the_host_owns_consumption_and_peers_see_bites_without_private_feedback() -> Result<()> {
    for end in [None, Some(31), Some(32)] {
        let dir = tempfile::tempdir()?;
        let mut r = setup(dir.path())?;
        let a = r.explorers.get_mut(&A).unwrap();
        a.vitals.food = 0;
        a.vitals.saturation = 0.;
        a.pack.items.belt[0] = Some(Stack {
            count: 2,
            ..Stack::one(366)
        });
        let mut cues = vec![];
        for tick in 0..=72 {
            if end.is_some() || tick == 0 {
                let command = if tick == 0 {
                    Some(Command::Eat)
                } else if Some(tick) == end {
                    Some(if tick == 31 {
                        Command::CancelWeapon
                    } else {
                        Command::EndMeal
                    })
                } else {
                    None
                };
                r.input(
                    &A,
                    Input {
                        command,
                        ..Default::default()
                    },
                )?;
            }
            r.step();
            let remote = snapshot(&r, B)?;
            assert!(!remote.interaction.eating());
            if let Some((time, sound)) = remote.peers[0].gesture.sound
                && time == remote.simulation_clock
            {
                cues.push((tick, sound));
            }
        }
        let f = snapshot(&r, A)?;
        let ate = end == Some(32);
        assert_eq!(f.explorer.vitals.food, if ate { 6 } else { 0 });
        assert_eq!(
            f.explorer.pack.items.belt[0].unwrap().count,
            if ate { 1 } else { 2 }
        );
        assert_eq!(
            cues.iter()
                .filter(|(_, c)| *c == ActionSound::Finish)
                .count(),
            usize::from(ate)
        );
        if end.is_some() {
            assert_eq!(
                &cues[..3],
                &[
                    (8, ActionSound::Bite),
                    (16, ActionSound::Bite),
                    (24, ActionSound::Bite)
                ]
            );
        } else {
            assert!(cues.is_empty());
        }
    }
    Ok(())
}

// Aim at the mattress during the last airborne tick of this descent.
fn fall_into_bed(r: &mut Realm) -> Result<()> {
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    for y in 117..128 {
        layer.world.set(0, y, -2, Block::Air);
    }
    r.explorers.get_mut(&A).unwrap().vitals.food = 10;
    r.online
        .get_mut(&A)
        .unwrap()
        .player
        .relocate([0.5, 126.5625, -1.5]);
    for step in 1..=17 {
        r.input(
            &A,
            Input {
                pitch: -1.53,
                command: (step == 17).then_some(Command::Use),
                ..Default::default()
            },
        )?;
        r.step();
    }
    Ok(())
}

#[test]
fn using_a_bed_between_fall_and_impact_preserves_one_landing_across_wake_or_restart() -> Result<()>
{
    for reload in [false, true] {
        for health in [2, 20] {
            let dir = tempfile::tempdir()?;
            let mut r = setup(dir.path())?;
            let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
            layer.life.rules.sleep_percentage = 50;
            r.explorers.get_mut(&A).unwrap().vitals.health = health;
            fall_into_bed(&mut r)?;
            let frame = snapshot(&r, A)?;
            assert!(frame.interaction.resting());
            assert!(frame.player.feet[1] > 116.5625);
            for _ in 0..10 {
                r.step();
            }
            let frame = snapshot(&r, A)?;
            assert_eq!(frame.player.feet[1], 116.5625);
            assert_eq!(frame.explorer.vitals.health, health);
            assert!(frame.interaction.resting());
            assert!(snapshot(&r, B)?.peers[0].gesture.bed.is_some());
            if reload {
                r.checkpoint().write()?;
                drop(r);
                r = Realm::open(dir.path(), "Resume", None)?;
                r.join(A, "First".into(), 2)?;
                r.join(B, "Second".into(), 2)?;
            } else {
                for _ in 10..101 {
                    r.step();
                }
                assert_eq!(snapshot(&r, A)?.clock, 24000);
            }
            for _ in 0..5 {
                r.step();
                let frame = snapshot(&r, A)?;
                assert!(!frame.interaction.resting());
                assert_eq!(frame.explorer.vitals.health, health - 2);
                assert_eq!(
                    frame.explorer.journal.deaths,
                    if health == 2 { 1 } else { 0 }
                );
                assert!(snapshot(&r, B)?.peers[0].gesture.bed.is_none());
            }
        }
    }
    Ok(())
}

#[test]
fn a_released_move_or_jump_still_wakes_before_the_final_vote() -> Result<()> {
    for jump in [false, true] {
        let dir = tempfile::tempdir()?;
        let mut r = setup(dir.path())?;
        r.leave(&B);
        use_bed(&mut r, A)?;
        for _ in 0..101 {
            r.step();
        }
        let feet = r.online[&A].player.feet;
        r.input(
            &A,
            Input {
                movement: if jump { [0, 0] } else { [0, 1] },
                jump,
                ..Default::default()
            },
        )?;
        r.input(&A, Input::default())?;
        r.step();
        let f = snapshot(&r, A)?;
        assert_eq!(f.clock, 15102);
        assert!(!f.interaction.resting());
        assert_eq!(
            f.interaction.message(f.simulation_clock),
            Some(Feedback::Interrupted)
        );
        r.step();
        assert_eq!(r.online[&A].player.feet, feet);
        use_bed(&mut r, A)?;
        r.step();
        r.step();
        assert!(snapshot(&r, A)?.interaction.resting());
    }
    Ok(())
}

#[test]
fn a_hit_and_natural_healing_on_the_same_tick_interrupt_sleep() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    r.leave(&B);
    let actor = r.explorers.get_mut(&A).unwrap();
    actor.vitals.health = 19;
    actor.vitals.saturation = 0.; // Schedule slow healing on tick 80.
    use_bed(&mut r, A)?;
    for _ in 0..79 {
        r.step();
    }
    assert!(snapshot(&r, A)?.interaction.resting());
    let actor = r.explorers.get_mut(&A).unwrap();
    r.layers
        .get_mut(&Dimension::Overworld)
        .unwrap()
        .life
        .hit_player(actor, r.online[&A].player.feet, 1, false);
    assert_eq!(actor.vitals.health, 18);
    r.step();
    let f = snapshot(&r, A)?;
    assert_eq!(f.explorer.vitals.health, 19);
    assert!(!f.interaction.resting());
    assert_eq!(
        f.interaction.message(f.simulation_clock),
        Some(Feedback::Interrupted)
    );
    // The first hit is over. An ignored repeat during recovery cannot wake a new rest.
    use_bed(&mut r, A)?;
    r.step();
    r.explorers.get_mut(&A).unwrap().vitals.hit(1);
    for _ in 0..101 {
        r.step();
    }
    assert_eq!(snapshot(&r, A)?.clock, 24000);
    Ok(())
}

#[test]
fn a_late_frame_after_releasing_a_second_meal_preserves_the_finished_serving() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    let a = r.explorers.get_mut(&A).unwrap();
    a.vitals.food = 0;
    a.vitals.saturation = 0.;
    a.pack.items.belt[0] = Some(Stack {
        count: 2,
        ..Stack::one(366)
    });
    let mut seen = Vec::new();
    let mut last = 0;
    let mut started = 0;
    for t in 0..=42 {
        let command = match t {
            0 => Some(Command::Eat),
            33 => Some(Command::EndMeal),
            _ => None,
        };
        r.input(
            &A,
            Input {
                command,
                ..Default::default()
            },
        )?;
        r.step();
        // Deliberately miss completion itself, then sample duplicate
        // owner and listener snapshots after the queued serving is released.
        if t == 32 {
            continue;
        }
        let mine = snapshot(&r, A)?;
        let peer = snapshot(&r, B)?;
        let now = mine.simulation_clock;
        if t == 0 {
            started = now;
        }
        let cue = mine.interaction.gesture(now).sound;
        assert_eq!(peer.peers[0].gesture.sound, cue);
        if let Some((at, sound)) = cue
            && at > last
        {
            seen.push((at - started, sound));
        }
        if t == 33 {
            assert_eq!(mine.interaction.message(now), Some(Feedback::Ate(366, 6)));
            assert_eq!(mine.explorer.pack.items.belt[0].unwrap().count, 1);
            assert_eq!(mine.explorer.vitals.food, 6);
            assert_eq!(cue, Some((started + 32, ActionSound::Finish)));
        }
        if t >= 40 {
            assert_eq!(cue, None);
        }
        last = now;
    }
    assert_eq!(
        seen,
        [
            (8, ActionSound::Bite),
            (16, ActionSound::Bite),
            (24, ActionSound::Bite),
            (32, ActionSound::Finish)
        ]
    );
    Ok(())
}

#[test]
fn a_short_sleep_still_requires_a_clear_exit_on_shared_dawn() -> Result<()> {
    for blocked in [false, true] {
        let dir = tempfile::tempdir()?;
        let mut r = setup(dir.path())?;
        r.configure(crate::host::RuleOptions {
            sleep_percentage: Some(50),
            ..Default::default()
        });
        r.online
            .get_mut(&B)
            .unwrap()
            .player
            .relocate([4.5, 116., 0.5]);
        use_bed(&mut r, A)?;
        for _ in 0..96 {
            r.step()
        }
        use_bed(&mut r, B)?;
        r.step();
        assert!(snapshot(&r, B)?.interaction.resting());
        if blocked {
            let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
            for x in 3..=5 {
                for z in -4..=-1 {
                    layer
                        .life
                        .change(&mut layer.world, [x, 117, z], Block::Stone);
                }
            }
        }
        for _ in 0..5 {
            r.step()
        }
        let b = snapshot(&r, B)?;
        assert_eq!(
            b.interaction.message(b.simulation_clock),
            Some(if blocked {
                Feedback::Interrupted
            } else {
                Feedback::Morning
            })
        );
    }
    Ok(())
}

#[test]
fn a_late_sleeper_keeps_their_landing_on_shared_dawn() -> Result<()> {
    for (vote, reload) in [(false, false), (true, false), (true, true)] {
        let dir = tempfile::tempdir()?;
        let mut r = setup(dir.path())?;
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        layer.life.rules.sleep_percentage = if vote { 50 } else { 100 };
        r.online
            .get_mut(&B)
            .unwrap()
            .player
            .relocate([4.5, 116., 0.5]);
        use_bed(&mut r, B)?;
        for _ in 0..85 {
            r.step()
        }
        fall_into_bed(&mut r)?;
        let first = snapshot(&r, A)?;
        if reload {
            r.checkpoint().write()?;
            drop(r);
            r = Realm::open(dir.path(), "resume", None)?;
            r.join(A, "First".into(), 2)?;
            r.join(B, "Second".into(), 2)?;
        }
        for _ in 0..110 {
            r.step()
        }
        let f = snapshot(&r, A)?;
        assert_eq!(f.explorer.vitals.health, 18);
        if vote {
            assert_eq!(first.clock, 24000);
            assert!(!first.interaction.resting());
            assert!(first.player.feet[1] > 116.5625);
            assert_eq!(
                first.interaction.message(first.simulation_clock),
                Some(Feedback::Interrupted)
            );
        }
    }
    Ok(())
}

#[test]
fn cancelling_after_a_bite_or_sip_keeps_it_in_delayed_owner_and_observer_frames() -> Result<()> {
    for (item, sound) in [
        (366, ActionSound::Bite),
        (335, ActionSound::Sip),
        (373, ActionSound::Sip),
    ] {
        let dir = tempfile::tempdir()?;
        let mut realm = setup(dir.path())?;
        let explorer = realm.explorers.get_mut(&A).unwrap();
        explorer.vitals.food = 2;
        explorer.vitals.saturation = 0.;
        explorer.pack.items.belt[0] = Some(Stack::one(item));
        for tick in 0..=16 {
            let command = match tick {
                0 => Some(Command::Eat),
                9 => Some(Command::EndMeal),
                _ => None,
            };
            realm.input(
                &A,
                Input {
                    command,
                    ..Default::default()
                },
            )?;
            realm.step();
            if tick < 9 {
                continue;
            }
            let owner = snapshot(&realm, A)?;
            let now = owner.simulation_clock;
            let private = owner.interaction.gesture(now);
            let public = snapshot(&realm, B)?.peers[0].gesture;
            for gesture in [private, public] {
                assert_eq!(gesture.meal_tick, None);
                let origin = now - tick;
                let expected = (tick < 16).then_some((sound, 1.));
                assert_eq!(gesture.audible(origin + 7, now, 0.), expected);
                assert!(gesture.audible(origin + 8, now, 0.).is_none());
            }
            assert_eq!(owner.interaction.message(now), Some(Feedback::Hold));
            assert_eq!(owner.explorer.pack.items.belt[0], Some(Stack::one(item)));
            assert_eq!(owner.explorer.vitals.food, 2);
        }
    }
    Ok(())
}

#[test]
fn both_peers_see_only_the_sleepers_boat_cat_gift_after_restart() -> Result<()> {
    use rustcraft_survival::life::{Body, Creature};
    use rustcraft_voxel::vehicles::VehicleKind;
    let dir = tempfile::tempdir()?;
    let mut r = prepare(Realm::open(dir.path(), "7", None)?)?;
    r.configure(crate::host::RuleOptions {
        sleep_percentage: Some(50),
        ..Default::default()
    });
    let owners = [A, B].map(|id| r.explorers[&id].owner);
    assert_ne!(owners[0], owners[1]);
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    let life = &mut layer.life;
    // Both cats would pass their rolls at tick 103. Only A sleeps.
    life.time = 1;
    for x in [2, 5] {
        layer.world.set(x, 115, -4, Block::PackedIce);
        life.fleet
            .launch(
                &mut layer.world,
                VehicleKind::Boat,
                [x, 115, -4],
                [0., 0., 1.],
            )
            .unwrap();
        life.entity(
            [x as f32 + 0.5, 116., -3.5],
            Body::Creature(Creature::Cat),
            10,
        );
    }
    let mut saved = serde_json::to_value(&*life)?;
    saved["environment"]["owner"] = serde_json::json!({"1":owners[0],"2":owners[1]});
    *life = serde_json::from_value(saved)?;
    use_bed(&mut r, A)?;
    for _ in 0..101 {
        r.step();
    }
    assert!(snapshot(&r, A)?.interaction.resting());
    assert!(!snapshot(&r, B)?.interaction.resting());
    r.step();
    assert_eq!(snapshot(&r, A)?.clock, 24000);
    for restart in [false, true] {
        if restart {
            r.checkpoint().write()?;
            drop(r);
            r = Realm::open(dir.path(), "restored", None)?;
            r.join(B, "Second".into(), 2)?;
            r.join(A, "First".into(), 2)?;
        }
        for id in [A, B] {
            let scene = Frame::from_scene(r.frame(&id, &mut Baseline::default())?.decode_scene()?)
                .expect("valid riders");
            let cats = scene
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::Creature(Creature::Cat)))
                .collect::<Vec<_>>();
            assert_eq!(cats.len(), 2);
            assert!(cats.iter().all(|e| e.bonded() && !e.seated()));
            let cat = cats.iter().find(|e| e.id == 1).unwrap();
            let drops = scene
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(s) if e.at[1] >= 115. => Some((s, e.at)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(drops, [(Stack::one(365), cat.at)]);
        }
    }
    Ok(())
}
