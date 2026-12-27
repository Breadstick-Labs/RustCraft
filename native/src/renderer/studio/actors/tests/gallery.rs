use super::*;

#[test]
fn swim_control_matches_adult_preview_support() {
    let catalog = listing();
    let mut swimmers = HashSet::new();
    for row in catalog["mobs"].as_array().unwrap() {
        let key = row["key"].as_str().unwrap();
        let swims = row["swim"] == true;
        assert_eq!(swims, preview(key, "swim").is_ok(), "{key}");
        if swims {
            swimmers.insert(key);
        }
    }
    for key in ["mob:Cod", "mob:Squid", "mob:GlowSquid", "mob:Guardian"] {
        assert!(swimmers.contains(key), "{key}");
    }
    assert!(!swimmers.contains("mob:Frog"));
    assert!(preview("mob:Frog", "young swim").is_ok());
}

const GALLERY: [Creature; 9] = [
    Creature::Blaze,
    Creature::CaveSpider,
    Creature::Creeper,
    Creature::Enderman,
    Creature::Ghast,
    Creature::Silverfish,
    Creature::Skeleton,
    Creature::SnowGolem,
    Creature::Spider,
];

// The Zombie is a live child control. The three restricted subjects only have adult previews.
fn subjects() -> impl Iterator<Item = (Creature, bool)> {
    GALLERY
        .into_iter()
        .chain([Creature::Zombie])
        .map(|kind| (kind, true))
        .chain(
            [Creature::Giant, Creature::Illusioner, Creature::LanternMoth]
                .map(|kind| (kind, false)),
        )
}

fn pose(kind: Creature, young: bool, frame: u32) -> Result<Display> {
    let age = if young { "young" } else { "" };
    let motion = match kind {
        Creature::Ghast | Creature::Blaze | Creature::LanternMoth => "hover",
        _ => "walk",
    };
    preview(
        &format!("mob:{}", kind.symbol()),
        &format!("{age} {motion} frame {frame}"),
    )
}

