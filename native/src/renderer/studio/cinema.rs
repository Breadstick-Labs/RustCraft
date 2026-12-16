//! Offline shot scripting for the native QA tool. No save, network or game loop.
mod direction;
mod editor;
mod expr;
mod manifest;
mod movie;
mod render;
mod script;
mod sets;
#[cfg(test)]
mod tests;
mod worker;

pub(super) use editor::Editor;

use super::*;
use anyhow::{Context, Result, bail, ensure};
use direction::{Camera, Frame, Scene};
use glam::{IVec3, vec3};
use manifest::{Exposure, Manifest};
use render::Renderer;
use rustcraft_survival::life::Creature;
use rustcraft_voxel::Generator;
use script::{Cue, Script, Set, Shot};
use sha2::{Digest, Sha256};
use std::{fs, io::Write};

const USAGE: &str = "Use rustcraft-studio check SCRIPT, compare BASE TAKE [--art], or film SCRIPT DIRECTORY [--preview] [--mp4] [--range FIRST LAST] [--step N]";
const STARTER: &str = "film 1
fps 30
shot Bench 60
world 16427 805 69 -660 2
stage meadow 10 10
place 0 0 0 Log
camera -2,2,4 | 0,0.5,0 | 45
at 60 camera smooth 2,2,4 | 0,0.5,0 | 40
at 30 break 0 0 0 Log
";
const HERO: &str = include_str!("../../../../examples/shots/before-nightfall.shot");
const GALLERY: &str = include_str!("../../../../examples/shots/gallery.shot");
const DOORWAY: &str = include_str!("../../../../examples/shots/doorway.shot");
const WORKSHOP: &str = include_str!("../../../../examples/shots/workshop.shot");

fn check_fov(fov: f32) -> Result<()> {
    ensure!(
        (1.0..=160.).contains(&fov),
        "vertical field of view must be 1–160 degrees"
    );
    Ok(())
}

