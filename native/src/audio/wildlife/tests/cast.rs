use super::super::cast::Cast;
use super::*;
use rustcraft_survival::life::MobSignal::{self, Draw, Rest, Strike};

fn action(kind: Creature, code: u8, pose: MobSignal) -> ActorView {
    let mut e = resident(Body::Creature(kind)).with_mob_pose(pose, 0., 0., false);
    e.fleece = code;
    e
}

#[test]
fn preparation_is_not_a_release_and_uninterrupted_spells_fire_only_once() {
    use Cast::*;
    for (kind, code, start, fire) in [
        (Guardian, 48, Some(Lock), None),
        (ElderGuardian, 48, Some(Lock), None),
        (Warden, 48, Some(Charge), Some(Boom)),
        (Warden, 0, None, None),
        (Evoker, 1, Some(Gather), Some(Raise)),
        (Evoker, 2, Some(Gather), Some(Raise)),
        (Evoker, 3, Some(Gather), Some(Charm)),
        (Illusioner, 4, Some(Gather), Some(Charm)),
        (Illusioner, 5, Some(Gather), Some(Charm)),
        (Wither, 0, None, Some(Skull)),
    ] {
        for gap in 1..=8 {
            let mut scene = Nearby::default();
            let mut step =
                |pose, t| listen(&mut scene, &action(kind, code, pose), t).map(|v| v.sound);
            assert_eq!(step(Rest, 0), None);
            assert_eq!(step(Draw(0), 1), start.map(Sound::Cast));
            assert_eq!(step(Draw(6), 6), None);
            assert_eq!(step(Rest, 8), None);
            assert_eq!(step(Draw(0), 10), start.map(Sound::Cast));
            assert_eq!(step(Draw(17), 17), None);
            assert_eq!(
                step(Strike((gap - 1) as u8), 17 + gap),
                fire.map(Sound::Cast),
                "{kind:?} {gap}"
            );
            assert_eq!(step(Strike((gap - 1) as u8), 18 + gap), None);
            for pose in [Draw(6), Strike(0), Strike(7)] {
                assert!(listen(&mut Nearby::default(), &action(kind, code, pose), 12).is_none());
            }
        }
    }
}

#[test]
fn a_mirror_cast_and_the_next_bowshot_have_different_cues() {
    let mut scene = Nearby::default();
    let mut run =
        |t, code, pose| listen(&mut scene, &action(Illusioner, code, pose), t).map(|v| v.sound);
    assert_eq!(run(1, 4, Draw(16)), None);
    assert_eq!(run(3, 4, Strike(0)), Some(Sound::Cast(Cast::Charm)));
    assert_eq!(run(7, 0, Draw(0)), None);
    assert_eq!(run(14, 0, Draw(7)), None);
    assert_eq!(run(21, 0, Draw(14)), None);
    assert_eq!(run(27, 0, Strike(0)), Some(Sound::Release));
    assert_eq!(run(29, 0, Strike(2)), None);
}

#[cfg(feature = "item-studio")]
#[test]
fn bite_is_local_to_one_ring_when_crossing_tick_eight() {
    use rustcraft_survival::life::ShotKind;
    for gap in 1..=8 {
        let mut scene = Nearby::default();
        let mut ring: Vec<_> = (0..8)
            .map(|i| {
                let mut e = resident(Body::Shot {
                    kind: ShotKind::Fangs,
                    velocity: [0.; 3],
                });
                e.id = i + 1;
                e.at = [1. + i as f32, 0., -1.];
                e
            })
            .collect();
        let mut heard = 0;
        for age in 0..22 {
            if age % gap == 0 {
                let cue = scene.sample(&ring, age, [0.; 3], 1., &VillageView::default());
                if let Some((voice, _)) = cue {
                    heard += 1;
                    assert!((8..8 + gap).contains(&age));
                    assert_eq!(voice.sound, Sound::Cast(Cast::Snap));
                    assert!(scene.pan > 0.);
                    assert!(scene.volley.is_empty());
                }
                assert!(
                    Nearby::default()
                        .sample(&ring, age, [0.; 3], 1., &VillageView::default())
                        .is_none()
                );
                ring.reverse();
            }
            for trap in &mut ring {
                trap.stage_bow_step();
            }
        }
        assert_eq!(heard, 1);
    }
}

