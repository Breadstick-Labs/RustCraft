//! WGPU readback of the same scenes and inventory painter, without a window.
use super::*;
use anyhow::{Context, Result, ensure};
use eframe::egui_wgpu::ScreenDescriptor;
use egui::{Align2, Color32, FontId, Rect, pos2, vec2};
use image::{RgbaImage, imageops};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::fs;

const WIDTH: u32 = 896;
const HEIGHT: u32 = 168;
const PER_SHEET: usize = 16;
const COLUMNS: [u32; 6] = [8, 192, 350, 508, 742, 896];
const NAMES: [&str; 5] = ["inventory", "model", "drop", "hand", "explorer"];

pub(super) fn run(
    config: WgpuConfiguration,
    dir: &Path,
    art: &Art,
    pack: Option<PathBuf>,
) -> Result<()> {
    fs::create_dir_all(dir)?;
    ensure!(
        dir.read_dir()?.next().is_none(),
        "Choose a new or empty directory for the export"
    );
    let state = headless(&config)?;
    let info = state.adapter.get_info();
    println!("RustCraft Studio on {} ({:?})", info.name, info.backend);
    let ctx = egui::Context::default();
    let mut stage = Stage::new(&ctx, state.clone(), art);
    let mut items = export_items(&ctx, &mut stage, dir, false)?;
    inspect_grips(&ctx, &mut stage, &mut items, dir)?;
    let night = export_items(&ctx, &mut stage, dir, true)?;
    let mut states = export_states(&ctx, &mut stage, dir)?;
    let connected = export_connections(&ctx, &mut stage, dir, &mut states, false)?;
    let turns = export_connections(&ctx, &mut stage, dir, &mut states, true)?;
    for state in &states[1..] {
        ensure!(
            ["day", "reverse", "night"]
                .iter()
                .any(|&view| state["sha256"][view] != states[0]["sha256"][view]),
            "Invisible placed state {}",
            state["name"]
        );
        ensure!(
            state["sha256"]["underside"] != states[0]["sha256"]["underside"],
            "Invisible underside for {}",
            state["name"]
        );
    }
    let pixels = &art.terrain;
    pixels.save(dir.join("terrain.png"))?;
    let variants = textures::variants::row(pixels);
    variants.save(dir.join("variants.png"))?;
    item_art::sprite_sheet().save(dir.join("sprites.png"))?;
    drop(stage);
    snapshot(&ctx, &state, art, pack, None)?.save(dir.join("studio.png"))?;
    // Protect the actual sheets as well as the per-pane comparisons.
    let mut files = std::collections::BTreeMap::new();
    for entry in dir.read_dir()? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "png") {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            files.insert(name, hex::encode(Sha256::digest(fs::read(path)?)));
        }
    }
    let mut tiles = std::collections::BTreeMap::new();
    for (name, sheet) in [
        ("terrain", pixels),
        ("sprite", item_art::sprite_sheet()),
        ("variant", &variants),
    ] {
        let columns = sheet.width() / 16;
        for i in 0..(sheet.height() / 16) * columns {
            let tile =
                imageops::crop_imm(sheet, i % columns * 16, i / columns * 16, 16, 16).to_image();
            tiles.insert(
                format!("{name}:{i}"),
                hex::encode(Sha256::digest(tile.as_raw())),
            );
        }
    }
    // A manifest means the export completed, including the UI snapshot.
    let manifest = json!({
        "format": 1, "look": art.look, "version": env!("CARGO_PKG_VERSION"), "adapter": info.name,
        "counts": {"items": items.len(), "night": night.len(), "states": states.len(),
            "undersides": states.len(), "connections": connected, "stair_turns": turns,
            "meals": items.iter().filter(|row| row.get("meal").is_some()).count()},
        "files": files, "tile_sha256":tiles,"terrain_sha256": hex::encode(Sha256::digest(pixels.as_raw())),
        "sprites_sha256": hex::encode(Sha256::digest(item_art::sprite_sheet().as_raw())),
        "variants_sha256": hex::encode(Sha256::digest(variants.as_raw())),
        "backend": format!("{:?}", info.backend), "items": items, "night": night, "states": states,
    });
    fs::write(
        dir.join("catalog.json"),
        serde_json::to_vec_pretty(&manifest)?,
    )?;
    Ok(())
}

