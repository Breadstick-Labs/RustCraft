//! The graphical package check can save title and gameplay previews from the real framebuffer.
use eframe::egui::{self, ColorImage};
use std::{env, path::PathBuf};

pub struct WindowSmoke {
    pub mining: bool,
    pub demo: bool,
    pub demo_frames: u32,
    pub pickups: bool,
    frame: u32,
    title_start: u32,
    title_frames: u32,
    waiting: u32,
    directory: Option<PathBuf>,
    scenic: bool,
    capture_tick: u32,
    requested_world: bool,
    captured_title: bool,
    captured_world: bool,
}

impl WindowSmoke {
    pub fn new() -> Self {
        let scene = env::var("RUSTCRAFT_PREVIEW_SCENE").unwrap_or_default();
        let directory = env::var_os("RUSTCRAFT_PREVIEW_DIR").map(PathBuf::from);
        Self::for_scene(&scene, directory)
    }

    fn for_scene(scene: &str, directory: Option<PathBuf>) -> Self {
        Self {
            frame: 0,
            demo_frames: 0,
            demo: matches!(scene, "demo" | "pickups"),
            pickups: scene == "pickups",
            // First sampled frame at 30 fps, independent of the PNG numbering.
            title_start: env::var("RUSTCRAFT_PREVIEW_TITLE_START")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0),
            waiting: 0,
            mining: scene == "mining",
            title_frames: env::var("RUSTCRAFT_PREVIEW_TITLE_FRAMES")
                .ok()
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(0)
                .min(1800),
            scenic: matches!(
                scene,
                "irrigation"
                    | "irrigation-side"
                    | "wheat"
                    | "character"
                    | "builder"
                    | "cabin"
                    | "palette"
                    | "interior"
                    | "inventory"
                    | "outfit"
            ),
            capture_tick: if matches!(scene, "end" | "archery") {
                75
            } else {
                30
            },
            directory,
            requested_world: false,
            captured_title: false,
            captured_world: false,
        }
    }

    // Hold a still while the renderer finishes the horizon. Otherwise growth
    // and fluid updates can keep rebuilding nearby meshes for the whole shot.
    pub fn hold_scene(&self, tick: u32) -> bool {
        self.directory.is_some() && self.scenic && tick >= self.capture_tick
    }

    fn ready(&self, tick: u32, terrain_ready: bool) -> bool {
        tick >= self.capture_tick && (!self.scenic || terrain_ready)
    }

    // Advance by exactly one frame, independent of PNG compression and display
    // pacing. Leave time for the UI to finish laying out before frame zero.
    pub fn title_seconds(&self) -> Option<f64> {
        (self.title_frames != 0)
            .then(|| (f64::from(self.title_start) + f64::from(self.frame.saturating_sub(9))) / 30.)
    }

    /// Return true once when the smoke test should create its disposable world.
    pub fn frame(
        &mut self,
        ctx: &egui::Context,
        tick: Option<u32>,
        title_ready: bool,
        terrain_ready: bool,
    ) -> bool {
        if self.directory.is_some() && !title_ready {
            self.waiting += 1;
            assert!(self.waiting < 1200, "Title terrain did not finish loading");
            return false;
        }
        self.frame += 1;
        if let Some(dir) = &self.directory {
            let demo = self.demo && tick.is_some();
            if self.title_frames > 0 || demo {
                let (prefix, offset, count) = if demo {
                    (
                        "game",
                        self.demo_frames.checked_sub(31),
                        if self.pickups { 120 } else { 240 },
                    )
                } else {
                    ("title", self.frame.checked_sub(10), self.title_frames)
                };
                if offset == Some(0) {
                    std::fs::create_dir_all(dir).expect("create frame folder");
                }
                if let Some(index) = offset.filter(|i| *i < count) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(
                        index,
                    )));
                }
                let capture = ctx.input(|input| {
                    input.events.iter().find_map(|event| {
                        let egui::Event::Screenshot {
                            user_data, image, ..
                        } = event
                        else {
                            return None;
                        };
                        Some((
                            *user_data.data.as_ref()?.downcast_ref::<u32>()?,
                            image.clone(),
                        ))
                    })
                });
                if let Some((index, image)) = capture {
                    save_png(&dir.join(format!("{prefix}-{index:04}.png")), &image);
                    if index + 1 == count {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                assert!(self.frame < count + 1200, "No sequence received");
                return false;
            }
            if self.frame == 110 {
                std::fs::create_dir_all(dir).expect("create preview folder");
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(
                    "title",
                )));
            }
            if !self.requested_world && tick.is_some_and(|t| self.ready(t, terrain_ready)) {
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

pub(crate) fn save_png(path: &std::path::Path, image: &ColorImage) {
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

pub fn fieldcraft(
    w: &mut rustcraft_voxel::World,
    life: &mut rustcraft_survival::life::Life,
    e: &mut rustcraft_survival::life::Explorer,
    player: &mut rustcraft_voxel::player::Player,
) {
    use rustcraft_survival::{
        Stack,
        life::{Aim, Command},
    };
    use rustcraft_voxel::Block;
    let [cx, y, cz] = player.feet.map(|v| v.floor() as i32);
    let pos = |x: i32, h: i32, z: i32| [cx + x, y + h, cz + z];
    for x in -5..=7 {
        for z in -7..=4 {
            w.set(cx + x, y - 2, cz + z, Block::Sandstone);
            w.set(
                cx + x,
                y - 1,
                cz + z,
                if x >= 2 { Block::Water } else { Block::Planks },
            );
            for h in 0..=5 {
                w.set(cx + x, y + h, cz + z, Block::Air);
            }
        }
    }
    for x in -3..=1 {
        for h in 0..=2 {
            w.set(
                cx + x,
                y + h,
                cz - 3,
                if x == -3 || x == 1 {
                    Block::Log
                } else {
                    Block::Planks
                },
            );
        }
    }
    let feet = [cx as f32 + 0.5, y as f32, cz as f32 + 2.8];
    player.relocate(feet);
    player.yaw = 0.08;
    player.pitch = -0.14;
    let a = Aim {
        feet,
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some((pos(-1, 1, -3), pos(-1, 1, -2))),
        can_place: true,
    };
    e.pack.items.belt[0] = Some(Stack::one(321));
    life.act(w, e, a, false, Some(Command::Use));
    e.pack.items.belt[0] = Some(Stack::one(323));
    let at = pos(0, 1, -2);
    life.act(
        w,
        e,
        Aim {
            hit: Some((pos(0, 1, -3), at)),
            ..a
        },
        false,
        Some(Command::Use),
    );
    let target = Aim {
        hit: Some((at, pos(0, 1, -1))),
        ..a
    };
    for (row, s) in ["Shoreline", "Fishing dock"].iter().enumerate() {
        let mut text = ['\0'; 15];
        for (out, c) in text.iter_mut().zip(s.chars()) {
            *out = c;
        }
        life.act(
            w,
            e,
            target,
            false,
            Some(Command::WriteSign(row as u8, text)),
        );
    }
    life.act(w, e, target, false, Some(Command::Close));
    w.set(cx + 1, y, cz - 1, Block::Jukebox);
    e.pack.items.belt[0] = Some(Stack::one(2261));
    life.act(
        w,
        e,
        Aim {
            hit: Some((pos(1, 0, -1), pos(1, 0, 0))),
            ..a
        },
        false,
        Some(Command::Use),
    );
    e.pack.items.belt[0] = Some(Stack::one(346));
    life.act(
        w,
        e,
        Aim {
            direction: [0.6, -0.3, -0.74],
            ..a
        },
        false,
        Some(Command::Use),
    );
}

#[cfg(not(target_arch = "wasm32"))]
pub fn app_icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
        .expect("valid embedded RustCraft icon")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Exercise the real screenshot request without writing a framebuffer.
    fn requests_world(shot: &mut WindowSmoke, tick: u32, terrain_ready: bool) -> bool {
        shot.title_frames = 0;
        let output = egui::Context::default().run(Default::default(), |ctx| {
            assert!(!shot.frame(ctx, Some(tick), true, terrain_ready));
        });
        output.viewport_output.values().any(|viewport| {
            viewport
                .commands
                .iter()
                .any(|cmd| matches!(cmd, egui::ViewportCommand::Screenshot(_)))
        })
    }

    #[test]
    fn scenic_previews_hold_the_subject_until_the_horizon_is_ready() {
        for scene in ["wheat", "irrigation-side", "inventory", "cabin"] {
            let mut shot = WindowSmoke::for_scene(scene, Some(PathBuf::new()));
            assert!(!shot.hold_scene(29));
            assert!(!requests_world(&mut shot, 29, true));
            assert!(shot.hold_scene(30));
            assert!(!requests_world(&mut shot, 30, false));
            assert!(requests_world(&mut shot, 30, true));
            assert!(!requests_world(&mut shot, 30, true));
            assert!(shot.hold_scene(33));
        }
        assert!(!WindowSmoke::for_scene("wheat", None).hold_scene(30));
    }

    #[test]
    fn action_previews_keep_their_timing_even_without_distant_terrain() {
        for (scene, tick) in [
            ("motion", 30),
            ("mining", 30),
            ("hand-278", 30),
            ("archery", 75),
            ("end", 75),
        ] {
            let mut shot = WindowSmoke::for_scene(scene, Some(PathBuf::new()));
            assert!(!requests_world(&mut shot, tick - 1, true));
            assert!(requests_world(&mut shot, tick, false));
            assert!(!shot.hold_scene(tick));
        }
    }
}
