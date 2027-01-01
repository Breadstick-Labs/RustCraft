use super::*;
use crate::audio::wildlife::calls::Action::*;
use crate::audio::wildlife::perch;
use rustcraft_survival::life::{FelinePose, ParrotCall};

#[test]
fn calls_come_from_the_bird_once_even_on_a_shoulder_or_sparse_snapshot() {
    let mut heard = Vec::new();
    for (i, call) in ParrotCall::ALL.into_iter().enumerate() {
        let mut e = resident(Body::Creature(Parrot));
        let mut scene = Nearby::default();
        let left = i % 2 == 0;
        e.at = [if left { -4. } else { 4. }, 0., 0.];
        assert_eq!(listen(&mut scene, &e, 1), None);
        e = e.with_parrot_pose(false, Some(left), Some(call));
        let (v, gain) = scene
            .sample(
                std::slice::from_ref(&e),
                5,
                [0.; 3],
                1.,
                &VillageView::default(),
            )
            .unwrap();
        assert_eq!(v.sound, Sound::Action(Imitate(i as u8)));
        assert_eq!(v.kind, Parrot);
        assert_eq!(gain, 0.75);
        assert_eq!(scene.pan < 0., left);
        assert!(scene.volley.is_empty());
        for t in [5, 6, 7, 11, 35] {
            assert_eq!(listen(&mut scene, &e, t), None);
        }
        let mut rejoin = Nearby::default();
        assert_eq!(listen(&mut rejoin, &e, 3), None);
        assert_eq!(listen(&mut rejoin, &e, 4), None);
        let sound = crate::audio::render(Tone {
            cue: Cue::Positioned(Voice { seed: 23, ..v }, scene.pan),
            gain,
            variant: 0,
        });
        assert!(sound.len() > 2400 && sound.len() < 48_000, "{call:?}");
        assert!(sound.iter().all(|s| s.is_finite() && s.abs() < 0.52));
        // Preserve the soft lead of a rising call. Require both an audible
        // onset within 50 ms and a full voice within the first 150 ms.
        assert!(sound.iter().take(1200).any(|s| s.abs() > 0.004), "{call:?}");
        assert!(sound.iter().take(3600).any(|s| s.abs() > 0.026), "{call:?}");
        if !heard.contains(&sound) {
            heard.push(sound);
        }
    }
    assert_eq!(heard.len(), 41);
}

#[test]
fn a_held_imitation_never_swallows_damage_or_reappears_after_it() {
    let mut e = resident(Body::Creature(Parrot));
    let mut scene = Nearby::default();
    assert!(listen(&mut scene, &e, 1).is_none());
    e = e.with_parrot_pose(false, None, Some(ParrotCall::Mob(Creeper)));
    e.health -= 1;
    assert_eq!(listen(&mut scene, &e, 2).unwrap().sound, Sound::Hurt);
    assert!(listen(&mut scene, &e, 3).is_none());
    e = e.with_parrot_pose(false, None, None);
    assert!(listen(&mut scene, &e, 6).is_none());
    e = e.with_parrot_pose(false, None, Some(ParrotCall::Mob(Creeper)));
    assert!(matches!(
        listen(&mut scene, &e, 8).unwrap().sound,
        Sound::Action(Imitate(_))
    ));
    e.at[0] = 17.;
    assert!(listen(&mut scene, &e, 9).is_none());
    e.at[0] = 0.;
    assert!(listen(&mut scene, &e, 10).is_none());
}

#[test]
fn a_carried_bird_never_walks_and_landing_discards_partial_wingbeats() {
    let mut scene = Nearby::default();
    let mut e = resident(Body::Creature(Parrot)).with_parrot_pose(false, Some(true), None);
    for t in 0..18 {
        e.at[0] += 0.12;
        assert_eq!(listen(&mut scene, &e, t), None);
    }
    e = e.with_parrot_pose(false, None, None).with_parrot_flight();
    for t in 18..=31 {
        e.at[0] += 0.12;
        let voice = listen(&mut scene, &e, t);
        assert_eq!(voice.map(|v| v.sound), (t == 28).then_some(Sound::Motion));
        if let Some(v) = voice {
            assert_ne!(v.seed >> 31, 0);
        }
    }
    e = e.with_parrot_pose(false, None, None);
    assert!(listen(&mut scene, &e, 32).is_none());
    for t in 33..=39 {
        e.at[0] += 0.1;
        let voice = listen(&mut scene, &e, t);
        assert_eq!(voice.map(|v| v.sound), (t == 39).then_some(Sound::Motion));
        if let Some(v) = voice {
            assert_eq!(v.seed >> 31, 0);
        }
    }
}

