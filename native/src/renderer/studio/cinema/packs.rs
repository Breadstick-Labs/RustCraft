//! A track is evaluated in shot time, even on a seek or a rotated export.
//! The host supplies PNGs. Script and MCP input can only select a name.
use super::*;
use std::{collections::BTreeMap, sync::Arc};

pub(super) const NAMES: [&str; 2] = ["current", "classic"];

#[derive(Default)]
pub(in crate::renderer::studio) struct Library {
    pub files: BTreeMap<String, (PathBuf, image::RgbaImage)>,
}

impl Library {
    pub fn load(&mut self, name: &str, path: PathBuf) -> Result<()> {
        script::identifier(name)?;
        ensure!(!NAMES.contains(&name), "'{name}' is a built-in pack");
        let pixels = textures::load_png(&path).with_context(|| {
            format!("Cannot load texture pack '{name}' from {}", path.display())
        })?;
        let count = self.files.len() + usize::from(!self.files.contains_key(name));
        capacity::check(
            "Named terrain atlases",
            (count as u64)
                .saturating_mul(pixels.as_raw().len() as u64)
                .saturating_mul(2),
        )?;
        self.files.insert(name.into(), (path, pixels));
        Ok(())
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        NAMES
            .into_iter()
            .chain(self.files.keys().map(String::as_str))
    }
}

pub(super) type Palettes = BTreeMap<String, Arc<Art>>;

impl Script {
    // A named terrain PNG changes only the ground. Use the actual immutable
    // mob page selected for this take, even after the artist saves a new PNG.
    // Built-in pack names deliberately switch the whole look.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn compile_with_art(text: &str, current: &Art, library: &Library) -> Result<Self> {
        let mut script = Self::compile(text, current.look, library)?;
        for (name, palette) in &mut script.palettes {
            if library.files.contains_key(name) {
                let palette = Arc::make_mut(palette);
                palette.mobs = current.mobs.clone();
                palette.mob_cutouts = current.mob_cutouts;
                palette.skins = current.skins.clone();
            }
        }
        Ok(script)
    }

    pub fn compile(text: &str, look: Look, library: &Library) -> Result<Self> {
        let mut film = Self::parse(text)?;
        for shot in &film.shots {
            for change in shot.packs.0.values() {
                let name = &change.name;
                if name == "current" || film.palettes.contains_key(name) {
                    continue;
                }
                let art = match name.as_str() {
                    "classic" => Art::builtin(Look::Classic),
                    _ => {
                        let (_, pixels) = library.files.get(name).with_context(|| {
                            let hint = if cfg!(target_arch = "wasm32") {
                                "Use current or classic here, or bind this pack in desktop Studio"
                                    .to_string()
                            } else {
                                format!(
                                    "Bind a PNG in Pack changes or use --texture {name} FILE.png"
                                )
                            };
                            format!(
                                "line {} ({}): missing texture pack '{name}'. {hint}",
                                change.line, shot.name
                            )
                        })?;
                        Art::with_terrain(look, pixels.clone())
                    }
                };
                film.palettes.insert(name.clone(), Arc::new(art));
            }
        }
        Ok(film)
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    #[default]
    Instant,
    Left,
    Right,
    Diagonal,
}

impl Mode {
    pub const ALL: [Self; 4] = [Self::Instant, Self::Left, Self::Right, Self::Diagonal];

    pub fn key(self) -> &'static str {
        match self {
            Self::Instant => "instant",
            Self::Left => "left",
            Self::Right => "right",
            Self::Diagonal => "diagonal",
        }
    }
}

pub(super) struct Change {
    pub line: usize,
    pub name: String,
    pub mode: Mode,
    pub duration: u32,
}

#[derive(Default)]
pub(super) struct Track(pub BTreeMap<u32, Change>);