pub(super) fn preview(
    config: WgpuConfiguration,
    preview: Preview<'_>,
    path: &Path,
    art: &Art,
    pack: Option<PathBuf>,
) -> Result<()> {
    ensure!(
        path.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("png")),
        "Choose a PNG output file"
    );
    let image = snapshot(
        &egui::Context::default(),
        &headless(&config)?,
        art,
        pack,
        Some(preview),
    )?;
    let file = fs::File::create_new(path).context("Choose a new file in an existing directory")?;
    let mut out = std::io::BufWriter::new(file);
    image.write_to(&mut out, image::ImageFormat::Png)?;
    std::io::Write::flush(&mut out)?;
    Ok(())
}

fn snapshot(
    ctx: &egui::Context,
    state: &RenderState,
    art: &Art,
    pack: Option<PathBuf>,
    selection: Option<Preview<'_>>,
) -> Result<RgbaImage> {
    let mut studio = ui::Studio::new(ctx, state.clone(), art, pack);
    if let Some(preview) = selection {
        studio.preview(preview)?;
    }
    Readback::new(state, [1280, 800]).paint(ctx, state, |ctx| studio.show(ctx))
}

pub(super) fn headless(config: &WgpuConfiguration) -> Result<RenderState> {
    let rt = tokio::runtime::Builder::new_current_thread().build()?;
    let instance = rt.block_on(config.wgpu_setup.new_instance());
    rt.block_on(RenderState::create(config, &instance, None, None, 1, false))
        .context("RustCraft Studio needs a WGPU adapter")
}

fn hashes(
    card: &RgbaImage,
    names: &[&str],
    columns: &[u32],
) -> std::collections::BTreeMap<String, String> {
    // Exclude captions and sheet position from each fingerprint.
    names
        .iter()
        .zip(columns.windows(2))
        .map(|(name, pair)| {
            let crop = imageops::crop_imm(card, pair[0], 32, pair[1] - pair[0], 128).to_image();
            (name.to_string(), hex::encode(Sha256::digest(crop.as_raw())))
        })
        .collect()
}

fn hand_coverage(card: &RgbaImage, empty: &RgbaImage) -> usize {
    let crop = |image: &RgbaImage| imageops::crop_imm(image, COLUMNS[3], 32, 224, 126).to_image();
    isolate_grip(&mut crop(card), &crop(empty)).0
}

// Keep the unchanged background once. Only suppress *identical* pixels in
// the overlay, even when a difference is too subtle to count as a grip.
fn isolate_grip(actual: &mut RgbaImage, empty: &RgbaImage) -> (usize, Option<u32>) {
    let (w, h) = actual.dimensions();
    let mut pixels = 0;
    let mut gap = w.min(h);
    for (x, y, pixel) in actual.enumerate_pixels_mut() {
        let other = empty[(x, y)];
        if *pixel == other {
            *pixel = image::Rgba([0; 4]);
        } else if (0..3).any(|ch| pixel[ch].abs_diff(other[ch]) > 4) {
            pixels += 1;
            gap = gap.min(w - x - 1).min(h - y - 1);
        }
    }
    (pixels, (pixels != 0).then_some(gap))
}

