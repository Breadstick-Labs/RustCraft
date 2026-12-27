use super::*;
use rustcraft_survival::fish::COLORS;

#[test]
fn young_trust_choices_match_the_projected_coats() -> Result<()> {
    let mut projected = HashSet::new();
    for actor in variants() {
        if let Actor::Mob(Mob::Creature {
            young: true, look, ..
        }) = actor
            && look.bonded()
        {
            let (life, _) = actor.at_origin(73, 0);
            let view = &life.entities[0];
            assert!(view.bonded() && matches!(view.body, Body::Young(_)));
            assert!(projected.insert(CreatureModel::of(view).unwrap()));
        }
    }
    // Follow the controls available to the browser and CLI, including
    // species with a single unnamed coat.
    for row in listing()["mobs"].as_array().unwrap() {
        let key = row["key"].as_str().unwrap();
        if row["young_bond"] != true {
            assert!(preview(key, "young bonded").is_err(), "{key}");
            continue;
        }
        assert!(row["young"] == true && row["bonded"] == true);
        let coats = row["variants"]
            .as_array()
            .filter(|_| row["adult_variants"] != true);
        for i in 0..coats.map_or(1, Vec::len) {
            let mut options = String::from("young bonded");
            if let Some(names) = coats {
                options.push_str(" variant ");
                options.push_str(names[i].as_str().unwrap());
            }
            let actor = preview(key, &options)?.actor;
            let (life, _) = actor.at_origin(73, 0);
            let model = CreatureModel::of(&life.entities[0]).unwrap();
            assert!(projected.remove(&model), "{key} {options}");
        }
    }
    assert!(
        projected.is_empty(),
        "{} unlisted young companion coats",
        projected.len()
    );
    Ok(())
}

#[test]
fn companions_share_pose_and_collar_between_the_bench_and_the_herd() -> Result<()> {
    let mut keys = HashSet::new();
    for kind in [Creature::Cat, Creature::Wolf] {
        for young in [false, true] {
            for &variant in kind.coats_at(young) {
                for pose in ["watch", "sit"] {
                    let mut palettes = [HashSet::new(), HashSet::new()];
                    for (n, color) in COLORS.iter().enumerate() {
                        let d = preview(
                            &format!("mob:{}", kind.symbol()),
                            &format!(
                                "variant {variant} bonded {pose} {} collar {} frame 20",
                                if young { "young" } else { "" },
                                color.replace(' ', "")
                            ),
                        )?;
                        let mut e = d.actor.at_origin(73, 0).0.entities.remove(0);
                        d.companion(&mut e);
                        d.exercise.unwrap().pose(20, &mut e);
                        assert!(e.bonded());
                        assert_eq!(e.collar_dye(), Some(15 - n as u8));
                        assert_eq!(e.seated(), pose == "sit");
                        assert_eq!(d.approach(9, young), 0.);
                        let key = CreatureModel::of(&e).unwrap();
                        assert!(
                            keys.insert(key),
                            "{kind:?} {variant} {pose} {color} {young}"
                        );
                        let angry =
                            CreatureModel::of(&e.clone().with_wolf_pose(false, None, true, false))
                                .unwrap();
                        assert_eq!(angry != key, kind == Creature::Wolf);
                        for (i, style) in [false, true].into_iter().enumerate() {
                            let mut mesh = vec![];
                            key.build(&mut mesh, [0.; 3], style);
                            let mesh = crate::avatars::rig::bake(key, style, &mesh);
                            if kind == Creature::Wolf {
                                let mut snap = vec![];
                                angry.build(&mut snap, [0.; 3], style);
                                let snap = crate::avatars::rig::bake(angry, style, &snap);
                                assert_eq!(mesh.len(), snap.len());
                                assert!(mesh.iter().zip(&snap).any(|(a, b)| a.uv != b.uv));
                                assert!(
                                    mesh.iter()
                                        .zip(&snap)
                                        .all(|(a, b)| (a.pos, a.motion) == (b.pos, b.motion))
                                );
                                assert_eq!(
                                    mesh.iter().any(|v| v.motion & 255 == 181),
                                    pose == "sit"
                                );
                            }
                            assert!(mesh.iter().any(|v| v.pos[1] == 0.));
                            assert!(
                                mesh.iter()
                                    .all(|v| v.pos[1] >= 0. && v.pos.iter().all(|x| x.is_finite()))
                            );
                            let mut hash = std::collections::hash_map::DefaultHasher::new();
                            use std::hash::Hasher;
                            hash.write(bytemuck::cast_slice(&mesh));
                            assert!(palettes[i].insert(hash.finish()), "{kind:?} {color}");
                        }
                    }
                }
            }
        }
    }
    let d = preview("mob:Parrot", "sit frame 20")?;
    let mut e = d.actor.at_origin(73, 0).0.entities.remove(0);
    let before = CreatureModel::of(&e);
    d.companion(&mut e);
    assert!(e.seated() && e.collar_dye().is_none());
    assert!(before != CreatureModel::of(&e));
    let mut v = vec![];
    CreatureModel::of(&e).unwrap().append(&mut v, [0.; 3]);
    assert!(v.iter().all(|v| !matches!(v.tile & 255, 102 | 103)));
    for (key, options) in [
        ("mob:Parrot", "sit collar White"),
        ("mob:Ocelot", "bonded sit"),
        ("mob:Fox", "bonded collar Blue"),
        ("mob:Wolf", "collar Red"),
        ("mob:Wolf", "sit walk"),
        ("mob:Cat", "sit collar Blue collar Lime"),
        ("mob:Cat", "sit collar Teal"),
        ("mob:Donkey", "bonded sit"),
        ("mob:Pig", "sit"),
    ] {
        assert!(preview(key, options).is_err(), "{key} {options}");
    }
    Ok(())
}

