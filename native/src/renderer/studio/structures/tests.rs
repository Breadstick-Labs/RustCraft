use super::*;

#[test]
fn chamber_cutaway_reveals_both_vaults_as_the_layer_rises() {
    let sample = preview(Kind::TrialChambers);
    for (p, block, layer) in [
        ([-10, 3, -8], Block::VaultEast, 0),
        ([-8, 9, -11], Block::OminousVaultSouth, 6),
    ] {
        assert!(sample.blocks.contains(&(p, block)));
        let camera = Camera {
            angle: Angle::Inside,
            layer,
            ..Default::default()
        };
        assert!(camera.section(true).accepts(&sample, p));
        if layer > 0 {
            assert!(!Section::Interior(layer - 1).accepts(&sample, p));
        }
    }
}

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

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn export_contains_each_final_sample_cell_once() {
    assert!(data(catalog().len()).is_err());
    for (index, &kind) in catalog().iter().enumerate() {
        let sample = preview(kind);
        let export = data(index).unwrap();
        assert_eq!(export["name"], kind.name());
        assert_eq!(export["origin"], serde_json::json!(sample.origin));
        let mut expected: std::collections::BTreeMap<_, _> = sample.blocks.into_iter().collect();
        expected.retain(|_, b| *b != Block::Air);
        let blocks = export["blocks"].as_array().unwrap();
        assert!(!blocks.is_empty());
        for cell in blocks {
            let pos: [i32; 3] = serde_json::from_value(cell["pos"].clone()).unwrap();
            let b = expected.remove(&pos).unwrap();
            assert!(!b.is_legacy_millwater());
            assert_eq!(cell["state"], format!("{b:?}"));
            if let Some(egg) = configured(b) {
                assert_eq!(cell["spawnEgg"]["name"], egg.name);
                assert_eq!(cell["spawnEgg"]["meta"], egg.meta);
            } else {
                assert!(cell.get("spawnEgg").is_none());
            }
        }
        assert!(expected.is_empty());
    }
}

#[test]
fn every_visible_piece_has_geometry_at_both_cutaway_anchors() {
    let mut count = 0;
    for &choice in &choices()[catalog().len()..] {
        let sample = choice.sample();
        for section in [Section::Interior(0), Section::Detail(0)] {
            assert!(
                sample
                    .blocks
                    .iter()
                    .any(|(p, _)| section.accepts(&sample, *p)),
                "{choice:?}"
            );
        }
        assert!(sample.blocks.iter().all(|(_, b)| !b.is_legacy_millwater()));
        count += 1;
    }
    println!("{count} piece views");
    assert!(count >= 1400);
}

#[test]
fn source_export_has_explicit_air_and_rejects_invalid_palettes() {
    let ship = Site::new(Choice::Piece("end_city/ship", 0));
    assert_eq!(ship.substitutions, 0);
    assert!(
        ship.sample
            .blocks
            .iter()
            .any(|(_, b)| *b == Block::PurpurBlock)
    );
    assert!(ship.description().contains("material substitutions"));
    let export = piece_data("empty", 0).unwrap();
    assert_eq!(export["blocks"][0]["state"], "rustcraft:air");
    assert!(piece_data("empty", 1).is_err());
    assert!(piece_data("absent", 0).is_err());
}

fn cage_site(block: Block) -> Site {
    Site::from_sample(
        Kind::Mineshaft.into(),
        Sample {
            blocks: vec![
                ([0, 0, 0], Block::ZombieSpawner),
                ([0, 0, 0], Block::Chest),
                ([-17, -2, 5], Block::Stone),
                ([-17, -1, 5], block),
                ([-17, 0, 5], Block::Stone),
                ([-16, -1, 5], Block::Stone),
                ([-17, -1, 4], Block::Stone),
                ([28, 1, 0], Block::CaveSpiderSpawner),
            ],
            seed: 1,
            origin: [356, 68, -204],
            focus: [0; 3],
            interior: [0; 3],
            radius: 30,
        },
    )
}