// The game changes the wrist transform for portrait and wide screens.
// Read all four full frames in one submission, ignoring the padding.
fn inspect_grips(
    ctx: &egui::Context,
    stage: &mut Stage,
    items: &mut [serde_json::Value],
    dir: &Path,
) -> Result<()> {
    let state = stage.state.clone();
    let targets = HAND_FRAMES.map(|(_, size)| Target::new(&state, size));
    let width: u32 = HAND_FRAMES.iter().map(|(_, size)| size[0]).sum();
    let height = HAND_FRAMES.iter().map(|(_, size)| size[1]).max().unwrap();
    const OBSERVER: u32 = 160;
    let peer = Target::new(&state, [OBSERVER, height]);
    let output = Readback::new(&state, [(width + OBSERVER).next_multiple_of(64), height]);
    let mut render = |entry: Option<&Entry>, meal: bool| -> Result<RgbaImage> {
        let controls = Controls {
            meal: meal.then_some(0.5),
            ..Default::default()
        };
        for (target, _) in &targets {
            stage.render(target, entry, View::Hand, controls);
        }
        if meal {
            stage.render(&peer.0, entry, View::Explorer, controls);
        }
        output.paint(ctx, &state, |ctx| {
            let mut left = 0.;
            let p = ctx.layer_painter(egui::LayerId::background());
            for ((_, id), (_, [w, h])) in targets.iter().zip(HAND_FRAMES) {
                p.image(
                    *id,
                    Rect::from_min_size(pos2(left, 0.), vec2(w as f32, h as f32)),
                    Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                    Color32::WHITE,
                );
                left += w as f32;
            }
            if meal {
                p.image(
                    peer.1,
                    Rect::from_min_size(pos2(left, 0.), vec2(OBSERVER as f32, height as f32)),
                    Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                    Color32::WHITE,
                );
            }
        })
    };
    let frames = |row: &RgbaImage| {
        let mut left = 0;
        HAND_FRAMES.map(|(_, [w, h])| {
            let frame = imageops::crop_imm(row, left, 0, w, h).to_image();
            left += w;
            frame
        })
    };
    let empty = frames(&render(None, false)?);
    let mut background = RgbaImage::new(width, height);
    let mut x = 0;
    for frame in &empty {
        imageops::replace(&mut background, frame, x, 0);
        x += i64::from(frame.width());
    }
    background.save(dir.join("grip-bg.png"))?;
    let entries = catalog::items();
    for (batch, records) in items.chunks_mut(PER_SHEET).enumerate() {
        let sheet = format!("grip-{:02}.png", batch + 1);
        let mut overlays = RgbaImage::new(width, height * records.len() as u32);
        for (row, record) in records.iter_mut().enumerate() {
            let entry = &entries[batch * PER_SHEET + row];
            let mut frames = frames(&render(Some(entry), false)?);
            let mut left = 0;
            for (i, (aspect, _)) in HAND_FRAMES.iter().enumerate() {
                let frame = &mut frames[i];
                let hash = hex::encode(Sha256::digest(frame.as_raw()));
                let (count, gap) = isolate_grip(frame, &empty[i]);
                if count == 0 {
                    eprintln!("{} invisible in the full {aspect} frame", entry.key);
                }
                record["grip_pixels"][*aspect] = json!(count);
                record["grip_sha256"][*aspect] = json!(hash);
                record["grip_gap"][*aspect] = json!(gap);
                imageops::replace(&mut overlays, frame, left, i64::from(height) * row as i64);
                left += i64::from(frame.width());
            }
            record["grip_sheet"] = json!(sheet);
            record["grip_row"] = json!(row);
        }
        overlays.save(dir.join(sheet))?;
    }
    // The meal lift peaks on the same tick in both game cameras. Save
    // that moment for every edible stack, including the milk bucket.
    let mut meals: Vec<_> = entries
        .iter()
        .zip(items)
        .filter(|(entry, _)| consumable_stack(entry.stack))
        .collect();
    for (page, batch) in meals.chunks_mut(PER_SHEET).enumerate() {
        let sheet = format!("meal-{:02}.png", page + 1);
        let mut pixels = RgbaImage::new(width + OBSERVER, height * batch.len() as u32);
        for (row, (entry, record)) in batch.iter_mut().enumerate() {
            let scene = render(Some(entry), true)?;
            let crop = imageops::crop_imm(&scene, 0, 0, width + OBSERVER, height);
            imageops::replace(&mut pixels, &*crop, 0, i64::from(height) * row as i64);
            let observer = imageops::crop_imm(&scene, width, 0, OBSERVER, height).to_image();
            let mut meal = json!({"sheet": sheet, "row": row, "tick": meal_ticks(entry.stack.id) / 2,
                "sha256": {"explorer": hex::encode(Sha256::digest(observer.as_raw()))}});
            for (i, frame) in frames(&scene).iter_mut().enumerate() {
                let ratio = HAND_FRAMES[i].0;
                meal["sha256"][ratio] = json!(hex::encode(Sha256::digest(frame.as_raw())));
                let (count, gap) = isolate_grip(frame, &empty[i]);
                ensure!(
                    count > 0 && meal["sha256"][ratio] != record["grip_sha256"][ratio],
                    "Missing meal pose for {} at {ratio}",
                    entry.key
                );
                meal["pixels"][ratio] = json!(count);
                meal["gap"][ratio] = json!(gap);
            }
            record["meal"] = meal;
        }
        pixels.save(dir.join(sheet))?;
    }
    state.renderer.write().free_texture(&peer.1);
    for (_, id) in targets {
        state.renderer.write().free_texture(&id);
    }
    Ok(())
}

