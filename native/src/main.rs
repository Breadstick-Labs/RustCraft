#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod explorer_art;
mod hud;
mod online;
mod panorama;
mod preview;
mod saves;
mod session;
mod sound;
mod terrain_art;
mod title;
mod view;

use app::Desktop;
use rustcraft::expedition::{Expedition, Movement};
use std::{error::Error, time::Duration};

fn smoke() -> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let slot = saves::new_slot(directory.path());
    let mut session = session::Session::new(Expedition::seeded("Native smoke")?);
    let player = session.game().explorer();
    let (x, y) = (player.x as i32 + 1, player.y as i32 + 6);
    assert!(session.edit(|g| g.mine(x, y)) > 0);
    let inventory = session.game().explorer().inventory;
    let selected = inventory
        .iter()
        .position(|&n| n > 0)
        .ok_or("Nothing collected")?;
    session.edit(|g| {
        g.select(selected);
        assert!(g.place(x, y));
    });
    session.advance(
        Duration::from_millis(100),
        Movement {
            walk: 1,
            ..Default::default()
        },
    );
    assert_eq!(session.game().tick(), 3);
    saves::write(&slot, session.game())?;
    let restored = saves::read(&slot)?;
    assert_eq!(restored.snapshot(), session.game().snapshot());
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let mode = args.next();
    if args.next().is_some() {
        return Err("Expected at most one option.".into());
    }
    if mode.as_deref() == Some("--smoke-test".as_ref()) {
        return smoke();
    }
    let window_smoke = mode.as_deref() == Some("--window-smoke".as_ref());
    if mode.is_some() && !window_smoke {
        return Err("Use --smoke-test, --window-smoke, or launch without options.".into());
    }
    let temporary = window_smoke.then(tempfile::tempdir).transpose()?;
    let directory = match &temporary {
        Some(t) => t.path().to_owned(),
        None => saves::directory()?,
    };
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_icon(preview::app_icon())
            .with_inner_size([1080.0, 680.0])
            .with_min_inner_size([420.0, 300.0]),
        ..Default::default()
    };
    eframe::run_native(
        "RustCraft",
        options,
        Box::new(move |cc| {
            crate::title::style(&cc.egui_ctx);
            Ok(Box::new(Desktop::new(directory, window_smoke)))
        }),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    /// Digests recorded by importing both browser exports into the exploration WASM.
    #[test]
    fn imported_browser_worlds_match_at_rest_and_after_sixty_ticks() {
        let cases: &[(&[u8], &str, &str)] = &[
            (
                include_bytes!("../../tests/fixtures/edited-v1.faultglass"),
                "8d11103b4a26257ec3e7b363c4902fb94a4c77c7eec4e5ab01f07b6f03d06590",
                "d018bac77783a71e64b29161efde4c026d6e1e7c8d940480236ac2a92d62e9d8",
            ),
            (
                include_bytes!("../../tests/fixtures/edited-v2.faultglass"),
                "631b91bea44da7bbef979e647d9bac4fb71627bc4e7687e700e7690351b0d640",
                "b89484455d12663ef1cba0a6b96f6605d1407a6ccbf2951b522e9c18eb3ed586",
            ),
        ];
        for &(bytes, before, after) in cases {
            let mut game = Expedition::restore(bytes).unwrap();
            assert_eq!(format!("{:x}", Sha256::digest(game.snapshot())), before);
            for _ in 0..60 {
                game.step(Movement::default());
            }
            assert_eq!(format!("{:x}", Sha256::digest(game.snapshot())), after);
        }
    }

    #[test]
    fn parallel_window_forks_and_broken_import_preserves_original() {
        let dir = tempfile::tempdir().unwrap();
        let path = saves::new_slot(dir.path());
        let (original, _first) = saves::claim(dir.path(), path.clone()).unwrap();
        let (fork, _second) = saves::claim(dir.path(), path.clone()).unwrap();
        assert_ne!(original, fork);
        let game = Expedition::seeded("Quartz").unwrap();
        saves::write(&path, &game).unwrap();
        let bad = dir.path().join("incomplete.rustcraft");
        std::fs::write(&bad, b"FGLS").unwrap();
        assert!(saves::read(&bad).is_err());
        assert_eq!(saves::read(&path).unwrap().snapshot(), game.snapshot());
    }
}

#[cfg(test)]
mod lan_ui_test;
