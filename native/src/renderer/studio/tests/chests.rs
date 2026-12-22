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
    ] {
        let controls = Controls {
            state: Some(block),
            pitch: 0.08,
            yaw: -0.19,
            zoom: -0.34,
            ..Default::default()
        };
        let mut previous = None;
        for degrees in [0, 45, 90] {
            let (s, c) = (degrees as f32).to_radians().sin_cos();
            stage.gpu.lids[0] = [
                [8.5, controls.stage_y() as f32 + 0.5, 8.5, 0.5],
                [0., 1., s, c],
            ];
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
    Ok(())
}