fn export_items(
    ctx: &egui::Context,
    stage: &mut Stage,
    dir: &Path,
    night: bool,
) -> Result<Vec<serde_json::Value>> {
    let state = stage.state.clone();
    let targets = VIEWS.map(|view| {
        Target::new(
            &state,
            if view == View::Hand {
                HAND_FRAMES[0].1
            } else {
                [148, 128]
            },
        )
    });
    let output = Readback::new(&state, [WIDTH, HEIGHT]);
    let items = catalog::items();
    let controls = Controls {
        night,
        ..Default::default()
    };
    let ids = targets.each_ref().map(|t| t.1);
    stage.render(&targets[2].0, None, View::Hand, controls);
    let empty = output.paint(ctx, &state, |ctx| paint_card(ctx, &items[0], ids))?;
    let mut records = vec![];
    let prefix = if night { "night" } else { "sheet" };
    for (index, batch) in items.chunks(PER_SHEET).enumerate() {
        let sheet = format!("{prefix}-{:02}.png", index + 1);
        let mut pixels = RgbaImage::new(2 * WIDTH, batch.len().div_ceil(2) as u32 * HEIGHT);
        for (i, entry) in batch.iter().enumerate() {
            for (view, target) in VIEWS.into_iter().zip(&targets) {
                stage.render(&target.0, Some(entry), view, controls);
            }
            let card = output.paint(ctx, &state, |ctx| paint_card(ctx, entry, ids))?;
            let x = i as u32 % 2 * WIDTH;
            let y = i as u32 / 2 * HEIGHT;
            imageops::replace(&mut pixels, &card, x.into(), y.into());
            let coverage = hand_coverage(&card, &empty);
            if coverage == 0 {
                eprintln!("{} has no visible hand pixels in {sheet}", entry.key);
            }
            records.push(json!({
                "key": entry.key, "name": entry.name, "creative": entry.creative,
                "tiles": entry.tiles,
                "sheet": sheet, "rect": [x, y, WIDTH, HEIGHT],
                "hand_pixels": coverage, "sha256": hashes(&card, &NAMES, &COLUMNS),
            }));
        }
        pixels.save(dir.join(&sheet))?;
        println!("{}  {}/{}", sheet, records.len(), items.len());
    }
    for id in ids {
        state.renderer.write().free_texture(&id);
    }
    Ok(records)
}