#[test]
fn couriers_and_cave_bats_replay_their_own_exercises_both_ways() -> Result<()> {
    for (name, key) in [("Allay", "deliver"), ("Allay", "dance"), ("Bat", "roost")] {
        let d = preview(&format!("mob:{name}"), key)?;
        let mut e = d.actor.at_origin(73, 0).0.entities.remove(0);
        for f in (0..80).chain((0..80).rev()) {
            d.exercise.unwrap().pose(f, &mut e);
            match key {
                "deliver" => assert_eq!(
                    e.allay(),
                    AllayPose {
                        holding: (10..68).contains(&f),
                        ..Default::default()
                    }
                ),
                "dance" => assert_eq!(
                    e.allay(),
                    AllayPose {
                        holding: true,
                        dancing: (10..65).contains(&f),
                        ..Default::default()
                    }
                ),
                _ => assert_eq!(e.form == Form::Hanging, (14..60).contains(&f)),
            }
            assert_eq!(d.approach(f, false), 0.);
        }
        let other = if name == "Allay" {
            "mob:Bat"
        } else {
            "mob:Allay"
        };
        assert!(preview(other, key).is_err());
    }
    Ok(())
}

#[test]
fn rehearsals_share_armor_and_postures_with_living_animals() -> Result<()> {
    for young in ["", "young"] {
        let d = preview("mob:Armadillo", &format!("{young} curl frame 105"))?;
        let mut e = d.actor.at_origin(73, 0).0.entities.remove(0);
        assert_eq!(d.frames(), 140);
        use form::Roll::*;
        for (f, roll, peeking) in [
            (0, Open, false),
            (10, Closing, false),
            (20, Closing, false),
            (21, Closed, false),
            (49, Closed, true),
            (57, Closed, false),
            (100, Closed, false),
            (101, Opening, false),
            (130, Opening, false),
            (131, Open, false),
            (50, Closed, true),
        ] {
            d.exercise.unwrap().pose(f, &mut e);
            assert_eq!(
                e.form.armor(),
                form::Armadillo {
                    roll,
                    peeking,
                    ..Default::default()
                }
            );
            assert_eq!(d.approach(f, false), 0.);
        }
        for action in ["beg", "shake", "bite"] {
            let d = preview("mob:Wolf", &format!("bonded {young} {action}"))?;
            let mut e = d.actor.at_origin(73, 0).0.entities.remove(0);
            for f in (0..d.frames()).rev() {
                d.exercise.unwrap().pose(f, &mut e);
                assert!(e.bonded());
                assert_eq!(e.wolf_angry(), action == "bite" && (10..58).contains(&f));
                if action == "bite" {
                    use rustcraft_survival::life::MobSignal::*;
                    assert_eq!(
                        e.mob_signal(),
                        match f {
                            22..=29 | 42..=49 => Strike(((f - 2) % 20) as u8),
                            10..=57 => Follow,
                            _ => Rest,
                        }
                    );
                }
                assert_eq!(e.wolf_begging(), action == "beg" && (8..62).contains(&f));
                assert_eq!(e.wolf_wet(), action == "shake" && f <= 50);
                assert_eq!(
                    e.wolf_shake(),
                    (action == "shake" && (10..=50).contains(&f)).then(|| (f - 10) as u8)
                );
            }
        }
    }
    for (grade, wear) in [("New", 0), ("Light", 4), ("Medium", 20), ("Heavy", 44)] {
        for pose in ["sit", "bonded watch", "bonded shake"] {
            let d = preview(
                "mob:Wolf",
                &format!("{pose} collar Blue scutes {grade} tint 04c0aa"),
            )?;
            let piece = d.scutes.unwrap();
            assert!(piece.valid());
            assert_eq!(piece.damage(), wear);
            assert_eq!(piece.wolf_tint(), Some([4, 192, 170]));
        }
    }
    for args in [
        "tint a0b0c0",
        "scutes New",
        "young sit scutes Heavy",
        "sit scutes Bad",
        "bonded scutes Medium scutes New",
        "curl",
    ] {
        assert!(preview("mob:Wolf", args).is_err(), "{args}");
    }
    assert!(preview("mob:Cat", "sit scutes New").is_err());
    assert!(preview("mob:Armadillo", "shake").is_err());
    Ok(())
}

