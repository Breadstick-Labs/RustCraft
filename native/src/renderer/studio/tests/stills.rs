//! Render every public bottle arrangement and both historical item keys.
//! Inspect the actual station HUD as a private viewer in several batch phases.
use super::*;
use anyhow::Result;
use image::RgbaImage;
use rustcraft_survival::{
    Slot,
    life::{Explorer, Station},
};

fn capture(name: &str, image: &RgbaImage) -> Result<()> {
    if let Some(dir) = std::env::var_os("RUSTCRAFT_STAND_SCREENSHOTS") {
        image.save(Path::new(&dir).join(format!("{name}.png")))?;
    }
    Ok(())
}

fn gallery(stage: &mut Stage, ctx: &egui::Context, name: &str) -> Result<()> {
    let state = stage.state.clone();
    let output = export::Readback::new(&state, [320, 240]);
    let mut variants = Vec::new();
    for mask in 0..8 {
        let block = Block::brewing_stand(mask).unwrap();
        let mut views = Vec::new();
        for (angle, yaw, night) in [
            ("day", 0., false),
            ("reverse", std::f32::consts::PI, false),
            ("east", std::f32::consts::FRAC_PI_2, false),
            ("night", 0., true),
        ] {
            let frame = output.scene(&state, |target| {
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
            capture(&format!("{name}-mask{mask}-{angle}"), &frame)?;
            views.push(frame);
        }
        assert!(
            !variants.contains(&views),
            "indistinguishable {name} arrangement {mask}"
        );
        variants.push(views);
    }
    for id in [117, 379] {
        let entries = catalog::items();
        let stack = Stack::one(id);
        let entry = entries.iter().find(|entry| entry.stack == stack).unwrap();
        let icons = export::Readback::new(&state, [128, 128]);
        let slot = |stack| {
            icons.paint(ctx, &state, |ctx| {
                let painter = ctx.layer_painter(egui::LayerId::background());
                item_art::paint_slot(&painter, ctx.screen_rect().shrink(8.), Slot::Belt(0), stack);
            })
        };
        let icon = slot(Some(stack))?;
        assert_ne!(icon, slot(None)?);
        capture(&format!("{name}-{id}-Icon"), &icon)?;
        for view in VIEWS {
            let mut draw = |entry| {
                output.scene(&state, |target| {
                    stage.render(target, entry, view, Controls::default())
                })
            };
            let image = draw(Some(entry))?;
            assert_ne!(image, draw(None)?, "{name}-{id}-{view:?}");
            capture(&format!("{name}-{id}-{view:?}"), &image)?;
        }
    }
    Ok(())
}

fn panels(stage: &Stage, ctx: &egui::Context, name: &str) -> Result<()> {
    let wardrobe = crate::skin::Wardrobe::new(ctx, skin::ranger());
    for [w, h] in [[320, 568], [832, 304], [960, 640]] {
        let output = export::Readback::new(&stage.state, [w, h]);
        let mut palette = crate::survival_ui::Palette::default();
        let mut actor = Explorer::default();
        actor.station = Station::Brew([0; 3]);
        actor.pack.items.belt[..5]
            .copy_from_slice(&[373, 374, 372, 377, 379].map(|id| Some(Stack::one(id))));
        let stand = actor.gear.stand.get_or_insert_default();
        stand.ingredient = Some(Stack {
            count: 2,
            ..Stack::one(372)
        });
        stand.bottles = [373, 373, 374].map(|id| Some(Stack::one(id)));
        let mut frames = Vec::new();
        for phase in ["cold", "active", "finished"] {
            let b = actor.gear.stand.as_mut().unwrap();
            if phase == "active" {
                b.fuel.powder = Some(Stack {
                    count: 3,
                    ..Stack::one(377)
                });
                b.tick();
            }
            if phase != "cold" {
                for _ in 0..200 {
                    b.tick();
                }
            }
            let mut draw = || {
                output.paint(ctx, &stage.state, |ctx| {
                    assert!(
                        crate::survival_ui::hud(
                            ctx,
                            &actor,
                            &mut 0,
                            &mut palette,
                            &wardrobe,
                            None,
                            None
                        )
                        .is_none()
                    );
                })
            };
            for _ in 0..3 {
                draw()?;
            }
            let image = draw()?;
            assert!(
                image.pixels().filter(|p| p[0] > 160).count() > 50,
                "dim or hidden menu"
            );
            assert!(!frames.contains(&image));
            capture(&format!("{name}-{w}x{h}-{phase}"), &image)?;
            frames.push(image);
        }
    }
    Ok(())
}

fn stress_pack(value: u8) -> Art {
    let mut art = Art::default();
    for pixel in art.terrain.pixels_mut() {
        pixel.0[..3].fill(value);
    }
    art
}

#[test]
fn stand_sources_cover_both_themed_and_uniform_terrain() {
    use sha2::{Digest, Sha256};
    let mut seen = std::collections::HashSet::new();
    let packs = Look::ALL
        .into_iter()
        .map(|look| (look.name(), Art::builtin(look)))
        .chain([("Bright", stress_pack(245)), ("Dark", stress_pack(16))]);
    for (name, art) in packs {
        let source = &art.terrain;
        let row = crate::terrain::brewing::row(source);
        let items = item_art::sprite_sheet();
        assert_eq!(row.dimensions(), (source.width(), 16));
        assert!(seen.insert(Sha256::digest(source.as_raw())));
        if std::env::var_os("RUSTCRAFT_STAND_SCREENSHOTS").is_some() {
            for (kind, image) in [("terrain", source), ("wells", &row), ("items", items)] {
                println!(
                    "PACK {name} {kind} {} {} {:x}",
                    image.width(),
                    image.height(),
                    Sha256::digest(image.as_raw())
                );
            }
        }
    }
    assert_eq!(seen.len(), Look::ALL.len() + 2);
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn brewing_stand_slots_packs_controls_and_paid_batches() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let ctx = egui::Context::default();
    // Readback freezes egui's clock at zero. Capture fully open menus.
    ctx.style_mut(|style| style.animation_time = 0.001);
    let mut stage = Stage::new(&ctx, state, &Art::default());
    for look in Look::ALL {
        let art = Art::builtin(look);
        stage.gpu.apply_art(&stage.state.queue, &art);
        item_art::install(&ctx, &art.terrain);
        gallery(&mut stage, &ctx, look.name())?;
        panels(&stage, &ctx, look.name())?;
    }
    for (name, value) in [("Bright", 245), ("Dark", 16)] {
        let art = stress_pack(value);
        stage.gpu.apply_art(&stage.state.queue, &art);
        item_art::install(&ctx, &art.terrain);
        gallery(&mut stage, &ctx, name)?;
    }
    Ok(())
}
