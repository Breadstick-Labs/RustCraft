//! Shared Studio shot scripting. No save, network or game loop.
mod capacity;
mod circuits;
mod direction;
#[cfg(not(target_arch = "wasm32"))]
mod editor;
mod expr;
#[cfg(not(target_arch = "wasm32"))]
mod frames;
#[cfg(not(target_arch = "wasm32"))]
mod manifest;
#[cfg(not(target_arch = "wasm32"))]
pub(super) mod mcp;
#[cfg(not(target_arch = "wasm32"))]
mod movie;
mod packs;
pub(super) use packs::Library;
#[cfg(target_arch = "wasm32")]
mod browser;
#[cfg(target_arch = "wasm32")]
mod inspector;
mod reader;
mod render;
mod script;
mod sets;
#[cfg(test)]
mod tests;
#[cfg(not(target_arch = "wasm32"))]
mod worker;

#[cfg(not(target_arch = "wasm32"))]
pub(super) use editor::Editor;

#[cfg(not(target_arch = "wasm32"))]
pub(super) use movie::recover as recover_movies;

use super::*;
use anyhow::{Context, Result, bail, ensure};
use direction::{Camera, Frame, Scene};
#[cfg(not(target_arch = "wasm32"))]
use frames::Rows;
use glam::{IVec3, vec3};
#[cfg(not(target_arch = "wasm32"))]
use manifest::{Exposure, Manifest};
use render::Renderer;
use rustcraft_voxel::Generator;
use script::{Cue, Script, Set, Shot};
use sha2::{Digest, Sha256};
use std::fs;
#[cfg(not(target_arch = "wasm32"))]
use std::io::Write;

const USAGE: &str = "Use rustcraft-studio check SCRIPT, compare BASE TAKE [--art], movie SCRIPT FILE.webm|FILE.mp4 [--preview], or film SCRIPT DIRECTORY [--preview] [--webm | --mp4] [--range FIRST LAST] [--step N]";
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
const BREAKWATER: &str = include_str!("../../../../examples/shots/breakwater.shot");
const LOOM: &str = include_str!("../../../../examples/shots/lantern-loom.shot");
const FLIGHT: &str = include_str!("../../../../examples/shots/flight.shot");
// The editor, smoke tests and agent server expose the same editable examples.
const EXAMPLES: &[(&str, &str, &str)] = &[
    ("example:workshop", "Workshop", WORKSHOP),
    ("example:doorway", "Homecoming", DOORWAY),
    ("example:flight", "First Flight", FLIGHT),
    ("example:before-nightfall", "Before Nightfall", HERO),
    ("example:gallery", "Gallery", GALLERY),
    (
        "example:passengers",
        "Passengers",
        include_str!("../../../../examples/shots/passengers.shot"),
    ),
    ("example:breakwater", "Breakwater", BREAKWATER),
    ("example:lantern-loom", "Lantern Loom", LOOM),
    (
        "example:swatches",
        "Pack changes",
        include_str!("../../../../examples/shots/swatches.shot"),
    ),
];

#[cfg(test)]
pub(super) fn parse_example(source: &str) -> Result<()> {
    Script::parse(source).map(|_| ())
}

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

#[cfg(test)]
fn step(script: &Script, shot: &Shot, scene: &mut Scene, local: u32) -> Result<Frame> {
    advance(script, shot, scene, local, &mut || Ok(()))
}