#[test]
fn feline_rehearsals_scrub_in_both_directions_on_the_scene_clock() -> Result<()> {
    use rustcraft_survival::life::{FelinePose::*, MobSignal::*};
    for young in ["", "young"] {
        for key in ["mob:Cat", "mob:Ocelot"] {
            let mut display = preview(key, &format!("{young} pounce"))?;
            let mut e = display.actor.at_origin(73, 0).0.entities.remove(0);
            for f in (0..display.frames()).rev() {
                display.frame = f;
                display.exercise.unwrap().pose(f, &mut e);
                let (pose, signal, step) = match f {
                    4..=17 => (Stalk, Follow, 0.071),
                    18..=27 => (Sprint, Follow, 0.211),
                    28..=35 | 48..=55 => (Idle, Strike(((f - 28) % 20) as u8), 0.),
                    36..=47 => (Idle, Follow, 0.),
                    _ => (Idle, Rest, 0.),
                };
                assert_eq!((e.feline_pose(), e.mob_signal()), (pose, signal));
                assert_eq!(display.approach(1, !young.is_empty()), step);
            }
        }
        for action in ["nap", "hiss"] {
            assert!(preview("mob:Ocelot", action).is_err());
            let d = preview("mob:Cat", &format!("{young} {action}"))?;
            let mut e = d.actor.at_origin(73, 0).0.entities.remove(0);
            for f in 0..d.frames() {
                d.exercise.unwrap().pose(f, &mut e);
                assert_eq!(
                    e.feline_pose(),
                    match (action, f) {
                        ("nap", 6..=21) => Relax,
                        ("nap", 22..=65) => Lying,
                        ("hiss", 14..=21) => Hiss,
                        _ => Idle,
                    }
                );
                assert_eq!(e.mob_signal(), Rest);
                assert_eq!(e.bonded(), action == "nap");
                assert!(!e.seated());
                assert_eq!(d.approach(f, !young.is_empty()), 0.);
            }
        }
    }
    Ok(())
}

