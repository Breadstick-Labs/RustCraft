use super::*;
mod archer;
mod calls;
mod cast;
mod cube;
mod glow;
mod pasture;
mod perch;
mod travel;
use crate::audio::Tone;
use rustcraft_survival::{
    fish::Puff,
    life::{AllayPose, Explorer, Life, form},
};
use rustcraft_voxel::{Block, World, player::Player};
use std::sync::mpsc;

const ALL: [Creature; 35] = [
    Armadillo, Allay, Bat, Dolphin, Horse, Cow, Sheep, Pig, Chicken, Mooshroom, Wolf, Squid,
    Villager, SnowGolem, Zombie, Spider, Creeper, Skeleton, CaveSpider, Silverfish, Slime,
    Enderman, Blaze, Ghast, Pigman, MagmaCube, Husk, Stray, Bogged, Breeze, HappyGhast, Frog,
    Sniffer, Turtle, Shulker,
];

fn resident(body: Body) -> ActorView {
    let mut life = Life::default();
    life.entity([0.; 3], body, 4);
    life.visible([0.; 3]).pop().unwrap()
}

fn listen(scene: &mut Nearby, e: &ActorView, tick: u64) -> Option<Voice> {
    scene
        .sample(
            std::slice::from_ref(e),
            tick,
            [0.; 3],
            1.,
            &VillageView::default(),
        )
        .map(|v| v.0)
}

#[test]
fn roster_only_reacts_to_known_transitions() {
    for body in ALL
        .into_iter()
        .map(Body::Creature)
        .chain(ALL.into_iter().map(Body::Young))
        .map(|body| (body, false))
        .chain([(Body::Creature(Creeper), true), (Body::Creature(Pig), true)])
    {
        let (body, special) = body;
        let kind = match body {
            Body::Creature(k) | Body::Young(k) => k,
            _ => unreachable!(),
        };
        let mut scene = Nearby::default();
        let mut e = resident(body);
        e.set_powered(special);
        e.set_saddled(special);
        assert!(listen(&mut scene, &e, 0).is_none());
        e.health -= 1;
        let v = listen(&mut scene, &e, 1).unwrap();
        assert_eq!(v.kind, kind);
        assert_eq!(v.young, matches!(body, Body::Young(_)));
        assert_eq!(v.sound, Sound::Hurt);
        for tick in 2..8 {
            assert!(listen(&mut scene, &e, tick).is_none());
        }
        e.health = 0;
        let expected = Some(Sound::Lost);
        assert_eq!(listen(&mut scene, &e, 8).map(|s| s.sound), expected);
        assert!(listen(&mut scene, &e, 9).is_none());
        assert!(
            scene
                .sample(&[], 10, [0.; 3], 1., &VillageView::default())
                .is_none()
        );
        assert!(scene.residents.is_empty());
        assert!(listen(&mut scene, &e, 11).is_none());
    }
}

#[test]
fn idle_and_motion_follow_the_body_and_observed_travel() {
    for kind in ALL {
        let mut scene = Nearby::default();
        let mut e = resident(Body::Creature(kind));
        if kind == Bat {
            e.form = Form::Natural; // A hanging bat can skip its ambient call.
        } else if kind == Dolphin {
            e.form = Form::Dolphin(form::Dolphin {
                wet: true,
                ..Default::default()
            }); // Strokes are only audible underwater.
        }
        let calls: Vec<_> = (0..180)
            .filter_map(|tick| listen(&mut scene, &e, tick))
            .collect();
        let quiet = matches!(kind, Creeper | SnowGolem | Slime | MagmaCube);
        assert_eq!(calls.is_empty(), quiet, "{kind:?}");
        assert!(calls.iter().all(|v| v.sound == Sound::Idle));
        e.at[0] += 5.;
        assert!(listen(&mut scene, &e, 180).is_none());
        let mut events = Vec::new();
        for tick in 181..201 {
            match kind {
                Slime | MagmaCube => {
                    // A repeated age zero describes a fresh jump. Advance
                    // the cue until the ordinary idle pose takes over.
                    e = e.with_cube_pulse(rustcraft_survival::life::CubePulse::Jump(
                        (tick - 181) as u8,
                    ));
                }
                Squid => e.at[1] += 0.1,
                _ => e.at[0] += 0.1,
            }
            if let Some(v) = listen(&mut scene, &e, tick) {
                events.push(v.sound);
            }
        }
        let silent = matches!(
            kind,
            Enderman | Blaze | Breeze | Ghast | HappyGhast | Shulker | Allay | Bat
        );
        if matches!(kind, Slime | MagmaCube) {
            assert_eq!(events, [Sound::Contact(super::cube::Contact::Jump)]);
        } else {
            assert_eq!(events.contains(&Sound::Motion), !silent, "{kind:?}");
        }
    }
}

