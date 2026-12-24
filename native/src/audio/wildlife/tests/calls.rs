use super::*;
use crate::audio::wildlife::calls::Action::*;

#[test]
fn repeated_and_discontinuous_frames_never_replay_a_one_shot() {
    for (kind, before, after, action) in [
        (Allay, 0, 1, Receive),
        (Allay, 3, 0, Return),
        (Dolphin, 1, 33, Feed),
        (Bat, 1, 0, TakeOff),
        (Dolphin, 1, 3, Breach),
        (Dolphin, 2, 1, Splash),
        (Dolphin, 1, 5, Play),
    ] {
        let mut e = resident(Body::Creature(kind));
        let mut scene = Nearby::default();
        e.fleece = before;
        assert_eq!(listen(&mut scene, &e, 1), None);
        e.fleece = after;
        assert_eq!(
            listen(&mut scene, &e, 3).unwrap().sound,
            Sound::Action(action)
        );
        for tick in 3..9 {
            assert_eq!(listen(&mut scene, &e, tick), None);
        }
        e.fleece = before;
        assert_eq!(listen(&mut scene, &e, 90), None);
        e.at[0] = 16.;
        assert_eq!(listen(&mut scene, &e, 91), None);
        e.at[0] = 0.;
        e.fleece = after;
        assert_eq!(listen(&mut scene, &e, 92), None);

        scene = Nearby::default();
        e.fleece = before;
        assert!(listen(&mut scene, &e, 1).is_none());
        e.fleece = after;
        e.health -= 1;
        assert_eq!(listen(&mut scene, &e, 2).unwrap().sound, Sound::Hurt);
        assert_eq!(listen(&mut scene, &e, 3), None);
        for seed in [0, u32::MAX] {
            let sound = Sound::Action(action);
            let v = Voice {
                kind,
                sound,
                seed,
                young: false,
            };
            let clip = render(v, 1.);
            assert!(clip.len() > 600);
            assert!(clip.iter().any(|x| x.abs() > 0.01));
            assert!(clip.iter().all(|x| x.abs() < 1.));
            assert!(
                clip.iter()
                    .zip(render(v, 0.5))
                    .all(|(x, y)| (*x * 0.5 - y).abs() < 1e-6)
            );
        }
    }
}

#[test]
fn releasing_one_item_triggers_delivery_even_when_the_remaining_cargo_flag_is_unchanged() {
    use rustcraft_survival::life::MobSignal::Strike;
    for (before, after) in [(1, 1), (3, 3), (3, 1)] {
        for (delta, age, audible) in [(1, 0, true), (2, 1, true), (1, 1, false), (40, 0, false)] {
            let mut e = resident(Body::Creature(Allay));
            let mut scene = Nearby::default();
            e.fleece = before;
            assert!(listen(&mut scene, &e, 1).is_none());
            e.fleece = after;
            e = e.with_mob_pose(Strike(age), 0., 0., false);
            assert_eq!(
                listen(&mut scene, &e, 1 + delta).map(|v| v.sound),
                audible.then_some(Sound::Action(Deliver))
            );
            assert!(listen(&mut scene, &e, 1 + delta).is_none());
            assert!(listen(&mut scene, &e, 2 + delta).is_none());
        }
    }
}

#[test]
fn attacks_sound_once_on_release_and_yield_to_hurt() {
    use rustcraft_survival::life::MobSignal::Strike;
    for hurt in [true, false] {
        let mut e = resident(Body::Creature(Dolphin));
        let mut scene = Nearby::default();
        e.fleece = 1;
        assert!(listen(&mut scene, &e, 0).is_none());
        e.health -= u16::from(hurt);
        e = e.with_mob_pose(Strike(0), 0., 0., false);
        let v = listen(&mut scene, &e, 1).unwrap();
        assert_eq!(
            v.sound,
            if hurt {
                Sound::Hurt
            } else {
                Sound::Action(Attack)
            }
        );
        assert!(render(v, 1.).iter().any(|x| x.abs() > 0.01));
        assert!(listen(&mut scene, &e, 2).is_none());
    }
}