#[test]
fn a_meal_is_consumed_once_even_if_another_attempt_immediately_follows() {
    for kind in [Cat, Parrot] {
        let mut e = resident(Body::Creature(kind));
        let mut scene = Nearby::default();
        for (t, bite, event) in [
            (1, 0u8, false),
            (4, 2, true),
            (5, 3, false),
            (6, 1, true),
            (9, 4, false),
            (21, 1, false),
        ] {
            e = e.with_pet_meal(bite.checked_sub(1));
            assert_eq!(
                listen(&mut scene, &e, t).map(|v| v.sound),
                event.then_some(Sound::Action(Feed))
            );
        }
    }
}

#[test]
fn purrs_continue_across_the_settling_pose_and_stop_on_a_hiss() {
    let mut e = resident(Body::Creature(Cat)).with_companion_pose(true, false);
    let mut scene = Nearby::default();
    assert!(listen(&mut scene, &e, 1).is_none());
    e = e.with_feline_pose(FelinePose::Relax);
    assert_eq!(
        listen(&mut scene, &e, 2).unwrap().sound,
        Sound::Action(Purr)
    );
    e = e.with_feline_pose(FelinePose::Lying);
    for t in 3..36 {
        assert!(listen(&mut scene, &e, t).is_none());
    }
    assert_eq!(
        listen(&mut scene, &e, 36).unwrap().sound,
        Sound::Action(Purr)
    );
    e = e.with_feline_pose(FelinePose::Hiss);
    assert_eq!(
        listen(&mut scene, &e, 37).unwrap().sound,
        Sound::Action(Spit)
    );
    for t in 38..73 {
        assert!(listen(&mut scene, &e, t).is_none());
    }
}

#[test]
fn timing_and_voice_are_independent_of_the_coat() {
    for id in 0..256 {
        let domestic = perch::pause(Cat, id, 20, false);
        assert!(domestic >= 122);
        assert_eq!(perch::pause(Parrot, id, 20, false), domestic);
        assert_eq!(perch::pause(Ocelot, id, 20, false), domestic + 780);
    }
    let call = |young, coat, voice, bonded| {
        let mut e = resident(if young {
            Body::Young(Cat)
        } else {
            Body::Creature(Cat)
        });
        e.form = Form::breed(Cat, coat, voice);
        e = e.with_companion_pose(bonded, false);
        let seed = perch::inflection(Cat, &e, young, 731);
        render(
            Voice {
                kind: Cat,
                young,
                seed,
                sound: Sound::Idle,
            },
            1.,
        )
    };
    assert_eq!(call(true, 0, 0, true), call(true, 0, 1, true));
    assert_eq!(call(false, 0, 0, true), call(false, 5, 0, true));
    assert_ne!(call(false, 0, 0, true), call(false, 0, 1, true));
    assert_ne!(call(false, 0, 0, true), call(false, 0, 0, false));
}

#[test]
fn ambient_rest_period_depends_on_species_before_the_shared_retry_roll() {
    for id in [7, 29, 300] {
        let retry = perch::pause(Zombie, id, 42, false) - 80;
        assert!((2..=1001).contains(&retry));
        for (kind, ticks) in [
            (Allay, 80),
            (WanderingTrader, 80),
            (Cow, 120),
            (Hoglin, 120),
            (Shulker, 120),
            (ZombieNautilus, 120),
            (Guardian, 160),
            (ElderGuardian, 160),
            (Turtle, 200),
            (Horse, 400),
            (Mule, 400),
            (TraderLlama, 400),
            (CamelHusk, 400),
            (Ocelot, 900),
        ] {
            assert_eq!(perch::pause(kind, id, 42, false), ticks + retry, "{kind:?}");
        }
    }
}

#[test]
fn a_passenger_lengthens_the_next_ghast_pause_including_after_a_hit() {
    for mounted in [false, true] {
        let mut scene = Nearby::default();
        let mut e = resident(Body::Creature(HappyGhast));
        assert!(listen(&mut scene, &e, 1).is_none());
        scene.residents.get_mut(&e.id).unwrap().idle = 2;
        for tick in [2, 3] {
            if tick == 3 {
                e.health -= 1;
            }
            let (v, _) = scene
                .sample_with_riders(
                    std::slice::from_ref(&e),
                    tick,
                    [0.; 3],
                    1.,
                    &VillageView::default(),
                    |id| mounted && id == e.id,
                )
                .unwrap();
            assert_eq!(v.sound, if tick == 2 { Sound::Idle } else { Sound::Hurt });
            let elapsed = scene.residents[&e.id].idle - tick;
            let rest = perch::pause(HappyGhast, e.id, tick, false);
            assert_eq!(elapsed, rest + if mounted { 600 } else { 0 });
        }
    }
}

#[test]
fn a_hatchling_is_quiet_between_injuries() {
    let mut scene = Nearby::default();
    let mut e = resident(Body::Young(Turtle));
    assert!(listen(&mut scene, &e, 1).is_none());
    scene.residents.get_mut(&e.id).unwrap().idle = 2;
    assert!(listen(&mut scene, &e, 2).is_none());
    e.health -= 1;
    assert_eq!(listen(&mut scene, &e, 3).unwrap().sound, Sound::Hurt);
}