#[test]
fn superseded_snapshots_gaps_scene_changes_and_mute_cannot_replay() {
    let (tx, rx) = mpsc::sync_channel(32);
    let mut a = Audio {
        tx: Some(tx),
        ..Default::default()
    };
    let mut e = resident(Body::Creature(Pig));
    for (tick, hp, volume) in [
        (10, 4, 1.),
        (10, 3, 1.),
        (9, 2, 1.),
        (11, 4, 1.),
        (20, 2, 1.),
        (21, 1, 0.),
        (22, 1, 1.),
    ] {
        e.health = hp;
        a.wildlife(
            std::slice::from_ref(&e),
            tick,
            [0.; 3],
            volume,
            &VillageView::default(),
        );
    }
    a.pause();
    e.health = 0;
    a.wildlife(
        std::slice::from_ref(&e),
        23,
        [0.; 3],
        1.,
        &VillageView::default(),
    );
    a.reset_wildlife();
    e.health = 4;
    a.wildlife(
        std::slice::from_ref(&e),
        1,
        [0.; 3],
        1.,
        &VillageView::default(),
    );
    e.body = Body::Creature(Pigman);
    e.health = 2;
    a.wildlife(
        std::slice::from_ref(&e),
        2,
        [0.; 3],
        1.,
        &VillageView::default(),
    );
    assert!(rx.try_recv().is_err());
    e.health -= 1;
    for tick in [3, 3, 2, 4] {
        a.wildlife(
            std::slice::from_ref(&e),
            tick,
            [0.; 3],
            0.5,
            &VillageView::default(),
        );
    }
    let t = rx.try_recv().unwrap();
    assert!(matches!(
        t.cue,
        Cue::Wildlife(Voice {
            kind: Pigman,
            sound: Sound::Hurt,
            ..
        })
    ));
    assert_eq!(t.gain, 0.45);
    assert!(rx.try_recv().is_err());
}

#[test]
fn distance_is_three_dimensional_and_non_residents_never_trigger() {
    for (d, expected) in [
        (0., 0.45),
        (8., 0.225),
        (16., 0.),
        (16.1, 0.),
        (f32::NAN, 0.),
    ] {
        let mut s = Nearby::default();
        let mut e = resident(Body::Creature(Sheep));
        e.at[1] = d;
        let mut drop = resident(Body::Drop(rustcraft_survival::Stack::one(1)));
        drop.id = e.id;
        for tick in 0..2 {
            let result = s.sample(
                &[drop.clone(), e.clone()],
                tick,
                [0.; 3],
                0.5,
                &VillageView::default(),
            );
            let level = if tick == 0 { 0. } else { expected };
            assert_eq!(result.map_or(0., |(_, g)| g), level);
            e.health -= 1;
            drop.health -= 1;
        }
    }
}