#[test]
fn original_effects_fade_out_and_leave_headroom_in_the_stereo_mixer() {
    use Cast::*;
    for cue in [
        Gather, Lock, Charge, Charm, Raise, Stock, Crank, Latch, Inhale, Warn, Skull, Snap, Boom,
    ] {
        for seed in [0, 121, u32::MAX] {
            let a = cue.samples(seed, 1.);
            let b = cue.samples(seed, 0.25);
            assert!(a.len() > 9000 && a.len() < 52000);
            if cue == Charge {
                assert!(a.len() <= 35 * 1200);
            }
            let peak = a.iter().map(|x| x.abs()).fold(0., f32::max);
            assert!((0.1..0.51).contains(&peak), "{cue:?} {peak}");
            assert!(a[0].abs() < 0.001 && a.last().unwrap().abs() < 0.001);
            assert!(a.iter().zip(b).all(|(x, y)| x * 0.25 == y));
        }
    }
}

#[test]
fn crossbow_load_clicks_follow_progress_and_never_repeat_during_the_hold() {
    use Cast::*;
    for kind in [Pillager, Piglin] {
        for hop in [1, 2, 3, 4, 5] {
            let mut scene = Nearby::default();
            let mut cues = vec![];
            for t in (0..=55).step_by(hop) {
                let e = action(kind, 0, Draw((t.min(25) * 4 / 5) as u8));
                if let Some(v) = listen(&mut scene, &e, t) {
                    cues.push((t, v.sound));
                }
                assert!(listen(&mut scene, &e, t).is_none());
            }
            let sample = |n: u64| n.div_ceil(hop as u64) * hop as u64;
            assert_eq!(
                cues,
                [
                    (sample(5), Sound::Cast(Stock)),
                    (sample(13), Sound::Cast(Crank)),
                    (sample(25), Sound::Cast(Latch))
                ]
            );
        }

        let mut scene = Nearby::default();
        let mut step = |n, t| listen(&mut scene, &action(kind, 0, n), t).map(|v| v.sound);
        assert_eq!(step(Draw(20), 0), None);
        assert_eq!(step(Draw(20), 4), None);
        assert_eq!(step(Rest, 5), None);
        assert_eq!(step(Draw(0), 6), None);
        assert_eq!(step(Draw(3), 10), None);
        assert_eq!(step(Rest, 11), None);
        assert_eq!(step(Draw(0), 12), None);
        assert_eq!(step(Draw(5), 19), Some(Sound::Cast(Stock)));
        assert_eq!(step(Draw(11), 26), Some(Sound::Cast(Crank)));
        assert_eq!(step(Draw(16), 33), None);
        assert_eq!(step(Draw(20), 37), Some(Sound::Cast(Latch)));
        assert_eq!(step(Draw(20), 44), None);
        assert_eq!(step(Draw(20), 51), None);
        assert_eq!(step(Strike(0), 57), Some(Sound::Release));
        assert_eq!(step(Strike(1), 58), None);
        // An outage beyond the sound window discards the old track.
        assert_eq!(step(Draw(0), 60), None);
        assert_eq!(step(Draw(11), 74), None);
        assert_eq!(step(Strike(1), 110), None);

        let mut unarmed = action(kind, 0, Draw(20));
        unarmed.kit = unarmed
            .kit
            .with_weapon(rustcraft_survival::life::Weapon::Bare);
        assert_eq!(super::super::cast::event(&unarmed, Draw(19), 1), None);
    }
}

#[test]
fn an_air_attack_can_be_interrupted_after_the_warning() {
    for (kind, alert) in [(Ghast, Cast::Warn), (Breeze, Cast::Inhale)] {
        let mut scene = Nearby::default();
        let mut step = |pose, t| listen(&mut scene, &action(kind, 0, pose), t).map(|v| v.sound);
        assert_eq!(step(Draw(13), 0), None);
        assert_eq!(step(Rest, 1), None);
        assert_eq!(step(Draw(0), 3), Some(Sound::Cast(alert)));
        assert_eq!(step(Draw(0), 3), None);
        assert_eq!(step(Draw(6), 8), None);
        assert_eq!(step(Rest, 9), None);
        assert_eq!(step(Rest, 20), None);
        assert_eq!(step(Draw(2), 23), Some(Sound::Cast(alert)));
        assert_eq!(step(Draw(10), 29), None);
        assert_eq!(step(Strike(0), 37), Some(Sound::Release));
        assert_eq!(step(Strike(0), 37), None);
    }
}
