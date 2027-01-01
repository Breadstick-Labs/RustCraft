use super::*;
use rustcraft_survival::{
    life::{Aim, Body, Command, Creature, Life},
    stonecutting::{Cut, Target},
};
use rustcraft_voxel::Block;
use std::sync::mpsc;

fn listener() -> (Audio, mpsc::Receiver<crate::audio::Tone>) {
    let (tx, rx) = mpsc::sync_channel(32);
    (
        Audio {
            tx: Some(tx),
            ..Default::default()
        },
        rx,
    )
}

#[test]
fn only_an_accepted_result_sounds_once_for_each_click_or_batch() {
    let (mut audio, rx) = listener();
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let mut w = World::new(7);
    let site = [0, 116, -2];
    w.set(0, 116, -2, Block::Stonecutter);
    let aim = Aim {
        feet: [0.5, 115., 0.5],
        hit: Some((site, [0, 116, -1])),
        slot: 0,
        direction: [0., 0., -1.],
        can_place: false,
    };
    assert!(Order::active(&actor).is_none());
    life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
    let input = Stack {
        count: 16,
        ..Stack::one(1)
    };
    actor.pack.grid.slots[0] = Some(input);
    audio.cutter_selection(0.);
    assert!(rx.try_recv().is_err());
    audio.cutter_selection(1.);
    assert!(matches!(rx.try_recv().unwrap().cue, Cue::Saw(Saw::Select)));
    for (n, target, expected) in [
        (64, Target::Cursor, false),
        (2, Target::Cursor, true),
        (2, Target::Cursor, false),
        (2, Target::Inventory, true),
    ] {
        let order = Order::active(&actor).unwrap();
        let result = Stack {
            count: n,
            ..Stack::one(44)
        };
        let cmd = Command::Cut(Cut {
            station: site,
            input: if target == Target::Inventory {
                actor.pack.grid.slots[0].unwrap()
            } else {
                input
            },
            result,
            target,
        });
        life.act(&mut w, &mut actor, aim, false, Some(cmd));
        audio.cutter_result(order, &actor, 1.);
        assert_eq!(
            rx.try_recv()
                .is_ok_and(|t| matches!(t.cue, Cue::Saw(Saw::Result))),
            expected
        );
        if let Some(order) = Order::active(&actor) {
            audio.cutter_result(order, &actor, 1.);
        }
        assert!(rx.try_recv().is_err());
    }
    assert_eq!(actor.pack.grid.slots[0], None);
    assert_eq!(actor.journal.made[&44], 32);
    actor.pack.grid.slots[0] = Some(input);
    let order = Order::active(&actor).unwrap();
    life.act(&mut w, &mut actor, aim, false, Some(Command::Close));
    audio.cutter_result(order, &actor, 1.);
    assert!(rx.try_recv().is_err());
}

#[test]
fn a_real_mason_gets_a_work_cue_only_at_the_saw_during_a_shift() {
    use rustcraft_voxel::Generator;
    for (version, site) in [
        (Generator::Trials, [1235, 71, 877]),
        (Generator::Watersheds, [1683, 67, 2797]),
    ] {
        check_saw(World::with_generator(3905553, version), site);
    }
}

fn check_saw(mut world: World, [x, y, z]: [i32; 3]) {
    assert_eq!(
        world.get(x, y, z).launch_id(),
        Block::Stonecutter.launch_id()
    );
    let (mut audio, rx) = listener();
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    let feet = [x as f32 - 0.5, y as f32, z as f32 + 1.5];
    life.set_world_time(2500);
    life.entity(
        [feet[0], feet[1], feet[2] - 1.],
        Body::Creature(Creature::Villager),
        20,
    );
    let newcomer = life.visible(feet);
    audio.mason_work(&newcomer, &world, 0, 2499, feet, 1.);
    life.tick(&mut world, &[feet]);
    assert_eq!(
        life.entities[0].villager().unwrap().profession,
        Profession::Mason
    );
    let ready = &life.visible(feet);
    audio.mason_work(ready, &world, 1, 2500, feet, 1.);
    let tone = rx.try_recv().unwrap();
    assert!(matches!(tone.cue, Cue::Saw(Saw::Work)));
    assert!(tone.gain > 0. && tone.gain < 1.);
    for tick in [1, 2, 3, 5] {
        audio.mason_work(ready, &world, tick, 2500, feet, 1.);
    }
    audio.pause();
    audio.mason_work(ready, &world, 6, 2500, feet, 1.);
    for (time, volume, listener) in [(9999, 1., feet), (2500, 0., feet), (2500, 1., [0.; 3])] {
        audio.reset_masons();
        audio.mason_work(&newcomer, &world, 6, time, listener, volume);
        audio.mason_work(ready, &world, 7, time, listener, volume);
    }
    audio.reset_masons();
    world.set(x, y, z, Block::Air);
    audio.mason_work(&newcomer, &world, 8, 2500, feet, 1.);
    audio.mason_work(ready, &world, 9, 2500, feet, 1.);
    assert!(rx.try_recv().is_err());
}

#[test]
fn three_original_timbres_have_distinct_quiet_tails_and_headroom() {
    for cue in [Saw::Select, Saw::Result, Saw::Work] {
        let signal = render(cue, 1., 7);
        let quiet = render(cue, 0.5, 7);
        assert!(signal.iter().any(|n| n.abs() > 0.1));
        assert!(signal.iter().all(|n| n.is_finite() && n.abs() <= 0.6));
        assert!(signal.iter().zip(&quiet).all(|(n, q)| *n * 0.5 == *q));
        assert!(signal[signal.len() - 96..].iter().all(|n| n.abs() < 0.002));
        assert_ne!(signal, render(cue, 1., 6));
    }
}