#[test]
fn solo_and_sparse_peer_views_hear_the_same_live_health_edges() {
    // Simulate a following hen. The host sends only visible entities,
    // including a defeated body for four ticks before it disappears.
    let mut w = World::new(77);
    let mut l = Life::default();
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    let mut p = Player::new(77);
    p.relocate([0.5, 116., 0.5]);
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(rustcraft_survival::Stack::one(295));
    for x in -3..=3 {
        for z in -3..=8 {
            w.set(x, 115, z, Block::Stone);
            for y in 116..120 {
                w.set(x, y, z, Block::Air);
            }
        }
    }
    l.entity([0.5, 116., 6.5], Body::Creature(Chicken), 4);
    let mut solo = Nearby::default();
    let mut peer = Nearby::default();
    let mut local = Vec::new();
    let mut remote = Vec::new();
    for tick in 1..=48 {
        if tick == 25 || tick == 39 {
            l.entities[0].health = if tick == 25 { 2 } else { 0 };
        }
        l.tick_players(&mut w, [(&actor, &p)]);
        let entities = l.visible(p.feet);
        if let Some((v, _)) = solo.sample(&entities, l.time, p.feet, 1., &VillageView::default()) {
            local.push(v.sound);
        }
        if tick % 2 == 0 {
            let view: Vec<ActorView> =
                serde_json::from_slice(&serde_json::to_vec(&entities).unwrap()).unwrap();
            if let Some((v, _)) = peer.sample(&view, l.time, p.feet, 1., &VillageView::default()) {
                remote.push(v.sound);
            }
            assert!(
                peer.sample(&view, l.time, p.feet, 1., &VillageView::default())
                    .is_none()
            );
        }
    }
    for heard in [local, remote] {
        assert!(heard.contains(&Sound::Motion));
        let calls: Vec<_> = heard.into_iter().filter(|s| *s != Sound::Motion).collect();
        assert_eq!(calls, [Sound::Hurt, Sound::Lost]);
    }
}

#[test]
fn sparse_replies_keep_call_variants_and_never_delay_a_health_change() {
    let mut e = resident(Body::Creature(Wolf));
    let calls = |interval: u64| {
        let mut scene = Nearby::default();
        (1..=800)
            .filter(|t| t % interval == 0)
            .filter_map(|t| listen(&mut scene, &e, t).map(|voice| (t, voice)))
            .collect::<Vec<_>>()
    };
    let local = calls(1);
    let peer = calls(3);
    assert!(local.len() >= 3);
    assert_eq!(local.len(), peer.len());
    for ((a, v), (b, w)) in local.iter().zip(peer) {
        assert_eq!(*v, w);
        assert!((*a..=*a + 2).contains(&b));
    }
    let mut scene = Nearby::default();
    for t in 1..=local[0].0 {
        listen(&mut scene, &e, t);
    }
    e.health -= 1;
    assert_eq!(
        listen(&mut scene, &e, local[0].0 + 1).unwrap().sound,
        Sound::Hurt
    );
}

#[test]
fn a_full_snapshot_is_quiet_on_arrival_and_bounded_under_load() {
    let mut scene = Nearby::default();
    let mut herd = vec![resident(Body::Creature(Cow)); 1024];
    for (id, e) in herd.iter_mut().enumerate() {
        e.id = id as u64;
    }
    let mut calls = 0;
    let mut steps = 0;
    for tick in 0..600 {
        let sample = scene.sample(&herd, tick, [0.; 3], 1., &VillageView::default());
        assert_eq!(scene.residents.len(), 512);
        if tick < 44 {
            assert!(sample.is_none());
        } else if let Some((v, _)) = sample {
            match v.sound {
                Sound::Motion => steps += 1,
                Sound::Idle => calls += 1,
                _ => panic!(),
            }
        }
        if tick >= 80 {
            for e in &mut herd {
                e.at[0] = if tick % 2 == 0 { 0.13 } else { 0. };
            }
        }
    }
    assert!((8..=14).contains(&calls));
    assert!((1..=104).contains(&steps));
}

