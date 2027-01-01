use super::*;

#[test]
fn glide_is_quiet_and_ink_is_a_transition_only_at_a_fresh_hit() {
    for body in [Body::Creature(GlowSquid), Body::Young(GlowSquid)] {
        let mut e = resident(body);
        let mut scene = Nearby::default();
        let mut calls = 0;
        for t in 0..188 {
            e.at[0] = 0.5 * (t as f32 * 0.18).cos();
            if let Some(v) = listen(&mut scene, &e, t) {
                assert_eq!(v.sound, Sound::Idle);
                calls += 1;
            }
        }
        assert!(calls > 0);
        e.form = Form::GlowSquid {
            dark_ticks: 99,
            ink: true,
        };
        e.health -= 1;
        let v = listen(&mut scene, &e, 189).unwrap();
        assert_eq!(v.sound, Sound::Squirt);
        assert_eq!(v.young, matches!(body, Body::Young(_)));
        assert!(listen(&mut scene, &e, 189).is_none());
        assert!(listen(&mut Nearby::default(), &e, 190).is_none());
        for t in 190..198 {
            e.form = Form::GlowSquid {
                dark_ticks: e.dark_ticks() - 1,
                ink: true,
            };
            assert!(listen(&mut scene, &e, t).is_none());
        }
        e.health -= 1;
        assert_eq!(listen(&mut scene, &e, 198).unwrap().sound, Sound::Hurt);
        for t in 199..207 {
            assert!(listen(&mut scene, &e, t).is_none());
        }
        e.health = 0;
        assert_eq!(listen(&mut scene, &e, 207).unwrap().sound, Sound::Lost);
        assert!(listen(&mut scene, &e, 208).is_none());
    }
}

#[test]
fn sixteen_block_range_and_no_spurious_ink_on_rejoin_or_teleport() {
    for distance in [0., 8., 15.75, 16., 20.] {
        let mut scene = Nearby::default();
        let mut e = resident(Body::Creature(GlowSquid));
        e.at[2] = distance;
        assert!(listen(&mut scene, &e, 0).is_none());
        e.health -= 1;
        e.form = Form::GlowSquid {
            dark_ticks: 100,
            ink: true,
        };
        let sample = scene.sample(
            std::slice::from_ref(&e),
            1,
            [0.; 3],
            0.5,
            &VillageView::default(),
        );
        assert_eq!(
            sample.map(|(v, g)| (v.sound, g)),
            (distance < 16.).then_some((Sound::Squirt, 0.5 * (1. - distance / 16.)))
        );
        assert!(listen(&mut scene, &e, 100).is_none());
        e.health -= 1;
        assert!(
            scene
                .sample(&[e], 101, [9., 0., 0.], 1., &VillageView::default())
                .is_none()
        );
    }
}

#[test]
fn four_distinct_calls_use_the_regular_mixer_and_a_bounded_tail() {
    let mut signatures = std::collections::HashSet::new();
    for sound in [Sound::Idle, Sound::Hurt, Sound::Squirt, Sound::Lost] {
        let samples = |young, seed, gain| {
            crate::audio::render(Tone {
                cue: Cue::Wildlife(Voice {
                    kind: GlowSquid,
                    young,
                    sound,
                    seed,
                }),
                gain,
                variant: 0,
            })
        };
        for young in [false, true] {
            let full = samples(young, 5, 1.);
            let half = samples(young, 5, 0.5);
            assert!(full.iter().zip(half).all(|(a, b)| *a * 0.5 == b));
            assert!(
                signatures.insert(
                    full.iter()
                        .step_by(100)
                        .map(|s| (s * 32767.) as i16)
                        .collect::<Vec<_>>()
                )
            );
            assert_ne!(full, samples(young, 6, 1.));
            for seed in [0, 1, 2, 3, 4, 17, u32::MAX] {
                let pcm = samples(young, seed, 1.);
                assert!(pcm.len() < 108_000 && pcm.len() > 23_000 && pcm.len() % 2 == 1);
                assert_eq!((pcm[0], pcm[pcm.len() - 1]), (0., 0.));
                assert!(pcm.iter().all(|s| s.is_finite() && s.abs() < 0.225));
                let rms = (pcm.iter().map(|s| s * s).sum::<f32>() / pcm.len() as f32).sqrt();
                assert!(
                    (0.004..=0.039).contains(&rms),
                    "{young} {sound:?} {seed} {rms}"
                );
            }
        }
        assert!(samples(false, 0, 1.).len() > samples(true, 0, 1.).len());
    }
    assert_eq!(signatures.len(), 8);
}
#[test]
fn dense_squirts_drain_as_finite_one_shots_and_never_leave_a_queue() {
    // Worst running sequence with a fresh damaged resident per tick.
    // The listener already chooses one winning transition, and the mixer
    // takes an owned mono buffer that expires with its last sample.
    let mut scene = Nearby::default();
    let mut herd = (0..32)
        .map(|n| {
            let mut e = resident(Body::Creature(GlowSquid));
            e.id = n + 1;
            e.health = 10;
            e
        })
        .collect::<Vec<_>>();
    let mut voices = Vec::<usize>::new();
    let mut peak = 0;
    let mut chosen = 0;
    for tick in 0..=340u64 {
        for pending in &mut voices {
            *pending = pending.saturating_sub(1_200);
        }
        voices.retain(|&pending| pending > 0);
        if tick > 0 && tick <= 192 {
            let target = &mut herd[tick as usize % 32];
            target.health -= 1;
            target.form = Form::GlowSquid {
                dark_ticks: 100,
                ink: true,
            };
        }
        let observed = if tick <= 192 { herd.as_slice() } else { &[] };
        if let Some((voice, gain)) =
            scene.sample(observed, tick, [0.; 3], 1., &VillageView::default())
        {
            assert_eq!(voice.kind, GlowSquid);
            assert_eq!(voice.sound, Sound::Squirt);
            chosen += 1;
            voices.push(render(voice, gain).len());
        }
        peak = peak.max(voices.len());
    }
    // At most ceil(2.74 s / 0.8 pitch / 0.25 s between starts).
    assert!(peak > 1 && peak <= 14, "{peak}");
    assert_eq!(chosen, 39);
    assert!(voices.is_empty() && scene.residents.is_empty());
}