impl Track {
    pub fn add(&mut self, line: usize, start: u32, length: u32, args: &str) -> Result<()> {
        let mut words = args.split_whitespace();
        let name = words.next().context("pack needs a name")?;
        script::identifier(name)?;
        let key = words.next().unwrap_or("instant");
        let mode = Mode::ALL
            .into_iter()
            .find(|m| m.key() == key)
            .context("choose instant, left, right or diagonal")?;
        let duration = if mode == Mode::Instant {
            0
        } else {
            let n: u32 = words
                .next()
                .and_then(|n| n.parse().ok())
                .context("a swipe needs a duration in frame intervals")?;
            ensure!(n >= 2, "use at least two intervals for a visible swipe");
            n
        };
        ensure!(words.next().is_none(), "unexpected pack arguments");
        ensure!(
            duration < length - start,
            "pack change must finish inside the shot"
        );
        // Also works when cues are added out of order in the editor.
        if let Some((&prev, change)) = self.0.range(..=start + duration).next_back() {
            ensure!(
                prev + change.duration < start,
                "pack change overlaps the one on line {}",
                change.line
            );
        }
        self.0.insert(
            start,
            Change {
                line,
                name: name.into(),
                mode,
                duration,
            },
        );
        Ok(())
    }

    fn sample(&self, frame: u32) -> (&str, Option<(&str, Wipe)>) {
        let mut cues = self.0.range(..=frame).rev();
        let Some((&start, cue)) = cues.next() else {
            return ("current", None);
        };
        let elapsed = frame - start;
        if elapsed >= cue.duration {
            return (&cue.name, None);
        }
        let previous = cues.next().map_or("current", |(_, cue)| cue.name.as_str());
        if elapsed == 0 || previous == cue.name {
            return (previous, None);
        }
        (
            previous,
            Some((
                &cue.name,
                Wipe {
                    mode: cue.mode,
                    elapsed,
                    duration: cue.duration,
                },
            )),
        )
    }

    pub fn resolve(&self, frame: u32, current: &Arc<Art>, palettes: &Palettes) -> Result<Blend> {
        let find = |name: &str| {
            if name == "current" {
                Ok(current.clone())
            } else {
                palettes
                    .get(name)
                    .cloned()
                    .with_context(|| format!("unbound texture pack '{name}'"))
            }
        };
        let (first, next) = self.sample(frame);
        Ok(Blend {
            first: find(first)?,
            next: match next {
                Some((name, wipe)) => Some((find(name)?, wipe)),
                None => None,
            },
        })
    }
}

