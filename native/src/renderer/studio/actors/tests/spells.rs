use super::*;
use rustcraft_survival::life::{Body, MobSignal, ShotKind};

#[test]
fn spell_previews_have_reversible_clocks_and_share_the_authority_pose() -> Result<()> {
    for (name, period, start, release) in [
        ("Guardian", 100, 10, 90),
        ("ElderGuardian", 80, 10, 70),
        ("Warden", 102, 0, 35),
        ("Evoker", 100, 1, 19),
        ("Illusioner", 80, 1, 19),
        ("Wither", 40, 0, 20),
    ] {
        let key = format!("mob:{name}");
        let d = preview(&key, &format!("cast frame {release}"))?;
        assert!(d.fixed_angle());
        assert_eq!(d.frames(), period);
        assert!(preview(&key, &format!("cast frame {period}")).is_err());
        for opt in ["young cast", "cast cast", "cast walk", "cast shoot"] {
            assert!(preview(&key, opt).is_err(), "{name} {opt}");
        }
        let action = d.attack.unwrap();
        for frame in (0..period * 2).rev() {
            let f = frame % period;
            let (mut life, _) = d.actor.at_origin(73, f);
            action.enact(d.actor, frame, &mut life);
            let e = &life.entities[0];
            let pose = e.mob_signal();
            assert_eq!(pose == MobSignal::Strike(0), f == release);
            assert_eq!(
                pose == MobSignal::Draw(0),
                (start..release).contains(&f) && (f - start) * 20 < release - start
            );
            assert_eq!(
                e.beam_line().is_some(),
                matches!(name, "Guardian" | "ElderGuardian" | "Warden")
                    && (start..release + 8).contains(&f)
            );
            let mut seen = HashSet::new();
            for shot in &life.entities[1..] {
                assert!(seen.insert(shot.id));
                assert!(shot.at.into_iter().all(f32::is_finite));
                assert_ne!(shot.id, e.id);
                assert!(matches!(
                    (&shot.body, name),
                    (
                        Body::Shot {
                            kind: ShotKind::Skull,
                            ..
                        },
                        "Wither"
                    ) | (
                        Body::Shot {
                            kind: ShotKind::Fangs,
                            ..
                        },
                        "Evoker"
                    )
                ));
            }
            if name == "Evoker" {
                let inner = usize::from((19..41).contains(&f)) * 5;
                let outer = usize::from((22..44).contains(&f)) * 8;
                assert_eq!(seen.len(), inner + outer);
                if f == 27 {
                    assert_eq!(life.entities[1].projectile_sample().unwrap().1, 8);
                    assert_eq!(life.entities[6].projectile_sample().unwrap().1, 5);
                }
            }
        }
    }
    assert!(preview("mob:Pig", "cast").is_err());
    Ok(())
}

#[test]
fn fang_view_shows_one_above_ground_bite() -> Result<()> {
    let key = "projectile:Fangs";
    assert!(preview(key, "frame 22").is_err());
    for frame in 0..22 {
        let d = preview(key, &format!("frame {frame}"))?;
        assert_eq!(d.frames(), 22);
        assert!(d.fixed_angle());
        let (life, _) = d.actor.at_origin(12, frame);
        let trap = &life.entities[0];
        assert_eq!(trap.at, [0.; 3]);
        assert_eq!(trap.projectile_sample(), Some(([0.; 3], frame)));
    }
    Ok(())
}

#[test]
fn illusioner_spell_does_not_nock_or_release_an_arrow() -> Result<()> {
    let key = "mob:Illusioner";
    for command in ["left shoot", "shoot", "cast", "cast left"] {
        let mut d = preview(key, command)?;
        for f in 0..d.frames() {
            d.frame = f;
            let (mut life, _) = d.actor.at_origin(73, f);
            if let Some(a) = d.attack {
                a.enact(d.actor, f, &mut life);
                assert_eq!(life.entities.len(), 1);
                assert_eq!(life.entities[0].spell().is_some(), (1..27).contains(&f));
            } else {
                d.archery(&mut life, Vec3::ZERO);
                assert!(life.entities[0].spell().is_none());
                if f % 40 == 30 {
                    assert!((life.entities[1].at[1] - 1.5575).abs() < 1e-5);
                }
            }
        }
    }
    Ok(())
}
