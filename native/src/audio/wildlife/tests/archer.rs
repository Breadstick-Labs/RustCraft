use super::*;
use rustcraft_survival::life::MobSignal::{Draw, Rest, Strike};

#[test]
fn sparse_shots_have_one_sound_per_release_and_no_follow_through_echo() {
    for kind in [Skeleton, Stray, Bogged, Parched] {
        let mut releases = Vec::new();
        for step in [1, 2, 3, 4, 5, 8] {
            let mut scene = Nearby::default();
            let mut sounds = Vec::new();
            let mob = resident(Body::Creature(kind));
            for tick in (0..=100).step_by(step) {
                let pose = match tick {
                    1..=20 => Draw((tick - 1) as u8),
                    21..=28 => Strike((tick - 21) as u8),
                    41..=60 => Draw((tick - 41) as u8),
                    61..=68 => Strike((tick - 61) as u8),
                    81..=96 => Draw((tick - 81) as u8), // Interrupted
                    _ => Rest,
                };
                let e = mob.clone().with_mob_pose(pose, 1., 0.4, false);
                if let Some(voice) = listen(&mut scene, &e, tick)
                    && voice.sound == Sound::Release
                {
                    sounds.push(voice);
                }
                assert!(listen(&mut scene, &e, tick).is_none());
                assert!(scene.volley.is_empty());
            }
            assert_eq!(sounds.len(), 2);
            if releases.is_empty() {
                releases = sounds;
            } else {
                assert_eq!(sounds, releases);
            }
        }
        let mut scene = Nearby::default();
        let stale = resident(Body::Creature(kind)).with_mob_pose(Strike(3), 0., 0., false);
        assert!(listen(&mut scene, &stale, 100).is_none());
        assert!(listen(&mut scene, &stale, 101).is_none());
        assert!(listen(&mut scene, &stale, 130).is_none());
    }
}

#[test]
fn volleys_keep_the_nearest_releases_in_stereo_without_a_backlog() {
    let mut scene = Nearby::default();
    let mut mobs = Vec::new();
    for n in 1..=80 {
        let mut e = resident(Body::Creature(Skeleton)).with_mob_pose(Strike(0), 0., 0., false);
        e.id = n;
        e.at[0] = if n == 1 { -1. } else { n as f32 };
        mobs.push(e);
    }
    mobs.reverse();
    let view = VillageView::default();
    let drawing: Vec<_> = mobs
        .iter()
        .cloned()
        .map(|m| m.with_mob_pose(Draw(19), 0., 0., false))
        .collect();
    assert!(scene.sample(&drawing, 19, [0.; 3], 1., &view).is_none());
    let (voice, level) = scene.sample(&mobs, 20, [0.; 3], 1., &view).unwrap();
    assert_eq!(voice.sound, Sound::Release);
    assert!(scene.pan < -0.8);
    assert_eq!(scene.volley.len(), 2);
    let mut total = level;
    for &(other, gain, pan) in &scene.volley {
        assert_ne!(voice.seed, other.seed);
        assert!(pan > 0.8 && gain < level);
        total += gain;
    }
    assert!(total * 0.29 < 1.);
    for tick in [20, 21, 22] {
        assert!(scene.sample(&mobs, tick, [0.; 3], 1., &view).is_none());
        assert!(scene.volley.is_empty());
    }
}

#[test]
fn bowstrings_snap_in_the_first_tick_with_a_quieter_tail() {
    for seed in 0..32 {
        let samples = render(
            Voice {
                kind: Skeleton,
                young: false,
                sound: Sound::Release,
                seed,
            },
            1.,
        );
        assert_eq!(samples[0], 0.);
        assert_eq!(*samples.last().unwrap(), 0.);
        assert!(samples.iter().all(|x| x.abs() < 0.30));
        let onset = samples.iter().position(|s| s.abs() > 0.04).unwrap();
        assert!((24 * 25..24 * 50).contains(&onset));
        let power = |s: &[f32]| s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32;
        assert!(power(&samples[..2400]) > 8. * power(&samples[2400..]));
    }
}

