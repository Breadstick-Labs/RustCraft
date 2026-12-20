//! Exercise the registered material pipeline, the portable item and the
//! actual container UI with both built-in looks and uniform pack controls.
use super::*;
mod freight;
use anyhow::Result;
use image::RgbaImage;
use rustcraft_survival::{
    Slot,
    life::{Explorer, Station},
};

fn capture(name: &str, image: &RgbaImage) -> Result<()> {
    if let Some(dir) = std::env::var_os("RUSTCRAFT_HOPPER_SCREENSHOTS") {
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

#[test]
fn all_hopper_states_share_the_same_three_pack_sources_without_aliasing_the_stand() {
    use crate::{terrain, textures::hopper};
    use sha2::{Digest, Sha256};
    let mut rows = std::collections::BTreeSet::new();
    for (name, art) in packs() {
        let row = hopper::row(&art.terrain);
        assert_eq!(row.dimensions(), (256, 16));
        assert!(rows.insert(row.as_raw().clone()));
        println!(
            "hopper-pack {name} input {:x} row {:x}",
            Sha256::digest(art.terrain.as_raw()),
            Sha256::digest(row.as_raw())
        );
        for b in Block::ALL.iter().copied().filter(|b| b.launch_id() == 210) {
            assert!(terrain::partial_block(b));
            for face in 0..3 {
                let tile = terrain::tile_index(terrain::face_tile(b, face));
                assert_eq!(hopper::index(tile), Some(face));
                assert_eq!(terrain::source_tile(b, face), 126 + face);
                assert!(terrain::brewing::index(tile).is_none());
                for y in 0..16 {
                    for x in 0..16 {
                        assert_eq!(row[(face * 16 + x, y)][3], 255);
                    }
                }
            }
        }
        assert!(row[(16, 0)][0] > row[(24, 8)][0] + 42);
    }
}

fn gallery(stage: &mut Stage, ctx: &egui::Context, name: &str) -> Result<()> {
    let state = stage.state.clone();
    let output = export::Readback::new(&state, [320, 240]);
    let mut poses = Vec::new();
    for (direction, face) in [
        ("down", [0, -1, 0]),
        ("north", [0, 0, -1]),
        ("south", [0, 0, 1]),
        ("west", [-1, 0, 0]),
        ("east", [1, 0, 0]),
    ] {
        let mut previous = None;
        for enabled in [true, false] {
            let block = Block::hopper(face, enabled);
            let mode = if enabled { "ready" } else { "locked" };
            let mut views = Vec::new();
            for (angle, yaw, night) in [
                ("day", 0., false),
                ("east", std::f32::consts::FRAC_PI_2, false),
                ("reverse", std::f32::consts::PI, false),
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
                capture(&format!("{name}-{direction}-{mode}-{angle}"), &frame)?;
                views.push(frame);
            }
            if let Some(active) = &previous {
                assert_eq!(active, &views, "locked hoppers retain the same steel shell");
            } else {
                assert!(!poses.contains(&views), "{name} outlet {direction}");
                poses.push(views.clone());
                previous = Some(views);
            }
        }
    }
    let id = 210;
    let items = catalog::items();
    let stack = Stack::one(id);
    let entry = items.iter().find(|e| e.stack == stack).unwrap();
    let icons = export::Readback::new(&state, [128, 128]);
    let slot = |s| {
        icons.paint(ctx, &state, |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::background());
            item_art::paint_slot(&painter, ctx.screen_rect().shrink(8.), Slot::Belt(0), s);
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
        assert_ne!(image, draw(None)?, "{name} {view:?}");
        capture(&format!("{name}-{id}-{view:?}"), &image)?;
    }
    Ok(())
}

fn menu(stage: &Stage, ctx: &egui::Context, name: &str, cart: bool) -> Result<()> {
    let wardrobe = crate::skin::Wardrobe::new(ctx, skin::ranger());
    for [w, h] in [[320, 568], [832, 304], [960, 640]] {
        let output = export::Readback::new(&stage.state, [w, h]);
        let mut palette = crate::survival_ui::Palette::default();
        let mut actor = Explorer::default();
        actor.station = if cart {
            Station::HopperCart(13)
        } else {
            Station::Hopper([-1, 111, 3])
        };
        let belt = if cart {
            [211, 408, 210]
        } else {
            [54, 210, 265]
        };
        actor.pack.items.belt[..3].copy_from_slice(&belt.map(|id| Some(Stack::one(id))));
        let mut empty = None;
        for (load, chest) in [
            ("empty", [None; 5]),
            (
                "loaded",
                [373, 265, 210, 264, 54].map(|id| Some(Stack::one(id))),
            ),
        ] {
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
                            Some(&chest)
                        )
                        .is_none()
                    );
                })
            };
            for _ in 0..3 {
                draw()?;
            }
            let image = draw()?;
            capture(&format!("{name}-{w}x{h}-{load}"), &image)?;
            if let Some(baseline) = &empty {
                assert_ne!(&image, baseline);
            } else {
                empty = Some(image);
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn hopper_outlets_slots_and_inventory_windows() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let ctx = egui::Context::default();
    ctx.style_mut(|style| style.animation_time = 0.001);
    let mut stage = Stage::new(&ctx, state, &Art::default());
    for (name, art) in packs() {
        stage.gpu.apply_art(&stage.state.queue, &art);
        item_art::install(&ctx, &art.terrain);
        gallery(&mut stage, &ctx, name)?;
        if matches!(name, "Classic" | "Storybook") {
            menu(&stage, &ctx, name, false)?;
        }
    }
    Ok(())
}
