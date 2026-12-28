//! The catalog poses, inventory portraits, held models and a cooking rack
//! exercise independent render paths through the live renderer.
use super::*;
use anyhow::Result;
use image::RgbaImage;
use rustcraft_survival::{
    Slot,
    life::{Aim, Command, Explorer},
};

#[test]
#[ignore = "needs a WGPU adapter"]
fn candle_flames_stay_bright_at_midnight_without_lighting_the_wax() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    let mut life = Life::default();
    life.time = 18000;
    for y in Y..=Y + 1 {
        stage.world.set(8, y, 7, Block::WarpedPlanks);
    }
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        for cake in [false, true] {
            // Face the south side of the two-texel flame. A candle on a
            // cake sits eight texels higher than one on the ground.
            let h = if cake { 1. } else { 0.5 };
            let focus = Vec3::new(8.46875, Y as f32 + h, 8.5);
            for lit in [false, true] {
                let block = if cake {
                    Block::candle_cake(4200, lit)
                } else {
                    Block::Candle.with_candles(1, lit, false)
                }
                .unwrap();
                stage.world.set(8, Y, 8, block);
                mesh(&stage.state, &stage.world, &mut stage.gpu.columns);
                let eye = focus + Vec3::Z * 1.5;
                let image = elixirs::actors_from(&mut stage, &life, None, focus, eye)?;
                let [r, g, b, _] = image[(160, 120)].0;
                let bright = r > 175 && g > 120 && g > b;
                assert_eq!(bright, lit, "{look:?} {block:?} RGB {r} {g} {b}");
                // Four texels below the flame is wax in both poses.
                assert!(image[(160, 179)][0] < 110, "{look:?} {block:?} wax");
            }
        }
    }
    Ok(())
}

