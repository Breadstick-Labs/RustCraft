// The standalone app only needs these parts of the native engine.
mod avatars;
mod chest;
// Shared prediction bound used in contact shadows.
mod connection;
mod contact;
mod ending;
#[allow(unused_imports, reason = "The player uses the sign editor re-export.")]
mod field_art;
mod held;
mod item_art;
mod machine_art;
mod preview;
mod renderer;
mod resolution;
mod skin;
mod terrain;
mod textures;
#[cfg(target_os = "windows")]
mod windows_gpu;

// The character preview also shares the menu's visual styling.
mod game_app {
    pub(crate) mod pad_ui;
    pub(crate) mod theme;
    pub(crate) use theme::{dialog, heading, menu_frame, menu_style, primary};
}
