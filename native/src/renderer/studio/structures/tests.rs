use super::*;

#[test]
fn every_preset_frames_signed_and_asymmetric_bounds() {
    for high in [
        Vec3::new(44., 87., 25.),
        Vec3::new(-41., 147., -16.),
        Vec3::new(38., 57., -17.),
    ] {
        let bounds = Bounds {
            low: Vec3::new(-43., 55., -19.),
            high,
        };
        for (angle, _) in ANGLES {
            for yaw in [0., 1.2, 3.1, 4.4] {
                for aspect in [1., 4. / 3., 16. / 9.] {
                    let camera = Camera {
                        angle,
                        yaw,
                        ..Default::default()
                    };
                    let (_, view) = camera.matrix(bounds, aspect);
                    for corner in bounds.corners() {
                        let p = view.project_point3(corner);
                        assert!(
                            p.x.abs() < 0.91 && p.y.abs() < 0.91 && (0.0..=1.).contains(&p.z),
                            "{angle:?} {corner} projected to {p}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn cutaways_keep_the_landmark_and_clip_the_near_wall_and_roof() {
    let sample = Sample {
        blocks: vec![
            ([-17, 0, 5], Block::Stone),
            ([-17, 2, 5], Block::Stone),
            ([12, -2, -1], Block::Stone),
        ],
        seed: 1,
        origin: [356, 68, -204],
        focus: [-17, 0, 5],
        interior: [12, -1, -1],
        radius: 20,
    };
    let detail = Section::Detail(1);
    assert!(detail.accepts(&sample, sample.focus));
    assert!(!detail.accepts(&sample, [-17, 0, 3]));
    assert!(!detail.accepts(&sample, [-17, 2, 5]));
    assert!(Section::Detail(2).accepts(&sample, [-17, 2, 5]));
    let (_, clipped) = stage_cells(&sample, detail).unwrap();
    assert_eq!(clipped.low, Vec3::new(-17., 68., 5.));
    assert_eq!(clipped.high, clipped.low + Vec3::ONE);
    let (_, inside) = stage_cells(&sample, Section::Interior(0)).unwrap();
    assert_eq!(inside.low, Vec3::new(12., 66., -1.));
    let (_, whole) = stage_cells(&sample, Section::Whole).unwrap();
    assert_eq!(whole.low, Vec3::new(-17., 66., -1.));
    assert_eq!(whole.high, Vec3::new(13., 71., 6.));
}

#[test]
fn all_structures_have_content_in_each_default_cutaway() {
    assert!(!catalog().is_empty());
    for &kind in catalog() {
        let site = Site::new(kind);
        for section in [Section::Whole, Section::Interior(1), Section::Detail(1)] {
            assert!(
                site.sample
                    .blocks
                    .iter()
                    .any(|&(p, _)| section.accepts(&site.sample, p)),
                "{kind:?} {section:?}"
            );
        }
        assert!(site.description().contains(kind.special()));
    }
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn all_structure_views_render_visible_and_uncropped() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state.clone(), &Art::default());
    let image = readback::Readback::new(&state, [320, 240]);
    for &kind in catalog() {
        let mut site = Site::new(kind);
        for (angle, label) in ANGLES {
            let camera = Camera {
                angle,
                layer: 1,
                ..Default::default()
            };
            let frame = image.scene(&state, |target| site.draw(&mut stage, target, camera))?;
            let bg = frame[(0, 0)];
            let mut area = 0;
            for (x, y, &pixel) in frame.enumerate_pixels() {
                if pixel != bg {
                    assert!(
                        x > 0 && y > 0 && x < 319 && y < 239,
                        "{kind:?} {label} cropped"
                    );
                    area += 1;
                }
            }
            assert!(area > 100, "{kind:?} {label} only {area} pixels");
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn structures_window_browses_and_switches_presets() -> Result<()> {
    use egui::{Event, Key, Modifiers};
    let state = export::headless(&WgpuConfiguration::default())?;
    let ctx = egui::Context::default();
    let mut studio = ui::Studio::new(&ctx, state.clone(), &Art::default(), None);
    studio.open_structures();
    let surface = readback::Readback::new(&state, [1280, 800]);
    let mut draw = |key: Option<Key>| {
        surface.paint(&ctx, &state, |ctx| {
            if let Some(key) = key {
                ctx.input_mut(|i| {
                    i.events.push(Event::Key {
                        key,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Modifiers::NONE,
                    })
                });
            }
            studio.show(ctx);
        })
    };
    let center =
        |frame: &image::RgbaImage| image::imageops::crop_imm(frame, 540, 280, 440, 350).to_image();
    draw(None)?;
    let mut before = center(&draw(None)?);
    for (key, name) in [
        (Key::ArrowDown, "next"),
        (Key::Num2, "outside"),
        (Key::Num3, "inside"),
        (Key::Num4, "special"),
    ] {
        draw(Some(key))?;
        let frame = draw(None)?;
        if let Some(dir) = std::env::var_os("RUSTCRAFT_STRUCTURE_SCREENSHOTS") {
            let mut file =
                std::fs::File::create_new(PathBuf::from(dir).join(format!("{name}.png")))?;
            frame.write_to(&mut file, image::ImageFormat::Png)?;
        }
        let after = center(&frame);
        assert!(before != after, "{name} did not update the viewport");
        before = after;
    }
    Ok(())
}
