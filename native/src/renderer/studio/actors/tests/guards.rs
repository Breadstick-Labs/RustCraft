use super::*;
use rustcraft_survival::life::MobSignal;

#[test]
fn creaking_lights_at_first_sight_and_stays_awake_after_the_gaze_breaks() -> Result<()> {
    for options in ["", "walk", "watch"] {
        let display = preview("mob:Creaking", options)?;
        for frame in [79, 80, 8, 64, 7, 65, 88, 0] {
            let mut actor = display.actor.at_origin(13, frame).0.entities.remove(0);
            if let Some(exercise) = display.exercise {
                exercise.pose(frame, &mut actor);
            }
            let f = frame % 80;
            assert_eq!(actor.creaking_awake(), options != "watch" || f >= 8);
            assert_eq!(
                actor.creaking_frozen(),
                options == "watch" && (8..=64).contains(&f)
            );
        }
    }
    Ok(())
}

#[test]
fn watchman_shows_only_the_cracks_and_poppy_and_replays_ten_tick_lifts() -> Result<()> {
    for (stage, coat) in Creature::IronGolem.coats_at(false).iter().enumerate() {
        for exercise in ["lift", "offer"] {
            let d = preview("mob:IronGolem", &format!("variant {coat} {exercise}"))?;
            for f in (0..80).rev() {
                let mut e = d.actor.at_origin(13, 0).0.entities.remove(0);
                d.exercise.unwrap().pose(f, &mut e);
                let lifting = exercise == "lift" && matches!(f, 28..=37 | 48..=57);
                assert_eq!(matches!(e.mob_signal(), MobSignal::Strike(_)), lifting);
                if lifting {
                    assert_eq!(e.mob_signal(), MobSignal::Strike(((f - 28) % 20) as u8));
                }
                let bloom = exercise == "offer" && (10..65).contains(&f);
                let code = stage as u8 | (u8::from(bloom) << 2);
                let model = CreatureModel::of(&e).unwrap();
                assert!(model == CreatureModel::Adult(Creature::IronGolem, code));
                assert_eq!(e.offering_flower(), bloom);
                e.set_offering_flower(!bloom);
                assert_eq!(e.iron_cracks(), stage as u8);
                assert!(CreatureModel::of(&e) != Some(model));
                e.set_offering_flower(bloom);
                assert!(CreatureModel::of(&e) == Some(model));
                if matches!(f, 9 | 10 | 33 | 37 | 38 | 64 | 65) {
                    {
                        let mut mesh = vec![];
                        model.append(&mut mesh, [0.; 3]);
                        let ids: HashSet<_> = mesh.iter().map(|v| v.tile & 255).collect();
                        assert_eq!(ids, (202..=if bloom { 208 } else { 207 }).collect());
                        let max = mesh.iter().map(|v| v.pos[1]).fold(0., f32::max);
                        assert!((max - 2.7).abs() < 0.001);
                        assert!(mesh.iter().any(|v| v.pos[1] == 0.));
                    }
                }
            }
        }
    }
    for (key, options) in [
        ("mob:CopperGolem", "lift"),
        ("mob:IronGolem", "lift offer"),
        ("mob:IronGolem", "lift young"),
        ("mob:SnowGolem", "offer"),
    ] {
        assert!(preview(key, options).is_err());
    }
    Ok(())
}

#[test]
fn polar_bears_brace_for_two_swipes_without_changing_their_mesh() -> Result<()> {
    let d = preview("mob:PolarBear", "rear")?;
    for frame in (0..80).rev() {
        let mut e = d.actor.at_origin(13, 0).0.entities.remove(0);
        d.exercise.unwrap().pose(frame, &mut e);
        let rise = match frame {
            18..=23 => frame - 17,
            38..=43 => frame - 37,
            24..=27 | 44..=47 => 6,
            28..=33 => 33 - frame,
            48..=53 => 53 - frame,
            _ => 0,
        };
        assert_eq!(e.bear_stance(), rise as u8);
        assert_eq!(e.bear_warning(), (18..=23).contains(&frame));
        assert_eq!(
            matches!(e.mob_signal(), MobSignal::Strike(_)),
            matches!(frame,28..=35 | 48..=55)
        );
        assert!(CreatureModel::of(&e) == Some(CreatureModel::Adult(Creature::PolarBear, 0)));
    }
    for opt in ["watch", "young watch"] {
        let d = preview("mob:PolarBear", opt)?;
        let mut e = d.actor.at_origin(13, 0).0.entities.remove(0);
        d.exercise.unwrap().pose(22, &mut e);
        {
            let mut mesh = vec![];
            CreatureModel::of(&e).unwrap().append(&mut mesh, [0.; 3]);
            let ids: HashSet<_> = mesh.iter().map(|v| v.tile & 255).collect();
            assert_eq!(ids, (209..=215).collect());
            let height = mesh.iter().map(|v| v.pos[1]).fold(0., f32::max);
            assert!((height - if opt.contains("young") { 0.7 } else { 1.4 }).abs() < 0.02);
            assert!(mesh.iter().any(|v| v.pos[1] == 0.));
        }
    }
    assert!(preview("mob:PolarBear", "young rear").is_err());
    assert!(preview("mob:Panda", "rear").is_err());
    Ok(())
}