#[test]
fn reloading_on_the_exact_release_tick_never_replays_the_shot() {
    for kind in [Skeleton, Stray, Bogged, Parched] {
        let (tx, rx) = mpsc::sync_channel(8);
        let mut audio = Audio {
            tx: Some(tx),
            ..Default::default()
        };
        let view = VillageView::default();
        let mob = resident(Body::Creature(kind));
        let draw = mob.clone().with_mob_pose(Draw(19), 0., 0., false);
        let shot = mob.with_mob_pose(Strike(0), 0., 0., false);
        for (tick, e) in [(20, &draw), (21, &shot)] {
            audio.wildlife(std::slice::from_ref(e), tick, [0.; 3], 1., &view);
        }
        assert!(matches!(
            rx.try_recv().unwrap().cue,
            Cue::Wildlife(Voice {
                sound: Sound::Release,
                ..
            })
        ));
        audio.reset_wildlife();
        for (tick, volume, e) in [
            (21, 1., &shot),
            (60, 1., &draw),
            (61, 0., &shot),
            (62, 1., &shot),
            (70, 1., &draw),
            (79, 1., &shot),
        ] {
            audio.wildlife(std::slice::from_ref(e), tick, [0.; 3], volume, &view);
        }
        assert!(rx.try_recv().is_err());
    }
}

#[test]
fn thrown_weapons_have_separate_cues_and_never_sound_on_swipes() {
    use rustcraft_survival::life::{MobSignal::Follow, Weapon::*};
    for (kind, weapon, previous, expected) in [
        (Drowned, Trident, Draw(19), true),
        (Drowned, FishingRod, Follow, false),
        (Frostbite, IceBall, Draw(16), true),
        (Frostbite, IceBall, Follow, false),
        (Parched, IronSword, Follow, false),
        (WitherSkeleton, StoneSword, Follow, false),
        (Husk, IronSpear, Draw(20), false),
    ] {
        let mut scene = Nearby::default();
        let mut actor = resident(Body::Creature(kind));
        actor.kit = actor.kit.with_weapon(weapon);
        let before = actor.clone().with_mob_pose(previous, 0., 0., false);
        let after = actor.with_mob_pose(Strike(3), 0., 0., false);
        assert!(listen(&mut scene, &before, 10).is_none());
        let release = listen(&mut scene, &after, 14).filter(|v| v.sound == Sound::Release);
        assert_eq!(release.is_some(), expected, "{kind:?} {weapon:?}");
        assert!(listen(&mut scene, &after, 15).is_none());
        if let Some(voice) = release {
            let samples = render(voice, 1.);
            let peak = samples.iter().map(|s| s.abs()).fold(0_f32, f32::max);
            assert!((0.28..0.30).contains(&peak));
            let onset = samples.iter().position(|s| s.abs() > 0.01).unwrap();
            let (delay, length) = if kind == Drowned {
                (10, 1180)
            } else {
                (23, 475)
            };
            assert!((delay * 24..(delay + 8) * 24).contains(&onset));
            assert!(samples.len().abs_diff(length * 24) <= 1);
        }
    }
}