fn capture(name: &str, image: &RgbaImage) -> Result<()> {
    if let Some(dir) = std::env::var_os("RUSTCRAFT_HEARTH_SCREENSHOTS") {
        image.save(Path::new(&dir).join(format!("{name}.png")))?;
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn confirmed_liquid_plumes_are_visible_then_clear_in_both_looks() -> Result<()> {
    use rustcraft_voxel::machines::{DeviceEvent, DeviceSound::*};
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    stage.world.set(8, Y - 1, 8, Block::Stone);
    let focus = FEET + Vec3::Y * 0.84;
    let eye = FEET + Vec3::new(0.3, 1.9, 2.5);
    let mut life = Life::default();
    let mut sample = |stage: &mut Stage, age: u64| {
        life.time = 6000 + age;
        elixirs::actors_from(stage, &life, None, focus, eye)
    };
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        for (sound, cell) in [
            (Evaporate, Block::Air),
            (CoolLava, Block::Obsidian),
            (Extinguish, Block::Water),
        ] {
            stage.world.set(8, Y, 8, cell);
            mesh(&stage.state, &stage.world, &mut stage.gpu.columns);
            // Match terrain, sky and texture animation at both sample ticks.
            let empty = sample(&mut stage, 4)?;
            let later = sample(&mut stage, 14)?;
            stage.gpu.liquid_effect(DeviceEvent {
                tick: 6000,
                at: [8, Y, 8],
                sound,
            });
            let live = sample(&mut stage, 4)?;
            let changed = empty
                .pixels()
                .zip(live.pixels())
                .filter(|(a, b)| a != b)
                .count();
            assert!(changed > 40, "{look:?} {sound:?} changed {changed} pixels");
            assert!(
                sample(&mut stage, 14)? == later,
                "{look:?} {sound:?} outlived the burst"
            );
            let name = format!("{}-{sound:?}", look.name());
            capture(&format!("{name}-control"), &empty)?;
            capture(&format!("{name}-active"), &live)?;
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn hearth_gallery_and_cooking() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let ctx = egui::Context::default();
    let icons = export::Readback::new(&state, [96, 96]);
    let images = export::Readback::new(&state, [384, 320]);
    let items = catalog::items();
    for look in Look::ALL {
        let name = look.name();
        let art = Art::builtin(look);
        let mut stage = Stage::new(&ctx, state.clone(), &art);
        item_art::install(&ctx, &art.terrain);
        let mut seen = Vec::new();
        for id in [4246, 4247] {
            let stack = Stack::one(id);
            let entry = items.iter().find(|e| e.stack == stack).unwrap();
            let slot = |s| {
                icons.paint(&ctx, &state, |ctx| {
                    let painter = ctx.layer_painter(egui::LayerId::background());
                    item_art::paint_slot(&painter, ctx.screen_rect().shrink(8.), Slot::Belt(0), s);
                })
            };
            let icon = slot(Some(stack))?;
            assert_ne!(icon, slot(None)?);
            assert!(!seen.contains(&icon));
            capture(&format!("{name}-{id}-Icon"), &icon)?;
            seen.push(icon);
            for view in VIEWS {
                let mut draw = |e| {
                    images.scene(&state, |target| {
                        stage.render(target, e, view, Controls::default())
                    })
                };
                let picture = draw(Some(entry))?;
                assert_ne!(picture, draw(None)?, "{name} {id} {view:?}");
                capture(&format!("{name}-{id}-{view:?}"), &picture)?;
            }
            let block = Block::from_item(id, 0).unwrap();
            let mut axes = Vec::new();
            for (index, &state_block) in Block::ALL
                .iter()
                .filter(|b| b.launch_id() == id)
                .enumerate()
            {
                let picture = images.scene(&state, |target| {
                    stage.render(
                        target,
                        None,
                        View::Model,
                        Controls {
                            state: Some(state_block),
                            ..Default::default()
                        },
                    )
                })?;
                // An empty rack has half-turn symmetry. Food breaks it.
                if state_block.campfire_turn() < 2 {
                    axes.push(picture.clone());
                } else {
                    assert_eq!(axes[index / 4 * 2 + index % 2], picture, "{state_block:?}");
                }
                capture(&format!("{name}-{id}-pose-{index:02}"), &picture)?;
            }
            assert_eq!(axes.len(), 12);
            for (label, neighbors, underside) in [
                ("floor", Neighbors::Floor, false),
                ("bottom", Neighbors::Solo, true),
            ] {
                let picture = images.scene(&state, |target| {
                    stage.render(
                        target,
                        None,
                        View::Model,
                        Controls {
                            state: Some(block),
                            neighbors,
                            underside,
                            ..Default::default()
                        },
                    )
                })?;
                capture(&format!("{name}-{id}-{label}"), &picture)?;
            }
            let mut poses = Vec::new();
            for (label, turn, lit, wet) in [
                ("north", 0, true, false),
                ("east", 1, true, false),
                ("cold", 0, false, false),
                ("wet", 0, false, true),
            ] {
                for tick in if lit {
                    &[0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24][..]
                } else {
                    &[0][..]
                } {
                    let picture = images.scene(&state, |target| {
                        stage.render(
                            target,
                            None,
                            View::Model,
                            Controls {
                                state: Some(block.campfire_pose(turn, lit, false, wet)),
                                tick: *tick,
                                night: lit,
                                ..Default::default()
                            },
                        )
                    })?;
                    if *tick == 0 {
                        assert!(!poses.contains(&picture));
                        poses.push(picture.clone());
                    }
                    capture(&format!("{name}-{id}-{label}-{tick}"), &picture)?;
                }
            }
        }
        // The independent soul-fire cutout has no timber or inventory entry.
        assert!(!items.iter().any(|e| e.stack.id == 4233));
        let control = images.scene(&state, |target| {
            stage.render(
                target,
                None,
                View::Model,
                Controls {
                    state: Some(Block::SoulFire),
                    ..Default::default()
                },
            )
        })?;
        capture(&format!("{name}-soul-fire"), &control)?;
        let cell = [8, Y, 8];
        let mut life = Life::default();
        let mut actor = Explorer::default();
        let aim = Aim {
            feet: [8.5, Y as f32, 10.5],
            direction: [0., -0.5, -0.866],
            slot: 0,
            hit: Some((cell, [8, Y + 1, 8])),
            can_place: true,
        };
        life.time = 6000;
        for (label, b) in [
            ("smoke", Block::Campfire),
            ("signal", Block::SignalCampfire),
        ] {
            stage.world.set(8, Y, 8, b);
            mesh(&state, &stage.world, &mut stage.gpu.columns);
            let picture = elixirs::actors_from(
                &mut stage,
                &life,
                None,
                FEET + Vec3::Y * 12.,
                FEET + Vec3::new(0., 12., 38.),
            )?;
            capture(&format!("{name}-{label}"), &picture)?;
        }
        stage.world.set(8, Y, 8, Block::Campfire);
        mesh(&state, &stage.world, &mut stage.gpu.columns);
        let empty = elixirs::actors_from(
            &mut stage,
            &life,
            None,
            FEET + Vec3::Y * 0.46,
            FEET + Vec3::new(0.35, 2.1, 1.43),
        )?;
        for id in [319, 349, 363, 365] {
            actor.pack.items.belt[0] = Some(Stack::one(id));
            life.act(&mut stage.world, &mut actor, aim, false, Some(Command::Use));
        }
        assert_eq!(life.campfire_items(cell).iter().flatten().count(), 4);
        let full = elixirs::actors_from(
            &mut stage,
            &life,
            None,
            FEET + Vec3::Y * 0.46,
            FEET + Vec3::new(0.35, 2.1, 1.43),
        )?;
        assert_ne!(empty, full);
        capture(&format!("{name}-empty"), &empty)?;
        capture(&format!("{name}-full"), &full)?;
        for (i, block) in [
            Block::Campfire.with_campfire_lit(false),
            Block::SoulCampfire,
        ]
        .into_iter()
        .enumerate()
        {
            stage.world.set(8, Y, 8, block);
            mesh(&state, &stage.world, &mut stage.gpu.columns);
            let picture = elixirs::actors_from(
                &mut stage,
                &life,
                None,
                FEET + Vec3::Y * 0.46,
                FEET + Vec3::new(0.35, 2.1, 1.43),
            )?;
            capture(&format!("{name}-rack-{i}"), &picture)?;
        }
    }
    Ok(())
}
