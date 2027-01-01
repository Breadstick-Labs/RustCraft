use super::*;

const FORMS: [(&str, &str, &str, f32, f32); 4] = [
    ("HappyGhast", "Ghastling", "hover", 4., 0.95),
    ("Frog", "Tadpole", "walk", 0.5, 0.3),
    ("Turtle", "Hatchling", "walk", 0.4, 0.12),
    ("Sniffer", "Snifflet", "walk", 1.75, 0.875),
];

#[test]
fn the_tadpole_shows_its_fin_without_overriding_the_chosen_camera() -> Result<()> {
    let key = "mob:Frog";
    let mut frog = preview(key, "")?;
    let adult = frog.actor;
    let tadpole = preview(key, "young swim frame 5")?;
    let view = |d: Display| (d.yaw, d.pitch, d.parallel);
    assert_ne!(view(frog), view(tadpole));
    assert_eq!(view(tadpole), view(Display::new(tadpole.actor)));
    frog.set_actor(tadpole.actor);
    assert_eq!(view(frog), view(tadpole));
    frog.set_actor(adult);
    assert_eq!(view(frog), view(Display::new(adult)));

    for angle in ["front", "iso", "side", "back"] {
        let chosen = preview(key, angle)?;
        assert_eq!(view(preview(key, &format!("young {angle}"))?), view(chosen));
    }
    frog.yaw += 0.25;
    let chosen = view(frog);
    frog.set_actor(tadpole.actor);
    assert_eq!(view(frog), chosen);
    Ok(())
}