#[test]
fn only_wet_strokes_move_water_including_vertical_swims() {
    for wet in [false, true] {
        let mut e = resident(Body::Creature(Dolphin));
        e.fleece = u8::from(wet);
        let mut scene = Nearby::default();
        for t in 1..=11 {
            e.at[1] += 0.18;
            assert_eq!(
                listen(&mut scene, &e, t).map(|v| v.sound),
                (t == 11 && wet).then_some(Sound::Motion)
            );
        }
    }
}

#[test]
fn swimming_and_holding_an_item_select_distinct_calls_without_a_step() {
    for kind in [Allay, Dolphin] {
        let mut e = resident(Body::Creature(kind));
        let mut clips = vec![];
        for flag in [0, 1] {
            let mut scene = Nearby::default();
            e.fleece = flag;
            let v = (1..=164).find_map(|t| listen(&mut scene, &e, t)).unwrap();
            assert_eq!(v.sound, Sound::Idle);
            assert_eq!(v.seed >> 31, u32::from(flag));
            clips.push(render(v, 1.));
        }
        assert_ne!(clips[0].len(), clips[1].len());
    }
}
#[test]
fn a_roost_resets_wingbeats_and_takeoff_pans_from_the_roost() {
    let mut e = resident(Body::Creature(Bat));
    let mut scene = Nearby::default();
    e.at[0] = 4.;
    e.fleece = 1;
    for t in 1..28 {
        assert!(listen(&mut scene, &e, t).is_none());
    }
    e.fleece = 0;
    let (v, g) = scene
        .sample(
            std::slice::from_ref(&e),
            28,
            [0.; 3],
            1.,
            &VillageView::default(),
        )
        .unwrap();
    assert_eq!(v.sound, Sound::Action(TakeOff));
    assert!((g - 0.3375).abs() < 1e-5);
    assert!(scene.pan > 0.);
    for t in 29..=58 {
        e.at[1] += 0.05;
        assert_eq!(
            listen(&mut scene, &e, t).map(|v| v.sound),
            (t == 58).then_some(Sound::Motion)
        );
    }
}

#[test]
fn sampled_voices_vary_in_pitch_and_preserve_headroom_at_the_mix_bus() {
    for kind in [Allay, Bat, Dolphin] {
        for sound in [Sound::Idle, Sound::Hurt, Sound::Lost, Sound::Motion] {
            if kind == Allay && sound == Sound::Motion {
                continue;
            }
            let mix = |young, seed, gain| {
                crate::audio::render(Tone {
                    cue: Cue::Wildlife(Voice {
                        kind,
                        young,
                        seed,
                        sound,
                    }),
                    gain,
                    variant: 0,
                })
            };
            let entire = mix(false, 1, 1.);
            assert_ne!(entire, mix(false, 2, 1.));
            assert_ne!(entire, mix(true, 1, 1.));
            assert!(
                entire
                    .iter()
                    .zip(mix(false, 1, 0.5))
                    .all(|(a, b)| *a * 0.5 == b)
            );
            for seed in [0, 255, 1 << 31, u32::MAX, 77, 138865029] {
                for young in [false, true] {
                    let s = mix(young, seed, 1.);
                    let rms = (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt();
                    assert!((1200..66000).contains(&s.len()));
                    assert!(s[0] == 0. && s.last().unwrap().abs() < 0.002);
                    assert!(s.iter().all(|x| x.abs() < 0.60));
                    assert!((0.004..0.125).contains(&rms), "{kind:?} {sound:?} {rms}");
                }
            }
        }
    }
}

#[test]
fn resting_bats_skip_three_of_four_ambient_rolls_without_a_motion_loop() {
    let mut e = resident(Body::Creature(Bat));
    e.fleece = 1;
    let mut voiced = 0;
    for id in 1..=128 {
        e.id = id;
        let mut scene = Nearby::default();
        assert!(listen(&mut scene, &e, 0).is_none());
        let due = scene.residents[&id].idle;
        let sound = (1..=due)
            .find_map(|t| listen(&mut scene, &e, t))
            .map(|v| v.sound);
        assert_eq!(
            sound,
            draw(id, due).is_multiple_of(4).then_some(Sound::Idle)
        );
        voiced += usize::from(sound.is_some());
    }
    assert!((16..49).contains(&voiced));
}