pub(super) struct Blend {
    pub first: Arc<Art>,
    pub next: Option<(Arc<Art>, Wipe)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Wipe {
    mode: Mode,
    elapsed: u32,
    duration: u32,
}

impl Wipe {
    // Test pixel centers in normalized coordinates. At progress p, a right
    // swipe reveals x < p. Diagonal reveals (x + y)/2 < p, from top left.
    // Integer arithmetic also keeps long shots and odd-sized previews stable.
    pub fn apply(self, old: &mut image::RgbaImage, new: &image::RgbaImage) {
        debug_assert_eq!(old.dimensions(), new.dimensions());
        let [w, h, p, n] = [old.width(), old.height(), self.elapsed, self.duration].map(u128::from);
        let stride = w as usize * 4;
        for (y, (dest, src)) in old
            .as_mut()
            .chunks_exact_mut(stride)
            .zip(new.as_raw().chunks_exact(stride))
            .enumerate()
        {
            // Count positive odd integers strictly below limit / scale.
            let count =
                |limit: u128, scale: u128| ((limit + scale - 1) / (2 * scale)).min(w) as usize * 4;
            let range = match self.mode {
                Mode::Instant => 0..stride,
                Mode::Left => stride - count(2 * w * p, n)..stride,
                Mode::Right => 0..count(2 * w * p, n),
                Mode::Diagonal => {
                    0..count(
                        (4 * w * h * p).saturating_sub((2 * y as u128 + 1) * w * n),
                        h * n,
                    )
                }
            };
            dest[range.clone()].copy_from_slice(&src[range]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cues_are_local_nonoverlapping_and_independent_of_source_order() -> Result<()> {
        let mut track = Track::default();
        track.add(3, 7, 15, "current diagonal 5")?;
        track.add(9, 2, 15, "sunset")?;
        track.add(11, 3, 15, "classic left 3")?;
        assert_eq!(track.sample(1), ("current", None));
        assert_eq!(track.sample(2), ("sunset", None));
        assert_eq!(track.sample(3), ("sunset", None));
        assert_eq!(track.sample(6), ("classic", None));
        assert_eq!(track.sample(7), ("classic", None));
        assert_eq!(track.sample(12), ("current", None));
        assert_eq!(
            track.sample(9),
            (
                "classic",
                Some((
                    "current",
                    Wipe {
                        mode: Mode::Diagonal,
                        elapsed: 2,
                        duration: 5
                    }
                ))
            )
        );
        for (frame, cue) in [
            (7, "classic"),
            (9, "current"),
            (12, "current"),
            (0, "sunset left 3"),
            (13, "sunset right 2"),
        ] {
            assert!(track.add(10, frame, 15, cue).is_err(), "{frame} {cue}");
        }
        for args in [
            "",
            "../x",
            "C:/test.png",
            "x.png",
            "classic up 2",
            "classic instant 1",
            "classic left",
            "classic diagonal 1",
            "classic right -1",
            "classic left 0",
            "current right 4294967295",
            "classic right 2 junk",
        ] {
            assert!(
                Track::default().add(1, 8, u32::MAX, args).is_err(),
                "{args}"
            );
        }
        Ok(())
    }

    #[test]
    fn every_revealed_pixel_matches_the_normalized_boundary() {
        for (w, h) in [(9, 5), (16, 9), (7, 12), (1, 1)] {
            let new = image::RgbaImage::from_pixel(w, h, image::Rgba([8, 7, 6, 5]));
            for mode in [Mode::Left, Mode::Right, Mode::Diagonal] {
                for elapsed in 0..=14 {
                    let mut old = image::RgbaImage::new(w, h);
                    Wipe {
                        mode,
                        elapsed,
                        duration: 14,
                    }
                    .apply(&mut old, &new);
                    for (x, y, p) in old.enumerate_pixels() {
                        let target = match mode {
                            Mode::Right => (2 * x + 1) * 14 < 2 * w * elapsed,
                            Mode::Left => (2 * (w - x) - 1) * 14 < 2 * w * elapsed,
                            Mode::Diagonal => {
                                ((2 * x + 1) * h + (2 * y + 1) * w) * 14 < 4 * w * h * elapsed
                            }
                            _ => unreachable!(),
                        };
                        assert_eq!(
                            p.0,
                            if target { [8, 7, 6, 5] } else { [0; 4] },
                            "{mode:?} {x} {y} {elapsed}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn only_the_host_binds_files_and_compiled_takes_keep_their_pixels() -> Result<()> {
        let text = format!("{STARTER}at 4 pack spring right 10\n");
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("named art.png");
        let mut library = Library::default();
        let error = Script::compile(&text, Look::Classic, &library)
            .err()
            .unwrap()
            .to_string();
        assert!(
            error.contains("line ") && error.contains("Bench") && error.contains("spring"),
            "{error}"
        );
        let mut painted = Look::Classic.terrain();
        painted.get_pixel_mut(0, 0).0 = [167, 47, 28, 255];
        painted.save(&path)?;
        for name in ["current", "classic", "bad name", "a/b"] {
            assert!(library.load(name, path.clone()).is_err());
        }
        library.load("spring", path.clone())?;
        let mut art = Art::default();
        Arc::make_mut(&mut art.mobs).get_pixel_mut(0, 1).0 = [23, 120, 84, 1];
        art.mob_cutouts = true;
        let film = Script::compile_with_art(&text, &art, &library)?;
        art.mob_cutouts = false;
        assert!(film.palettes["spring"].mob_cutouts);
        assert!(Arc::ptr_eq(&film.palettes["spring"].mobs, &art.mobs));
        Arc::make_mut(&mut art.mobs).get_pixel_mut(0, 1).0 = [7, 44, 225, 1];
        assert_eq!(film.palettes["spring"].mobs[(0, 1)].0, [23, 120, 84, 1]);
        Look::Classic.terrain().save(&path)?;
        library.load("spring", path)?;
        assert_eq!(film.palettes["spring"].look, Look::Classic);
        assert_eq!(film.palettes["spring"].terrain, painted);
        assert_ne!(film.palettes["spring"].terrain, library.files["spring"].1);
        Ok(())
    }
}
