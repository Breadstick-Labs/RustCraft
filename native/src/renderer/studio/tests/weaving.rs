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
    let items = catalog::items();
    let plain = items.iter().find(|e| e.stack == Stack::one(4257)).unwrap();
    let ominous = items
        .iter()
        .find(|e| e.stack == Stack::ominous_banner())
        .unwrap();
    let mut washed = ominous.clone();
    washed.stack = washed.stack.wash_banner().unwrap();
    let mut six = washed.clone();
    six.stack = six.stack.wash_banner().unwrap();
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
    // Read the original mount through the same nearby furnishing view as
    // play. A plain magenta banner must stay visually distinct from it.
    let mut world = World::with_generator(3905553, rustcraft_voxel::Generator::FurnishedEnd);
    let at = [-940, 88, -1200];
    let city_pose = world.block_state(at);
    assert_eq!(city_pose, Block::MagentaWallBannerW);
    let view = Life::default().furnishings.view_in(
        &world,
        at.map(|x| x as f32 + 0.5),
        &Explorer::default(),
    );
    let magenta = items.iter().find(|e| e.stack == Stack::one(4259)).unwrap();
    let mut city = magenta.clone();
    city.stack = view.banners[&at];
    let mut first = city.clone();
    first.stack = city.stack.wash_banner().unwrap();
    assert_eq!(first.stack.wash_banner(), Some(magenta.stack));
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
            let a = draw(plain)?;
            let b = draw(&design)?;
            capture(format!("{view:?}-{pose:?}-plain"), &a)?;
            capture(format!("{view:?}-{pose:?}"), &b)?;
            assert!(a != b, "{look:?} {view:?} {pose:?}");
            let full = draw(ominous)?;
            let seven = draw(&washed)?;
            let prefix = draw(&six)?;
            capture(format!("Ominous-{view:?}-{pose:?}"), &full)?;
            capture(format!("Seven-{view:?}-{pose:?}"), &seven)?;
            capture(format!("Six-{view:?}-{pose:?}"), &prefix)?;
            assert!(
                full != seven && full != a,
                "{look:?} {view:?} {pose:?} edge"
            );
            assert!(seven != prefix, "{look:?} {view:?} {pose:?} roundel");
            assert!(a == draw(plain)?);
        }
        for (aspect, size) in HAND_FRAMES {
            let hand = export::Readback::new(&state, size);
            let draw = |stage: &mut Stage, entry| {
                hand.scene(&state, |target| {
                    stage.render(target, Some(entry), View::Hand, Controls::default());
                })
            };
            let image = draw(&mut stage, ominous)?;
            assert!(
                image != draw(&mut stage, &washed)?,
                "{aspect} {look:?} edge"
            );
            assert!(image != draw(&mut stage, &six)?, "{aspect} {look:?} eyes");
            capture(format!("Ominous-Hand-{}", aspect.replace(':', "x")), &image)?;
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
        let mut icons = std::collections::HashSet::new();
        for id in 4257..=4272 {
            let icon = paint(Stack::one(id))?;
            capture(format!("Dye-{id}-Icon"), &icon)?;
            assert!(
                icons.insert(icon.into_raw()),
                "{look:?} duplicate icon {id}"
            );
        }
        for wall in [false, true] {
            let mut colors = std::collections::HashSet::new();
            for id in 4257..=4272 {
                let cloth = items.iter().find(|e| e.stack == Stack::one(id)).unwrap();
                let mut pose = cloth.placed().unwrap().banner().unwrap();
                pose.wall = wall;
                pose.rotation = if wall { 8 } else { 0 };
                let block = pose.block().unwrap();
                let frame = output.scene(&state, |target| {
                    stage.render(
                        target,
                        Some(cloth),
                        View::Model,
                        Controls {
                            state: Some(block),
                            ..Default::default()
                        },
                    )
                })?;
                capture(format!("Dye-{block:?}"), &frame)?;
                assert!(
                    colors.insert(frame.into_raw()),
                    "{look:?} duplicate cloth {block:?}"
                );
            }
        }
        for (view, pose) in [
            (View::Model, Some(city_pose)),
            (View::Hand, None),
            (View::Drop, None),
        ] {
            let mut draw = |entry| {
                output.scene(&state, |target| {
                    stage.render(
                        target,
                        Some(entry),
                        view,
                        Controls {
                            state: pose,
                            ..Default::default()
                        },
                    )
                })
            };
            let framed = draw(&city)?;
            let washed = draw(&first)?;
            let blank = draw(magenta)?;
            assert!(
                framed != blank && framed != washed && washed != blank,
                "{look:?} {view:?} city chevrons"
            );
            capture(format!("City-{view:?}"), &framed)?;
            capture(format!("City-{view:?}-Washed"), &washed)?;
        }
        let city_icon = paint(city.stack)?;
        assert!(city_icon != paint(magenta.stack)? && city_icon != paint(first.stack)?);
        capture("City-Icon".into(), &city_icon)?;
        let woven = paint(design.stack)?;
        assert!(woven != paint(plain.stack)?);
        capture("Icon".into(), &woven)?;
        let full = paint(ominous.stack)?;
        let seven = paint(washed.stack)?;
        assert!(full != seven && seven != paint(six.stack)?);
        capture("Ominous-Icon".into(), &full)?;
        capture("Ominous-Stack".into(), &paint(ominous.slot_sample())?)?;
        for &block in Block::ALL.iter().filter(|b| b.launch_id() == 4257) {
            let pose = block.banner().unwrap();
            let [x, _, z] = pose.normal();
            let yaw = if pose.wall { 0. } else { x.atan2(z) - 0.35 };
            for (label, night, tick, zoom) in [("Day", false, 0, 0.), ("Night", true, 25, -0.4)] {
                let mut draw = |entry| {
                    output.scene(&state, |target| {
                        stage.render(
                            target,
                            Some(entry),
                            View::Model,
                            Controls {
                                state: Some(block),
                                yaw,
                                night,
                                tick,
                                zoom,
                                ..Default::default()
                            },
                        )
                    })
                };
                let mounted = draw(ominous)?;
                assert!(mounted != draw(plain)?, "{block:?} {look:?} {label}");
                capture(format!("Ominous-{block:?}-{label}"), &mounted)?;
            }
        }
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
                "Ominous-Loom",
                Station::Loom([1; 3]),
                [ominous.stack, Stack::one(351)],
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

#[test]
fn ominous_banner_search_and_pose_keep_the_component_separate_from_plain_white() {
    let entries = catalog::items();
    let stack = Stack::ominous_banner();
    assert!(!entries.iter().any(|e| e.matches("4257:1")));
    for id in 4257..=4272 {
        let plain = entries.iter().find(|e| e.stack == Stack::one(id)).unwrap();
        assert!(plain.creative);
        assert!(!plain.matches("white_banner@ominous"));
        assert!(!plain.matches("white_wall_banner@ominous"));
    }
    for key in [
        "ominous banner",
        "ominous_banner",
        "item:white_banner@ominous",
        "block:white_banner@ominous",
        "block:white_wall_banner@ominous",
    ] {
        let mut matches = entries.iter().filter(|e| e.matches(key));
        let entry = matches.next().unwrap();
        assert_eq!(entry.stack, stack);
        assert_eq!(entry.name, "Ominous Banner");
        assert!(entry.creative);
        assert_eq!(entry.placed(), Some(Block::WhiteBanner));
        assert!(matches.next().is_none());
        if let Some(pose) = catalog::ominous_pose(key) {
            assert_eq!(pose.banner().unwrap().wall, key.contains("wall"));
            let id = format!("#{}", pose.state_id());
            assert!(!entry.matches(&id));
            assert_eq!(
                entries.iter().find(|e| e.matches(&id)).unwrap().stack,
                Stack::one(4257)
            );
        }
    }
}
