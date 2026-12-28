//! Fixed cameras and a complete texture cycle keep changes in the actual
//! landscape pass separate from camera motion and sunlight.
use super::*;
use crate::streaming::{MeshUpdate, TerrainStream};
use anyhow::Result;
use image::RgbaImage;
use rustcraft_voxel::Column;

fn render(
    stage: &mut Stage,
    output: &export::Readback,
    eye: Vec3,
    view: Mat4,
    clock: u64,
    name: &str,
) -> Result<RgbaImage> {
    let state = &stage.state;
    let frame = output.scene(state, |image| {
        let scene = Landscape {
            player_offset: None,
            hand: None,
            view,
            eye,
            clock,
            daylight: 1.,
            dimension: Default::default(),
            medium: stage.world.loaded_medium(eye.into()),
            vision: Default::default(),
            clouds: false,
            radius: 8,
            damage: 0.,
            target: None,
            light: None,
            resolution: 100,
            benchmark_drawn: None,
        };
        scene.upload_view(&mut stage.gpu, &state.device, &state.queue, 1.);
        let mut encoder = state.device.create_command_encoder(&Default::default());
        scene.draw(&stage.gpu, &mut image.begin(&mut encoder));
        state.queue.submit([encoder.finish()]);
    })?;
    if let Some(dir) = std::env::var_os("RUSTCRAFT_LIQUID_SCREENSHOTS") {
        frame.save(Path::new(&dir).join(format!("{name}.png")))?;
    }
    Ok(frame)
}

#[derive(Debug, Clone, Copy)]
enum Channel {
    Pool,
    East,
    West,
    South,
    North,
    Bend,
    Fall,
}

fn levels(liquid: Block) -> fn(u8) -> Block {
    if liquid.is_lava() {
        Block::lava
    } else {
        Block::water
    }
}

fn channel(stage: &mut Stage, liquid: Block, path: Channel) -> (Vec3, Mat4) {
    use Channel::*;
    stage.world = World::new(73);
    let w = &mut stage.world;
    w.install(POS, Column::empty_for(w.generator()));
    let flow = levels(liquid);
    let (focus, direction, up) = if matches!(path, Fall) {
        for x in 2..14 {
            for y in Y - 1..=Y + 9 {
                w.set(x, y, 7, Block::Stone);
            }
            if (4..12).contains(&x) {
                for y in Y..Y + 8 {
                    w.set(x, y, 8, flow(8));
                }
                w.set(x, Y + 8, 8, liquid);
            }
        }
        (Vec3::new(8., Y as f32 + 4., 8.), Vec3::Z, Vec3::Y)
    } else {
        for x in 2..14 {
            for z in 2..14 {
                w.set(x, Y - 1, z, Block::Stone);
                let level = match path {
                    Pool => Some(0),
                    East => Some(x - 4),
                    West => Some(11 - x),
                    South => Some(z - 4),
                    North => Some(11 - z),
                    Bend if z == 6 && x <= 8 => Some(x - 4),
                    Bend if x == 8 && (7..=9).contains(&z) => Some(z - 2),
                    _ => None,
                };
                let inside = (4..12).contains(&x) && (4..12).contains(&z);
                let cell = level
                    .filter(|_| inside)
                    .map_or(Block::Stone, |n| flow(n as u8));
                w.set(x, Y, z, cell);
            }
        }
        (Vec3::new(8., Y as f32, 8.), Vec3::Y, -Vec3::Z)
    };
    mesh(&stage.state, w, &mut stage.gpu.columns);
    let eye = focus + direction * 9.;
    let view =
        Mat4::orthographic_rh(-5., 5., -5., 5., 0.03, 128.) * Mat4::look_at_rh(eye, focus, up);
    (eye, view)
}

