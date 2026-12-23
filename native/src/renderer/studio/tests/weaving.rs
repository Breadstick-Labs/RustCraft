use super::*;
use anyhow::Result;
use rustcraft_survival::{
    life::{Explorer, Station},
    stations::preview,
};

#[test]
#[ignore = "needs a WGPU adapter"]
fn woven_banner_and_station_views() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let ctx = egui::Context::default();
    ctx.style_mut(|s| s.animation_time = 0.001);
    let mut stage = Stage::new(&ctx, state.clone(), &Art::default());
    let plain = catalog::items()
        .into_iter()
        .find(|e| e.stack.id == 4257)
        .unwrap();
    let mut design = plain.clone();
    for (pattern, meta) in [(7, 4), (28, 1), (30, 0)] {
        design.stack = preview(
            [
                design.stack,
                Stack {
                    meta,
                    ..Stack::one(351)
                },
            ],
            pattern,
        )
        .unwrap();
    }
    for look in Look::ALL {
        let capture = |name: String, image: &image::RgbaImage| -> Result<()> {
            if let Some(dir) = std::env::var_os("RUSTCRAFT_WEAVING_SCREENSHOTS") {
                image.save(Path::new(&dir).join(format!("{}-{name}.png", look.name())))?;
            }
            Ok(())
        };
        let art = Art::builtin(look);
        stage.gpu.apply_art(&state.queue, &art);
        item_art::install(&ctx, &art.terrain);
        let output = export::Readback::new(&state, [320, 240]);
        let wall = Block::ALL
            .iter()
            .copied()
            .find(|b| b.launch_id() == 4257 && b.banner().is_some_and(|b| b.wall))
            .unwrap();
        for (view, pose) in VIEWS
            .into_iter()
            .map(|v| (v, None))
            .chain([(View::Model, Some(wall))])
        {
            let mut draw = |e| {
                output.scene(&state, |target| {
                    stage.render(
                        target,
                        Some(e),
                        view,
                        Controls {
                            state: pose,
                            ..Default::default()
                        },
                    )
                })
            };
            let a = draw(&plain)?;
            let b = draw(&design)?;
            capture(format!("{view:?}-{pose:?}-plain"), &a)?;
            capture(format!("{view:?}-{pose:?}"), &b)?;
            assert!(a != b, "{look:?} {view:?} {pose:?}");
            assert!(a == draw(&plain)?);
        }
        let icon = export::Readback::new(&state, [128, 128]);
        let paint = |stack| {
            icon.paint(&ctx, &state, |ctx| {
                let painter = ctx.layer_painter(egui::LayerId::background());
                item_art::paint_slot(
                    &painter,
                    ctx.screen_rect().shrink(8.),
                    rustcraft_survival::Slot::Belt(0),
                    Some(stack),
                );
            })
        };
        let woven = paint(design.stack)?;
        assert!(woven != paint(plain.stack)?);
        capture("Icon".into(), &woven)?;
        let output = export::Readback::new(&state, [480, 340]);
        let wardrobe = crate::skin::Wardrobe::new(&ctx, skin::ranger());
        let mut palette = crate::survival_ui::Palette::default();
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(design.stack);
        for (name, station, inputs) in [
            (
                "Loom",
                Station::Loom([1; 3]),
                [design.stack, Stack::one(351)],
            ),
            (
                "Cartography",
                Station::Cartography([2; 3], Some((3, false))),
                [
                    Stack {
                        meta: 0x10001,
                        ..Stack::one(358)
                    },
                    Stack::one(358),
                ],
            ),
        ] {
            actor.station = station;
            actor.pack.grid.slots[..2].copy_from_slice(&inputs.map(Some));
            actor.chart = (0..31 * 31)
                .map(|i| if i % 31 + i / 31 < 25 { 194 } else { 220 })
                .collect();
            let mut draw = || {
                output.paint(&ctx, &state, |ctx| {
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
                    )
                })
            };
            for _ in 0..3 {
                draw()?;
            }
            capture(name.into(), &draw()?)?;
        }
    }
    Ok(())
}
