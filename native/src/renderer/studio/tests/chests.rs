use super::*;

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