// Compare how well the next image matches a one-texel shift in either
// direction. A positive result means the pattern traveled right or down.
fn drift(frames: &[RgbaImage], [x0, y0, x1, y1]: [u32; 4], [dx, dy]: [u32; 2]) -> f64 {
    let mut forward = 0u64;
    let mut backward = 0u64;
    for (a, b) in frames.iter().zip(frames.iter().cycle().skip(1)) {
        for y in y0..y1 {
            for x in x0..x1 {
                let difference = |u, v| {
                    (0..3)
                        .map(|c| u64::from(a[(x, y)][c].abs_diff(b[(u, v)][c])))
                        .sum::<u64>()
                };
                forward += difference(x + dx, y + dy);
                backward += difference(x - dx, y - dy);
            }
        }
    }
    (backward as f64 - forward as f64) / (forward + backward).max(1) as f64
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn texture_motion_reverses_with_the_stream_and_descends_a_fall() -> Result<()> {
    use Channel::*;
    let state = export::headless(&WgpuConfiguration::default())?;
    let output = export::Readback::new(&state, [320, 320]);
    let mut missed = vec![];
    for look in Look::ALL {
        let mut stage = Stage::new(
            &egui::Context::default(),
            state.clone(),
            &Art::builtin(look),
        );
        for liquid in [Block::Water, Block::Lava] {
            let rate = if liquid.is_lava() { 0.15 } else { 0.32 };
            for path in [Pool, East, West, South, North, Bend, Fall] {
                let (eye, view) = channel(&mut stage, liquid, path);
                let name = format!("{look:?}-{liquid:?}-{path:?}");
                let mut frames = Vec::with_capacity(16);
                for phase in 0..16 {
                    let clock = 6000 + ((phase as f32 + 0.5) / rate) as u64;
                    frames.push(render(
                        &mut stage,
                        &output,
                        eye,
                        view,
                        clock,
                        &format!("{name}-{phase:02}"),
                    )?);
                }
                // At 32 pixels per block, one texture texel spans two pixels.
                // Sample the two straight legs of the narrow elbow separately.
                let (horizontal, vertical) = if matches!(path, Bend) {
                    ([64, 100, 148, 124], [164, 132, 188, 216])
                } else {
                    ([80, 80, 240, 240], [80, 80, 240, 240])
                };
                let x = drift(&frames, horizontal, [2, 0]);
                let y = drift(&frames, vertical, [0, 2]);
                println!("{name} right {x:.4} down {y:.4}");
                let follows = match path {
                    Pool => x.abs() < 0.04 && y.abs() < 0.04,
                    East => x > 0.04,
                    West => x < -0.04,
                    South | Fall => y > 0.04,
                    North => y < -0.04,
                    Bend => x > 0.04 && y > 0.04,
                };
                if !follows {
                    missed.push(name);
                }
            }
        }
    }
    assert!(missed.is_empty(), "motion did not follow {missed:?}");
    Ok(())
}

// The edge is x = -1/0. Leave a viewing aperture below the middle of
// the stream to inspect its underside from air, even with opaque lava.
const BED: i32 = -29;
const BANKS: [ChunkPos; 2] = [POS, ChunkPos { x: -1, z: 0 }];

fn bed(stage: &mut Stage) -> TerrainStream {
    stage.world = World::new(73);
    let w = &mut stage.world;
    let mut stream = TerrainStream::new(1);
    stream.set_radius(4);
    for x in -5..=5 {
        for z in -5..=5 {
            w.install(ChunkPos { x, z }, Column::empty_for(w.generator()));
        }
    }
    for x in -8..8 {
        for z in 0..16 {
            w.set(x, BED - 5, z, Block::Stone);
            if !((-2..=2).contains(&x) && (5..=10).contains(&z)) {
                w.set(x, BED - 1, z, Block::Stone);
            }
            if !(-2..=2).contains(&x) {
                w.set(x, BED, z, Block::Stone);
            }
        }
    }
    stage.gpu.columns.set_order(POS, &BANKS);
    stream
}

fn patch_bed(world: &mut World, stream: &mut TerrainStream, row: [Block; 5]) {
    for pos in BANKS {
        let mut patch = vec![];
        for z in 3..13 {
            for (x, block) in (-2..=2).zip(row) {
                if ChunkPos::at(x, z) == pos && world.loaded_block([x, BED, z]) != Some(block) {
                    let i = ((BED - world.min_y()) * 16 + z) * 16 + x.rem_euclid(16);
                    patch.push((i as u32, block));
                }
            }
        }
        if !patch.is_empty() {
            assert!(world.apply_edits(pos, &patch));
            stream.invalidate_patch(pos, &patch);
        }
    }
    assert!(BANKS.iter().all(|&p| !stream.mesh_current(p)));
}

type Views = [RgbaImage; 3];

fn bed_views(stage: &mut Stage, output: &export::Readback, name: &str) -> Result<Views> {
    let mut view = |angle: &str, x, y: f32, z| {
        let eye = Vec3::new(x, BED as f32 + y, z);
        let aim = Vec3::new(0., BED as f32 + 0.48, 8.);
        let matrix =
            Mat4::perspective_rh(1.1, 16. / 9., 0.03, 128.) * Mat4::look_at_rh(eye, aim, Vec3::Y);
        render(stage, output, eye, matrix, 6000, &format!("{name}-{angle}"))
    };
    Ok([
        view("Above", 0.21, 5., 14.5)?,
        view("Below", 0.18, -3., 9.)?,
        view("Grazing", -0.13, 0.57, 14.5)?,
    ])
}

fn advance_bed(
    stage: &mut Stage,
    stream: &mut TerrainStream,
    output: &export::Readback,
    previous: Option<&Views>,
    name: &str,
) -> Result<Views> {
    use std::time::{Duration, Instant};

    let deadline = Instant::now() + Duration::from_secs(15);
    let mut frame = 0;
    loop {
        frame += 1;
        assert!(Instant::now() < deadline, "stale seam in {name}");
        let mut uploaded = [false; 2];
        stream.advance(&mut stage.world, POS, |change| {
            if let MeshUpdate::Upload(pos, mesh, light) = change
                && let Some(i) = BANKS.iter().position(|p| *p == pos)
            {
                uploaded[i] = true;
                stage
                    .gpu
                    .columns
                    .upload(&stage.state.device, pos, mesh, light);
            }
        });
        if let Some(old) = previous {
            assert_eq!(uploaded[0], uploaded[1], "split upload in {name}");
            if !uploaded[0] {
                let pending = bed_views(stage, output, &format!("{name}-Pending{frame}"))?;
                assert!(pending == *old, "unstable frame in {name}");
                continue;
            }
        }
        if BANKS.iter().all(|&p| stream.mesh_current(p)) {
            println!("{name} after {frame} advances");
            return bed_views(stage, output, name);
        }
        std::thread::yield_now();
    }
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn a_live_border_drain_and_refill_replaces_both_sides_in_one_frame() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let output = export::Readback::new(&state, [480, 270]);
    for look in Look::ALL {
        let mut stage = Stage::new(
            &egui::Context::default(),
            state.clone(),
            &Art::builtin(look),
        );
        for liquid in [Block::Water, Block::Lava] {
            let flow = levels(liquid);
            let full = [liquid, flow(2), flow(4), flow(2), liquid];
            let prefix = format!("{look:?}-{liquid:?}");
            let mut stream = bed(&mut stage);
            let dry = advance_bed(
                &mut stage,
                &mut stream,
                &output,
                None,
                &format!("{prefix}-Dry"),
            )?;
            let mut step = |label: &str, row, old: &Views| -> Result<Views> {
                patch_bed(&mut stage.world, &mut stream, row);
                let name = format!("{prefix}-{label}");
                let new = advance_bed(&mut stage, &mut stream, &output, Some(old), &name)?;
                let changed: [usize; 3] = std::array::from_fn(|i| {
                    old[i]
                        .pixels()
                        .zip(new[i].pixels())
                        .filter(|(a, b)| a != b)
                        .count()
                });
                println!("{name} changed pixels {changed:?}");
                assert!(!changed.contains(&0), "unchanged view of {name}");
                Ok(new)
            };
            let filled = step("Full", full, &dry)?;
            // Edit only x = -2/-1. Shared corner heights on the far side
            // must change in the same frame despite no patch for that side.
            let falling = step(
                "Receding",
                [Block::Air, flow(6), flow(4), flow(2), liquid],
                &filled,
            )?;
            let drained = step("Drained", [Block::Air; 5], &falling)?;
            assert!(drained == dry, "residue in {prefix}");
            let refill = step("Refilled", full, &drained)?;
            assert!(refill == filled, "changed slope in {prefix}");
        }
    }
    Ok(())
}
