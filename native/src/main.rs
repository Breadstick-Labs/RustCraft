#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod controller;
mod game_app;
mod preview;
mod renderer;
mod scene;
mod slots;
mod terrain;
mod wordmark;

use rustcraft_voxel::Block;
use std::{error::Error, path::PathBuf};
fn smoke() -> anyhow::Result<()> {
    let directory = tempfile::tempdir()?;
    let (slot, mut world) = slots::Slot::create(directory.path(), "Package check".into(), 73)?;
    let y = 105;
    for x in [-17, -16] {
        world.set(x, y, -1, Block::Log);
    }
    slot.save(&world)?;
    drop(slot);
    let (path, _) = slots::list(directory.path())?
        .pop()
        .ok_or_else(|| anyhow::anyhow!("Missing world"))?;
    let (_, mut restored) = slots::Slot::open(path)?;
    for x in [-17, -16] {
        anyhow::ensure!(restored.get(x, y, -1) == Block::Log, "Lost chunk edit");
    }
    Ok(())
}
fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let window = match args.as_slice() {
        [] => false,
        [arg] if arg == "--smoke-test" => return smoke().map_err(Into::into),
        [arg] if arg == "--window-smoke" => true,
        _ => return Err("Use --smoke-test, --window-smoke, or launch without options.".into()),
    };
    let tmp = window.then(tempfile::tempdir).transpose()?;
    let root: PathBuf = match &tmp {
        Some(t) => t.path().to_path_buf(),
        None => slots::root()?,
    };
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        depth_buffer: 24,
        viewport: eframe::egui::ViewportBuilder::default()
            .with_icon(preview::app_icon())
            .with_inner_size([1280., 720.])
            .with_min_inner_size([480., 340.]),
        ..Default::default()
    };
    eframe::run_native(
        "RustCraft",
        options,
        Box::new(move |cc| Ok(Box::new(game_app::Desktop::new(cc, root, window)))),
    )?;
    Ok(())
}