// States are distinct from item metadata. In particular, facing and power
// may share a portable stack. Include air as an empty-stage reference.
fn export_states(
    ctx: &egui::Context,
    stage: &mut Stage,
    dir: &Path,
) -> Result<Vec<serde_json::Value>> {
    const W: u32 = 596;
    const COLS: u32 = 3;
    let state = stage.state.clone();
    let targets = std::array::from_fn::<_, 4, _>(|_| Target::new(&state, [144, 128]));
    let output = Readback::new(&state, [W.next_multiple_of(64), HEIGHT]);
    let mut records = vec![];
    for (index, batch) in Block::ALL.chunks(COLS as usize * 10).enumerate() {
        let sheet = format!("states-{:02}.png", index + 1);
        let mut pixels = RgbaImage::new(COLS * W, (batch.len() as u32).div_ceil(COLS) * HEIGHT);
        for (i, &b) in batch.iter().enumerate() {
            let name = format!("{b:?}");
            for (k, target) in targets.iter().enumerate() {
                stage.render(
                    &target.0,
                    None,
                    View::Model,
                    Controls {
                        state: Some(b),
                        yaw: if k == 1 { std::f32::consts::PI } else { 0. },
                        night: k == 2,
                        underside: k == 3,
                        ..Default::default()
                    },
                );
            }
            let card = output.paint(ctx, &state, |ctx| {
                let p = ctx.layer_painter(egui::LayerId::background());
                p.rect_filled(
                    Rect::from_min_size(pos2(0., 0.), vec2(W as f32, HEIGHT as f32)).shrink(1.),
                    4.,
                    Color32::from_rgb(24, 31, 39),
                );
                p.text(
                    pos2(8., 16.),
                    Align2::LEFT_CENTER,
                    format!("#{}   {name}", b.state_id()),
                    FontId::monospace(14.),
                    Color32::WHITE,
                );
                for (k, (_, id)) in targets.iter().enumerate() {
                    let rect =
                        Rect::from_min_size(pos2(4. + k as f32 * 148., 32.), vec2(144., 128.));
                    p.image(
                        *id,
                        rect,
                        Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                        Color32::WHITE,
                    );
                }
            })?;
            let x = i as u32 % COLS * W;
            let y = i as u32 / COLS * HEIGHT;
            let visible = imageops::crop_imm(&card, 0, 0, W, HEIGHT);
            imageops::replace(&mut pixels, &*visible, x.into(), y.into());
            records.push(json!({
                "key": b.state_id().to_string(), "name": name, "item_id": b.launch_id(),
                "tiles": catalog::Tiles::new(None,Some(b)),
                "sheet": sheet, "rect": [x, y, W, HEIGHT],
                // Keep the existing three pixel windows stable for old baselines.
                "sha256": hashes(&card, &["day", "reverse", "night", "underside"], &[4, 152, 300, 444, 592]),
            }));
        }
        pixels.save(dir.join(&sheet))?;
        println!("{}  {}/{}", sheet, records.len(), Block::ALL.len());
    }
    for (_, id) in targets {
        state.renderer.write().free_texture(&id);
    }
    Ok(records)
}

// A separate sheet keeps each serialized state's four original views
// comparable to earlier exports. Only render paths that the engine joins.
fn export_connections(
    ctx: &egui::Context,
    stage: &mut Stage,
    dir: &Path,
    states: &mut [serde_json::Value],
    stairs: bool,
) -> Result<usize> {
    const SIZE: [u32; 2] = [256, 192];
    let [width, height] = SIZE;
    let patterns = if stairs {
        Neighbors::TURNS
    } else {
        Neighbors::CONNECTIONS
    };
    let mut entries = Block::ALL
        .iter()
        .copied()
        .zip(states)
        .filter(|&(block, _)| patterns[0].supports(block))
        .collect::<Vec<_>>();
    let count = entries.len();
    if count == 0 {
        return Ok(0);
    }
    let state = stage.state.clone();
    let (target, id) = Target::new(&state, SIZE);
    let output = Readback::new(&state, SIZE);
    // Keep the original connection sheet and record contract. Hundreds
    // of stair states get bounded pages with an explicit sheet name.
    let page_rows = if stairs { 16 } else { count };
    for (page, rows) in entries.chunks_mut(page_rows).enumerate() {
        let filename = if stairs {
            format!("stairs-{:02}.png", page + 1)
        } else {
            "connections.png".to_owned()
        };
        let mut sheet = RgbaImage::new(width * patterns.len() as u32, height * rows.len() as u32);
        for (row, (block, record)) in rows.iter_mut().enumerate() {
            let b = *block;
            let mut digests = std::collections::BTreeMap::new();
            for (col, neighbors) in patterns.into_iter().enumerate() {
                if !neighbors.supports(b) {
                    continue;
                }
                stage.render(
                    &target,
                    None,
                    View::Model,
                    Controls {
                        state: Some(b),
                        neighbors,
                        ..Default::default()
                    },
                );
                let frame = output.paint(ctx, &state, |ctx| {
                    let p = ctx.layer_painter(egui::LayerId::background());
                    p.image(
                        id,
                        ctx.screen_rect(),
                        Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                        Color32::WHITE,
                    );
                })?;
                imageops::replace(
                    &mut sheet,
                    &frame,
                    i64::from(width) * col as i64,
                    i64::from(height) * row as i64,
                );
                digests.insert(
                    neighbors.name(),
                    hex::encode(Sha256::digest(frame.as_raw())),
                );
            }
            if stairs {
                record["stair_turns"] = json!({"sheet": filename, "row": row, "sha256": digests});
            } else {
                record["connections"] = json!({"row": row, "sha256": digests});
            }
        }
        sheet.save(dir.join(filename))?;
    }
    state.renderer.write().free_texture(&id);
    Ok(count)
}

