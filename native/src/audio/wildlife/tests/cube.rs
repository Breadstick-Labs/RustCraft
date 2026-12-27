use super::super::cube::Contact::{self, *};
use super::*;
use rustcraft_survival::life::{CubePulse, MobSignal};

#[test]
fn one_edge_per_hop_survives_gaps_without_replaying_warps_or_old_impulses() {
    for kind in [Slime, MagmaCube, SulfurCube] {
        for delay in 0..=2 {
            let mut scene = Nearby::default();
            let mut e = resident(Body::Creature(kind));
            let take = |s: &mut Nearby, e: &ActorView, tick| listen(s, e, tick).map(|v| v.sound);
            assert_eq!(take(&mut scene, &e, 0), None);
            for (t, lift) in [0.24, 0.32, 0.42, 1.2].into_iter().enumerate() {
                e.at[1] += lift;
                assert_eq!(take(&mut scene, &e, 1 + t as u64), None);
            }
            let d = u64::from(delay);
            for (at, expected) in [(5, Jump), (16, Land)] {
                assert_eq!(take(&mut scene, &e, at - 1), None);
                let edge = |n| {
                    e.clone().with_cube_pulse(if expected == Jump {
                        CubePulse::Jump(n)
                    } else {
                        CubePulse::Land(n)
                    })
                };
                assert_eq!(
                    take(&mut scene, &edge(delay), at + d),
                    Some(Sound::Contact(expected))
                );
                assert_eq!(take(&mut scene, &edge(delay), at + d), None);
                assert_eq!(take(&mut Nearby::default(), &edge(delay), at + d), None);
                if delay < 2 {
                    assert_eq!(take(&mut scene, &edge(delay + 1), at + d + 1), None);
                }
            }
        }
    }
}

#[test]
fn physical_contact_and_cargo_use_the_observed_side_and_countdown_once() {
    let mut scene = Nearby::default();
    let mut e = resident(Body::Creature(SulfurCube));
    e.at[0] = 4.;
    let mut step = |e: &ActorView, tick| {
        let out = listen(&mut scene, e, tick);
        if out.is_some() {
            assert_eq!(scene.pan > 0., e.at[0] > 0.);
        }
        out.map(|v| v.sound)
    };
    assert!(step(&e, 0).is_none());
    e.form = Form::Sulfur(rustcraft_survival::life::Swallowed::Wood);
    assert_eq!(step(&e, 1), Some(Sound::Contact(Swallow)));
    e.at[0] = -4.;
    assert_eq!(step(&e, 2), None);
    let landing = |age| e.clone().with_cube_pulse(CubePulse::Land(age));
    assert_eq!(step(&landing(0), 5), Some(Sound::Contact(Bounce)));
    assert_eq!(step(&landing(1), 6), None);
    e.form = Form::Natural;
    assert_eq!(step(&e, 7), Some(Sound::Contact(Expel)));
    e.form = Form::Sulfur(rustcraft_survival::life::Swallowed::Tnt);
    let burning = |n| e.clone().with_mob_pose(MobSignal::Fuse(n), 0., 0., false);
    assert_eq!(step(&e, 10), Some(Sound::Contact(Swallow)));
    assert_eq!(step(&burning(1), 11), Some(Sound::Hiss));
    for t in 12..=33 {
        assert_eq!(step(&burning((t - 10) as u8), t), None);
    }
    assert_eq!(step(&burning(29), 130), None);
}

#[test]
fn larger_springs_carry_further_above_the_floor_without_clipping() {
    for kind in [Slime, MagmaCube, SulfurCube] {
        for n in [1, 2, 3, 4] {
            let young = n == 1;
            let mut e = resident(if young {
                Body::Young(kind)
            } else {
                Body::Creature(kind)
            });
            if !e.set_cube_size(n) && !(kind == SulfurCube && n <= 2) {
                continue;
            }
            let mut scene = Nearby::default();
            assert!(listen(&mut scene, &e, 1).is_none());
            e = e.with_cube_pulse(CubePulse::Jump(0));
            let (v, gain) = scene
                .sample(&[e], 2, [0.; 3], 1., &VillageView::default())
                .unwrap();
            assert_eq!(gain, 0.4 * f32::from(n));
            assert_eq!(v.sound, Sound::Contact(Contact::Jump));
            let mut effects = vec![v.sound, Sound::Contact(Land), Sound::Hurt, Sound::Lost];
            if kind == SulfurCube && !young {
                effects.extend([
                    Sound::Hiss,
                    Sound::Contact(Bounce),
                    Sound::Contact(Swallow),
                    Sound::Contact(Expel),
                ]);
            }
            for sound in effects {
                let v = Voice { sound, ..v };
                let samples = render(v, gain);
                assert!(samples.len() <= 48000);
                assert!(samples.iter().all(|s| s.is_finite() && s.abs() < 0.82));
                assert!(
                    samples.iter().take(3600).any(|s| s.abs() > 0.012),
                    "{kind:?} {n} {sound:?}"
                );
                assert_eq!(samples[0], 0.);
                assert_eq!(samples.last(), Some(&0.));
            }
        }
    }
}
