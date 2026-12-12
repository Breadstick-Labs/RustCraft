//! Classic four-pixel arms. Normalize both PNG layouts to a single 64² atlas
//! before sending pixels to either renderer or the network.
use eframe::egui::{self, TextureHandle};
use image::{Rgba, RgbaImage};
use std::{fs, io, path::Path};

// Keys never end in ".png", keeping them distinct from imported files.
const STYLES: [(&str, &str); 3] = [
    ("", "Lantern keeper"),
    ("coast", "Shore scout"),
    ("grove", "Orchard hand"),
];

pub fn ranger() -> RgbaImage {
    outfit("")
}
fn outfit(style: &str) -> RgbaImage {
    let mut im = RgbaImage::new(64, 64);
    let mut fill = |x: u32, y: u32, w: u32, h: u32, hex: u32| {
        for j in y..y + h {
            for i in x..x + w {
                let n = ((i * 17 + j * 31 + i * j * 7) % 9) as u8;
                let [r, g, b] =
                    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8].map(|v| v.saturating_sub(n));
                im.put_pixel(i, j, Rgba([r, g, b, 255]));
            }
        }
    };
    let [hair, skin, coat, pants, leather, gold, scarf, lip] = match style {
        "coast" => [
            0x282136, 0x955132, 0x384b82, 0x293346, 0x503137, 0x69e0cc, 0xffbc59, 0x612d2b,
        ],
        "grove" => [
            0x963f25, 0xffc58c, 0x587846, 0x443150, 0x583834, 0xfacf75, 0xa92749, 0xbb5641,
        ],
        _ => [
            0x462b33, 0xd99262, 0x287376, 0x36405a, 0x633931, 0xffbc59, 0xd95832, 0xa04c43,
        ],
    };
    fill(0, 0, 32, 16, hair);
    fill(0, 16, 56, 16, coat);
    fill(8, 10, 8, 6, skin);
    fill(8, 10, 2, 1, hair);
    fill(14, 10, 2, 1, hair);
    for x in [9, 13] {
        fill(x, 12, 2, 1, 0xffedd3);
    }
    for x in [10, 13] {
        fill(x, 12, 1, 1, 0x213043);
    }
    fill(11, 14, 2, 1, lip);
    for x in [5, 17] {
        fill(x, 12, 2, 2, skin);
    }
    match style {
        "coast" => {
            // A white knit cap with a blue band and a diamond badge.
            fill(32, 8, 32, 2, 0xf0e8d5);
            fill(40, 0, 8, 8, 0xe7decc);
            fill(32, 10, 32, 1, coat);
            fill(43, 9, 2, 2, gold);
            fill(9, 15, 6, 1, hair);
            fill(8, 13, 1, 3, hair);
            fill(15, 13, 1, 3, hair);
        }
        "grove" => {
            // Long hair, two small braids and a flower behind one ear.
            fill(32, 8, 8, 8, hair);
            fill(48, 8, 16, 8, hair);
            fill(40, 0, 8, 8, hair);
            fill(40, 8, 8, 2, hair);
            fill(40, 10, 1, 3, hair);
            fill(47, 10, 1, 3, hair);
            fill(46, 9, 3, 1, 0xf599a8);
            fill(47, 8, 1, 3, 0xf599a8);
            fill(47, 9, 1, 1, gold);
            for x in [33, 38] {
                fill(x, 36, 2, 7, hair);
                fill(x, 42, 2, 1, scarf);
            }
        }
        _ => {
            fill(32, 8, 32, 2, 0xb34e34);
            fill(40, 0, 8, 8, 0xa44335);
            fill(32, 8, 32, 1, 0xea7640);
            fill(45, 8, 2, 2, gold);
        }
    }
    fill(16, 16, 24, 16, coat);
    fill(23, 21, 2, 9, 0x1f525d);
    fill(16, 20, 24, 2, scarf);
    fill(21, 22, 2, 3, scarf);
    fill(16, 29, 24, 2, leather);
    fill(23, 29, 2, 2, gold);
    for i in 0..8 {
        fill(20 + i, 27 - i, 2, 2, leather);
        fill(32 + i, 20 + i, 1, 2, leather);
    }
    for (x, y) in [(40, 16), (32, 48)] {
        fill(x, y, 16, 16, coat);
        fill(x, y + 10, 16, 2, leather);
        fill(x, y + 10, 16, 1, gold);
        fill(x, y + 12, 16, 4, skin);
        fill(x + 8, y, 4, 4, skin);
    }
    for (x, y) in [(0, 16), (16, 48)] {
        fill(x, y, 16, 16, pants);
        fill(x, y + 12, 16, 4, leather);
        fill(x, y + 15, 16, 1, hair);
        fill(x + 8, y, 4, 4, hair);
        fill(x + 5, y + 12, 2, 1, gold);
    }
    im
}