#[test]
fn harness_colors_use_one_hover_joint_and_lower_the_goggles_only_on_adults() -> Result<()> {
    use rustcraft_survival::life::horses::Appearance;
    let key = "mob:HappyGhast";
    for invalid in [
        "goggles",
        "harness 16",
        "harness 2 young",
        "young harness 2",
        "harness 2 harness 4",
        "harness 2 goggles goggles",
        "harness 3 tint ffffff",
        "saddle",
        "chest",
        "carpet 2",
        "armor Gold",
    ] {
        assert!(preview(key, invalid).is_err(), "{invalid}");
    }
    for other in ["mob:Horse", "mob:Llama", "mob:Ghast", "mob:Strider"] {
        assert!(preview(other, "harness 1").is_err());
    }
    let kind = Creature::HappyGhast;
    let mut keys = HashSet::new();
    for color in 0..16 {
        for (ridden, pose) in [(false, ""), (true, "goggles")] {
            let d = preview(key, &format!("harness {color} {pose}"))?;
            assert_eq!(d.gear.harness(), Some(color));
            assert_eq!(d.goggles, ridden);
            let look = Appearance {
                id: 1,
                tame: true,
                tack: d.gear,
                cargo_slots: 0,
                max_health: 20,
                grazing: false,
                airborne: false,
                charge: 0,
                rider: d.goggles.then_some(0),
                jockey: None,
            };
            let parts = CreatureModel::tack(kind, &look).collect::<Vec<_>>();
            assert_eq!(parts.len(), 1);
            let part = parts[0];
            assert!(keys.insert(part));
            assert_eq!(part.attachment_layer(), Some(0));
            {
                let mut v = Vec::new();
                part.append(&mut v, [0.; 3]);
                assert!(!v.is_empty());
                assert!(
                    v.iter()
                        .all(|p| p.tile == 52 && (1.0..4.2).contains(&p.pos[1]))
                );
                // Each outside face must span the belt-to-crown gap.
                for x in [-23., 23.] {
                    for z in [-32.5, 32.5] {
                        assert!(
                            v.as_chunks::<3>().0.iter().any(|face| {
                                face.iter().all(|p| {
                                    p.pos[2] * 16. == z && (p.pos[0] * 16. - x).abs() <= 3.5
                                }) && face.iter().any(|p| p.pos[1] * 16. <= 58.)
                                    && face.iter().any(|p| p.pos[1] * 16. >= 62.5)
                            }),
                            "unattached strap at ({x}, {z})"
                        );
                    }
                }
                let lens = v
                    .iter()
                    .filter(|p| p.pos[2] < -2.3)
                    .map(|p| p.pos[1])
                    .fold(f32::INFINITY, f32::min);
                assert!(lens.is_finite());
                assert_eq!(lens < 3., ridden);
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn harness_goggles_and_tints_remain_distinct() -> Result<()> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    let mut distinct = HashSet::new();
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        for angle in ["front", "side"] {
            for gear in ["", "harness 1", "harness 1 goggles", "harness 9 goggles"] {
                let show = preview("mob:HappyGhast", &format!("{angle} {gear} hover frame 7"))?;
                let image = show.image(&mut stage)?;
                let mut hash = DefaultHasher::new();
                image.as_raw().hash(&mut hash);
                assert!(distinct.insert(hash.finish()), "{look:?} {angle} {gear}");
                let (w, h) = image.dimensions();
                for (x, y, px) in image.enumerate_pixels() {
                    if *px != image[(0, 0)] {
                        assert!(
                            x > 0 && y > 0 && x + 1 < w && y + 1 < h,
                            "clipped {look:?} {angle} {gear}"
                        );
                    }
                }
                if let Some(dir) = std::env::var_os("RUSTCRAFT_ACTOR_SCREENSHOTS") {
                    image.save(
                        Path::new(&dir).join(format!("HappyGhast-{look:?}-{angle}-{gear}.png")),
                    )?;
                }
            }
        }
    }
    Ok(())
}

#[test]
fn hatchlings_resolve_the_right_body_and_motion_at_each_age() -> Result<()> {
    let catalog = listing();
    let mut keys = HashSet::new();
    for (name, offspring, gait, adult, child) in FORMS {
        let row = catalog["mobs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["name"] == name)
            .unwrap();
        assert_eq!(row["young_name"], offspring);
        let key = format!("mob:{name}");
        for (age, height) in [("", adult), ("young", child)] {
            let young = !age.is_empty();
            let motion = if young && name == "Frog" {
                "swim"
            } else {
                gait
            };
            let show = preview(&key, &format!("{motion} {age} frame 5"))?;
            assert!(show.fixed_angle());
            let (life, _) = show.actor.at_origin(73, 5);
            let entity = &life.entities[0];
            assert_eq!(matches!(entity.body, Body::Young(_)), young);
            let model = CreatureModel::of(entity).unwrap();
            assert!(keys.insert(model));
            {
                let mut classic = Vec::new();
                model.append(&mut classic, [0.; 3]);
                let body = &classic;
                let mut low = f32::INFINITY;
                let mut high = f32::NEG_INFINITY;
                for v in body {
                    low = low.min(v.pos[1]);
                    high = high.max(v.pos[1]);
                }
                assert!(low >= 0. && low < 0.1 * height, "{age} {name} bottom {low}");
                assert!(
                    (0.8 * height..=1.03 * height).contains(&high),
                    "{age} {name} top {high}"
                );
                let expected: &[u32] = match (name, young) {
                    ("HappyGhast", _) => &[52, 53],
                    ("Frog", true) => &[40, 41],
                    ("Frog", false) => &[59, 60, 61],
                    ("Turtle", _) => &[54, 55],
                    ("Sniffer", _) => &[56, 57, 58],
                    _ => unreachable!(),
                };
                for id in expected {
                    assert!(body.iter().any(|v| v.tile & 255 == *id));
                }
            }
        }
    }
    assert_eq!(keys.len(), 8);
    assert!(preview("mob:Frog", "young walk").is_err());
    assert!(preview("mob:Frog", "swim").is_err());
    assert!(preview("mob:HappyGhast", "nectar").is_err());
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn hatchlings_keep_their_silhouette_and_replay_their_motion() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state.clone(), &Art::default());
    let output = export::Readback::new(&state, [512, 384]);
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        for (name, offspring, gait, _, _) in FORMS {
            for age in ["", "young"] {
                let label = if age.is_empty() { name } else { offspring };
                let motion = if label == "Tadpole" { "swim" } else { gait };
                let mut render = |options: &str| -> Result<image::RgbaImage> {
                    let show =
                        preview(&format!("mob:{name}"), &format!("{age} {motion} {options}"))?;
                    let model = show.stage(&mut stage);
                    let image =
                        output.scene(&state, |target| model.draw(&mut stage, target, show))?;
                    if let Some(dir) = std::env::var_os("RUSTCRAFT_ACTOR_SCREENSHOTS") {
                        image.save(
                            Path::new(&dir).join(format!("{look:?}-{label}-{options}.png")),
                        )?;
                    }
                    if !options.contains("field") {
                        let bg = image[(0, 0)];
                        let mut visible = 0;
                        for (x, y, p) in image.enumerate_pixels() {
                            if *p != bg {
                                assert!(
                                    x > 0
                                        && y > 0
                                        && x + 1 < image.width()
                                        && y + 1 < image.height(),
                                    "clipped {label} {options}"
                                );
                                visible += 1;
                            }
                        }
                        assert!(visible > 150, "missing {label} {options}");
                    }
                    Ok(image)
                };
                let first = render("frame 0")?;
                for option in ["front", "side", "back", "iso", "field frame 5"] {
                    render(option)?;
                }
                for frame in [3, 5, 13] {
                    assert!(first != render(&format!("frame {frame}"))?, "still {label}");
                }
                assert!(first == render("frame 0")?, "unstable {label}");
            }
        }
    }
    Ok(())
}
