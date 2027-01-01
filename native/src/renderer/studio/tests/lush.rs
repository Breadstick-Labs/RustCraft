//! Exercise both themed packs through the same renderer that feeds Studio.
use super::*;
use anyhow::Result;
use image::RgbaImage;
use rustcraft_survival::Slot;
use std::collections::HashSet;

fn capture(name: &str, image: &RgbaImage) -> Result<()> {
    if let Some(folder) = std::env::var_os("RUSTCRAFT_UNDERGROWTH_SCREENSHOTS") {
        image.save(Path::new(&folder).join(format!("{name}.png")))?;
    }
    Ok(())
}

#[test]
fn dripleaf_preview_keeps_the_selected_half_and_drains_only_its_companion() {
    for turn in 0..4 {
        for upper in [false, true] {
            for wet in [false, true] {
                let subject = Block::small_leaf(turn, upper, wet);
                let pair = small_pair(subject);
                assert_eq!(pair[usize::from(upper)], subject);
                assert_eq!(
                    pair[usize::from(!upper)],
                    Block::small_leaf(turn, !upper, false)
                );
            }
        }
    }
}

#[test]
fn all_plants_have_shared_source_faces_and_real_belt_entries() {
    use crate::textures::lush::{index, selector, source};
    let mut material = HashSet::new();
    let items = catalog::items();
    let mut states = 0;
    for &block in Block::ALL.iter().filter(|b| b.is_garden()) {
        let id = block.launch_id();
        let stack = Stack::one(id);
        let entry = items.iter().find(|entry| entry.stack == stack).unwrap();
        assert_eq!(item_art::material_stack(block), stack);
        assert_eq!(entry.block.unwrap().launch_id(), id);
        assert_eq!(entry.tiles.sprite.is_some(), item_art::sprite_item(id));
        assert_eq!(
            hanging_anchor(block).is_some(),
            matches!(id, 190 | 195 | 196 | 199)
        );
        for face in 0..3 {
            let chosen = selector(block, face);
            assert!(index(chosen).is_some());
            assert_eq!(terrain::tile_index(terrain::face_tile(block, face)), chosen);
            assert_eq!(terrain::source_tile(block, face), source(chosen));
            assert!(source(chosen) < 384);
        }
        material.insert(id);
        states += 1;
    }
    assert_eq!(states, 151);
    assert_eq!(material.len(), 20);
}

#[test]
#[ignore = "requires a WGPU adapter"]
fn village_gardens_and_cave_plants_in_both_looks() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let ctx = egui::Context::default();
    let mut stage = Stage::new(&ctx, state, &Art::default());
    let state = stage.state.clone();
    let output = export::Readback::new(&state, [320, 240]);
    let slots = export::Readback::new(&state, [128, 128]);
    let entries = catalog::items();
    for look in Look::ALL {
        let art = Art::builtin(look);
        let name = look.name();
        stage.gpu.apply_art(&stage.state.queue, &art);
        item_art::install(&ctx, &art.terrain);
        let mut appearances = HashSet::new();
        let blank = |v| {
            slots.paint(&ctx, &state, |ctx| {
                let painter = ctx.layer_painter(egui::LayerId::background());
                item_art::paint_slot(&painter, ctx.screen_rect().shrink(8.), Slot::Belt(0), v);
            })
        };
        let empty = blank(None)?;
        for id in 182..=201 {
            let stack = Stack::one(id);
            let row = entries.iter().find(|e| e.stack == stack).unwrap();
            let icon = blank(Some(stack))?;
            assert_ne!(icon, empty, "missing {id} slot");
            assert!(
                appearances.insert(icon.as_raw().clone()),
                "duplicate {id} slot"
            );
            capture(&format!("{name}-{id}-Icon"), &icon)?;
            for view in VIEWS {
                let mut show = |e| {
                    output.scene(&state, |target| {
                        stage.render(target, e, view, Controls::default())
                    })
                };
                let frame = show(Some(row))?;
                assert_ne!(frame, show(None)?, "{name}-{id}-{view:?}");
                capture(&format!("{name}-{id}-{view:?}"), &frame)?;
            }
        }
        for &b in Block::ALL.iter().filter(|b| b.is_garden()) {
            for (view, yaw, night, underside) in [
                ("day", 0., false, false),
                ("night", 2.1, true, false),
                ("under", 0., false, true),
            ] {
                let frame = output.scene(&state, |target| {
                    stage.render(
                        target,
                        None,
                        View::Model,
                        Controls {
                            state: Some(b),
                            yaw,
                            night,
                            underside,
                            ..Default::default()
                        },
                    )
                })?;
                capture(&format!("{name}-{}-{b:?}-{view}", b.state_id()), &frame)?;
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires a WGPU adapter"]
fn spore_blossom_particles_move_independently_of_the_terrain_mesh() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    let set = |stage: &mut Stage, source| {
        for x in [6, 8, 10] {
            for z in [5, 8] {
                stage.world.set(x, Y + 4, z, Block::MossBlock);
                stage.world.set(x, Y + 3, z, source);
            }
        }
    };
    set(&mut stage, Block::SporeBlossom);
    mesh(&stage.state, &stage.world, &mut stage.gpu.columns);
    let mut life = crate::avatars::Cast::default();
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        let mut changes = HashSet::new();
        for t in [6000, 6004, 6008, 6012, 6016, 6020, 6024, 6028, 6032, 6036] {
            life.time = t;
            // Leave the flower and its animated calyx in the GPU mesh.
            // Only the authoritative particle sources differ between images.
            set(&mut stage, Block::Air);
            let empty = super::elixirs::actors(&mut stage, &life, None, 8.)?;
            set(&mut stage, Block::SporeBlossom);
            let active = super::elixirs::actors(&mut stage, &life, None, 8.)?;
            let changed = active
                .pixels()
                .zip(empty.pixels())
                .enumerate()
                .filter_map(|(i, (a, b))| (a != b && a[1] > a[0] && a[1] > a[2]).then_some(i))
                .collect::<Vec<_>>();
            if !changed.is_empty() {
                changes.insert(changed);
            }
            if let Some(dir) = std::env::var_os("RUSTCRAFT_SPORE_SCREENSHOTS") {
                for (tag, image) in [("motes", &active), ("control", &empty)] {
                    image.save(Path::new(&dir).join(format!("{look:?}-{t}-{tag}.png")))?;
                }
            }
        }
        eprintln!("{look:?} distinct spore frames {}", changes.len());
        assert!(changes.len() >= 6);
    }
    Ok(())
}