fn normalize(mut im: RgbaImage) -> io::Result<RgbaImage> {
    if im.width() != 64 || !matches!(im.height(), 32 | 64) {
        return Err(io::Error::other("Use a 64×32 or 64×64 PNG."));
    }
    if im.height() == 32 {
        let mut full = RgbaImage::new(64, 64);
        image::imageops::replace(&mut full, &im, 0, 0);
        // Older fully opaque sheets often have an unused solid hat rectangle.
        if (0..16).all(|y| (32..64).all(|x| im[(x, y)][3] == 255)) {
            for y in 0..16 {
                for x in 32..64 {
                    full[(x, y)][3] = 0;
                }
            }
        }
        for (src, dst) in [(0, 16), (40, 32)] {
            for (from, to, y, h) in [
                (4, 4, 0, 4),
                (8, 8, 0, 4),
                (0, 8, 4, 12),
                (4, 4, 4, 12),
                (8, 0, 4, 12),
                (12, 12, 4, 12),
            ] {
                for j in y..y + h {
                    for i in 0..4 {
                        full[(dst + to + i, 48 + j)] = im[(src + from + 3 - i, 16 + j)];
                    }
                }
            }
        }
        im = full;
    }
    for (x, y, w) in [(0, 0, 32), (0, 16, 56), (16, 48, 32)] {
        for j in y..y + 16 {
            for i in x..x + w {
                im[(i, j)][3] = 255;
            }
        }
    }
    Ok(im)
}
fn read(path: &Path) -> io::Result<RgbaImage> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.len() > 1024 * 1024 || !metadata.is_file() {
        return Err(io::Error::other("Choose a PNG file under 1 MiB."));
    }
    let bytes = fs::read(path)?;
    let reader =
        image::ImageReader::with_format(std::io::Cursor::new(&bytes), image::ImageFormat::Png);
    if !matches!(
        reader.into_dimensions().map_err(io::Error::other)?,
        (64, 32 | 64)
    ) {
        return Err(io::Error::other("Use a 64×32 or 64×64 PNG."));
    }
    normalize(
        image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
            .map_err(io::Error::other)?
            .to_rgba8(),
    )
}
pub fn load(root: &Path, name: &str) -> io::Result<RgbaImage> {
    if STYLES.iter().any(|(key, _)| name == *key) {
        return Ok(outfit(name));
    }
    if Path::new(name).file_name() != Some(name.as_ref())
        || !name.to_ascii_lowercase().ends_with(".png")
    {
        return Err(io::Error::other("Choose a PNG from the skins folder."));
    }
    read(&root.join("skins").join(name))
}

