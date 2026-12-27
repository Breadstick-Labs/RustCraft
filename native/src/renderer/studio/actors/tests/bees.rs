use super::*;
#[test]
fn apiary_studio_quotes_each_age_appearance_and_held_hover_phase() -> Result<()> {
    let list = listing();
    let row = list["mobs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == "Bee")
        .unwrap();
    assert_eq!(row["young"], true);
    assert_eq!(row["walk"], false);
    assert_eq!(row["hover"], true);
    assert_eq!(row["appearances"].as_array().unwrap().len(), 5);
    let mut keys = HashSet::new();
    for young in [false, true] {
        let form = if young { "young" } else { "" };
        for display in [
            "",
            "nectar",
            "angry",
            "nectar angry",
            "spent",
            "nectar spent",
        ] {
            let options = format!("{display} {form} hover frame 19");
            let show = preview("mob:Bee", &options)?;
            assert_eq!(show.pose_tick(40), 59);
            assert!(show.fixed_angle());
            let (life, _) = show.actor.at_origin(19, show.frame);
            let e = &life.entities[0];
            assert_eq!(
                e.form,
                Form::Bee(form::Bee {
                    nectar: display.contains("nectar"),
                    angry: display.contains("angry"),
                    spent: display.contains("spent"),
                    foraging: false,
                })
            );
            assert!(e.bee());
            assert_eq!(matches!(e.body, Body::Young(_)), young);
            assert!(keys.insert(CreatureModel::of(e).unwrap()));
            let snippet = show.actor.snippet();
            let spec = snippet
                .lines()
                .next()
                .unwrap()
                .split_once(" fern ")
                .unwrap()
                .1;
            assert_eq!(Actor::Mob(Mob::parse(spec, young)?), show.actor);
        }
    }
    assert_eq!(keys.len(), 12);
    for options in [
        "nectar nectar",
        "spent angry",
        "angry spent",
        "swim",
        "walk",
        "dim",
        "hover hover",
    ] {
        assert!(preview("mob:Bee", options).is_err(), "{options}");
    }
    assert_eq!(preview("mob:Bee", "frame 19")?.pose_tick(40), 40);
    assert_eq!(preview("mob:GlowSquid", "swim frame 19")?.pose_tick(40), 59);
    assert_eq!(preview("mob:Sheep", "walk frame 19")?.pose_tick(40), 40);
    assert!(preview("mob:Pig", "hover").is_err());
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn apiary_face_wings_nectar_and_stinger_stay_visible_through_scrubs() -> Result<()> {
    use crate::renderer::studio::tests::apiary::{capture, samples};
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state.clone(), &Art::default());
    let output = export::Readback::new(&state, [384, 288]);
    for (look, art) in samples() {
        stage.gpu.apply_art(&stage.state.queue, &art);
        let mut render = |show: Display| {
            let model = show.stage(&mut stage);
            output.scene(&state, |target| model.draw(&mut stage, target, show))
        };
        for (age, form) in [("adult", ""), ("young", "young")] {
            let mut masks = Vec::new();
            for (state, condition) in [
                "",
                "nectar",
                "angry",
                "nectar angry",
                "spent",
                "nectar spent",
            ]
            .into_iter()
            .enumerate()
            {
                let mut poses = Vec::new();
                for angle in ["front", "side", "back", "iso"] {
                    let show = preview(
                        "mob:Bee",
                        &format!("{form} {condition} {angle} hover frame 19"),
                    )?;
                    let image = render(show)?;
                    let bg = image[(0, 0)];
                    let (w, h) = image.dimensions();
                    let mut visible = 0;
                    for (x, y, p) in image.enumerate_pixels() {
                        if *p != bg {
                            assert!(
                                x > 0 && y > 0 && x + 1 < w && y + 1 < h,
                                "{look} {age} {state} {angle} clipped"
                            );
                            visible += 1;
                        }
                    }
                    assert!(visible > 750);
                    capture(&format!("{look}-{age}-{state}-{angle}"), &image)?;
                    poses.push(image);
                }
                assert!(!masks.contains(&poses), "{look} {age} {state} repeated");
                masks.push(poses);
            }
            let mut hover = preview("mob:Bee", &format!("{form} hover"))?;
            let first = render(hover)?;
            for frame in [0, 1, 2, 3, 7, 11, 19] {
                hover.frame = frame;
                let pic = render(hover)?;
                if frame == 1 {
                    assert!(pic != first);
                }
                capture(&format!("{look}-{age}-hover-{frame}"), &pic)?;
            }
            let field = preview("mob:Bee", &format!("{form} nectar hover field frame 19"))?;
            let in_field = render(field)?;
            capture(&format!("{look}-{age}-field"), &in_field)?;
            hover.frame = 0;
            assert!(first == render(hover)?);
        }
    }
    Ok(())
}