fn paint_card(ctx: &egui::Context, entry: &Entry, images: [egui::TextureId; 4]) {
    let p = ctx.layer_painter(egui::LayerId::background());
    p.rect_filled(
        ctx.screen_rect().shrink(1.),
        4.,
        Color32::from_rgb(24, 31, 39),
    );
    p.text(
        pos2(10., 16.),
        Align2::LEFT_CENTER,
        &entry.key,
        FontId::monospace(14.),
        Color32::from_rgb(136, 218, 189),
    );
    p.text(
        pos2(98., 16.),
        Align2::LEFT_CENTER,
        &entry.name,
        FontId::proportional(16.),
        Color32::WHITE,
    );
    p.text(
        pos2(887., 16.),
        Align2::RIGHT_CENTER,
        format!(
            "{}   /   Drop   /   Hand (crop)   /   Explorer",
            entry.model_label()
        ),
        FontId::proportional(13.),
        Color32::from_gray(174),
    );
    let square = |x, y, size| Rect::from_min_size(pos2(x, y), egui::Vec2::splat(size));
    slot(&p, square(8., 40., 42.), entry.stack);
    slot(&p, square(8., 106., 42.), entry.slot_sample());
    item_art::icon(&p, square(56., 32., 128.), entry.stack);
    for (i, id) in images.into_iter().enumerate() {
        let hand = VIEWS[i] == View::Hand;
        let size = if hand {
            vec2(224., 126.)
        } else {
            vec2(148., 128.)
        };
        let rect = Rect::from_min_size(pos2(COLUMNS[i + 1] as f32, 32.), size);
        let uv = Rect::from_min_max(
            if hand { pos2(0.5, 0.5) } else { pos2(0., 0.) },
            pos2(1., 1.),
        );
        p.image(id, rect, uv, Color32::WHITE);
    }
}

pub(super) struct Readback {
    pitch: u32,
    target: wgpu::Texture,
    buffer: wgpu::Buffer,
    screen: ScreenDescriptor,
}

impl Readback {
    pub(super) fn new(state: &RenderState, size: [u32; 2]) -> Self {
        let target = texture(
            &state.device,
            size,
            state.target_format,
            wgpu::TextureUsages::COPY_SRC,
        );
        let pitch = (size[0] * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = state.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Studio readback"),
            size: u64::from(pitch) * u64::from(size[1]),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            target,
            buffer,
            pitch,
            screen: ScreenDescriptor {
                size_in_pixels: size,
                pixels_per_point: 1.,
            },
        }
    }

