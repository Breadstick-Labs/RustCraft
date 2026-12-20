use super::*;

#[test]
fn freight_variants_and_cart_load_are_individually_identifiable() {
    let entries = catalog::items();
    let states = catalog::states(&entries);
    let mut labels = std::collections::BTreeSet::new();
    let mut models = std::collections::BTreeSet::new();
    for row in states.iter().filter(|r| r.block.launch_id() == 211) {
        assert_eq!(entries[row.item.unwrap()].stack, Stack::one(211));
        assert_eq!(
            row.matches("waterlogged", &entries),
            row.block.is_waterlogged()
        );
        let (_, label) = row.caption.split_once("211:0").unwrap();
        assert!(labels.insert(label));
        assert!(crate::machine_art::special(row.block));
        let vertices = crate::machine_art::portable(row.block);
        assert!(vertices.iter().all(|v| v.pos.iter().all(|n| n.is_finite())));
        models.insert(
            vertices
                .iter()
                .map(|v| v.pos.map(f32::to_bits))
                .collect::<Vec<_>>(),
        );
    }
    for b in Block::ALL.iter().copied().filter(|b| b.launch_id() == 211) {
        assert_eq!(Neighbors::Solo.track_pad(b), b);
        for layout in Neighbors::patterns().filter(|layout| layout.supports(b)) {
            let pad = layout.track_pad(b);
            let [_, [x, dy, z]] = layout.offsets() else {
                panic!("{layout:?}");
            };
            let read = |p: [i32; 3]| {
                if p == [0; 3] || layout.offsets().contains(&p) {
                    pad
                } else if p[1] < 0 || (*dy == 1 && p == [*x, 0, *z]) {
                    Block::Stone
                } else {
                    Block::Air
                }
            };
            let path = |p| rustcraft_voxel::vehicles::RailPath::at(p, pad, read);
            assert_eq!(path([0; 3]).rise(), (*dy == 1).then_some([*x, *z]));
            for &p in layout.offsets() {
                assert_eq!(path(p).rise(), None);
            }
            assert_eq!(pad.activator_rise(), None);
            assert_eq!(pad.activator_along_x(), *x != 0);
            assert_eq!(pad.is_waterlogged(), b.is_waterlogged());
            assert_eq!(pad.activator_powered(), b.activator_powered());
        }
    }
    assert_eq!(labels.len(), 24);
    assert_eq!(models.len(), 6);
    assert_eq!(catalog::cargo(Stack::one(408)), Some(Block::Hopper));
    for enabled in [true, false] {
        let mut vertices = vec![];
        crate::machine_art::vehicle(
            &mut vertices,
            [0.; 3],
            0.,
            rustcraft_voxel::vehicles::VehicleKind::HopperCart { enabled },
        );
        assert!(
            vertices
                .iter()
                .all(|v| v.pos.into_iter().all(f32::is_finite))
        );
        assert!(vertices.iter().any(|v| v.pos[1] > 0.55));
    }
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn all_activator_states_and_loaded_cart_through_the_actual_pack_pipeline() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let ctx = egui::Context::default();
    ctx.style_mut(|style| style.animation_time = 0.001);
    let mut stage = Stage::new(&ctx, state.clone(), &Art::default());
    let output = export::Readback::new(&state, [320, 240]);
    let icons = export::Readback::new(&state, [128, 128]);
    let items = catalog::items();
    for (name, art) in packs() {
        stage.gpu.apply_art(&stage.state.queue, &art);
        item_art::install(&ctx, &art.terrain);
        for id in [211, 408] {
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
            capture(&format!("{name}-{id}-Icon"), &icon)?;
            for view in VIEWS {
                let mut render = |entry| {
                    output.scene(&state, |target| {
                        stage.render(target, entry, view, Controls::default())
                    })
                };
                let image = render(Some(entry))?;
                assert_ne!(image, render(None)?);
                capture(&format!("{name}-{id}-{view:?}"), &image)?;
            }
            if id == 408 {
                for (side, yaw) in [
                    ("front", 0.),
                    ("side", 1.57),
                    ("back", std::f32::consts::PI),
                ] {
                    let image = output.scene(&state, |target| {
                        stage.render(
                            target,
                            Some(entry),
                            View::Model,
                            Controls {
                                yaw,
                                pitch: 0.32,
                                ..Default::default()
                            },
                        )
                    })?;
                    capture(&format!("{name}-{id}-{side}"), &image)?;
                }
            }
        }
        for block in Block::ALL.iter().copied().filter(|b| b.launch_id() == 211) {
            let connected = match block.activator_rise() {
                Some([1, 0]) => Neighbors::RiseEast,
                Some([-1, 0]) => Neighbors::RiseWest,
                Some([0, 1]) => Neighbors::RiseSouth,
                Some(_) => Neighbors::RiseNorth,
                _ if block.activator_along_x() => Neighbors::RowX,
                _ => Neighbors::RowZ,
            };
            for (view, neighbors, night) in [
                ("solo", Neighbors::Solo, false),
                ("row", connected, false),
                ("night", connected, true),
            ] {
                let image = output.scene(&state, |target| {
                    stage.render(
                        target,
                        None,
                        View::Model,
                        Controls {
                            state: Some(block),
                            neighbors,
                            night,
                            ..Default::default()
                        },
                    )
                })?;
                capture(&format!("{name}-{}-{view}", block.state_id()), &image)?;
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn cart_menu_title_and_inventory_fit_small_portrait_and_landscape() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let ctx = egui::Context::default();
    ctx.style_mut(|style| style.animation_time = 0.001);
    let mut stage = Stage::new(&ctx, state.clone(), &Art::default());
    for (name, art) in packs() {
        if matches!(name, "Classic" | "Storybook") {
            stage.gpu.apply_art(&stage.state.queue, &art);
            item_art::install(&ctx, &art.terrain);
            menu(&stage, &ctx, name, true)?;
        }
    }
    Ok(())
}
