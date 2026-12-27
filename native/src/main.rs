#![cfg_attr(
    all(target_os = "windows", not(feature = "item-studio")),
    windows_subsystem = "windows"
)]

mod audio;
mod avatars;
mod benchmark;
mod chest;
mod chime;
mod connection;
mod contact;
mod controller;
mod ending;
mod field_art;
#[cfg(not(target_arch = "wasm32"))]
mod folders;
mod game_app;
mod held;
#[cfg(feature = "interaction-trace")]
mod interaction;
mod item_art;
mod lake;
mod machine_art;
mod navigation;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
use web::{online, workers};
#[cfg(not(target_arch = "wasm32"))]
mod online;
mod preferences;
mod preview;
mod renderer;
mod resolution;
mod scene;
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
mod score;
mod skin;
mod slots;
mod streaming;
#[cfg(not(target_arch = "wasm32"))]
mod survival_check;
mod survival_ui;
mod terrain;
mod textures;
#[cfg(not(target_arch = "wasm32"))]
mod updates;
mod vital_hud;
#[cfg(target_os = "windows")]
mod windows_gpu;
mod wordmark;
#[cfg(not(target_arch = "wasm32"))]
mod workers;

#[cfg(not(target_arch = "wasm32"))]
use rustcraft_voxel::Block;
#[cfg(not(target_arch = "wasm32"))]
use std::{error::Error, path::PathBuf};

#[cfg(not(target_arch = "wasm32"))]
const GAME_TITLE: &str = concat!("RustCraft ", env!("CARGO_PKG_VERSION"));

#[cfg(not(target_arch = "wasm32"))]
fn game_window(size: [f32; 2]) -> eframe::egui::ViewportBuilder {
    // The app ID used for window persistence stays stable between releases.
    eframe::egui::ViewportBuilder::default()
        .with_title(GAME_TITLE)
        .with_icon(preview::app_icon())
        .with_inner_size(size)
        .with_min_inner_size([480., 340.])
}

#[cfg(not(target_arch = "wasm32"))]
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
#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    #[cfg(feature = "item-studio")]
    if args.first().is_some_and(|arg| arg == "--item-studio") {
        return renderer::studio::run(&args[1..]);
    }
    if args.first().is_some_and(|arg| arg == "--slot") {
        let [_, action, folder, rest @ ..] = args.as_slice() else {
            return Err("Use --slot ACTION WORLD [NEW_DESTINATION]".into());
        };
        if rest.len() > 1 {
            return Err("Expected a single destination".into());
        }
        println!(
            "{}",
            slots::Slot::maintain(
                action.to_str().ok_or("Invalid action")?,
                std::path::Path::new(folder),
                rest.first().map(std::path::Path::new)
            )?
        );
        return Ok(());
    }
    let mut connect = None;
    let benchmark_path = match args.as_slice() {
        [arg, path] => benchmark::Route::parse(arg).map(|route| (PathBuf::from(path), route)),
        _ => None,
    };
    let window = match args.as_slice() {
        [] => false,
        [arg] if arg == "--version" || arg == "-V" => {
            println!("{GAME_TITLE}");
            return Ok(());
        }
        _ if benchmark_path.is_some() => false,
        [flag, address] if flag == "--join" || flag == "--peer-smoke" => {
            connect = Some((
                address.to_str().ok_or("Invalid address")?.parse()?,
                flag == "--peer-smoke",
            ));
            false
        }
        [arg] if arg == "--smoke-test" => {
            return smoke()
                .and_then(|_| survival_check::run())
                .map_err(Into::into);
        }
        [arg] if arg == "--window-smoke" => true,
        _ => {
            return Err(
                "Use --join IP:PORT, --smoke-test, --window-smoke, --benchmark FILE, --benchmark-pan FILE, --benchmark-land FILE, --benchmark-water FILE, --benchmark-cave FILE, --benchmark-walk FILE, --benchmark-flight FILE, --benchmark-crowd FILE, or launch without options."
                    .into(),
            );
        }
    };
    let tmp = (window || benchmark_path.is_some())
        .then(tempfile::tempdir)
        .transpose()?;
    let root: PathBuf = match &tmp {
        Some(t) => t.path().to_path_buf(),
        None => slots::root()?,
    };
    let bench = benchmark_path.is_some();
    let mut prefs = preferences::Preferences::load(&root);
    let presentation = bench.then(benchmark::Presentation::from_env).transpose()?;
    if let Some(options) = presentation {
        prefs.vsync = options.timing == benchmark::Timing::Vsync;
        prefs.frame_limit = options.frame_limit;
    }
    let vsync = window || prefs.vsync;
    let queue_depth = match presentation {
        Some(options) => options.queue_depth,
        None => benchmark::Presentation::gameplay_queue(vsync),
    };
    let size = if bench {
        benchmark::framebuffer().map(|n| n as f32)
    } else {
        [1280., 720.]
    };
    #[cfg(target_os = "windows")]
    let mut setup = windows_gpu::setup();
    #[cfg(not(target_os = "windows"))]
    let mut setup = eframe::egui_wgpu::WgpuSetup::default();
    if std::env::var_os("RUSTCRAFT_FRAME_TRACE").is_some()
        && std::env::var("RUSTCRAFT_TRACE_GPU").as_deref() == Ok("1")
        && let eframe::egui_wgpu::WgpuSetup::CreateNew(options) = &mut setup
    {
        let original = options.device_descriptor.clone();
        options.device_descriptor = std::sync::Arc::new(move |adapter| {
            let mut desc = original(adapter);
            let timer = adapter.features() & wgpu::Features::TIMESTAMP_QUERY;
            if timer.is_empty() {
                eprintln!("World timestamps unavailable on this adapter");
            }
            desc.required_features |= timer;
            desc
        });
    }
    let options = eframe::NativeOptions {
        persist_window: !bench,
        vsync,
        wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
            wgpu_setup: setup,
            desired_maximum_frame_latency: queue_depth,
            present_mode: if vsync {
                wgpu::PresentMode::AutoVsync
            } else {
                wgpu::PresentMode::AutoNoVsync
            },
            ..Default::default()
        },
        renderer: eframe::Renderer::Wgpu,
        depth_buffer: 24,
        viewport: game_window(size),
        ..Default::default()
    };
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    eframe::run_native(
        "RustCraft",
        options,
        Box::new(move |cc| {
            let mut game = game_app::Desktop::new(
                cc,
                root,
                prefs,
                window,
                benchmark_path
                    .zip(presentation)
                    .map(|((path, route), presentation)| benchmark::Request {
                        path,
                        route,
                        presentation,
                    }),
                bench.then_some(done_tx),
            );
            if !window && !bench && !connect.is_some_and(|(_, probe)| probe) {
                game.updates.start();
            }
            if let Some((address, probe)) = connect {
                game.direct(address, probe);
            }
            Ok(Box::new(game))
        }),
    )?;
    if bench {
        done_rx.try_recv().map_err(|_| {
            std::io::Error::other("Benchmark window closed before the route finished")
        })??;
    }
    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn game_window_displays_the_package_version() {
    let window = game_window([1280., 720.]);
    assert_eq!(
        window.title.unwrap_or_default(),
        format!("RustCraft {}", env!("CARGO_PKG_VERSION"))
    );
}