#[test]
fn barrage_cues_only_on_witnessed_releases_and_drinks() {
    use rustcraft_survival::life::{MobSignal::Drink, Weapon};
    for k in [
        Blaze,
        Ghast,
        Breeze,
        Shulker,
        Witch,
        WanderingTrader,
        Pillager,
        Piglin,
        Llama,
        TraderLlama,
        SnowGolem,
    ] {
        for step in 1..=6 {
            let mut scene = Nearby::default();
            let resident = resident(Body::Creature(k));
            let mut events = vec![];
            for t in (0..=72).step_by(step) {
                let pose = match t {
                    0..=11 => Draw((16 + t / 3) as u8),
                    12..=23 if k == Blaze => Strike(((t - 12) % 6) as u8),
                    24..=31 if k == Blaze => Strike((t - 24) as u8),
                    12..=19 => Strike((t - 12) as u8),
                    34..=65 if matches!(k, Witch | WanderingTrader) => Drink((t - 34) as u8),
                    _ => Rest,
                };
                let e = resident.clone().with_mob_pose(pose, 0., 0., false);
                if let Some(v) = listen(&mut scene, &e, t)
                    && matches!(v.sound, Sound::Release | Sound::Eat)
                {
                    events.push(v.sound);
                }
                assert!(listen(&mut scene, &e, t).is_none());
            }
            let want = match k {
                Blaze => vec![Sound::Release; 3],
                Witch => vec![Sound::Release, Sound::Eat, Sound::Eat],
                WanderingTrader => vec![Sound::Eat, Sound::Eat],
                _ => vec![Sound::Release],
            };
            assert_eq!(events, want, "{k:?} every {step}");
        }
        let mut scene = Nearby::default();
        let mut e = resident(Body::Creature(k)).with_mob_pose(Strike(0), 0., 0., false);
        assert!(listen(&mut scene, &e, 10).is_none());
        assert!(listen(&mut scene, &e, 11).is_none());
        if k == Piglin {
            e.kit = e.kit.with_weapon(Weapon::GoldenSword);
            let draw = e.clone().with_mob_pose(Draw(20), 0., 0., false);
            assert!(listen(&mut scene, &draw, 12).is_none());
            assert!(listen(&mut scene, &e, 13).is_none());
        }
    }
}

#[test]
fn fire_spirit_breaking_off_ignition_for_a_swipe_has_no_shot() {
    let mob = resident(Body::Creature(Blaze));
    for step in 1..=6 {
        let mut scene = Nearby::default();
        let drawing = mob.clone().with_mob_pose(Draw(11), 0., 0., false);
        let swipe = mob.clone().with_mob_pose(Strike(0), 0., 0., false);
        assert!(listen(&mut scene, &drawing, 0).is_none());
        assert!(listen(&mut scene, &swipe, step).is_none());
    }
}

#[test]
fn launch_and_parched_recordings_vary_with_pitch_and_leave_mixer_headroom() {
    for (kind, sound) in [
        (Parched, Sound::Motion),
        (Parched, Sound::Lost),
        (Parched, Sound::Idle),
        (Parched, Sound::Hurt),
        (Frostbite, Sound::Release),
        (Drowned, Sound::Release),
        (Witch, Sound::Release),
        (Shulker, Sound::Release),
        (Blaze, Sound::Release),
        (Ghast, Sound::Release),
        (Breeze, Sound::Release),
        (Pillager, Sound::Release),
        (Piglin, Sound::Release),
        (Llama, Sound::Release),
        (TraderLlama, Sound::Release),
    ] {
        let sample = |seed, gain| {
            render(
                Voice {
                    kind,
                    young: false,
                    sound,
                    seed,
                },
                gain,
            )
        };
        let a = sample(0, 1.);
        assert_ne!(a, sample(u32::MAX, 1.), "{kind:?} {sound:?}");
        assert!(a.iter().zip(sample(0, 0.25)).all(|(x, y)| x * 0.25 == y));
        for seed in [0, 119, 255, 511] {
            let a = sample(seed, 1.);
            let peak = a.iter().map(|v| v.abs()).fold(0., f32::max);
            assert!((0.15..0.36).contains(&peak), "{kind:?} {sound:?} {peak}");
            assert!(a[0].abs() < 0.001 && a.last().unwrap().abs() < 0.001);
            if sound == Sound::Release {
                let start = a.iter().position(|s| s.abs() > 0.01).unwrap();
                assert!(start < 1200, "{kind:?} onset {start}");
            }
        }
    }
}

