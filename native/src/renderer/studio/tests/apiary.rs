//! Render the actual hotbar, block meshes and pickup/held views. Distinct
//! level counters share a closed entrance until the contents are ready.
use super::*;
use anyhow::Result;
use image::RgbaImage;
use rustcraft_survival::Slot;
use std::f32::consts::FRAC_PI_2;

pub(in crate::renderer::studio) fn samples() -> impl Iterator<Item = (&'static str, Art)> {
    Look::ALL
        .into_iter()
        .map(|look| (look.name(), Art::builtin(look)))
        .chain(
            [("Bright", 245), ("Dark", 16)]
                .into_iter()
                .map(|(label, value)| {
                    let mut art = Art::default();
                    for p in art.terrain.pixels_mut() {
                        p.0[..3].fill(value);
                    }
                    (label, art)
                }),
        )
}

pub(in crate::renderer::studio) fn capture(name: &str, image: &RgbaImage) -> Result<()> {
    if let Some(folder) = std::env::var_os("RUSTCRAFT_APIARY_SCREENSHOTS") {
        image.save(Path::new(&folder).join(format!("{name}.png")))?;
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn apiary_ready_entrances_stay_visible_in_every_orientation_and_pack() -> Result<()> {
    gallery(&[(236, 0), (237, 0), (383, 127)], true)
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn apiary_honey_products_have_distinct_slots_and_models() -> Result<()> {
    gallery(
        &[
            (236, 0),
            (237, 0),
            (383, 127),
            (603, 0),
            (222, 0),
            (238, 0),
            (620, 0),
        ],
        false,
    )
}

fn gallery(identities: &[(u16, u64)], show_homes: bool) -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let ctx = egui::Context::default();
    let icons = export::Readback::new(&state, [128, 128]);
    let images = export::Readback::new(&state, [320, 240]);
    let mut stage = Stage::new(&ctx, state.clone(), &Art::default());
    let items = catalog::items();
    for (name, art) in samples() {
        stage.gpu.apply_art(&stage.state.queue, &art);
        item_art::install(&ctx, &art.terrain);
        let mut seen = Vec::new();
        for &(id, meta) in identities {
            let stack = Stack {
                meta,
                ..Stack::one(id)
            };
            let entry = items.iter().find(|e| e.stack == stack).unwrap();
            let slot = |s| {
                icons.paint(&ctx, &state, |ctx| {
                    let painter = ctx.layer_painter(egui::LayerId::background());
                    item_art::paint_slot(&painter, ctx.screen_rect().shrink(8.), Slot::Belt(0), s);
                })
            };
            let icon = slot(Some(stack))?;
            assert!(icon != slot(None)?, "{name} {id} blank inventory");
            assert!(!seen.contains(&icon), "{name} {id} inventory");
            if show_homes || matches!(id, 222 | 603 | 238 | 620) {
                capture(&format!("{name}-{id}-Icon"), &icon)?;
            }
            seen.push(icon);
            for view in VIEWS {
                let mut draw = |e| {
                    images.scene(&state, |target| {
                        stage.render(target, e, view, Controls::default())
                    })
                };
                let picture = draw(Some(entry))?;
                assert_ne!(picture, draw(None)?, "{name} {id} {view:?}");
                if id == 620 && matches!(view, View::Hand | View::Explorer) {
                    let mut prior = picture.clone();
                    // Each sip repeats after ten ticks. Sample the lift,
                    // opposite points in a full sip, then the return.
                    for tick in [5_u8, 15, 20, 35] {
                        let controls = Controls {
                            meal: Some(f32::from(tick) / 40.),
                            ..Default::default()
                        };
                        assert_eq!(
                            explorer(stack, controls).gesture.meal_tick,
                            Some(tick * 4 / 5)
                        );
                        let sip = images.scene(&state, |target| {
                            stage.render(target, Some(entry), view, controls)
                        })?;
                        assert_ne!(sip, prior, "{name} {view:?} frozen at tick {tick}");
                        capture(&format!("{name}-{id}-{view:?}-{tick}"), &sip)?;
                        prior = sip;
                    }
                }
                if show_homes || matches!(id, 222 | 603 | 238 | 620) {
                    capture(&format!("{name}-{id}-{view:?}"), &picture)?;
                }
            }
        }
        if !show_homes {
            continue;
        }
        for base in Block::ALL.iter().copied().filter(|b| b.honey() == Some(0)) {
            let mut changed = 0;
            for angle in 0..4 {
                let mut draw = |b| {
                    images.scene(&state, |target| {
                        stage.render(
                            target,
                            None,
                            View::Model,
                            Controls {
                                state: Some(b),
                                yaw: angle as f32 * FRAC_PI_2,
                                ..Default::default()
                            },
                        )
                    })
                };
                let normal = draw(base)?;
                let full = draw(base.with_honey(5).unwrap())?;
                if normal != full {
                    changed += 1;
                }
                if angle == 0 {
                    for level in 1..=4 {
                        assert!(
                            draw(base.with_honey(level).unwrap())? == normal,
                            "partial {base:?} {level}"
                        );
                    }
                }
                for (level, picture) in [(0, &normal), (5, &full)] {
                    capture(&format!("{name}-{base:?}-{angle}-{level}"), picture)?;
                }
            }
            assert!((1..=3).contains(&changed), "{name} {base:?} {changed}");
        }
        let cage = images.scene(&state, |target| {
            stage.render(
                target,
                None,
                View::Model,
                Controls {
                    state: Some(Block::BeeSpawner),
                    ..Default::default()
                },
            )
        });
        capture(&format!("{name}-BeeSpawner"), &cage?)?;
    }
    Ok(())
}