// Re-encode dropped files so the profile only stores the validated pixels.
// Never overwrite a player's original or an existing edited template.
fn import(folder: &Path, path: &Path) -> io::Result<String> {
    let pixels = read(path)?;
    let stem = path
        .file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or("Explorer");
    let mut temp = tempfile::NamedTempFile::new_in(folder)?;
    pixels
        .write_to(temp.as_file_mut(), image::ImageFormat::Png)
        .map_err(io::Error::other)?;
    for i in 1..=999 {
        let name = if i == 1 {
            format!("{stem}.png")
        } else {
            format!("{stem} ({i}).png")
        };
        match temp.persist_noclobber(folder.join(&name)) {
            Ok(_) => return Ok(name),
            Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => temp = e.file,
            Err(e) => return Err(e.error),
        }
    }
    Err(io::Error::other("Rename the skin and try again."))
}
pub struct Wardrobe {
    pub texture: TextureHandle,
    pub pixels: RgbaImage,
    pub open: bool,
    files: Vec<String>,
    notice: String,
    yaw: f32,
}
impl Wardrobe {
    pub fn new(ctx: &egui::Context, pixels: RgbaImage) -> Self {
        let texture = ctx.load_texture(
            "Explorer",
            egui::ColorImage::from_rgba_unmultiplied([64, 64], pixels.as_raw()),
            egui::TextureOptions::NEAREST,
        );
        Self {
            pixels,
            texture,
            open: false,
            files: vec![],
            notice: String::new(),
            yaw: 0.36,
        }
    }
    pub fn show(&mut self, root: &Path) {
        self.open = true;
        let folder = root.join("skins");
        self.files.clear();
        self.notice.clear();
        match fs::create_dir_all(&folder).and_then(|_| fs::read_dir(folder)) {
            Ok(entries) => {
                for file in entries.flatten() {
                    if file.file_type().is_ok_and(|f| f.is_file())
                        && let Ok(name) = file.file_name().into_string()
                        && name.to_ascii_lowercase().ends_with(".png")
                    {
                        self.files.push(name);
                    }
                }
            }
            Err(e) => self.notice = e.to_string(),
        }
        self.files.sort();
    }
    fn preview(&mut self, ui: &mut egui::Ui, height: f32) {
        let width = ui.available_width().min(190.);
        let size = egui::vec2(width, (height - 44.).clamp(80., 220.).min(width * 1.42));
        let (r, gesture) = ui.allocate_exact_size(size, egui::Sense::drag());
        self.yaw = (self.yaw + gesture.drag_delta().x * 0.018).rem_euclid(std::f32::consts::TAU);
        let t = ui.input(|i| i.time) as f32;
        self.draw(
            ui,
            r,
            self.yaw,
            0.055 * (1.5 * t).sin(),
            0.18 * (t * 3.).sin(),
            [0; 4],
        );
        if ui.button("Turn around").clicked() {
            self.yaw += std::f32::consts::PI;
        }
    }
    pub fn inventory(&self, ui: &mut egui::Ui, size: egui::Vec2, armor: [u16; 4]) {
        let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        ui.painter()
            .rect_filled(r, 0., egui::Color32::from_rgb(20, 21, 35));
        let offset = ui
            .ctx()
            .pointer_hover_pos()
            .map(|p| p - r.center())
            .unwrap_or(egui::vec2(-70., 0.));
        let yaw = -(offset.x / 235.).atan() * 0.67;
        let pitch = -((offset.y + r.height() * 0.27) / 320.).atan() * 0.46;
        self.draw(ui, r, yaw, pitch, 0., armor);
    }
    // Project the same articulated model and UVs that appear in third person.
    fn draw(
        &self,
        ui: &egui::Ui,
        r: egui::Rect,
        yaw: f32,
        pitch: f32,
        stride: f32,
        armor: [u16; 4],
    ) {
        use glam::{Quat, Vec3};
        let peer = rustcraft_net::Peer {
            name: String::new(),
            skin: None,
            feet: [0., -0.9, 0.],
            yaw,
            pitch,
            armor,
            held: None,
            sneak: false,
        };
        let mut model = Vec::with_capacity(432);
        crate::avatars::append_peer(&mut model, &peer, 0, stride);
        let tilt = Quat::from_rotation_x(-0.125);
        for v in &mut model {
            v.pos = (tilt * Vec3::from(v.pos)).to_array();
        }
        let mut faces: Vec<_> = model
            .as_chunks::<6>()
            .0
            .iter()
            .filter(|face| {
                let [a, b, c, ..] = face.map(|v| Vec3::from(v.pos));
                (b - a).cross(c - a).z < 0.
            })
            .collect();
        faces.sort_by(|a, b| (b[0].pos[2] + b[2].pos[2]).total_cmp(&(a[0].pos[2] + a[2].pos[2])));
        // Preserve depth ordering between flat-shaded gear and cutout skin
        // layers. Batch successive faces using the same texture together.
        let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(r));
        let is_gear = |f: &[crate::terrain::Vertex; 6]| f[0].tile == u32::MAX;
        for run in faces.chunk_by(|a, b| is_gear(a) == is_gear(b)) {
            let gear = is_gear(run[0]);
            let mut mesh = if gear {
                egui::Mesh::default()
            } else {
                egui::Mesh::with_texture(self.texture.id())
            };
            for face in run {
                let points = [0, 5, 2, 1].map(|i| {
                    let [x, y, _] = face[i].pos;
                    r.center() - egui::vec2(x, y) * (r.height() / 2.1)
                });
                if gear {
                    let [red, green, blue] = face[0].color.map(|x| (255. * x) as u8);
                    let color = egui::Color32::from_rgb(red, green, blue);
                    let start = mesh.vertices.len() as u32;
                    for p in points {
                        mesh.colored_vertex(p, color);
                    }
                    mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|i| start + i));
                } else {
                    let uv = |i: usize| egui::pos2(face[i].color[0], face[i].color[1]) / 64.;
                    crate::item_art::quad(
                        &mut mesh,
                        points,
                        egui::Rect::from_two_pos(uv(0), uv(2)),
                        (face[0].color[2] * 255.) as u8,
                    );
                }
            }
            painter.add(mesh);
        }
    }
    pub fn panel(&mut self, ctx: &egui::Context, root: &Path, name: &mut String) -> bool {
        let mut changed = false;
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.open = false;
        }
        let screen = ctx.screen_rect().size();
        let width = (screen.x - 50.).clamp(260., 600.);
        let height = (screen.y - 150.).clamp(145., 300.);
        let preview = (width * 0.34).min(204.);
        egui::Area::new("character-picker".into())
            .movable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                crate::game_app::menu_frame().show(ui, |ui| {
                    ui.set_width(width);
                    crate::game_app::menu_style(ui);
                    ui.heading("Character");
                    ui.separator();
                    // The explorer stays visible as the player scrolls through a long skin list.
                    ui.horizontal_top(|ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(preview, height.min(270.)),
                            egui::Layout::top_down(egui::Align::Center),
                            |ui| self.preview(ui, height),
                        );
                        ui.vertical(|ui| {
                            ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
                            egui::ScrollArea::vertical()
                                .max_height(height)
                                .show(ui, |ui| changed = self.choose(ui, root, name));
                        });
                    });
                    ui.separator();
                    ui.small("Other players see your selected skin in multiplayer.");
                    if crate::game_app::primary(ui, "Done") {
                        self.open = false;
                    }
                });
            });
        changed
    }
    fn choose(&mut self, ui: &mut egui::Ui, root: &Path, name: &mut String) -> bool {
        let folder = root.join("skins");
        let mut changed = false;
        let ctx = ui.ctx().clone();
        let mut pick = None;
        if let Some(path) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
        {
            match import(&folder, &path) {
                Ok(file) => {
                    self.show(root);
                    pick = Some(file);
                }
                Err(e) => self.notice = e.to_string(),
            }
        }
        ui.horizontal_wrapped(|ui| {
            for (key, label) in STYLES {
                if ui.selectable_label(name == key, label).clicked() {
                    pick = Some(key.to_owned());
                }
            }
        });
        for file in &self.files {
            if ui.selectable_label(name == file, file).clicked() {
                pick = Some(file.clone());
            }
        }
        ui.separator();
        ui.label("Drop a 64×32 or 64×64 PNG here (up to 1 MiB).");
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Copy path")
                .on_hover_text(folder.display().to_string())
                .clicked()
            {
                ctx.copy_text(folder.display().to_string());
                self.notice = "Copied the skins folder path.".into();
            }
            if ui.button("Refresh").clicked() {
                self.show(root);
                pick = Some(name.clone());
            }
            if ui.button("Export template").clicked() {
                let (key, filename) = match name.as_str() {
                    "coast" => ("coast", "Scout.png"),
                    "grove" => ("grove", "Orchard.png"),
                    _ => ("", "Keeper.png"),
                };
                let result = fs::File::create_new(folder.join(filename)).and_then(|mut f| {
                    outfit(key)
                        .write_to(&mut f, image::ImageFormat::Png)
                        .map_err(io::Error::other)
                });
                self.show(root);
                self.notice = match result {
                    Ok(()) => format!("Saved {filename} in your skins folder."),
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                        format!("{filename} already exists. Rename it to export again.")
                    }
                    Err(e) => e.to_string(),
                };
            }
        });
        if let Some(file) = pick {
            match load(root, &file) {
                Ok(pixels) => {
                    self.texture.set(
                        egui::ColorImage::from_rgba_unmultiplied([64, 64], pixels.as_raw()),
                        egui::TextureOptions::NEAREST,
                    );
                    self.pixels = pixels;
                    *name = file;
                    changed = true;
                    self.notice.clear();
                }
                Err(e) => self.notice = e.to_string(),
            }
        }
        if !self.notice.is_empty() {
            ui.label(&self.notice);
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_limbs_are_mirrored_and_hat_cutouts_survive() {
        let mut im = RgbaImage::new(64, 32);
        im[(44, 20)] = Rgba([1, 2, 3, 0]);
        im[(0, 22)] = Rgba([4, 5, 6, 255]);
        im[(41, 10)] = Rgba([3, 7, 9, 255]);
        let im = normalize(im).unwrap();
        assert_eq!(im[(39, 52)], Rgba([1, 2, 3, 255]));
        assert_eq!(im[(27, 54)], Rgba([4, 5, 6, 255]));
        assert_eq!(im[(41, 10)][3], 255);
        assert_eq!(im[(40, 10)][3], 0);
        assert_eq!(im[(52, 52)][3], 0);
    }
    #[test]
    fn guarded_png_round_trip() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("skins");
        fs::create_dir(&path).unwrap();
        ranger().save(path.join("Test.png")).unwrap();
        assert!(load(root.path(), "../Test.png").is_err());
        assert_eq!(load(root.path(), "Test.png").unwrap(), ranger());
        RgbaImage::new(32, 32).save(path.join("small.png")).unwrap();
        assert!(load(root.path(), "small.png").is_err());
    }
}