#[test]
fn special_exposes_the_nearest_surviving_cage_and_names_its_egg_first() {
    let camera = Camera {
        angle: Angle::Special,
        layer: 1,
        ..Default::default()
    };
    for &b in Block::ALL.iter().filter(|b| b.configured_spawner()) {
        let site = cage_site(b);
        let egg = configured(b).unwrap();
        assert_eq!(site.cages.len(), 2);
        assert_eq!(site.cages[0].1.meta, egg.meta);
        assert!(site.description().contains(&format!("·  {}", egg.name)));
        assert_eq!(site.sample.focus, [-17, -1, 5]);
        let section = camera.section(!site.cages.is_empty());
        let (world, bounds) = stage_cells(&site.sample, section).unwrap();
        assert_eq!(world.loaded_block([-17, 67, 5]), Some(b));
        assert_eq!(bounds.low, Vec3::new(-17., 66., 5.));
        assert_eq!(bounds.high, Vec3::new(-16., 68., 6.));
    }
    for b in [Block::Spawner, Block::EmptySpawner] {
        let site = cage_site(b);
        assert_eq!(site.cages.len(), 1);
        assert_eq!(site.sample.focus, [28, 1, 0]);
    }
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn configured_structure_cages_show_their_creatures_through_the_bars() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state.clone(), &Art::default());
    let image = readback::Readback::new(&state, [640, 480]);
    let camera = Camera {
        angle: Angle::Special,
        layer: 1,
        ..Default::default()
    };
    for b in [
        Block::CaveSpiderSpawner,
        Block::MagmaCubeSpawner,
        Block::BlazeSpawner,
    ] {
        let mut site = cage_site(b);
        let visible = image.scene(&state, |target| site.draw(&mut stage, target, camera))?;
        // Keep identical terrain, camera and light, suppress only the actor pass.
        let cages = &mut site.model.as_mut().unwrap().cages;
        assert_eq!(cages.len(), 1);
        assert_eq!(cages[0].0, Vec3::new(-16.5, 67.5, 5.5));
        assert_eq!(cages[0].1.preset, Some(b));
        cages.clear();
        let empty = image.scene(&state, |target| site.draw(&mut stage, target, camera))?;
        let changed = visible
            .pixels()
            .zip(empty.pixels())
            .filter(|(a, b)| a != b)
            .count();
        assert!(changed > 100, "{b:?} changed only {changed} pixels");
    }
    Ok(())
}

/// Feed real terrain through the game's actor and landscape passes, without
/// the Studio cutaway or its explicit list of miniature meshes.
#[test]
#[ignore = "needs a WGPU adapter"]
fn game_camera_sees_the_generated_monster_room_egg() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    use rustcraft_voxel::Generator::{Trials, Watersheds};
    for (version, cell, expected, sample, control) in [
        (
            Trials,
            [0, 10, 95],
            Block::SpiderSpawner,
            "game-monster-room.png",
            "game-control.png",
        ),
        (
            Trials,
            [104, -36, 200],
            Block::TrialBreezeSpawner.trial_pose(false, 1),
            "game-trial.png",
            "game-trial-control.png",
        ),
        (
            Watersheds,
            [-42, -39, 39],
            Block::SpiderSpawner,
            "game-deep-room.png",
            "game-deep-room-control.png",
        ),
        (
            Watersheds,
            [792, -20, -1368],
            Block::TrialBreezeSpawner.trial_pose(false, 1),
            "game-watershed-trial.png",
            "game-watershed-trial-control.png",
        ),
    ] {
        check_game_cage(&mut stage, version, cell, expected, sample, control)?;
    }
    Ok(())
}