#[test]
fn goats_lower_the_whole_skull_and_keep_their_horns_during_the_jump() -> Result<()> {
    for option in ["ram", "leap", "young ram", "young leap"] {
        let d = preview("mob:Goat", option)?;
        let young = option.starts_with("young");
        let jump = option.ends_with("leap");
        for frame in (0..80).rev() {
            let mut e = d.actor.at_origin(13, 0).0.entities.remove(0);
            e.form = Form::breed(Creature::Goat, u8::from(!young), 1);
            d.exercise.unwrap().pose(frame, &mut e);
            let expected = match frame {
                10..=29 if !jump => MobSignal::Draw((frame - 10) as u8),
                30..=42 if !jump => MobSignal::Draw(20),
                43..=50 if !jump => MobSignal::Strike((frame - 43) as u8),
                _ => MobSignal::Rest,
            };
            assert_eq!(e.mob_signal(), expected);
            assert_eq!(e.goat_crouching(), jump && (8..=47).contains(&frame));
            assert_eq!(e.goat_airborne(), jump && (48..=62).contains(&frame));
            assert_eq!(e.form.voice(), 1);
            let mesh = if young {
                CreatureModel::Young(Creature::Goat, 0)
            } else {
                CreatureModel::Adult(Creature::Goat, 1)
            };
            assert!(CreatureModel::of(&e) == Some(mesh));
        }
    }
    assert!(preview("mob:Sheep", "leap").is_err());
    {
        for horns in 0..=3 {
            let mut mesh = vec![];
            CreatureModel::Adult(Creature::Goat, horns).append(&mut mesh, [0.; 3]);
            let ids: HashSet<_> = mesh.iter().map(|v| v.tile & 255).collect();
            assert_eq!(ids, (216..=221).collect());
            for (side, flag) in [(-1., 1), (1., 2)] {
                let horn = mesh.iter().any(|v| v.pos[0] * side > 0. && v.pos[1] > 1.36);
                assert_eq!(horn, horns == 0 || horns == flag);
            }
            assert!(mesh.iter().all(|v| v.pos[1] >= 0.));
        }
    }
    Ok(())
}

#[test]
fn young_goat_horn_variants_survive_studio_leaps_and_charges() -> Result<()> {
    for (horns, variant) in ["Both", "Left", "Right", "Hornless"]
        .into_iter()
        .enumerate()
    {
        for exercise in ["ram", "leap"] {
            let d = preview(
                "mob:Goat",
                &format!("young variant {variant} voice Screaming {exercise}"),
            )?;
            let mut e = d.actor.at_origin(13, 0).0.entities.remove(0);
            for frame in [0, 25, 36, 45, 55, 79, 0] {
                d.exercise.unwrap().pose(frame, &mut e);
                let model = CreatureModel::of(&e).unwrap();
                assert!(model == CreatureModel::Young(Creature::Goat, horns as u8));
                assert_eq!(
                    e.form,
                    Form::Goat {
                        horns: form::Horns::ALL[horns],
                        screaming: true
                    }
                );
                assert_eq!(e.goat_airborne(), exercise == "leap" && frame == 55);
                assert_eq!(
                    e.mob_signal() == MobSignal::Draw(20),
                    exercise == "ram" && frame == 36
                );
                {
                    let mut mesh = vec![];
                    model.append(&mut mesh, [0.; 3]);
                    // Only a horn extends above the kid's crown, on the head hinge.
                    for (side, single) in [(-1., 1), (1., 2)] {
                        let horn = mesh.iter().any(|v| {
                            v.tile & 255 == 217 && v.pos[0] * side > 0. && v.pos[1] > 39. / 64.
                        });
                        assert_eq!(
                            horn,
                            horns == 0 || horns == single,
                            "{variant} {exercise} {frame} side={side} "
                        );
                    }
                }
            }
        }
    }
    Ok(())
}