fn hash(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn step(script: &Script, shot: &Shot, scene: &mut Scene, local: u32) -> Result<Frame> {
    scene.advance(script, shot, local).map_err(|e| {
        anyhow::anyhow!(
            "{} frame {local} (output {}): {e:#}",
            shot.name,
            script.number(shot, local)
        )
    })
}

fn frame_count(n: u32) -> String {
    format!("{n} frame{}", if n == 1 { "" } else { "s" })
}

fn check(film: &Script, mut progress: impl FnMut(u32, u32) -> Result<()>) -> Result<()> {
    for shot in &film.shots {
        let mut scene = Scene::new(shot)?;
        let mut last = String::new();
        for local in 0..shot.length {
            progress(shot.begin + local, film.length)?;
            last = step(film, shot, &mut scene, local)?.digest;
        }
        println!("{} · {} · {last}", shot.name, frame_count(shot.length));
    }
    println!(
        "{} {} · {} at {} fps · {} × {}",
        film.shots.len(),
        if film.shots.len() == 1 {
            "shot"
        } else {
            "shots"
        },
        frame_count(film.length),
        film.fps,
        film.size[0],
        film.size[1]
    );
    Ok(())
}

pub(super) fn smoke_test() -> Result<()> {
    for source in [WORKSHOP, DOORWAY, HERO, GALLERY] {
        check(&Script::parse(source)?, |_, _| Ok(()))?;
    }
    Ok(())
}

#[derive(Default, Clone, Copy, serde::Serialize, serde::Deserialize)]
struct Selection {
    preview: bool,
    #[serde(default)]
    mp4: bool,
    range: Option<(u32, u32)>,
    stride: Option<u32>,
}

impl Selection {
    fn parse(mut args: &[OsString]) -> Result<Self> {
        let n = |s: &OsString| -> Result<u32> { Ok(s.to_str().context(USAGE)?.parse()?) };
        let mut selection = Self::default();
        while !args.is_empty() {
            match args {
                [opt, rest @ ..] if opt == "--mp4" && !selection.mp4 => {
                    selection.mp4 = true;
                    args = rest;
                }
                [opt, rest @ ..] if opt == "--preview" && !selection.preview => {
                    selection.preview = true;
                    args = rest;
                }
                [opt, a, b, rest @ ..] if opt == "--range" && selection.range.is_none() => {
                    selection.range = Some((n(a)?, n(b)?));
                    args = rest;
                }
                [opt, s, rest @ ..] if opt == "--step" && selection.stride.is_none() => {
                    selection.stride = Some(n(s)?);
                    args = rest;
                }
                _ => bail!(USAGE),
            }
        }
        Ok(selection)
    }

    fn frames(self, film: &Script) -> Result<impl Fn(u32) -> bool> {
        if self.mp4 {
            ensure!(
                self.range.is_none() && self.stride.is_none(),
                "MP4 needs a full film without --range or --step"
            );
            ensure!(
                self.size(film).iter().all(|x| x.is_multiple_of(2)),
                "MP4 needs an even width and height"
            );
        }
        let (first, last) = self.range.unwrap_or((0, film.length - 1));
        let step = self.stride.unwrap_or(1);
        ensure!(
            first <= last && last < film.length && step > 0,
            "choose an inclusive range within 0–{} and a positive step",
            film.length - 1
        );
        Ok(move |n| (first..=last).contains(&n) && (n - first).is_multiple_of(step))
    }

    fn size(self, film: &Script) -> [u32; 2] {
        let d = film.size[0].max(film.size[1]);
        if self.preview && d > 640 {
            film.size.map(|n| (n * 640 + d / 2) / d)
        } else {
            film.size
        }
    }
}

pub(super) fn run(
    config: WgpuConfiguration,
    pixels: &image::RgbaImage,
    args: &[OsString],
) -> Result<()> {
    match args {
        [mode, base, take, opts @ ..]
            if mode == "compare" && (opts.is_empty() || matches!(opts,[opt] if opt=="--art")) =>
        {
            manifest::compare(Path::new(base), Path::new(take), !opts.is_empty())
        }
        [mode, path] if mode == "check" => {
            check(&Script::parse(&Script::read(Path::new(path))?)?, |_, _| {
                Ok(())
            })
        }
        [mode, path, dir, rest @ ..] if mode == "film" => {
            let source = Script::read(Path::new(path))?;
            let script = Script::parse(&source)?;
            let selection = Selection::parse(rest)?;
            let _ = selection.frames(&script)?;
            let state = export::headless(&config)?;
            record(
                state,
                pixels,
                &source,
                &script,
                selection,
                Path::new(dir),
                |_, _| Ok(()),
            )
        }
        _ => bail!(USAGE),
    }
}

// Export and playback preparation advance exactly the same film, in
// production order. The output number also handles a loop crossing a cut.
fn shoot(
    state: RenderState,
    pixels: &image::RgbaImage,
    film: &Script,
    selection: Selection,
    mut progress: impl FnMut(u32, u32) -> Result<()>,
    mut save: impl FnMut(u32, &image::RgbaImage) -> Result<()>,
) -> Result<Vec<Exposure>> {
    let selected = selection.frames(film)?;
    let size = selection.size(film);
    let info = state.adapter.get_info();
    let mut renderer = Renderer::new(state, size, pixels)?;
    let count = (0..film.length).filter(|&n| selected(n)).count() as u32;
    let mut frames = Vec::with_capacity(count as usize);
    println!(
        "Recording {} on {} ({:?})",
        frame_count(count),
        info.name,
        info.backend
    );
    for shot in &film.shots {
        let Some(last) = (0..shot.length).rfind(|&f| selected(film.number(shot, f))) else {
            continue;
        };
        println!("{} · through local frame {last}", shot.name);
        let mut scene = Scene::new(shot)?;
        renderer.stage(&scene);
        for f in 0..=last {
            progress(frames.len() as u32, count)?;
            let frame = step(film, shot, &mut scene, f)?;
            renderer.step(&scene, &frame);
            let number = film.number(shot, f);
            if !selected(number) {
                continue;
            }
            let rgb = renderer.image(&scene, shot, &frame)?;
            save(number, &rgb)?;
            frames.push(Exposure {
                number,
                shot: shot.name.clone(),
                local: f,
                tick: frame.tick,
                camera: frame.cameras[0],
                scene_sha256: frame.digest,
                rgba_sha256: hash(rgb.as_raw()),
            });
        }
    }
    ensure!(frames.len() == count as usize, "incomplete capture");
    frames.sort_by_key(|row| row.number);
    Ok(frames)
}

fn record(
    state: RenderState,
    pixels: &image::RgbaImage,
    source: &str,
    film: &Script,
    selection: Selection,
    dir: &Path,
    mut progress: impl FnMut(u32, u32) -> Result<()>,
) -> Result<()> {
    let _ = selection.frames(film)?;
    let encoder = selection.mp4.then(movie::encoder).transpose()?;
    fs::create_dir_all(dir)?;
    ensure!(
        dir.read_dir()?.next().is_none(),
        "choose a new or empty film directory"
    );
    fs::File::create_new(dir.join("source.shot"))?.write_all(source.as_bytes())?;
    let info = state.adapter.get_info();
    let frames = shoot(
        state,
        pixels,
        film,
        selection,
        &mut progress,
        |number, rgb| {
            let path = dir.join(format!("{number:04}.png"));
            let mut out = std::io::BufWriter::new(fs::File::create_new(&path)?);
            rgb.write_to(&mut out, image::ImageFormat::Png)?;
            out.flush()?;
            Ok(())
        },
    )?;
    let count = frames.len() as u32;
    Manifest {
        format: 1,
        version: env!("CARGO_PKG_VERSION").into(),
        adapter: info.name,
        backend: format!("{:?}", info.backend),
        platform: Some(manifest::Platform {
            os: std::env::consts::OS.into(),
            arch: std::env::consts::ARCH.into(),
            driver: info.driver,
            driver_info: info.driver_info,
            revision: option_env!("RUSTCRAFT_BUILD_SHA").map(String::from),
        }),
        script_sha256: hash(source.as_bytes()),
        terrain_sha256: hash(pixels.as_raw()),
        size: selection.size(film),
        selection,
        fps: film.fps,
        samples: film.samples,
        shutter: film.shutter,
        length: film.length,
        start: film.start,
        frames,
    }
    .write(dir)?;
    println!("Saved {} to {}", frame_count(count), dir.display());
    if let Some(executable) = encoder {
        println!("Encoding film.mp4 with {}", executable.display());
        movie::encode(&executable, dir, film, progress)
            .context("PNG sequence saved. Could not finish film.mp4")?;
    }
    Ok(())
}

#[test]
#[ignore = "explicit legacy website capture, needs WGPU and RUSTCRAFT_FILM"]
fn capture() -> Result<()> {
    use std::env;
    let dir = PathBuf::from(env::var_os("RUSTCRAFT_FILM").context("choose an output directory")?);
    let source = if env::var_os("RUSTCRAFT_GALLERY").is_some() {
        GALLERY
    } else {
        HERO
    };
    let preview = env::var_os("RUSTCRAFT_PROOF").is_some();
    record(
        export::headless(&WgpuConfiguration::default())?,
        &textures::original(),
        source,
        &Script::parse(source)?,
        Selection {
            preview,
            stride: preview.then_some(15),
            ..Default::default()
        },
        &dir,
        |_, _| Ok(()),
    )
}