#[test]
fn parrot_flight_dance_and_calls_use_the_five_live_coats() -> Result<()> {
    use rustcraft_survival::life::ParrotCall::Mob;
    for &coat in Creature::Parrot.coats_at(false) {
        for exercise in ["flight", "dance", "mimic"] {
            let d = preview("mob:Parrot", &format!("variant {coat} {exercise} frame 18"))?;
            for f in [
                0, 7, 8, 10, 11, 12, 18, 19, 20, 45, 46, 53, 54, 61, 62, 64, 65, 79,
            ] {
                let mut e = d.actor.at_origin(15, 0).0.entities.remove(0);
                let before = e.form;
                d.exercise.unwrap().pose(f, &mut e);
                assert_eq!(e.form, before);
                assert_eq!(
                    e.parrot_flying(),
                    exercise == "flight" && (8..62).contains(&f)
                );
                assert_eq!(
                    e.parrot_dancing(),
                    exercise == "dance" && (10..65).contains(&f)
                );
                assert_eq!(e.parrot_shoulder(), (exercise == "mimic").then_some(true));
                assert_eq!(
                    e.parrot_imitation(),
                    match (exercise, f) {
                        ("mimic", 12..=19) => Some(Mob(Creature::Skeleton)),
                        ("mimic", 46..=53) => Some(Mob(Creature::Creeper)),
                        _ => None,
                    }
                );
                if f != 18 {
                    continue;
                }
                for style in [false, true] {
                    let mut mesh = Vec::new();
                    CreatureModel::of(&e)
                        .unwrap()
                        .append_with_style(&mut mesh, [0.; 3], style);
                    let joints: HashSet<_> = mesh.iter().map(|v| v.tile & 255).collect();
                    assert_eq!(joints, (193..=201).collect());
                    assert!(mesh.iter().any(|v| v.pos[1] == 0.));
                    assert!(mesh.iter().all(|v| (0.0..=0.901).contains(&v.pos[1])));
                }
            }
        }
    }
    for (key, options) in [
        ("mob:Allay", "mimic"),
        ("mob:Cat", "dance"),
        ("mob:Parrot", "flight sit"),
        ("mob:Bat", "flight"),
    ] {
        assert!(preview(key, options).is_err());
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn parrot_flight_stays_inside_the_studio_frame() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state.clone(), &Art::default());
    let output = export::Readback::new(&state, [384, 288]);
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        for coat in Creature::Parrot.coats_at(false) {
            for bonded in ["", "bonded"] {
                for angle in ["iso", "side"] {
                    let mut show = preview(
                        "mob:Parrot",
                        &format!("variant {coat} {bonded} flight {angle}"),
                    )?;
                    for frame in 0..show.frames() {
                        show.frame = frame;
                        let model = show.stage(&mut stage);
                        let image =
                            output.scene(&state, |target| model.draw(&mut stage, target, show))?;
                        if *coat == "Green"
                            && bonded == "bonded"
                            && [0, 28, 79].contains(&frame)
                            && let Some(dir) = std::env::var_os("RUSTCRAFT_ACTOR_SCREENSHOTS")
                        {
                            image.save(
                                std::path::Path::new(&dir)
                                    .join(format!("parrot-{look:?}-{angle}-{frame}.png")),
                            )?;
                        }
                        let bg = image[(0, 0)];
                        let mut visible = 0;
                        for (x, y, pixel) in image.enumerate_pixels() {
                            if *pixel != bg {
                                assert!(
                                    x > 0
                                        && y > 0
                                        && x + 1 < image.width()
                                        && y + 1 < image.height(),
                                    "{look:?} {coat} {bonded} {angle} frame {frame} clipped at {x},{y}"
                                );
                                visible += 1;
                            }
                        }
                        assert!(
                            visible > 100,
                            "{look:?} {coat} {bonded} {angle} frame {frame} missing"
                        );
                    }
                }
            }
        }
    }
    Ok(())
}
