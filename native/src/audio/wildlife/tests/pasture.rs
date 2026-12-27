use super::*;
use rustcraft_survival::life::MobSignal::*;

#[test]
fn pig_coat_voice_and_saddle_are_independent() {
    for (body, saddled) in [
        (Body::Creature(Pig), false),
        (Body::Young(Pig), false),
        (Body::Creature(Pig), true),
    ] {
        let mut banks = Vec::new();
        for code in 0..=3 {
            let mut baseline = None;
            for coat in 0..=2 {
                let mut scene = Nearby::default();
                let mut pig = resident(body);
                pig.set_saddled(saddled);
                pig.form = Form::breed(Pig, coat, code);
                assert!(listen(&mut scene, &pig, 1).is_none());
                pig.health -= 1;
                let voice = listen(&mut scene, &pig, 2).unwrap();
                assert_eq!(voice.sound, Sound::Hurt);
                assert_eq!(voice, *baseline.get_or_insert(voice));
                let samples = render(voice, 1.);
                if coat == 0 {
                    banks.push(samples);
                }
            }
        }
        assert_eq!(banks[0], banks[3]);
        for i in 0..3 {
            assert_eq!(
                banks[i] == banks[(i + 1) % 3],
                matches!(body, Body::Young(_))
            );
        }
    }
}

#[test]
fn pig_eating_and_tack_are_one_shot_transitions() {
    let mut scene = Nearby::default();
    let mut pig = resident(Body::Creature(Pig));
    assert!(listen(&mut scene, &pig, 0).is_none());
    for (at, sound) in [(1, Sound::Eat), (7, Sound::Saddle), (13, Sound::Unsaddle)] {
        match sound {
            Sound::Eat => pig = pig.with_mob_pose(Affection, 0., 0., false),
            Sound::Saddle => pig.set_saddled(true),
            _ => pig.set_saddled(false),
        }
        assert!(listen(&mut Nearby::default(), &pig, at).is_none());
        let cue = listen(&mut scene, &pig, at).unwrap();
        assert_eq!(cue.sound, sound);
        assert!(render(cue, 1.).iter().any(|x| x.abs() > 0.05));
        for n in at..at + 6 {
            assert!(listen(&mut scene, &pig, n).is_none());
        }
    }
}

#[test]
fn fuse_only_warns_on_observed_ignition_including_sparse_views() {
    for charged in [false, true] {
        for gap in [1, 2, 3, 4, 5, 8] {
            let mut scene = Nearby::default();
            let mut warnings = vec![];
            for tick in (0..=64).step_by(gap) {
                let signal = match tick {
                    8..=18 => Fuse((tick - 8) as u8),
                    19..=27 => Fuse((28 - tick) as u8),
                    36..=64 => Fuse((tick - 36) as u8),
                    _ => Rest,
                };
                let mut e = resident(Body::Creature(Creeper)).with_mob_pose(signal, 0., 0., false);
                e.set_powered(charged);
                assert!(listen(&mut Nearby::default(), &e, tick).is_none());
                if let Some(cue) = listen(&mut scene, &e, tick) {
                    assert_eq!(cue.sound, Sound::Hiss);
                    warnings.push(tick);
                }
                assert!(listen(&mut scene, &e, tick).is_none());
            }
            assert_eq!(warnings.len(), 2);
            assert!(warnings[0] < 8 + gap as u64 && warnings[1] < 36 + gap as u64);
        }
    }
}

#[test]
fn pasture_voices_follow_the_resident_not_the_coat_or_event_draw() {
    for kind in [Cow, Chicken] {
        for body in [Body::Creature(kind), Body::Young(kind)] {
            for sound in [Sound::Idle, Sound::Hurt, Sound::Lost, Sound::Motion] {
                let observe = |coat, voice| {
                    let mut e = resident(body);
                    e.form = Form::breed(kind, coat, voice);
                    let mut scene = Nearby::default();
                    assert!(listen(&mut scene, &e, 1).is_none());
                    match sound {
                        Sound::Hurt => e.health -= 1,
                        Sound::Lost => e.health = 0,
                        _ => {}
                    }
                    for tick in 2..=400 {
                        if sound == Sound::Motion {
                            e.at[0] += 0.2;
                        }
                        if let Some(v) = listen(&mut scene, &e, tick) {
                            assert_eq!(v.sound, sound);
                            assert!(listen(&mut scene, &e, tick).is_none());
                            return (tick, v);
                        }
                    }
                    panic!("missing {body:?} {sound:?}");
                };
                let (t, classic) = observe(0, 0);
                let (u, other) = observe(0, 1);
                assert_eq!(t, u);
                for coat in 0..=2 {
                    assert_eq!(observe(coat, 0), (t, classic));
                    assert_eq!(observe(coat, 1), (t, other));
                    assert_eq!(observe(coat, 2), (t, classic));
                }
                let shared = sound == Sound::Motion || matches!(body, Body::Young(Chicken));
                assert_eq!(classic == other, shared, "{body:?} {sound:?}");
                assert_eq!(classic.seed & 0x7fff_ffff, other.seed & 0x7fff_ffff);
                let a = render(classic, 1.);
                let b = render(other, 1.);
                assert_eq!(a == b, shared);
                assert_eq!(a.len() == b.len(), shared);
                for out in [a, b] {
                    assert!(out.iter().any(|x| x.abs() > 0.03));
                    assert!(out.iter().all(|x| x.abs() < 0.31));
                }
            }
        }
    }
}
