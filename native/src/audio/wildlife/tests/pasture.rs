use super::*;
use rustcraft_survival::life::MobSignal::*;

#[test]
fn pig_coat_voice_and_saddle_are_independent() {
    for body in [Body::Creature(Pig), Body::Young(Pig), Body::SaddledPig] {
        let mut banks = Vec::new();
        for code in 0..=3 {
            let mut baseline = None;
            for coat in 0..=2 {
                let mut scene = Nearby::default();
                let mut pig = resident(body);
                pig.fleece = coat | 16 | code << 5;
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
            Sound::Saddle => pig.body = Body::SaddledPig,
            _ => pig.body = Body::Creature(Pig),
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
    for body in [Body::Creature(Creeper), Body::ChargedCreeper] {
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
                let e = resident(body).with_mob_pose(signal, 0., 0., false);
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