#[test]
fn importing_never_replaces_an_edited_template() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("Trip.png");
    ranger().save(&src).unwrap();
    let before = fs::read(&src).unwrap();
    assert_eq!(import(d.path(), &src).unwrap(), "Trip (2).png");
    assert_eq!(fs::read(&src).unwrap(), before);
    assert_eq!(read(&d.path().join("Trip (2).png")).unwrap(), ranger());
}

#[test]
fn starter_looks_are_distinct_and_have_opaque_bases() {
    let root = tempfile::tempdir().unwrap();
    let outfits = STYLES.map(|(key, _)| load(root.path(), key).unwrap());
    for (i, im) in outfits.iter().enumerate() {
        assert_eq!(&normalize(im.clone()).unwrap(), im);
        assert!(!outfits[..i].contains(im));
    }
}

#[test]
fn character_panel_imports_once_and_preserves_the_selection_on_error() {
    let root = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut wardrobe = Wardrobe::new(&ctx, ranger());
    wardrobe.show(root.path());
    let mut selected = String::new();
    let path = root.path().join("Coat.png");
    outfit("coast").save(&path).unwrap();
    let input = |path| egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(960., 540.),
        )),
        dropped_files: vec![egui::DroppedFile {
            path: Some(path),
            ..Default::default()
        }],
        ..Default::default()
    };
    let _ = ctx.run(input(path.clone()), |ctx| {
        wardrobe.panel(ctx, root.path(), &mut selected);
    });
    assert_eq!(selected, "Coat.png");
    assert_eq!(wardrobe.pixels, outfit("coast"));
    assert_eq!(fs::read_dir(root.path().join("skins")).unwrap().count(), 1);
    fs::write(&path, b"corrupt").unwrap();
    let _ = ctx.run(input(path), |ctx| {
        wardrobe.panel(ctx, root.path(), &mut selected);
    });
    assert!(!wardrobe.notice.is_empty());
    assert_eq!(selected, "Coat.png");
    assert_eq!(load(root.path(), &selected).unwrap(), outfit("coast"));
}