fn check_game_cage(
    stage: &mut Stage,
    version: rustcraft_voxel::Generator,
    [x, y, z]: [i32; 3],
    expected: Block,
    sample: &str,
    control: &str,
) -> Result<()> {
    let state = &stage.state;
    let mut world = World::with_generator(3905553, version);
    let pos = ChunkPos::at(x, z);
    let center = Vec3::new(x as f32, y as f32, z as f32) + Vec3::splat(0.5);
    let eye = center + Vec3::new(0.32, 0.41, -1.92);
    let mut positions = vec![pos];
    positions.extend(terrain::neighbors(pos));
    for &p in &positions {
        world.column(p);
    }
    let gpu = &mut stage.gpu;
    gpu.columns = Columns::new(state);
    for &p in &positions {
        let sides = terrain::neighbors(p).map(|s| world.loaded(s));
        let (vertices, light) = terrain::column_quads(p, world.loaded(p).unwrap(), sides);
        gpu.columns.upload(&state.device, p, &vertices, light);
    }
    gpu.columns.set_order(pos, &positions);
    let life = Life::default();
    let image = readback::Readback::new(state, [800, 600]);
    let mut render = |world: &World| {
        gpu.update_actors(
            &state.device,
            &state.queue,
            ActorFrame {
                cages: life.cage_views(world, eye.into()).into(),
                local_craft: false,
                #[cfg(feature = "item-studio")]
                shot_seats: None,
                campfires: &[],
                peers: &[],
                entities: &[],
                courting: &[],
                leads: &[],
                village: None,
                horses: None,
                fish: None,
                elixirs: None,
                notes: &[],
                devices: Default::default(),
                listener: eye.into(),
                view_yaw: 0.,
                encounter: &Default::default(),
                furnishings: &life.furnishings,
                daylight: 1.,
                tick: 32,
                world,
            },
        );
        image.scene(state, |target| {
            let scene = Landscape {
                player_offset: Some(Vec3::ZERO),
                hand: None,
                view: Mat4::perspective_rh(0.82, target.aspect, 0.025, 260.)
                    * Mat4::look_at_rh(eye, center, Vec3::Y),
                eye,
                clock: 32,
                daylight: 1.,
                dimension: Default::default(),
                medium: Block::Air,
                vision: Default::default(),
                clouds: false,
                radius: 8,
                damage: 0.,
                target: None,
                light: None,
                resolution: 100,
                benchmark_drawn: None,
            };
            scene.upload_view(gpu, &state.device, &state.queue, 1.);
            let mut encoder = state.device.create_command_encoder(&Default::default());
            scene.draw(gpu, &mut target.begin(&mut encoder));
            state.queue.submit([encoder.finish()]);
        })
    };
    let cage = world.get(x, y, z);
    assert_eq!(cage, expected);
    let occupied = render(&world)?;
    world.set(x, y, z, Block::EmptySpawner);
    let empty = render(&world)?;
    let changed = occupied
        .pixels()
        .zip(empty.pixels())
        .filter(|(a, b)| a != b)
        .count();
    if let Some(dir) = std::env::var_os("RUSTCRAFT_STRUCTURE_SCREENSHOTS") {
        occupied.save(Path::new(&dir).join(sample))?;
        empty.save(Path::new(&dir).join(control))?;
    }
    println!("game camera {cage:?}: {changed} changed pixels");
    assert!(changed > 100);
    Ok(())
}

#[test]
fn relic_cutaways_retain_the_configured_variant_until_the_wave_ends() {
    for phase in 0..6 {
        let cage = Block::TrialBabyZombieSpawner;
        let b = cage.trial_pose(true, phase);
        let site = cage_site(b);
        if matches!(phase, 1 | 2) {
            assert_eq!(site.cages[0].1.preset, Some(cage));
            assert_eq!(displayed_egg(b).unwrap().preset, Some(cage));
        } else {
            assert_eq!(site.cages.len(), 1);
            assert!(displayed_egg(b).is_none());
        }
    }
}