    pub(super) fn paint(
        &self,
        ctx: &egui::Context,
        state: &RenderState,
        draw: impl FnMut(&egui::Context),
    ) -> Result<RgbaImage> {
        let [w, h] = self.screen.size_in_pixels;
        let frame = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(w as f32, h as f32))),
                time: Some(0.),
                ..Default::default()
            },
            draw,
        );
        let shapes = ctx.tessellate(frame.shapes, frame.pixels_per_point);
        let (device, queue) = (&state.device, &state.queue);
        let mut renderer = state.renderer.write();
        let mut encoder = device.create_command_encoder(&Default::default());
        for (id, delta) in &frame.textures_delta.set {
            renderer.update_texture(device, queue, *id, delta);
        }
        let cmds = renderer.update_buffers(device, queue, &mut encoder, &shapes, &self.screen);
        let view = self.target.create_view(&Default::default());
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            renderer.render(&mut pass.forget_lifetime(), &shapes, &self.screen);
        }
        self.copy(&mut encoder);
        queue.submit(cmds.into_iter().chain([encoder.finish()]));
        // An editor can replace an image in the same frame it stops showing it.
        // Match egui's window backend and submit its pending writes first.
        for id in &frame.textures_delta.free {
            renderer.free_texture(id);
        }
        self.pixels(device)
    }

    // Draw a clean 3D view directly into the same readback surface.
    pub(super) fn scene(
        &self,
        state: &RenderState,
        draw: impl FnOnce(&Target),
    ) -> Result<RgbaImage> {
        let [w, h] = self.screen.size_in_pixels;
        let depth = texture(
            &state.device,
            [w, h],
            wgpu::TextureFormat::Depth24Plus,
            wgpu::TextureUsages::empty(),
        );
        let image = Target {
            color: self.target.create_view(&Default::default()),
            depth: depth.create_view(&Default::default()),
            aspect: w as f32 / h as f32,
        };
        draw(&image);
        let mut encoder = state.device.create_command_encoder(&Default::default());
        self.copy(&mut encoder);
        state.queue.submit([encoder.finish()]);
        self.pixels(&state.device)
    }

    fn copy(&self, encoder: &mut wgpu::CommandEncoder) {
        encoder.copy_texture_to_buffer(
            self.target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.pitch),
                    rows_per_image: None,
                },
            },
            self.target.size(),
        );
    }

    fn pixels(&self, device: &wgpu::Device) -> Result<RgbaImage> {
        let [w, h] = self.screen.size_in_pixels;
        let (tx, rx) = std::sync::mpsc::channel();
        let slice = self.buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        device.poll(wgpu::Maintain::Wait);
        rx.recv()??;
        let mut bytes = Vec::with_capacity((w * h * 4) as usize);
        for row in slice.get_mapped_range().chunks_exact(self.pitch as usize) {
            bytes.extend_from_slice(&row[..(w * 4) as usize]);
        }
        self.buffer.unmap();
        RgbaImage::from_raw(w, h, bytes).context("Invalid WGPU readback dimensions")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    #[ignore = "needs a WGPU adapter"]
    fn pinned_basin_keeps_water_and_glass_visible_during_a_sip() {
        let ctx = egui::Context::default();
        let state = headless(&WgpuConfiguration::default()).unwrap();
        let mut stage = Stage::new(&ctx, state, &Art::default());
        let entries = catalog::items();
        let find = |key: &str| entries.iter().find(|e| e.key == key).unwrap();
        let (glass, water) = (find("374:0"), find("373:0"));
        for (ratio, [w, h]) in HAND_FRAMES {
            let (target, id) = Target::new(&stage.state, [w, h]);
            let output = Readback::new(&stage.state, [w.next_multiple_of(64), h]);
            let mut frame = |entry, controls| {
                stage.render(&target, entry, View::Hand, controls);
                output
                    .paint(&ctx, &stage.state, |ctx| {
                        ctx.layer_painter(egui::LayerId::background()).image(
                            id,
                            Rect::from_min_size(pos2(0., 0.), vec2(w as f32, h as f32)),
                            Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                            Color32::WHITE,
                        );
                    })
                    .unwrap()
            };
            for night in [false, true] {
                let mut controls = Controls {
                    night,
                    pin: Some(Block::Cauldron),
                    ..Default::default()
                };
                let dry = frame(Some(glass), controls);
                let mut previous = 0;
                for level in 1..=3 {
                    controls.pin = Some(Block::cauldron(level));
                    let empty = frame(None, controls);
                    let mut held = frame(Some(glass), controls);
                    let mut sip = frame(
                        Some(water),
                        Controls {
                            meal: Some(0.5),
                            ..controls
                        },
                    );
                    let pool = held
                        .pixels()
                        .zip(dry.pixels())
                        .filter(|(a, b)| a != b)
                        .count();
                    assert!(pool > previous, "level {level} at {ratio}, night {night}");
                    previous = pool;
                    for image in [&mut held, &mut sip] {
                        let (visible, gap) = isolate_grip(image, &empty);
                        assert!(visible > 0 && gap == Some(0), "{ratio}");
                    }
                    assert_ne!(held, sip);
                }
            }
        }
    }

    #[test]
    #[ignore = "needs a WGPU adapter"]
    fn resting_nether_plants_reach_the_hand_in_every_aspect() {
        let ctx = egui::Context::default();
        let state = headless(&WgpuConfiguration::default()).unwrap();
        let mut stage = Stage::new(&ctx, state, &Art::default());
        let state = stage.state.clone();
        let entries = catalog::items();
        let plants: Vec<_> = entries.iter().filter(|e| e.stack.id == 158).collect();
        assert_eq!(plants.len(), 7);
        for (ratio, size) in HAND_FRAMES {
            let output = Readback::new(&state, size);
            let mut render = |entry| {
                output
                    .scene(&state, |target| {
                        stage.render(target, entry, View::Hand, Controls::default());
                    })
                    .unwrap()
            };
            let empty = render(None);
            for &plant in &plants {
                let mut held = render(Some(plant));
                let (visible, gap) = isolate_grip(&mut held, &empty);
                let [w, h] = size;
                let mut bounds = [w, h, 0, 0];
                for (x, y, pixel) in held.enumerate_pixels() {
                    if pixel[3] > 0 {
                        bounds[0] = bounds[0].min(x);
                        bounds[1] = bounds[1].min(y);
                        bounds[2] = bounds[2].max(x);
                        bounds[3] = bounds[3].max(y);
                    }
                }
                println!("{} {ratio} {bounds:?} {visible} visible pixels", plant.key);
                assert!(visible > 0, "{} missing at {ratio}", plant.key);
                assert_eq!(gap, Some(0), "{} detached at {ratio}", plant.key);
            }
        }
    }

    #[test]
    fn only_visible_hand_changes_affect_coverage() {
        let empty = RgbaImage::new(WIDTH, HEIGHT);
        let mut card = empty.clone();
        card.put_pixel(16, 16, Rgba([255; 4]));
        card.put_pixel(COLUMNS[3], 32, Rgba([4, 0, 0, 255]));
        card.put_pixel(COLUMNS[3] + 223, 157, Rgba([0, 5, 0, 0]));
        card.put_pixel(COLUMNS[3] + 224, 158, Rgba([255; 4]));
        assert_eq!(hand_coverage(&card, &empty), 1);
    }

    #[test]
    fn hand_overlays_preserve_raw_pixels_and_detect_detached_grips() {
        let empty = RgbaImage::from_pixel(10, 8, Rgba([12, 39, 20, 255]));
        assert_eq!(isolate_grip(&mut empty.clone(), &empty), (0, None));
        let mut frame = empty.clone();
        frame.put_pixel(1, 7, Rgba([15, 39, 20, 255]));
        frame.put_pixel(5, 5, Rgba([19, 39, 20, 255]));
        let mut delta = frame.clone();
        assert_eq!(isolate_grip(&mut delta, &empty), (1, Some(2)));
        assert_eq!(delta[(0, 0)][3], 0);
        let mut restored = empty.clone();
        imageops::overlay(&mut restored, &delta, 0, 0);
        assert_eq!(restored, frame);
        frame.put_pixel(9, 3, Rgba([100; 4]));
        assert_eq!(isolate_grip(&mut frame, &empty), (2, Some(0)));
    }

    #[test]
    fn hashes_ignore_captions_and_pinpoint_the_changed_view() {
        let mut card = RgbaImage::new(WIDTH, HEIGHT);
        let expected = hashes(&card, &NAMES, &COLUMNS);
        card.put_pixel(120, 16, Rgba([255; 4]));
        assert_eq!(expected, hashes(&card, &NAMES, &COLUMNS));
        for (i, name) in NAMES.iter().enumerate() {
            card.put_pixel(COLUMNS[i], 32, Rgba([255; 4]));
            let result = hashes(&card, &NAMES, &COLUMNS);
            for &pane in &NAMES {
                assert_eq!(result[pane] != expected[pane], pane == *name);
            }
            card.put_pixel(COLUMNS[i], 32, Rgba([0; 4]));
        }
    }
}