#[test]
fn skin_limits_reject_oversized_files_and_clear_unused_legacy_hat() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("huge.png");
    fs::File::create(&file)
        .unwrap()
        .set_len(1024 * 1024 + 1)
        .unwrap();
    assert!(read(&file).unwrap_err().to_string().contains("MiB"));
    let opaque = RgbaImage::from_pixel(64, 32, Rgba([50, 90, 10, 255]));
    let pixels = normalize(opaque).unwrap();
    assert_eq!(pixels[(45, 12)][3], 0);
    assert_eq!(pixels[(13, 12)][3], 255);
}

#[test]
fn compact_picker_keeps_the_outfits_preview_and_done_visible() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut wardrobe = Wardrobe::new(&ctx, ranger());
    let mut selection = String::new();
    wardrobe.show(dir.path());
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(480., 340.));
    let mut draw = || {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ctx| {
                assert!(!wardrobe.panel(ctx, dir.path(), &mut selection));
            },
        )
    };
    let _ = draw();
    let out = draw();
    for label in [
        "Turn around",
        "Lantern keeper",
        "Shore scout",
        "Orchard hand",
        "Other players see your selected skin in multiplayer.",
        "Done",
    ] {
        assert!(
            out.shapes.iter().any(|shape| {
                let egui::Shape::Text(text) = &shape.shape else {
                    return false;
                };
                text.galley.text() == label
                    && shape
                        .clip_rect
                        .intersect(screen)
                        .contains_rect(text.visual_bounding_rect())
            }),
            "compact picker clipped {label}"
        );
    }
}
