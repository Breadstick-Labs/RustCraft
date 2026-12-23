//! Browser adapters for the same application, renderer and simulation as desktop.
pub(crate) mod online;
pub(crate) mod workers;
use std::{io, path::PathBuf};
use wasm_bindgen::prelude::*;

pub(crate) mod touch;
pub use touch::{
    hud_top, touch_belt, touch_cancel_use, touch_input, touch_jump_pair, touch_meal, touch_mode,
};

#[wasm_bindgen(module = "/src/web/platform.js")]
extern "C" {
    #[wasm_bindgen(catch)]
    async fn prepare() -> Result<(), JsValue>;
    pub fn capture(on: bool);
    pub fn gamepad_sample() -> Vec<f32>;
    pub fn gamepad_mode(active: bool, connected: bool, overlay: u8);
    pub fn manual_input() -> bool;
    pub fn mobile_layout() -> bool;
    pub fn escaped() -> bool;
    pub fn take_suspension() -> bool;
    pub fn inspect_item(text: &str);
    pub fn screen(name: &str, activity: &str, protect_tab: bool, resting: bool, chatting: bool);
    pub fn home();
    pub fn screenshot();
    fn movement(axis: u8) -> f32;
    fn unlocked_look() -> bool;
    pub fn volumes(title: f32, ambient: f32);
    pub fn play_samples(samples: &[f32], rate: u32, music: bool, pan: f32);
    pub fn saving() -> bool;
    pub fn storage_error() -> Option<String>;
}

pub fn mouse_motion(dt: f32, key_down: impl Fn(eframe::egui::Key) -> bool) -> eframe::egui::Vec2 {
    use eframe::egui::{Key, vec2};
    let mut motion = vec2(movement(0), movement(1));
    if unlocked_look() {
        let down = |key| u8::from(key_down(key)) as f32;
        let arrows = vec2(
            down(Key::ArrowRight) - down(Key::ArrowLeft),
            down(Key::ArrowDown) - down(Key::ArrowUp),
        );
        motion += arrows * (700. * dt.min(0.1));
    }
    motion
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}
pub fn get(key: &str) -> Option<String> {
    storage()?.get_item(&format!("rustcraft/{key}")).ok()?
}
pub fn set(key: &str, value: &str) -> io::Result<()> {
    storage()
        .and_then(|db| db.set_item(&format!("rustcraft/{key}"), value).ok())
        .ok_or_else(|| {
            io::Error::other("Browser storage unavailable. Check site permissions and free space.")
        })
}

#[wasm_bindgen]
pub async fn start(canvas: web_sys::HtmlCanvasElement) -> Result<(), JsValue> {
    prepare().await?;
    let root = PathBuf::new();
    let prefs = crate::preferences::Preferences::load(&root);
    let options = eframe::WebOptions {
        depth_buffer: 24,
        ..Default::default()
    };
    eframe::WebRunner::new()
        .start(
            canvas,
            options,
            Box::new(move |cc| {
                Ok(Box::new(crate::game_app::Desktop::new(
                    cc, root, prefs, false, None, None,
                )))
            }),
        )
        .await
}
