//! Fixed daylight, texture animation and terrain. Changing only the camera's
//! immersion time separates the fog response from sky and block lighting.
use super::*;
use crate::renderer::Vision;
use anyhow::Result;
use image::RgbaImage;
use rustcraft_voxel::Column;

fn pool(stage: &mut Stage, distance: i32, liquid: Block) {
    let world = &mut stage.world;
    let order = [ChunkPos::at(8, 18), POS];
    for p in order {
        world.install(p, Column::empty_for(world.generator()));
    }
    for x in 0..16 {
        for z in 0..22 {
            world.set(x, Y - 1, z, Block::Stone);
            for y in Y..Y + 5 {
                let wall = x == 0 || x == 15 || z == 0 || z == 21;
                world.set(x, y, z, if wall { Block::Stone } else { liquid });
            }
        }
    }
    for x in 7..=8 {
        for y in Y + 1..=Y + 2 {
            let block = if (x + y) % 2 == 0 {
                Block::Glowstone
            } else {
                Block::Obsidian
            };
            world.set(x, y, 17 - distance, block);
        }
    }
    for p in order {
        let sides = terrain::neighbors(p).map(|n| world.loaded(n));
        let (mesh, light) = terrain::column_quads(p, world.loaded(p).unwrap(), sides);
        stage
            .gpu
            .columns
            .upload(&stage.state.device, p, &mesh, light);
    }
    stage.gpu.columns.set_order(order[0], &order);
}

fn view_pool(
    stage: &mut Stage,
    output: &export::Readback,
    eye: Vec3,
    aim: Vec3,
    clock: u64,
    vision: Vision,
) -> Result<RgbaImage> {
    let state = &stage.state;
    output.scene(state, |image| {
        let scene = Landscape {
            player_offset: None,
            hand: None,
            view: Mat4::perspective_rh(1.2, image.aspect, 0.045, 200.)
                * Mat4::look_at_rh(eye, aim, Vec3::Y),
            eye,
            clock,
            daylight: match clock {
                6000 => 1.,
                18000 => 0.,
                _ => 0.5,
            },
            dimension: Default::default(),
            medium: stage.world.loaded_medium(eye.to_array()),
            vision,
            clouds: true,
            radius: 8,
            damage: 0.,
            target: None,
            light: None,
            resolution: 100,
            benchmark_drawn: None,
        };
        scene.upload_view(&mut stage.gpu, &state.device, &state.queue, 1.);
        let mut encoder = state.device.create_command_encoder(&Default::default());
        scene.draw(&stage.gpu, &mut image.begin(&mut encoder));
        state.queue.submit([encoder.finish()]);
    })
}

