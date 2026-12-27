//! Standalone Studio. Share the game's art and render passes directly.
//! No game startup, save slots, multiplayer clients or update installer.
#![allow(
    dead_code,
    reason = "The player target checks game-only paths in these shared modules."
)]

// Browser Studio is driven by the module worker through wasm-bindgen.
#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(feature = "interaction-trace")]
mod interaction;

include!("studio_engine.rs");

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [arg] if arg == "--version" || arg == "-V" => {
            println!("RustCraft Studio {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        [arg] if arg == "--help" || arg == "-h" => {
            println!(
                "RustCraft Studio {}\n\n{}\n\nOpen without arguments for the catalog, or use edit to open the script editor.\nUse --smoke-test to check the built-in examples without a GPU.",
                env!("CARGO_PKG_VERSION"),
                renderer::studio::USAGE
            );
            Ok(())
        }
        _ => renderer::studio::run(&args),
    }
}