#[test]
fn gallery_forms_stay_distinct_from_live_offspring_and_command_only_mobs() -> Result<()> {
    let catalog = listing();
    let mut models = HashSet::new();
    for (kind, has_preview) in subjects() {
        let row = catalog["mobs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["name"] == kind.symbol())
            .unwrap();
        assert_eq!(row["young"], has_preview, "{kind:?}");
        assert!(row.get("young_name").is_none());
        assert_eq!(kind.species().young.is_some(), kind == Creature::Zombie);
        if !has_preview {
            assert!(pose(kind, true, 0).is_err());
        }
        for young in [false, true].into_iter().take(1 + usize::from(has_preview)) {
            let show = pose(kind, young, 5)?;
            let (life, _) = show.actor.at_origin(73, 5);
            let entity = &life.entities[0];
            assert!(
                match entity.body {
                    Body::Young(k) => young && k == kind,
                    Body::Creature(k) => !young && k == kind,
                    _ => false,
                },
                "{kind:?} {young}"
            );
            let model = CreatureModel::of(entity).unwrap();
            assert!(models.insert(model), "{kind:?} {young}");
            for ornate in [false, true] {
                let mut vertices = Vec::new();
                model.append_with_style(&mut vertices, [0.; 3], ornate);
                assert!(!vertices.is_empty());
                assert!(vertices.iter().all(|v| v.pos.iter().all(|n| n.is_finite())));
            }
        }
    }
    let ghastling = preview("mob:HappyGhast", "young hover frame 5")?;
    let (life, _) = ghastling.actor.at_origin(73, 5);
    let child = &life.entities[0];
    assert!(matches!(child.body, Body::Young(Creature::HappyGhast)));
    assert!(!models.contains(&CreatureModel::of(child).unwrap()));
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn gallery_forms_move_in_both_looks_without_reusing_an_adult_frame() -> Result<()> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    let mut unique = HashSet::new();
    let mut failures = Vec::new();
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        for (kind, has_preview) in subjects() {
            for young in [false, true].into_iter().take(1 + usize::from(has_preview)) {
                for frame in [1, 7] {
                    let image = pose(kind, young, frame)?.image(&mut stage)?;
                    let mut hash = DefaultHasher::new();
                    image.as_raw().hash(&mut hash);
                    let duplicate = !unique.insert(hash.finish());
                    let mut clipped = false;
                    let background = image[(0, 0)];
                    let (w, h) = image.dimensions();
                    let mut visible = 0;
                    for (x, y, px) in image.enumerate_pixels() {
                        if *px != background {
                            visible += 1;
                            clipped |= x == 0 || y == 0 || x + 1 == w || y + 1 == h;
                        }
                    }
                    if duplicate || clipped || visible <= 100 {
                        failures.push(format!("{look:?} {kind:?} {young} {frame}: {visible} pixels, duplicate {duplicate}, clipped {clipped}"));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn pig_voices_preserve_each_coat_and_walking_pose_in_both_looks() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    let mut poses = HashSet::new();
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        for coat in ["Temperate", "Warm", "Cold"] {
            for frame in [1, 7] {
                let mut original = None;
                for voice in ["Classic", "Big", "Mini"] {
                    let show = preview(
                        "mob:Pig",
                        &format!("variant {coat} voice {voice} walk frame {frame}"),
                    )?;
                    let (life, _) = show.actor.at_origin(73, frame);
                    let form = life.entities[0].form;
                    assert_eq!(Creature::Pig.coats()[usize::from(form.coat())], coat);
                    assert_eq!(Creature::Pig.voices()[usize::from(form.voice())], voice);
                    let image = show.image(&mut stage)?;
                    if let Some(expected) = &original {
                        assert!(expected == &image, "{look:?} {coat} {voice} frame {frame}");
                    } else {
                        original = Some(image);
                    }
                }
                assert!(
                    poses.insert(original.unwrap().into_raw()),
                    "{look:?} {coat} frame {frame}"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn crawler_steps_keep_their_speed_through_every_scrub_boundary() -> Result<()> {
    use crate::renderer::motion::Motion;
    for kind in [Creature::Spider, Creature::CaveSpider, Creature::Silverfish] {
        for young in [false, true] {
            for frame in [0, 1, 19, 20, 21, 39, 40, 41, 59, 60, 61, 79] {
                let total = pose(kind, young, frame)?.walking_approach().unwrap();
                let mut last = None;
                let step = std::f32::consts::TAU / 120.;
                for n in (0..=total).rev() {
                    let at = [0., 0., n as f32 * step];
                    let (motion, mut sample) = Motion::sample(last, at, 10, 6000, 511);
                    motion.crawl(&mut sample);
                    if n == 0 {
                        assert!((sample.previous[2] - step).abs() < 1e-6);
                        let (phase, travel) = sample.crawl_step();
                        assert!((travel - 6. * step).abs() < 1e-5);
                        let expected = frame as f32 * std::f32::consts::TAU / 20.;
                        assert!(((phase + travel).sin() - expected.sin()).abs() < 1e-4);
                        assert!(((phase + travel).cos() - expected.cos()).abs() < 1e-4);
                    }
                    last = Some(motion);
                }
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn gallery_crawler_wrap_matches_a_full_stride_in_both_looks() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        for kind in [Creature::Spider, Creature::CaveSpider, Creature::Silverfish] {
            for young in [false, true] {
                let mut render = |frame| pose(kind, young, frame)?.image(&mut stage);
                let start = render(0)?;
                assert!(render(19)? != start);
                assert!(render(20)? == start);
                assert!(render(21)? != start);
                let mut still = pose(kind, young, 0)?;
                still.walk = false;
                assert!(
                    still.image(&mut stage)? != start,
                    "{kind:?} {young} {look:?}"
                );
            }
        }
    }
    Ok(())
}