fn target_contrast(image: &RgbaImage, distance: i32) -> u32 {
    // Interior of the two center tiles above the crosshair. A checkerboard
    // remains recognizable only if the lit square stands out from the dark one.
    let r = 104 / distance as u32;
    let green = |x: u32| {
        let mut sum = 0;
        for u in x - r / 2..x + r / 2 {
            for v in 180 - r - r / 2..180 - r + r / 2 {
                sum += u32::from(image[(u, v)][1]);
            }
        }
        sum / (2 * (r / 2)).pow(2)
    };
    green(320 - r).abs_diff(green(320 + r))
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn submerged_targets_gain_contrast_and_the_view_from_air_stays_fixed() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    println!("Adapter {:?}", state.adapter.get_info());
    let output = export::Readback::new(&state, [640, 360]);
    for look in Look::ALL {
        let mut stage = Stage::new(
            &egui::Context::default(),
            state.clone(),
            &Art::builtin(look),
        );
        for distance in [4, 8, 16] {
            pool(&mut stage, distance, Block::Water);
            let mut contrasts = vec![];
            let mut air = None;
            let mut dive = crate::renderer::WaterVision::default();
            for (pose, seconds, above, clock) in [
                ("air", 0, true, 6000),
                ("entry", 0, false, 6000),
                ("5s", 5, false, 6000),
                ("30s", 30, false, 6000),
                ("surfaced", 30, true, 6000),
                ("dawn", 30, true, 0),
                ("dusk", 30, true, 12000),
                ("dawn-dive", 30, false, 0),
                ("dusk-dive", 30, false, 12000),
            ] {
                let aim = Vec3::new(8., Y as f32 + 2., 18. - distance as f32);
                let eye = Vec3::new(8., Y as f32 + if above { 5.25 } else { 2. }, 18.);
                let medium = stage.world.loaded_medium(eye.to_array());
                assert_eq!(medium.is_water(), !above);
                let vision = Vision {
                    adaptation: dive.sample(20 * seconds, medium),
                    ..Default::default()
                };
                let frame = view_pool(&mut stage, &output, eye, aim, clock, vision)?;
                if let Some(dir) = std::env::var_os("RUSTCRAFT_VISIBILITY_SCREENSHOTS") {
                    frame.save(Path::new(&dir).join(format!("{look:?}-{distance}-{pose}.png")))?;
                }
                if distance == 16 && pose == "30s" {
                    // At full adaptation the foreground stone has red >= 19
                    // in both packs. A gap at a merged edge reveals sky at 6.
                    let floor = frame.rows().skip(270).flatten();
                    let holes = floor.filter(|pixel| pixel[0] < 12).count();
                    assert_eq!(holes, 0, "{look:?} sky visible through the pool floor");
                }
                let contrast = target_contrast(&frame, distance);
                assert!(contrast > 5, "{look:?} {distance} {pose} target obscured");
                if clock != 6000 {
                    continue;
                }
                if above {
                    if let Some(original) = &air {
                        assert!(
                            original == &frame,
                            "{look:?} {distance} above-water view changed"
                        );
                    }
                    air = Some(frame);
                } else {
                    println!("{look:?} {distance} blocks, {seconds}s contrast {contrast}");
                    contrasts.push(contrast);
                }
            }
            assert!(
                contrasts.windows(2).all(|w| w[1] > w[0]),
                "{look:?} {distance} target failed to gain contrast {contrasts:?}"
            );
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn night_vision_and_fire_resistance_reveal_their_respective_targets() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let output = export::Readback::new(&state, [640, 360]);
    for look in Look::ALL {
        let mut stage = Stage::new(
            &egui::Context::default(),
            state.clone(),
            &Art::builtin(look),
        );
        let eye = Vec3::new(8., Y as f32 + 2., 18.);
        for (liquid, distance) in [(Block::Water, 16), (Block::Lava, 2)] {
            pool(&mut stage, distance, liquid);
            assert_eq!(stage.world.loaded_medium(eye.into()), liquid);
            let aim = eye - Vec3::Z * distance as f32;
            let mut contrast = [0; 2];
            for active in [false, true] {
                let vision = Vision {
                    night: active && liquid.is_water(),
                    fire_resistant: active && liquid.is_lava(),
                    ..Default::default()
                };
                let frame = view_pool(&mut stage, &output, eye, aim, 18000, vision)?;
                contrast[usize::from(active)] = target_contrast(&frame, distance);
                if let Some(dir) = std::env::var_os("RUSTCRAFT_VISIBILITY_SCREENSHOTS") {
                    frame.save(
                        Path::new(&dir).join(format!("{look:?}-{liquid:?}-effect-{active}.png")),
                    )?;
                }
            }
            println!(
                "{look:?} {liquid:?} {distance} blocks at midnight, effect off/on {contrast:?}"
            );
            assert!(
                contrast[1] > contrast[0],
                "{look:?} {liquid:?} {contrast:?}"
            );
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn water_and_lava_tint_only_their_own_cosmetic_drops() -> Result<()> {
    use rustcraft_survival::environment::Weather;
    let state = export::headless(&WgpuConfiguration::default())?;
    let life = Life::default();
    let focus = FEET + Vec3::Y * 1.8;
    let eye = focus + Vec3::Z * 5.;
    for look in Look::ALL {
        let mut stage = Stage::new(
            &egui::Context::default(),
            state.clone(),
            &Art::builtin(look),
        );
        stage.world.set(8, Y, 8, Block::cauldron(0));
        stage.world.set(8, Y + 3, 8, Block::Stone);
        for source in [Block::Water, Block::Lava] {
            stage.world.set(8, Y + 4, 8, source);
            mesh(&stage.state, &stage.world, &mut stage.gpu.columns);
            let background = elixirs::actors_from(&mut stage, &life, None, focus, eye)?;
            let mut seen = false;
            for tick in 0..200 {
                let seconds = tick as f64 / 20.;
                stage
                    .gpu
                    .precipitation(&state, &stage.world, eye, Weather::Clear, seconds);
                if !matches!(stage.gpu.weather.mesh, Some((_, 1..))) {
                    continue;
                }
                let frame = elixirs::actors_from(&mut stage, &life, None, focus, eye)?;
                let colored = frame
                    .pixels()
                    .zip(background.pixels())
                    .filter(|(p, q)| {
                        p != q
                            && if source.is_lava() {
                                p[0] > p[2]
                            } else {
                                p[2] > p[0]
                            }
                    })
                    .count();
                if colored < 12 {
                    continue;
                }
                println!("{look:?} {source:?} drop at {seconds}s, {colored} colored pixels");
                if let Some(dir) = std::env::var_os("RUSTCRAFT_VISIBILITY_SCREENSHOTS") {
                    frame.save(Path::new(&dir).join(format!("{look:?}-{source:?}-drip.png")))?;
                }
                stage.world.set(8, Y + 4, 8, Block::Air);
                stage
                    .gpu
                    .precipitation(&state, &stage.world, eye, Weather::Clear, seconds);
                assert!(matches!(stage.gpu.weather.mesh, Some((_, 0))));
                seen = true;
                break;
            }
            assert!(seen, "{look:?} {source:?} drop missing or wrong color");
            assert_eq!(stage.world.get(8, Y, 8), Block::cauldron(0));
        }
    }
    Ok(())
}
