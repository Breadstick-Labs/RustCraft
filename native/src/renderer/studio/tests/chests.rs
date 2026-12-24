use super::*;

#[test]
#[ignore = "needs a WGPU adapter"]
fn barrel_lids_only_open_the_watched_cell() -> anyhow::Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let ctx = egui::Context::default();
    let mut stage = Stage::new(&ctx, state, &Art::default());
    let mut life = Life::default();
    life.time = 6000;
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        for turn in 0..6 {
            let block = Block::Barrel.barrel_pose(turn, false);
            let [x, y, z] = block.barrel_front();
            // Place the second barrel to camera right, touching the first.
            let cells = [[8, Y + 5, 8], [8 + z + y.abs(), Y + 5, 8 - x]];
            for [a, b, c] in cells {
                stage.world.set(a, b, c, block);
            }
            mesh(&stage.state, &stage.world, &mut stage.gpu.columns);
            let centers = cells.map(|cell| chest::center(cell, block));
            let focus = (centers[0] + centers[1]) * 0.5;
            let mut eye = focus + Vec3::from(block.barrel_front().map(|n| n as f32)) * 3.;
            if y != 0 {
                eye.z += 0.2; // Keep the view off the camera's vertical axis.
            }
            // Reuse the same closed terrain mesh for all three frames.
            stage.gpu.lids = Default::default();
            let closed = elixirs::actors_from(&mut stage, &life, None, focus, eye)?;
            for (i, center) in centers.into_iter().enumerate() {
                stage.gpu.lids[0] = chest::transform(block, center, 0.);
                let opened = elixirs::actors_from(&mut stage, &life, None, focus, eye)?;
                let mut changed = [0usize; 2];
                for (u, v, pixel) in opened.enumerate_pixels() {
                    if pixel != closed.get_pixel(u, v) {
                        changed[usize::from(u >= opened.width() / 2)] += 1;
                    }
                }
                assert!(
                    changed[i] > 500 && changed[1 - i] == 0,
                    "{look:?} {block:?} viewing {i} changed {changed:?} pixels"
                );
            }
            for [a, b, c] in cells {
                stage.world.set(a, b, c, Block::Air);
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn chest_lids_rotate_in_the_world_pass() -> anyhow::Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let ctx = egui::Context::default();
    let mut stage = Stage::new(&ctx, state.clone(), &Art::default());
    let output = export::Readback::new(&state, [384, 384]);
    for block in [
        Block::Chest,
        Block::TrappedChest,
        Block::EnderChest,
        Block::CopperChest,
        Block::Chest.chest_pose(2, 1),
        Block::CopperChest.chest_pose(2, 2),
    ] {
        let mut controls = Controls {
            state: Some(block),
            pitch: 0.08,
            yaw: -0.19,
            zoom: -0.34,
            ..Default::default()
        };
        let mut previous = None;
        for degrees in [0, 45, 90] {
            controls.lid = degrees as f32;
            let image = output.scene(&state, |target| {
                stage.render(target, None, View::Model, controls)
            })?;
            if let Some(dir) = std::env::var_os("RUSTCRAFT_CHEST_SCREENSHOTS") {
                image.save(Path::new(&dir).join(format!("{block:?}-{degrees}.png")))?;
            }
            if let Some(last) = previous.replace(image) {
                let changed = last
                    .pixels()
                    .zip(previous.as_ref().unwrap().pixels())
                    .filter(|(a, b)| a != b)
                    .count();
                assert!(
                    changed > 1000,
                    "{block:?} {degrees} degrees changed only {changed} pixels"
                );
            }
        }
    }
    let items = catalog::items();
    for id in [342, 621, 631] {
        let item = items.iter().find(|e| e.stack.id == id).unwrap();
        assert_eq!(
            preview_chest(item.placed(), Some(item.stack)),
            Some(Block::Chest)
        );
        let render = |stage: &mut Stage, lid| {
            output.scene(&state, |target| {
                stage.render(
                    target,
                    Some(item),
                    View::Model,
                    Controls {
                        lid,
                        ..Default::default()
                    },
                )
            })
        };
        assert!(
            render(&mut stage, 0.)? != render(&mut stage, 90.)?,
            "stationary vehicle lid {id}"
        );
    }
    Ok(())
}

#[test]
fn chest_size_preserves_facing_finish_and_ender_restriction() {
    for &b in Block::ALL.iter().filter(|b| b.is_chest()) {
        let large = Controls {
            large: Some(true),
            ..Default::default()
        }
        .chest_size(b);
        assert_eq!(large.chest_turn(), b.chest_turn());
        assert_eq!(large.chest_partner([0; 3]).is_some(), b.launch_id() != 240);
        let single = Controls {
            large: Some(false),
            ..Default::default()
        }
        .chest_size(large);
        assert_eq!(single.chest_side(), 0);
        assert_eq!(
            item_art::material_stack(single),
            item_art::material_stack(b)
        );
        assert_eq!(Controls::default().chest_size(b), b);
    }
}

#[test]
fn shulker_catalog_has_six_distinct_poses_per_dye() {
    let items = catalog::items();
    let states = catalog::states(&items);
    for id in 4337..=4353 {
        let entries: Vec<_> = items.iter().filter(|e| e.stack.id == id).collect();
        assert_eq!(entries.len(), 1);
        let entry = entries[0];
        let b = entry.placed().unwrap();
        assert_eq!(b.shulker_face(), [0, 1, 0]);
        assert_eq!(preview_chest(Some(b), None), Some(b));
        for label in ["up", "down", "north", "east", "south", "west"] {
            let rows = states
                .iter()
                .filter(|s| {
                    s.block.launch_id() == id && s.matches(&format!("facing {label}"), &items)
                })
                .collect::<Vec<_>>();
            assert_eq!(rows.len(), 1);
            let state = rows[0];
            assert_eq!(items[state.item.unwrap()].stack, Stack::one(id));
            assert_eq!(state.tiles.procedural, Some("textures::shulker"));
            assert_eq!(state.list_name(&items), &entry.name);
        }
    }
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn shulker_world_lid_motion_and_portable_views() -> anyhow::Result<()> {
    use rustcraft_survival::Slot;
    let state = export::headless(&WgpuConfiguration::default())?;
    let ctx = egui::Context::default();
    let mut stage = Stage::new(&ctx, state.clone(), &Art::default());
    let images = export::Readback::new(&state, [256, 256]);
    let slots = export::Readback::new(&state, [48, 48]);
    let items = catalog::items();
    for look in Look::ALL {
        let art = Art::builtin(look);
        stage.gpu.apply_art(&stage.state.queue, &art);
        item_art::install(&ctx, &art.terrain);
        let mut seen = Vec::new();
        for id in (4337..=4353).chain([683, 54]) {
            let entry = items.iter().find(|e| e.stack == Stack::one(id)).unwrap();
            let save = |label: &str, image: &image::RgbaImage| -> anyhow::Result<()> {
                if let Some(dir) = std::env::var_os("RUSTCRAFT_SHULKER_SCREENSHOTS") {
                    image.save(Path::new(&dir).join(format!("{look:?}-{id}-{label}.png")))?;
                }
                Ok(())
            };
            let icon = |s| {
                slots.paint(&ctx, &state, |ctx| {
                    let painter = ctx.layer_painter(egui::LayerId::background());
                    item_art::paint_slot(&painter, ctx.screen_rect(), Slot::Belt(0), s);
                })
            };
            let slot = icon(Some(entry.stack))?;
            assert!(
                slot != icon(None)? && !seen.contains(&slot),
                "{look:?} {id}"
            );
            if entry.stack.is_shulker_box() {
                assert!(
                    slot == icon(Some(Stack {
                        meta: 6,
                        ..entry.stack
                    }))?
                );
            }
            save("Icon", &slot)?;
            seen.push(slot);
            let mut draw = |e: Option<&Entry>, view, c| {
                images.scene(&state, |target| stage.render(target, e, view, c))
            };
            for view in VIEWS {
                let image = draw(Some(entry), view, Controls::default())?;
                assert!(image != draw(None, view, Controls::default())?);
                save(&format!("{view:?}"), &image)?;
                if entry.stack.is_shulker_box() && view == View::Drop {
                    let mut packed = entry.clone();
                    packed.stack.meta = 6;
                    assert!(image == draw(Some(&packed), view, Controls::default())?);
                }
            }
            if !entry.stack.is_shulker_box() {
                continue;
            }
            for (label, zoom) in [("Near", 0.), ("Walk", -0.8)] {
                let picture = draw(
                    Some(entry),
                    View::Hand,
                    Controls {
                        pin: entry.placed(),
                        zoom,
                        yaw: 0.48,
                        ..Default::default()
                    },
                )?;
                save(label, &picture)?;
            }
            let socket = draw(
                Some(entry),
                View::Model,
                Controls {
                    underside: true,
                    ..Default::default()
                },
            )?;
            save("Socket", &socket)?;
            for &b in Block::ALL.iter().filter(|b| b.launch_id() == id) {
                let [x, y, z] = b.shulker_face();
                let yaw = (x as f32).atan2(z as f32);
                let mut previous = None;
                let mut closed = None;
                for (label, lid) in [
                    ("closed", 0.),
                    ("turn", 135.),
                    ("open", 270.),
                    ("reset", 0.),
                ] {
                    let picture = draw(
                        None,
                        View::Model,
                        Controls {
                            state: Some(b),
                            lid,
                            yaw,
                            underside: y < 0,
                            pitch: if y < 0 { 0.58 } else { -0.08 },
                            ..Default::default()
                        },
                    )?;
                    save(&format!("{b:?}-{label}"), &picture)?;
                    if let Some(last) = previous.replace(picture.clone()) {
                        let changed = last
                            .pixels()
                            .zip(picture.pixels())
                            .filter(|(a, b)| a != b)
                            .count();
                        assert!(changed > 250, "{look:?} {b:?} {label} {changed}");
                    }
                    if label == "closed" {
                        closed = Some(picture);
                    } else if label == "reset" {
                        assert!(closed == Some(picture));
                    }
                }
            }
            for neighbors in [Neighbors::Floor, Neighbors::Wall] {
                let picture = draw(
                    Some(entry),
                    View::Model,
                    Controls {
                        neighbors,
                        night: neighbors == Neighbors::Wall,
                        ..Default::default()
                    },
                )?;
                save(&format!("{neighbors:?}"), &picture)?;
            }
        }
    }
    Ok(())
}