#[test]
fn voice_bank_is_bounded_varied_and_linear_through_the_real_mixer_path() {
    for kind in ALL
        .into_iter()
        // Longer recordings have their own mixing, onset and level checks.
        .filter(|kind| !matches!(kind, Allay | Armadillo | Bat | Dolphin | Wolf))
        .chain([Cod, Salmon, TropicalFish, Pufferfish])
    {
        for sound in [Sound::Idle, Sound::Hurt, Sound::Lost, Sound::Motion] {
            let samples = |young, seed, gain| {
                crate::audio::render(Tone {
                    cue: Cue::Wildlife(Voice {
                        kind,
                        young,
                        sound,
                        seed,
                    }),
                    gain,
                    variant: 0,
                })
            };
            let full = samples(false, 1, 1.);
            let half = samples(false, 1, 0.5);
            assert_ne!(full, samples(false, 2, 1.));
            assert_ne!(full, samples(true, 1, 1.));
            assert!(full.iter().zip(half).all(|(a, b)| *a * 0.5 == b));
            for seed in [0, 1, u32::MAX, 77, 138865029] {
                for young in [false, true] {
                    let s = samples(young, seed, 1.);
                    assert!(s.len() < 24500 && s.len() % 2 == 1);
                    assert_eq!((s[0], s[s.len() - 1]), (0., 0.));
                    assert!(s.iter().all(|v| v.abs() < 0.31));
                    let rms = (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt();
                    assert!((0.004..=0.064).contains(&rms), "{kind:?} {sound:?} {rms}");
                }
            }
        }
    }
}

#[test]
fn sparse_link_preserves_nearby_idle_and_motion_without_replaying() {
    for gap in [1, 4, 5, 6, 8] {
        let mut scene = Nearby::default();
        let mut cow = resident(Body::Creature(Cow));
        let (mut idle, mut motion) = (0, 0);
        for tick in (0..=600).step_by(gap) {
            cow.at[0] = ((tick % 160) as f32 - 80.).abs() * 0.07;
            if let Some(v) = listen(&mut scene, &cow, tick) {
                idle += i32::from(v.sound == Sound::Idle);
                motion += i32::from(v.sound == Sound::Motion);
            }
            assert!(listen(&mut scene, &cow, tick).is_none());
            assert!(listen(&mut scene, &cow, tick.saturating_sub(1)).is_none());
        }
        println!("gap={gap} idle={idle} motion={motion}");
        assert!(idle > 0 && motion > 0);
    }
}

#[test]
fn treatment_and_recovery_sound_once_without_echoes_after_rejoin_or_reload() {
    use rustcraft_survival::life::recovery::Patient;
    let (tx, rx) = mpsc::sync_channel(16);
    let mut a = Audio {
        tx: Some(tx),
        ..Default::default()
    };
    let mut e = resident(Body::Creature(Zombie));
    e.form = Form::Infected(rustcraft_survival::life::villagers::Outfit::from_code(
        1, false,
    ));
    let mut view = VillageView::default();
    let hear = |audio: &mut Audio, e: &ActorView, tick, volume, view: &VillageView| {
        audio.wildlife(std::slice::from_ref(e), tick, [0.; 3], volume, view)
    };
    view.patients.push(Patient {
        id: e.id,
        ..Default::default()
    });
    hear(&mut a, &e, 1, 1., &view);
    view.patients[0].remaining = 4500;
    hear(&mut a, &e, 2, 1., &view);
    assert!(matches!(rx.try_recv().unwrap().cue, Cue::Ignite));
    hear(&mut a, &e, 2, 1., &view);
    hear(&mut a, &e, 3, 1., &view);
    a.reset_wildlife();
    hear(&mut a, &e, 3, 1., &view);
    assert!(rx.try_recv().is_err());
    view.patients.clear();
    view.dizzy.push(e.id);
    e.body = Body::Creature(Villager);
    hear(&mut a, &e, 4, 1., &view);
    assert!(matches!(rx.try_recv().unwrap().cue, Cue::Grow));
    hear(&mut a, &e, 5, 1., &view);
    a.reset_wildlife();
    hear(&mut a, &e, 0, 1., &view);
    e.body = Body::Young(Zombie);
    view = VillageView::default();
    view.patients.push(Patient {
        id: e.id,
        ..Default::default()
    });
    hear(&mut a, &e, 1, 1., &view);
    view.patients[0].remaining = 3600;
    hear(&mut a, &e, 2, 0., &view);
    hear(&mut a, &e, 3, 1., &view);
    e.body = Body::Young(Villager);
    view.patients.clear();
    view.dizzy.push(e.id);
    hear(&mut a, &e, 99, 1., &view);
    assert!(rx.try_recv().is_err());
}

#[test]
fn aquatic_voices_are_quiet_at_rest_and_respond_to_flops_and_inflation() {
    for kind in [Cod, Salmon, TropicalFish, Pufferfish] {
        let mut e = resident(Body::Creature(kind));
        let mut scene = Nearby::default();
        e.form = Form::Natural;
        for t in 0..400 {
            e.at[0] = 0.01 * t as f32;
            assert!(listen(&mut scene, &e, t).is_none());
        }
        e.at[0] += 0.24;
        e.at[1] += 0.36;
        assert_eq!(listen(&mut scene, &e, 400).unwrap().sound, Sound::Motion);
        if kind == Pufferfish {
            let mut previous = 400;
            for (t, stage, sound) in [
                (430, Puff::Warning, Sound::Inflate),
                (470, Puff::Full, Sound::Inflate),
                (535, Puff::Warning, Sound::Deflate),
                (575, Puff::Calm, Sound::Deflate),
            ] {
                for step in previous + 1..t {
                    assert!(listen(&mut scene, &e, step).is_none());
                }
                previous = t + 1;
                e.form = Form::Puffer(stage);
                let v = listen(&mut scene, &e, t).unwrap();
                assert_eq!(v.sound, sound);
                let samples = render(v, 1.);
                assert!(samples.iter().all(|s| s.abs() <= 0.31));
                assert!(samples.iter().any(|s| s.abs() > 0.01));
                assert!(listen(&mut scene, &e, t + 1).is_none());
            }
        }
    }
}

#[test]
fn apiary_horizontal_motion_anger_and_range_follow_live_bees() {
    let level = |young, angry, x: f32, delta: [f32; 3]| {
        let mut nearby = Nearby::default();
        let mut e = resident(if young {
            Body::Young(Bee)
        } else {
            Body::Creature(Bee)
        });
        e.form = Form::Bee(form::Bee {
            angry,
            ..Default::default()
        });
        e.at = [x - delta[0], -delta[1], -delta[2]];
        assert!(listen(&mut nearby, &e, 1).is_none());
        e.at = [x, 0., 0.];
        nearby.sample(&[e], 2, [0.; 3], 1., &VillageView::default())
    };
    for young in [false, true] {
        assert!(level(young, false, 0., [0., 0.1, 0.]).is_none());
        assert!(level(young, true, 0., [0., 0., 0.]).is_none());
        assert!(level(young, false, 0., [2., 0., 0.]).is_none());
        for (angry, radius, call) in [(true, 10., Sound::Alarm), (false, 6., Sound::Motion)] {
            let (v, full) = level(young, angry, 0., [0., 0., 0.25]).unwrap();
            assert_eq!((v.sound, v.young), (call, young));
            assert!((0.17..=0.25).contains(&full));
            let (_, half) = level(young, angry, 0., [0., 0., 0.125]).unwrap();
            assert!((half * 2. - full).abs() < 1e-6);
            let (_, distant) = level(young, angry, radius * 0.5, [0., 0., 0.25]).unwrap();
            assert!((distant * 2. - full).abs() < 1e-6);
            assert!(level(young, angry, radius, [0., 0., 0.25]).is_none());
        }
    }
}

#[test]
fn apiary_live_sting_and_flower_cues_do_not_replay_on_join_or_after_a_gap() {
    let mut nearby = Nearby::default();
    let mut e = resident(Body::Young(Bee));
    e.form = Form::Bee(form::Bee {
        spent: true,
        ..Default::default()
    });
    assert!(listen(&mut nearby, &e, 1).is_none());
    assert!(listen(&mut nearby, &e, 2).is_none());
    e.form = Form::Natural;
    assert!(listen(&mut nearby, &e, 3).is_none());
    e.form = Form::Bee(form::Bee {
        foraging: true,
        ..Default::default()
    });
    assert_eq!(listen(&mut nearby, &e, 4).unwrap().sound, Sound::Pollinate);
    assert!(listen(&mut nearby, &e, 4).is_none());
    e.body = Body::Creature(Bee);
    e.form = Form::Bee(form::Bee {
        spent: true,
        ..Default::default()
    });
    let edge = listen(&mut nearby, &e, 5).unwrap();
    assert_eq!((edge.sound, edge.young), (Sound::Sting, false));
    assert!(listen(&mut nearby, &e, 6).is_none());
    e.form = Form::Natural;
    assert!(listen(&mut nearby, &e, 7).is_none());
    e.form = Form::Bee(form::Bee {
        spent: true,
        ..Default::default()
    });
    let late = 8 + rustcraft_voxel::SOUND_WINDOW;
    assert!(listen(&mut nearby, &e, late).is_none());
    let mut cow = resident(Body::Creature(Cow));
    cow.id = e.id + 1;
    e.form = Form::Bee(form::Bee {
        nectar: true,
        angry: true,
        spent: true,
        foraging: true,
    });
    let both = |e: &ActorView, cow: &ActorView, t, scene: &mut Nearby| {
        scene.sample(
            &[(*e).clone(), (*cow).clone()],
            t,
            [0.; 3],
            1.,
            &VillageView::default(),
        )
    };
    assert!(both(&e, &cow, late + 1, &mut nearby).is_none());
    cow.health -= 1;
    let (call, level) = both(&e, &cow, late + 2, &mut nearby).unwrap();
    assert_eq!((call.kind, call.sound), (Cow, Sound::Hurt));
    assert_eq!(level, 0.9);
    assert_eq!(nearby.residents.len(), 1);
}

#[test]
fn apiary_six_short_voices_are_deterministic_bounded_and_distinct() {
    let mut tones = std::collections::BTreeSet::new();
    for sound in [
        Sound::Motion,
        Sound::Alarm,
        Sound::Hurt,
        Sound::Lost,
        Sound::Sting,
        Sound::Pollinate,
    ] {
        for young in [false, true] {
            let v = Voice {
                kind: Bee,
                sound,
                young,
                seed: 0x718ec235,
            };
            let x = render(v, 1.);
            assert_eq!(x, render(v, 1.));
            assert!(x.len() <= 420 * 24);
            assert_eq!(x.len() % 2, 0);
            assert_eq!(x.first(), Some(&0.));
            assert_eq!(x.last(), Some(&0.));
            assert!(x.iter().all(|s| s.is_finite() && s.abs() <= 0.7));
            assert!(x.iter().any(|s| s.abs() > 0.10));
            let half = render(v, 0.5);
            assert!(half.iter().zip(&x).all(|(a, b)| *a == 0.5 * b));
            let unique = tones.insert(x.into_iter().map(f32::to_bits).collect::<Vec<_>>());
            assert_eq!(
                unique,
                !young || !matches!(sound, Sound::Sting | Sound::Pollinate)
            );
        }
    }
}

#[test]
fn before_the_first_step_new_and_restored_ignitions_are_distinct() {
    use rustcraft_survival::life::MobSignal::{Fuse, Rest};
    let (tx, rx) = mpsc::sync_channel(16);
    let mut audio = Audio {
        tx: Some(tx),
        ..Default::default()
    };
    let view = VillageView::default();
    for charged in [false, true] {
        let mut pod = resident(Body::Creature(Creeper));
        pod.set_powered(charged);
        for saved in [Rest, Fuse(0), Fuse(1), Fuse(17)] {
            audio.reset_wildlife();
            assert!(audio.needs_wildlife_origin());
            for (t, pose) in [(60, saved), (61, Fuse(1)), (62, Fuse(2))] {
                let e = pod.clone().with_mob_pose(pose, 0., 0., false);
                audio.wildlife(&[e], t, [0.; 3], 1., &view);
                assert!(!audio.needs_wildlife_origin());
            }
            if saved == Rest {
                assert!(matches!(
                    rx.try_recv().unwrap().cue,
                    Cue::Wildlife(Voice {
                        sound: Sound::Hiss,
                        ..
                    })
                ));
            }
            assert!(rx.try_recv().is_err());
        }
    }
}

#[test]
fn a_fuse_hisses_once_per_ignition_and_turning_reverses_the_stereo_field() {
    for charged in [false, true] {
        let mut l = Life::default();
        let mut world = World::new(7);
        l.rules.spawn_animals = false;
        l.rules.spawn_monsters = false;
        for x in 0..=12 {
            world.set(x, 118, 0, Block::Stone);
            for y in 119..=122 {
                world.set(x, y, 0, Block::Air);
            }
        }
        let feet = [0.5, 119., 0.5];
        l.entity([1.5, 119., 0.5], Body::Creature(Creeper), 20);
        let mut scene = Nearby::default();
        // Establish contact before the advance that ignites the fuse.
        assert!(
            scene
                .sample(&l.visible(feet), 0, feet, 1., &VillageView::default())
                .is_none()
        );
        for tick in 1..=10 {
            if tick == 5 {
                scene.yaw = std::f32::consts::PI;
            }
            l.tick(
                &mut world,
                &[if (5..10).contains(&tick) {
                    [11.5, 119., 0.5]
                } else {
                    feet
                }],
            );
            let mut e = l.visible(feet).remove(0);
            if charged {
                e.set_powered(true);
            }
            // Natural priming begins at zero. One pending growth sample
            // precedes the retreat. Wait for full deflation before return.
            use rustcraft_survival::life::MobSignal::Fuse;
            match tick {
                1..=5 => assert_eq!(e.mob_signal(), Fuse(tick as u8 - 1)),
                6..=8 => assert_eq!(e.mob_signal(), Fuse(9 - tick as u8)),
                9 => assert!(!matches!(e.mob_signal(), Fuse(_))),
                _ => assert_eq!(e.mob_signal(), Fuse(0)),
            }
            let cue = scene.sample(&[e], tick, feet, 1., &VillageView::default());
            if tick == 1 || tick == 10 {
                let (v, gain) = cue.unwrap();
                assert_eq!(v.sound, Sound::Hiss);
                assert_eq!(scene.pan > 0., tick == 1);
                let samples = render(v, gain);
                assert!(samples.iter().all(|s| s.abs() < 1.));
                assert!(samples.iter().any(|s| s.abs() > 0.05));
            } else {
                assert!(cue.is_none());
            }
        }
    }
}

#[test]
fn axolotl_plays_dead_quietly_without_losing_the_hurt_or_defeat_event() {
    for body in [Body::Creature(Axolotl), Body::Young(Axolotl)] {
        let mut scene = Nearby::default();
        let mut e = resident(body);
        assert!(listen(&mut scene, &e, 0).is_none());
        e.health -= 1;
        e.set_playing_dead(true);
        assert_eq!(listen(&mut scene, &e, 1).unwrap().sound, Sound::Hurt);
        for tick in 2..201 {
            e.at[0] = (tick % 2) as f32;
            assert!(listen(&mut scene, &e, tick).is_none());
        }
        e.health = 0;
        assert_eq!(listen(&mut scene, &e, 201).unwrap().sound, Sound::Lost);
        assert!(listen(&mut scene, &e, 202).is_none());
    }
}

#[test]
fn ominous_item_warnings_cross_sparse_frames_once_and_ignore_frame_ids() {
    use rustcraft_survival::life::OminousLoad;
    let mut scene = Nearby::default();
    let first = ActorView::staged(11, [1., 0., 0.], Body::Creature(Cow), Form::Natural);
    listen(&mut scene, &first, 0);
    let mut heard = Vec::new();
    for now in (3..80).step_by(3) {
        let item = ActorView::staged(
            now,
            [1., 0., 0.],
            Body::OminousItem {
                load: OminousLoad::Arrow,
                age: (now - 2) as u8,
                delay: 80,
            },
            Form::Natural,
        );
        listen(&mut scene, &item, now);
        if let Some((_, armed, _)) = scene.warning {
            heard.push((now, armed));
        }
        listen(&mut scene, &item, now);
        assert!(scene.warning.is_none());
    }
    assert_eq!(heard, [(3, false), (48, true)]);
}
