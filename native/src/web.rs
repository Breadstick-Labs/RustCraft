//! Browser adapters for the same application, renderer and simulation as desktop.
pub(crate) mod online;
use std::{io, path::PathBuf};
use wasm_bindgen::prelude::*;

pub(crate) mod touch;
pub use touch::{
    hud_top, touch_belt, touch_cancel_use, touch_input, touch_jump_pair, touch_meal, touch_mode,
    touch_sneak, touch_sprint,
};

#[wasm_bindgen(module = "/src/web/platform.js")]
extern "C" {
    #[wasm_bindgen(catch)]
    async fn prepare() -> Result<(), JsValue>;
    pub fn capture(on: bool);
    pub fn menu_keys(on: bool);
    pub fn control_hints(look: &str, use_button: i8);
    pub fn gamepad_sample() -> Vec<f32>;
    pub fn gamepad_mode(active: bool, connected: bool, overlay: u8);
    pub fn take_chat_dismissal() -> bool;
    pub fn manual_input() -> bool;
    pub fn mobile_layout() -> bool;
    pub fn escaped() -> bool;
    pub fn take_suspension() -> bool;
    pub fn inspect_item(text: &str);
    pub fn screen(
        name: &str,
        activity: &str,
        protect_tab: bool,
        resting: bool,
        view: &str,
        debug: bool,
        mounted: bool,
        chatting: bool,
    );
    pub fn home();
    pub fn screenshot();
    pub fn fullscreen();
    fn movement(axis: u8) -> f32;

    pub fn volumes(title: f32, ambient: f32);
    pub fn play_samples(samples: &[f32], rate: u32, music: bool, pan: f32);
    pub fn saving() -> bool;
    pub fn problem() -> bool;
    pub fn storage_error() -> Option<String>;
}

pub fn mouse_motion() -> eframe::egui::Vec2 {
    eframe::egui::vec2(movement(0), movement(1))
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

#[wasm_bindgen(module = "/src/web/benchmark.js")]
extern "C" {
    fn benchmark_route() -> Option<String>;
    pub(crate) fn benchmark_scale() -> u8;
    pub(crate) fn benchmark_thermal() -> bool;
    pub(crate) fn benchmark_mark(name: &str);
    pub(crate) fn benchmark_report(report: &str);
}

#[wasm_bindgen]
pub async fn start(canvas: web_sys::HtmlCanvasElement) -> Result<(), JsValue> {
    prepare().await?;
    let root = PathBuf::new();
    use crate::benchmark::{Presentation, Request, Route, Timing};
    let route = match benchmark_route().as_deref() {
        Some("camera") => Some(Route::Camera),
        Some("land") => Some(Route::Land),
        Some("water") => Some(Route::Water),
        Some("cave") => Some(Route::Cave),
        Some("pan") => Some(Route::Pan),
        _ => None,
    };
    // Only synthetic routes can run from a URL. They have neither a live
    // slot nor a writer and ignore the player's saved display preferences.
    let prefs = if route.is_some() {
        Default::default()
    } else {
        crate::preferences::Preferences::load(&root)
    };
    let request = route.map(|route| Request {
        path: PathBuf::new(),
        route,
        presentation: Presentation {
            timing: Timing::Gameplay,
            frame_limit: 0,
            queue_depth: None,
        },
    });
    let done = request.as_ref().map(|_| std::sync::mpsc::channel().0);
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
                    cc, root, prefs, false, request, done,
                )))
            }),
        )
        .await
}