fn advance(
    script: &Script,
    shot: &Shot,
    scene: &mut Scene,
    local: u32,
    check: &mut dyn FnMut() -> Result<()>,
) -> Result<Frame> {
    scene.advance(script, shot, local, check).map_err(|e| {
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

#[cfg(not(target_arch = "wasm32"))]
fn rehearse(
    film: &Script,
    mut progress: impl FnMut(u32, u32) -> Result<()>,
) -> Result<Vec<String>> {
    let mut digests = Vec::with_capacity(film.shots.len());
    for shot in &film.shots {
        let mut scene = Scene::load(shot, &mut || progress(shot.begin, film.length))?;
        let mut last = String::new();
        for local in 0..shot.length {
            progress(shot.begin + local, film.length)?;
            last = advance(film, shot, &mut scene, local, &mut || {
                progress(shot.begin + local, film.length)
            })?
            .digest;
        }
        digests.push(last);
    }
    Ok(digests)
}

#[cfg(not(target_arch = "wasm32"))]
fn check(film: &Script, progress: impl FnMut(u32, u32) -> Result<()>) -> Result<()> {
    for (shot, last) in film.shots.iter().zip(rehearse(film, progress)?) {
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

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn smoke_test() -> Result<()> {
    for &(_, _, source) in EXAMPLES {
        check(
            &Script::compile(source, Look::Classic, &Library::default())?,
            |_, _| Ok(()),
        )?;
    }
    Ok(())
}

#[derive(Default, Clone, Copy, serde::Serialize, serde::Deserialize)]
struct Selection {
    preview: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    webm: bool,
    #[serde(default)]
    mp4: bool,
    range: Option<(u32, u32)>,
    stride: Option<u32>,
}

impl Selection {
    #[cfg(not(target_arch = "wasm32"))]
    fn parse(mut args: &[OsString]) -> Result<Self> {
        let n = |s: &OsString| -> Result<u32> { Ok(s.to_str().context(USAGE)?.parse()?) };
        let mut selection = Self::default();
        while !args.is_empty() {
            match args {
                [opt, rest @ ..] if opt == "--webm" || opt == "--mp4" => {
                    ensure!(
                        selection.movie().is_none(),
                        "choose only one movie option, --webm or --mp4"
                    );
                    selection.webm = opt == "--webm";
                    selection.mp4 = opt == "--mp4";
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

    #[cfg(not(target_arch = "wasm32"))]
    fn movie(self) -> Option<movie::Format> {
        if self.webm {
            Some(movie::Format::WebM)
        } else if self.mp4 {
            Some(movie::Format::Mp4)
        } else {
            None
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn frames(self, film: &Script) -> Result<impl Fn(u32) -> bool> {
        ensure!(!(self.webm && self.mp4), "choose either WebM or MP4");
        if let Some(format) = self.movie() {
            ensure!(
                self.range.is_none() && self.stride.is_none(),
                "{} needs a full film without --range or --step",
                format.name()
            );
            ensure!(
                self.size(film).iter().all(|x| x.is_multiple_of(2)),
                "{} needs an even width and height",
                format.name()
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

    // All callers validate the selection first. No scan of a long timeline,
    // even for a single still in a rotated film.
    fn ordinal(self, number: u32) -> u32 {
        (number - self.range.map_or(0, |r| r.0)) / self.stride.unwrap_or(1)
    }

    fn count(self, film: &Script) -> u32 {
        self.ordinal(self.range.map_or(film.length - 1, |r| r.1)) + 1
    }

    fn last(self, film: &Script, shot: &Shot) -> Option<u32> {
        let (first, last) = self.range.unwrap_or((0, film.length - 1));
        let step = self.stride.unwrap_or(1);
        let end_in = |lo: u32, len: u32| {
            if len == 0 {
                return None;
            }
            let hi = last.min(lo + (len - 1));
            if hi < first {
                return None;
            }
            let n = hi - (hi - first) % step;
            n.checked_sub(lo)
        };
        let origin = film.number(shot, 0);
        let head = shot.length.min(film.length - origin);
        end_in(0, shot.length - head)
            .map(|n| head + n)
            .or_else(|| end_in(origin, head))
    }

    fn size(self, film: &Script) -> [u32; 2] {
        let d = film.size[0].max(film.size[1]);
        if self.preview && d > 640 {
            film.size
                .map(|n| ((u64::from(n) * 640 + u64::from(d / 2)) / u64::from(d)).max(1) as u32)
        } else {
            film.size
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn run(
    config: WgpuConfiguration,
    art: &Art,
    library: &Library,
    args: &[OsString],
) -> Result<()> {
    match args {
        [mode, base, take, opts @ ..]
            if mode == "compare" && (opts.is_empty() || matches!(opts,[opt] if opt=="--art")) =>
        {
            manifest::compare(Path::new(base), Path::new(take), !opts.is_empty())
        }
        [mode, path] if mode == "check" => check(
            &Script::compile_with_art(&Script::read(Path::new(path))?, art, library)?,
            |_, _| Ok(()),
        ),
        [mode, path, output, opts @ ..]
            if mode == "movie" && (opts.is_empty() || matches!(opts,[opt] if opt=="--preview")) =>
        {
            recover_movies();
            let script = Script::compile_with_art(&Script::read(Path::new(path))?, art, library)?;
            let dest = movie::Destination::new(PathBuf::from(output), false)?;
            dest.validate(&script, !opts.is_empty())?;
            dest.record(
                export::headless(&config)?,
                art,
                &script,
                !opts.is_empty(),
                |_, _| Ok(()),
            )?;
            println!("Saved {}", dest.path.display());
            Ok(())
        }
        [mode, path, dir, rest @ ..] if mode == "film" => {
            let source = Script::read(Path::new(path))?;
            let script = Script::compile_with_art(&source, art, library)?;
            let selection = Selection::parse(rest)?;
            let _ = selection.frames(&script)?;
            let state = export::headless(&config)?;
            record(
                state,
                art,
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
#[cfg(not(target_arch = "wasm32"))]
fn shoot(
    state: RenderState,
    art: &Art,
    film: &Script,
    selection: Selection,
    mut progress: impl FnMut(u32, u32) -> Result<()>,
    mut save: impl FnMut(u32, &image::RgbaImage) -> Result<Vec<u8>>,
) -> Result<Rows> {
    let selected = selection.frames(film)?;
    let size = selection.size(film);
    let info = state.adapter.get_info();
    let mut renderer = Renderer::new(state, size, art)?;
    let count = selection.count(film);
    let mut frames = Rows::new()?;
    println!(
        "Recording {} on {} ({:?})",
        frame_count(count),
        info.name,
        info.backend
    );
    for shot in &film.shots {
        let Some(last) = selection.last(film, shot) else {
            continue;
        };
        println!("{} · through local frame {last}", shot.name);
        let mut scene = Scene::load(shot, &mut || progress(frames.count, count))?;
        renderer.stage(&scene, &mut || progress(frames.count, count))?;
        for f in 0..=last {
            progress(frames.count, count)?;
            let mut stop = || progress(frames.count, count);
            let frame = advance(film, shot, &mut scene, f, &mut stop)?;
            let number = film.number(shot, f);
            let expose = selected(number);
            renderer.step(&scene, &frame, expose, &mut stop)?;
            if !expose {
                continue;
            }
            let rgb = pollster::block_on(renderer.image(&scene, film, shot, &frame, &mut stop))?;
            let png = save(number, &rgb)?;
            frames.push(
                selection.ordinal(number),
                &Exposure {
                    number,
                    shot: shot.name.clone(),
                    local: f,
                    tick: frame.tick,
                    camera: frame.cameras[0],
                    scene_sha256: frame.digest,
                    rgba_sha256: hash(rgb.as_raw()),
                },
                &png,
            )?;
        }
    }
    ensure!(frames.count == count, "incomplete capture");
    Ok(frames)
}

#[cfg(not(target_arch = "wasm32"))]
fn record(
    state: RenderState,
    art: &Art,
    source: &str,
    film: &Script,
    selection: Selection,
    dir: &Path,
    mut progress: impl FnMut(u32, u32) -> Result<()>,
) -> Result<()> {
    let _ = selection.frames(film)?;
    let encoder = selection.movie().map(movie::Encoder::find).transpose()?;
    fs::create_dir_all(dir)?;
    ensure!(
        dir.read_dir()?.next().is_none(),
        "choose a new or empty film directory"
    );
    fs::File::create_new(dir.join("source.shot"))?.write_all(source.as_bytes())?;
    let info = state.adapter.get_info();
    let frames = shoot(state, art, film, selection, &mut progress, |number, rgb| {
        let path = dir.join(format!("{number:04}.png"));
        let mut out = std::io::BufWriter::new(fs::File::create_new(&path)?);
        rgb.write_to(&mut out, image::ImageFormat::Png)?;
        out.flush()?;
        Ok(vec![])
    })?;
    let count = frames.count;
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
        terrain_sha256: hash(art.terrain.as_raw()),
        mobs_sha256: Some(hash(art.mobs.as_raw())),
        packs: film
            .palettes
            .iter()
            .map(|(name, art)| {
                (
                    name.clone(),
                    manifest::Pack {
                        look: art.look,
                        terrain_sha256: hash(art.terrain.as_raw()),
                        mobs_sha256: Some(hash(art.mobs.as_raw())),
                    },
                )
            })
            .collect(),
        look: art.look,
        size: selection.size(film),
        selection,
        fps: film.fps,
        samples: film.samples,
        shutter: film.shutter,
        length: film.length,
        start: film.start,
        frames,
    }
    .write(dir, || progress(count, count))?;
    println!("Saved {} to {}", frame_count(count), dir.display());
    if let Some(encoder) = encoder {
        encoder.encode(dir, film, progress).with_context(|| {
            format!(
                "PNG sequence saved. Could not finish {}",
                encoder.format.filename()
            )
        })?;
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
        &Art::default(),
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
