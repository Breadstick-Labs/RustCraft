use super::super::cast::Cast;
use super::*;
use rustcraft_survival::life::MobSignal::{self, Draw, Rest, Strike};

fn action(kind: Creature, code: u8, pose: MobSignal) -> Entity {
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
    for cue in [Gather, Lock, Charge, Charm, Raise, Skull, Snap, Boom] {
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
