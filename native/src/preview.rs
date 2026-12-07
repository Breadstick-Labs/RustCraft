//! The graphical package check can save title and gameplay previews from the real framebuffer.
use eframe::egui::{self, ColorImage};
use std::{env, path::PathBuf};

pub struct WindowSmoke {
    frame: u32,
    directory: Option<PathBuf>,
    requested_world: bool,
    captured_title: bool,
    captured_world: bool,
}

impl WindowSmoke {
    pub fn new() -> Self {
        Self {
            frame: 0,
            directory: env::var_os("RUSTCRAFT_PREVIEW_DIR").map(PathBuf::from),
            requested_world: false,
            captured_title: false,
            captured_world: false,
        }
    }

    /// Return true once when the smoke test should create its disposable world.
    pub fn frame(&mut self, ctx: &egui::Context, tick: Option<u32>) -> bool {
        self.frame += 1;
        if let Some(dir) = &self.directory {
            if self.frame == 110 {
                std::fs::create_dir_all(dir).expect("create preview folder");
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(
                    "title",
                )));
            }
            let capture_tick = if env::var("RUSTCRAFT_PREVIEW_SCENE").as_deref() == Ok("end") {
                75
            } else {
                30
            };
            if tick.is_some_and(|t| t >= capture_tick) && !self.requested_world {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(
                    "explore",
                )));
                self.requested_world = true;
            }
            let capture = ctx.input(|input| {
                input.events.iter().find_map(|event| {
                    let egui::Event::Screenshot {
                        user_data, image, ..
                    } = event
                    else {
                        return None;
                    };
                    let name = *user_data.data.as_ref()?.downcast_ref::<&'static str>()?;
                    Some((name, image.clone()))
                })
            });
            if let Some((name, image)) = capture {
                save_png(&dir.join(format!("{name}.png")), &image);
                match name {
                    "title" => self.captured_title = true,
                    "explore" => self.captured_world = true,
                    _ => (),
                }
            }
            if self.captured_world {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            assert!(
                self.frame < 1200,
                "Renderer timed out while capturing previews"
            );
            self.captured_title && tick.is_none()
        } else {
            if self.frame >= 8 && tick.is_some_and(|t| t >= 2) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            self.frame == 2
        }
    }
}

fn save_png(path: &std::path::Path, image: &ColorImage) {
    let pixels: Vec<_> = image
        .pixels
        .iter()
        .flat_map(|color| color.to_array())
        .collect();
    image::save_buffer(
        path,
        &pixels,
        image.width() as u32,
        image.height() as u32,
        image::ColorType::Rgba8,
    )
    .expect("write native framebuffer PNG");
}

pub fn app_icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
        .expect("valid embedded RustCraft icon")
}
