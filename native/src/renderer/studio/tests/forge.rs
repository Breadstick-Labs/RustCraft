use super::*;
use anyhow::Result;
use rustcraft_survival::Slot;

#[test]
#[ignore = "needs a WGPU adapter"]
fn forge_gallery() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let ctx = egui::Context::default();
    let mut stage = Stage::new(&ctx, state, &Art::default());
    let state = stage.state.clone();
    let output = export::Readback::new(&state, [240, 192]);
    let icon = export::Readback::new(&state, [80, 80]);
    let entries = catalog::items();
    for look in Look::ALL {
        let art = Art::builtin(look);
        stage.gpu.apply_art(&state.queue, &art);
        item_art::install(&ctx, &art.terrain);
        let save = |name: String, frame: &image::RgbaImage| -> Result<()> {
            if let Some(p) = std::env::var_os("RUSTCRAFT_FORGE_SCREENSHOTS") {
                frame.save(Path::new(&p).join(format!("{look:?}-{name}.png")))?;
            }
            Ok(())
        };
        let mut slots = Vec::new();
        for id in (4296..=4300).chain(662..=671) {
            let stack = Stack::one(id);
            let entry = entries.iter().find(|e| e.stack == stack).unwrap();
            let slot = |item| {
                icon.paint(&ctx, &state, |ctx| {
                    let painter = ctx.layer_painter(egui::LayerId::background());
                    item_art::paint_slot(
                        &painter,
                        ctx.screen_rect().shrink(8.),
                        Slot::Belt(0),
                        item,
                    );
                })
            };
            let actual = slot(Some(stack))?;
            assert_ne!(actual, slot(None)?);
            assert!(!slots.contains(&actual), "duplicate slot {id}");
            slots.push(actual.clone());
            save(format!("{id}-Slot"), &actual)?;
            for view in VIEWS {
                let mut scene = |e| {
                    output.scene(&state, |target| {
                        stage.render(target, e, view, Controls::default())
                    })
                };
                let frame = scene(Some(entry))?;
                assert_ne!(frame, scene(None)?, "{look:?} {id} {view:?}");
                save(format!("{id}-{view:?}"), &frame)?;
            }
        }
        for block in Block::ALL
            .iter()
            .copied()
            .filter(|b| matches!(b.launch_id(), 4296..=4300))
        {
            let at_distance = output.scene(&state, |target| {
                stage.render(
                    target,
                    None,
                    View::Hand,
                    Controls {
                        pin: Some(block),
                        zoom: -0.75,
                        yaw: 0.36,
                        ..Default::default()
                    },
                )
            })?;
            save(format!("{}-Walk", block.state_id()), &at_distance)?;
            for (angle, yaw, night, underside) in [
                ("Day", 0., false, false),
                ("Night", 2.2, true, false),
                ("Base", 3.8, false, true),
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
                            underside,
                            ..Default::default()
                        },
                    )
                })?;
                save(format!("{block:?}-{angle}"), &frame)?;
            }
        }
        for neighbors in [Neighbors::Floor, Neighbors::Wall] {
            let tiled = output.scene(&state, |target| {
                stage.render(
                    target,
                    None,
                    View::Model,
                    Controls {
                        state: Some(Block::SmithingTable),
                        neighbors,
                        ..Default::default()
                    },
                )
            })?;
            save(format!("4300-{neighbors:?}"), &tiled)?;
        }
        let entry = entries.iter().find(|e| e.stack == Stack::one(669)).unwrap();
        let worn = output.scene(&state, |target| {
            stage.render(
                target,
                Some(entry),
                View::Explorer,
                Controls {
                    armor_set: true,
                    ..Default::default()
                },
            )
        })?;
        save("669-Set".into(), &worn)?;
    }
    Ok(())
}
