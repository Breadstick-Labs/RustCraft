use super::*;

const FORMS: [(&str, &str, &str, f32, f32); 4] = [
    ("HappyGhast", "Ghastling", "hover", 4., 0.95),
    ("Frog", "Tadpole", "walk", 0.5, 0.3),
    ("Turtle", "Hatchling", "walk", 0.4, 0.12),
    ("Sniffer", "Snifflet", "walk", 1.75, 0.875),
];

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
            let mesh = |ornate| {
                let mut vertices = Vec::new();
                model.append_with_style(&mut vertices, [0.; 3], ornate);
                vertices
            };
            let classic = mesh(false);
            let story = mesh(true);
            assert!(story.len() > classic.len());
            for body in [&classic, &story] {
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
fn hatchlings_keep_their_silhouette_and_replay_their_motion_in_both_looks() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state.clone(), &Art::default());
    let output = export::Readback::new(&state, [512, 384]);
    let mut classic = Vec::new();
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
                if look == Look::Classic {
                    classic.push(first.clone());
                } else {
                    assert!(!classic.contains(&first), "unchanged {label}");
                }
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
