use super::*;
use crate::audio::wildlife::calls::Action::*;

#[test]
fn repeated_and_discontinuous_frames_never_replay_a_one_shot() {
    use form::Roll::{Closed, Closing, Opening};
    let armor = |roll| form::Armadillo {
        roll,
        ..Default::default()
    };
    let actor = |kind, form| {
        let mut e = resident(Body::Creature(kind));
        e.form = form;
        e
    };
    let shell = |state| actor(Armadillo, Form::Armadillo(state));
    let rest = || shell(form::Armadillo::default());
    let closed = || shell(armor(Closed));
    let courier = |holding, delivering| {
        let mut e = resident(Body::Creature(Allay));
        e.set_allay(AllayPose {
            holding,
            delivering,
            ..Default::default()
        });
        e
    };
    let swim = |state| actor(Dolphin, Form::Dolphin(state));
    let wet = form::Dolphin {
        wet: true,
        ..Default::default()
    };
    let mut upright = resident(Body::Creature(PolarBear));
    upright.set_bear_pose(3, true);
    for (before, after, action) in [
        (resident(Body::Creature(PolarBear)), upright, Warn),
        (rest(), shell(armor(Closing)), Roll),
        (shell(armor(Closing)), closed(), Close),
        (
            closed(),
            shell(form::Armadillo {
                peeking: true,
                ..armor(Closed)
            }),
            Peek,
        ),
        (closed(), shell(armor(Opening)), Open),
        (
            rest(),
            shell(form::Armadillo {
                brushed: true,
                ..Default::default()
            }),
            Brush,
        ),
        (
            rest(),
            shell(form::Armadillo {
                shed: true,
                ..Default::default()
            }),
            Shed,
        ),
        (
            rest(),
            shell(form::Armadillo {
                fed: true,
                ..Default::default()
            }),
            Feed,
        ),
        (
            closed(),
            shell(form::Armadillo {
                deflected: true,
                ..armor(Closed)
            }),
            Deflect,
        ),
        (courier(false, false), courier(true, false), Receive),
        (courier(true, true), courier(false, false), Return),
        (swim(wet), swim(form::Dolphin { fed: true, ..wet }), Feed),
        (
            actor(Bat, Form::Hanging),
            actor(Bat, Form::Natural),
            TakeOff,
        ),
        (
            swim(wet),
            swim(form::Dolphin {
                breaching: true,
                ..wet
            }),
            Breach,
        ),
        (
            swim(form::Dolphin {
                breaching: true,
                ..Default::default()
            }),
            swim(wet),
            Splash,
        ),
        (
            swim(wet),
            swim(form::Dolphin {
                playing: true,
                ..wet
            }),
            Play,
        ),
    ] {
        let Body::Creature(kind) = before.body else {
            unreachable!()
        };
        let mut scene = Nearby::default();
        let mut e = before.clone();
        assert_eq!(listen(&mut scene, &e, 1), None);
        e = after.clone();
        assert_eq!(
            listen(&mut scene, &e, 3).unwrap().sound,
            Sound::Action(action)
        );
        for tick in 3..9 {
            assert_eq!(listen(&mut scene, &e, tick), None);
        }
        e = before.clone();
        assert_eq!(listen(&mut scene, &e, 90), None);
        e.at[0] = 16.;
        assert_eq!(listen(&mut scene, &e, 91), None);
        e.at[0] = 0.;
        e = after.clone();
        assert_eq!(listen(&mut scene, &e, 92), None);

        scene = Nearby::default();
        e = before.clone();
        assert!(listen(&mut scene, &e, 1).is_none());
        e = after.clone();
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
    for (before, after) in [(false, false), (true, true), (true, false)] {
        for (delta, age, audible) in [(1, 0, true), (2, 1, true), (1, 1, false), (40, 0, false)] {
            let mut e = resident(Body::Creature(Allay));
            let mut scene = Nearby::default();
            e.set_allay(AllayPose {
                holding: true,
                delivering: before,
                ..Default::default()
            });
            assert!(listen(&mut scene, &e, 1).is_none());
            e.set_allay(AllayPose {
                holding: true,
                delivering: after,
                ..Default::default()
            });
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
        e.form = Form::Dolphin(form::Dolphin {
            wet: true,
            ..Default::default()
        });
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
        e.form = Form::Dolphin(form::Dolphin {
            wet,
            ..Default::default()
        });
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
        for flag in [false, true] {
            let mut scene = Nearby::default();
            if kind == Allay {
                e.set_allay(AllayPose {
                    holding: flag,
                    ..Default::default()
                });
            } else {
                e.form = Form::Dolphin(form::Dolphin {
                    wet: flag,
                    ..Default::default()
                });
            }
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
    e.form = Form::Hanging;
    for t in 1..28 {
        assert!(listen(&mut scene, &e, t).is_none());
    }
    e.form = Form::Natural;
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
    for kind in [Allay, Armadillo, Bat, Dolphin, Wolf] {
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
    e.form = Form::Hanging;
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

#[test]
fn an_enclosed_shell_has_no_ambient_voice_or_footsteps() {
    let mut scene = Nearby::default();
    let mut e = resident(Body::Creature(Armadillo));
    e.form = Form::Armadillo(form::Armadillo {
        roll: form::Roll::Closed,
        ..Default::default()
    });
    for tick in 0..400 {
        e.at[0] = 0.15 * (tick % 2) as f32;
        assert_eq!(listen(&mut scene, &e, tick), None);
    }
}

#[test]
fn wolf_voices_are_independent_of_coat_and_a_new_observer_wont_restart_a_shake() {
    use rustcraft_survival::life::MobSignal;
    let mut barks = vec![];
    for bank in 0..7 {
        for coat in 0..9 {
            let mut scene = Nearby::default();
            let mut e = resident(Body::Creature(Wolf));
            e.form = Form::breed(Wolf, coat, bank);
            let voice = (0..200)
                .find_map(|tick| listen(&mut scene, &e, tick))
                .unwrap();
            assert_eq!(voice.sound, Sound::Idle);
            let bark = render(voice, 1.);
            if coat == 0 {
                assert!(!barks.contains(&bark), "duplicate bank {bank}");
                barks.push(bark);
            } else {
                assert_eq!(bark, barks[bank as usize]);
            }
        }
    }

    let mut scene = Nearby::default();
    let mut e = resident(Body::Creature(Wolf)).with_wolf_pose(true, None, false, false);
    assert_eq!(listen(&mut scene, &e, 0), None);
    e = e.with_wolf_pose(true, Some(2), false, false);
    let wring = listen(&mut scene, &e, 3).expect("dropped first two frames");
    assert_eq!(listen(&mut scene, &e, 3), None);
    assert_eq!(listen(&mut Nearby::default(), &e, 3), None);
    for t in 4..=9 {
        e = e.with_wolf_pose(true, Some((t - 1) as u8), false, false);
        assert_eq!(listen(&mut scene, &e, t), None);
    }
    e = e.with_wolf_pose(true, None, false, false);
    assert_eq!(listen(&mut scene, &e, 10), None);
    e = e.with_wolf_pose(true, Some(0), false, false);
    assert_eq!(listen(&mut scene, &e, 11).unwrap().sound, wring.sound);
    e = e.with_mob_pose(MobSignal::Strike(0), 0., 0., false);
    assert_ne!(listen(&mut scene, &e, 12).unwrap().sound, wring.sound);
    e = e.with_mob_pose(MobSignal::Strike(1), 0., 0., false);
    assert_eq!(listen(&mut scene, &e, 13), None);
}

#[test]
fn wolf_ambient_branch_uses_owner_health_and_anger_before_voice() {
    let mut e = resident(Body::Creature(Wolf));
    for bank in 0..7 {
        let mut barks = 0;
        for seed in 0..90 {
            e = e.with_companion_pose(false, false);
            e.form = Form::breed(Wolf, 7, bank);
            e.health = 8;
            let wild = companions::wolf_voice(&e, false, seed);
            assert_eq!(wild >> 29, u32::from(bank));
            assert_eq!(companions::wolf_voice(&e, true, seed) >> 29, 0);
            let state = (wild >> 27) & 3;
            assert!(matches!(state, 0 | 2));
            barks += usize::from(state == 0);
            e = e.with_companion_pose(true, false);
            e.health = 20;
            assert_eq!(companions::wolf_voice(&e, false, seed), wild);
            e.health = 19;
            let low = companions::wolf_voice(&e, false, seed);
            assert_eq!((low >> 27) & 3, if state == 0 { 0 } else { 3 });
            let angry = e.clone().with_wolf_pose(false, None, true, false);
            assert_eq!((companions::wolf_voice(&angry, false, seed) >> 27) & 3, 1);
        }
        assert_eq!(barks, 60);
    }
}

#[test]
fn heavy_swings_sound_at_contact_once_across_skipped_poses() {
    use rustcraft_survival::life::MobSignal::Strike;
    for (gap, age, hear) in [
        (1, 0, true),
        (2, 1, true),
        (1, 1, false),
        (5, 4, true),
        (2, 7, false),
        (1, 9, false),
    ] {
        let mut e = resident(Body::Creature(IronGolem));
        let mut scene = Nearby::default();
        assert!(listen(&mut scene, &e, 0).is_none());
        e = e.with_mob_pose(Strike(age), 0., 0., false);
        let heard = listen(&mut scene, &e, gap);
        assert_eq!(
            heard.map(|v| v.sound),
            hear.then_some(Sound::Action(Attack))
        );
        if let Some(v) = heard {
            let samples = render(v, 1.);
            assert!(samples[..360].iter().any(|x| x.abs() > 0.02));
        }
        assert!(listen(&mut scene, &e, gap).is_none());
        for n in age + 1..10 {
            e = e.with_mob_pose(Strike(n), 0., 0., false);
            assert!(listen(&mut scene, &e, gap + u64::from(n - age)).is_none());
        }
        assert!(listen(&mut Nearby::default(), &e, 101).is_none());
    }
}

#[test]
fn a_poppy_does_not_crack_or_repair_iron() {
    for (prior, next, a, b, expected) in [
        (75, 74, true, false, Some(Sound::Action(Crack))),
        (49, 74, false, false, Some(Sound::Action(Repair))),
        (99, 100, false, false, Some(Sound::Action(Repair))),
        (100, 99, false, true, Some(Sound::Hurt)),
        (24, 0, false, false, Some(Sound::Lost)),
        (24, 24, false, true, None),
        (60, 60, true, false, None),
    ] {
        let mut e = resident(Body::Creature(IronGolem));
        let mut scene = Nearby::default();
        e.health = prior;
        e.set_offering_flower(a);
        assert!(listen(&mut scene, &e, 0).is_none());
        e.health = next;
        e.set_offering_flower(b);
        let hit = listen(&mut scene, &e, 1);
        assert_eq!(hit.map(|v| v.sound), expected);
        if let Some(v) = hit {
            let samples = render(v, 1.);
            assert!(samples.iter().all(|x| x.is_finite() && x.abs() < 0.65));
            assert!(samples[..420].iter().any(|x| x.abs() > 0.02));
        }
        assert!(listen(&mut scene, &e, 2).is_none());
    }
}

#[test]
fn bear_warning_follows_the_first_rise_and_never_a_cub_or_a_swipe() {
    use rustcraft_survival::life::MobSignal::Strike;
    for body in [Body::Creature(PolarBear), Body::Young(PolarBear)] {
        let mut e = resident(body);
        let mut scene = Nearby::default();
        for tick in 0..=58 {
            let n = tick % 20;
            let stance = if n >= 11 {
                (n - 10).min(6)
            } else {
                6u64.saturating_sub(n)
            };
            e.set_bear_pose(stance as u8, matches!(tick,11..=16|51..=56));
            if n == 1 {
                e = e.with_mob_pose(Strike(0), 0., 0., false);
            } else {
                e = e.with_mob_pose(Default::default(), 0., 0., false);
            }
            let expected = matches!(body, Body::Creature(PolarBear)) && matches!(tick, 11 | 51);
            assert_eq!(
                listen(&mut scene, &e, tick).map(|v| v.sound),
                expected.then_some(Sound::Action(Warn)),
                "tick {tick}"
            );
            assert!(listen(&mut Nearby::default(), &e, tick).is_none());
        }
    }
}

#[test]
fn a_goat_announces_one_windup_and_only_real_contacts_and_leaps() {
    use rustcraft_survival::life::MobSignal::{Draw, Rest, Strike};
    for (body, kid) in [(Body::Creature(Goat), false), (Body::Young(Goat), true)] {
        for voice in [0, 1] {
            let mut e = resident(body);
            let mut scene = Nearby::default();
            for (tick, signal, horns, pose, cue) in [
                (1, Rest, 0, GoatPose::Standing, None),
                (4, Draw(1), 0, GoatPose::Standing, Some(Prepare)),
                (5, Draw(2), 0, GoatPose::Standing, None),
                (8, Rest, 0, GoatPose::Standing, None),
                (9, Draw(0), 0, GoatPose::Standing, Some(Prepare)),
                (29, Draw(20), 0, GoatPose::Standing, None),
                (35, Strike(2), 0, GoatPose::Standing, Some(Attack)),
                (36, Strike(3), 0, GoatPose::Standing, None),
                (38, Rest, 0, GoatPose::Standing, None),
                (39, Rest, 1, GoatPose::Standing, (!kid).then_some(SnapHorn)),
                (40, Rest, 1, GoatPose::Standing, None),
                (41, Rest, 1, GoatPose::Crouching, None),
                (44, Rest, 1, GoatPose::Airborne, Some(Jump)),
                (46, Rest, 1, GoatPose::Airborne, None),
                (48, Rest, 1, GoatPose::Standing, None),
            ] {
                e.form = Form::breed(Goat, horns, voice);
                e.set_goat_pose(pose);
                e = e.with_mob_pose(signal, 0., 0., false);
                let observed = listen(&mut scene, &e, tick);
                assert_eq!(
                    observed.map(|v| v.sound),
                    cue.map(Sound::Action),
                    "tick {tick}"
                );
                if let Some(v) = observed {
                    assert_eq!(v.seed >> 30 & 1, u32::from(voice));
                    let audible = render(v, 1.);
                    assert!(audible[..480].iter().any(|x| x.abs() > 0.01));
                    assert!(audible.iter().all(|x| x.is_finite() && x.abs() < 0.65));
                }
                assert!(listen(&mut scene, &e, tick).is_none());
                assert!(listen(&mut Nearby::default(), &e, tick).is_none());
            }
        }
    }
}
