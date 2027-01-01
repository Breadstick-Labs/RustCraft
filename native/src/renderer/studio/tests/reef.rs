//! Offscreen proof through the same terrain, slot, loose and held paths
//! used by the editor. Keep the art fixed while replacing a pack's base.
use super::*;
use anyhow::Result;
use image::RgbaImage;
use rustcraft_survival::Slot;

fn save(image: &RgbaImage, name: &str) -> Result<()> {
    if let Some(dir) = std::env::var_os("RUSTCRAFT_REEF_SCREENSHOTS") {
        image.save(Path::new(&dir).join(format!("{name}.png")))?;
    }
    Ok(())
}

fn packs() -> impl Iterator<Item = (&'static str, Art)> {
    Look::ALL
        .into_iter()
        .map(|look| (look.name(), Art::builtin(look)))
        .chain(
            [("Bright", 245), ("Dark", 16)]
                .into_iter()
                .map(|(name, value)| {
                    let mut art = Art::default();
                    for pixel in art.terrain.pixels_mut() {
                        pixel.0[..3].fill(value);
                    }
                    (name, art)
                }),
        )
}

fn gallery(stage: &mut Stage, ctx: &egui::Context, name: &str) -> Result<()> {
    let state = stage.state.clone();
    let output = export::Readback::new(&state, [240, 180]);
    let mut group = Vec::new();
    let mut poses = 0;
    let empty = output.scene(&state, |target| {
        stage.render(target, None, View::Model, Controls::default())
    })?;
    for &block in Block::ALL.iter().filter(|b| b.coral().is_some()) {
        let id = block.state_id();
        for (angle, yaw, night) in [
            ("day", 0., false),
            ("side", std::f32::consts::FRAC_PI_2, false),
            ("reverse", std::f32::consts::PI, false),
            ("night", 0., true),
        ] {
            if block.variant() != 0 && angle != "day" {
                continue;
            }
            let image = output.scene(&state, |target| {
                stage.render(
                    target,
                    None,
                    View::Model,
                    Controls {
                        state: Some(block),
                        yaw,
                        night,
                        ..Default::default()
                    },
                )
            })?;
            save(&image, &format!("{name}-state-{id}-{angle}"))?;
            if angle == "day" {
                assert!(image != empty, "{block:?} empty {name}");
                assert!(!group.contains(&image), "{block:?} repeated {name}");
                group.push(image);
                poses += 1;
                if group.len() == 10 {
                    group.clear();
                }
            }
        }
    }
    assert_eq!(poses, 130);

    let icons = export::Readback::new(&state, [64, 64]);
    let slot = |stack| {
        icons.paint(ctx, &state, |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::background());
            item_art::paint_slot(&painter, ctx.screen_rect().shrink(6.), Slot::Belt(0), stack);
        })
    };
    let bare = slot(None)?;
    let mut seen = Vec::new();
    for entry in catalog::items().iter().filter(|e| e.stack.is_coral()) {
        let prefix = format!("{name}-{}-{}", entry.stack.id, entry.stack.meta);
        let icon = slot(Some(entry.stack))?;
        save(&icon, &format!("{prefix}-Icon"))?;
        assert!(
            icon != bare && !seen.contains(&icon),
            "{prefix} empty or repeated"
        );
        seen.push(icon);
        for view in VIEWS {
            let mut draw = |entry| {
                output.scene(&state, |target| {
                    stage.render(target, entry, view, Controls::default())
                })
            };
            let image = draw(Some(entry))?;
            save(&image, &format!("{prefix}-{view:?}"))?;
            assert!(image != draw(None)?, "{prefix} {view:?} empty");
        }
    }
    assert_eq!(seen.len(), 30);
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn reef_states_and_items_under_classic_and_replacement_packs() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let ctx = egui::Context::default();
    ctx.style_mut(|style| style.animation_time = 0.001);
    let mut stage = Stage::new(&ctx, state, &Art::default());
    for (name, art) in packs() {
        stage.gpu.apply_art(&stage.state.queue, &art);
        item_art::install(&ctx, &art.terrain);
        gallery(&mut stage, &ctx, name)?;
    }
    Ok(())
}

#[test]
#[ignore = "requires a WGPU adapter"]
fn studio_water_shows_both_currents_and_clears_the_previous_column() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::scene(state.clone(), &Art::default());
    let target = export::Readback::new(&state, [256, 256]);
    let mut phases = std::collections::HashSet::new();
    for tick in [0, 3, 6, 9] {
        let mut render = |b| -> Result<RgbaImage> {
            let frame = target.scene(&state, |to| {
                stage.render(
                    to,
                    None,
                    View::Model,
                    Controls {
                        state: Some(b),
                        tick,
                        ..Default::default()
                    },
                )
            })?;
            assert_eq!(stage.world.loaded_block([8, Y, 8]), Some(Block::Air));
            Ok(frame)
        };
        let plain = render(Block::Water)?;
        for b in [Block::BubbleColumn, Block::BubbleColumnDown] {
            let active = render(b)?;
            let pixels = active
                .pixels()
                .zip(plain.pixels())
                .enumerate()
                .filter_map(|(i, (a, b))| (a != b).then_some(i))
                .collect::<Vec<_>>();
            assert!(!pixels.is_empty(), "{b:?} at {tick}");
            assert!(phases.insert(pixels));
            save(&active, &format!("{b:?}-{tick}"))?;
        }
        assert!(plain == render(Block::Water)?);
    }
    Ok(())
}