#[test]
fn a_lodged_shaft_is_heard_once_even_when_the_flight_was_skipped() {
    let velocity = [1., 0., 0.];
    for body in [
        Body::Missile {
            arrow: true,
            velocity,
        },
        Body::Thrown {
            item: 262,
            velocity,
        },
        Body::Shot {
            kind: rustcraft_survival::life::ShotKind::Trident,
            velocity,
        },
    ] {
        let mut scene = Nearby::default();
        let mut e = resident(body);
        e.at[0] = -8.;
        e.set_arrow_impact(Some(0));
        listen(&mut scene, &e, 10);
        assert!(scene.impact.is_none()); // Reconnect.
        e.set_arrow_impact(None);
        listen(&mut scene, &e, 11);
        assert!(scene.impact.is_none()); // In flight.
        e.set_arrow_impact(Some(0));
        listen(&mut scene, &e, 12);
        assert_eq!(scene.impact, Some((0.5, draw(e.id, 12), -0.84)));
        listen(&mut scene, &e, 12);
        assert!(scene.impact.is_none());
        e.set_arrow_impact(Some(4));
        listen(&mut scene, &e, 16);
        assert!(scene.impact.is_none()); // Already heard at tick 12.
        e.id += 1;
        e.at[0] = 8.;
        e.set_arrow_impact(Some(2));
        listen(&mut scene, &e, 19);
        assert_eq!(scene.impact, Some((0.5, draw(e.id, 17), 0.84)));
        e.set_arrow_impact(Some(0));
        listen(&mut scene, &e, 28);
        assert!(scene.impact.is_none()); // Stale.
        e.at[0] = 16.;
        listen(&mut scene, &e, 29);
        assert!(scene.impact.is_none());
        for (tick, volume) in [(30, 1.), (31, 0.), (32, f32::NAN)] {
            scene.sample(
                std::slice::from_ref(&e),
                tick,
                [10., 0., 0.],
                volume,
                &VillageView::default(),
            );
            assert!(scene.impact.is_none()); // Teleport, mute, invalid volume.
        }
    }
}

#[test]
fn the_nearest_wall_hit_does_not_silence_a_simultaneous_bowshot() {
    let mut scene = Nearby::default();
    let mob = resident(Body::Creature(Skeleton));
    listen(
        &mut scene,
        &mob.clone().with_mob_pose(Draw(19), 0., 0., false),
        20,
    );
    let mut far = resident(Body::Missile {
        arrow: true,
        velocity: [1., 0., 0.],
    });
    far.id = 2;
    far.at[0] = 7.;
    far.set_arrow_impact(Some(0));
    let mut near = far.clone();
    near.id = 3;
    near.at[0] = -4.;
    let mut snow = far.clone();
    snow.body = Body::Missile {
        arrow: false,
        velocity: [1., 0., 0.],
    };
    snow.id = 4;
    snow.at[0] = 0.;
    let all = [near, far, snow, mob.with_mob_pose(Strike(0), 0., 0., false)];
    let view = VillageView::default();
    assert_eq!(
        scene.sample(&all, 21, [0.; 3], 1., &view).unwrap().0.sound,
        Sound::Release
    );
    assert_eq!(scene.impact, Some((0.75, draw(3, 21), -0.84)));
    assert!(scene.sample(&all, 21, [0.; 3], 1., &view).is_none());
    assert!(scene.impact.is_none());
}

#[test]
fn impact_transient_starts_within_a_tick_and_scales_with_distance() {
    let clip = |seed, gain| {
        crate::audio::render(Tone {
            cue: Cue::Lodged(seed, 0.),
            gain,
            variant: 1,
        })
    };
    for seed in [0, 127, 255] {
        let full = clip(seed, 1.);
        assert!(full.iter().all(|x| x.abs() <= 0.46));
        assert!(full.iter().position(|x| x.abs() > 0.035).unwrap() < 1200);
        assert!(full.iter().zip(clip(seed, 0.5)).all(|(x, y)| 0.5 * x == y));
    }
    assert_ne!(clip(0, 1.), clip(255, 1.));
}
