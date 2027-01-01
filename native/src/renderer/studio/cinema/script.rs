//! One versioned text format for the editor, offline renderer and CPU checks.
use super::*;
use actors::{Mob, Projectile};
use expr::Expr;
use std::collections::{BTreeMap, BTreeSet};

use expr::Names;
use rustcraft_voxel::vehicles::VehicleView;
mod rides;

pub(super) struct Script {
    pub fps: u32,
    pub size: [u32; 2],
    pub samples: u32,
    pub shutter: f32,
    pub start: u32,
    pub length: u32,
    pub shots: Vec<Shot>,
    pub palettes: packs::Palettes,
}

pub(super) enum Binding {
    Scalar(Expr),
    SinCos(Expr),
}

pub(super) struct Shot {
    pub line: usize,
    pub packs: packs::Track,
    pub markers: BTreeMap<u32, (usize, String)>,
    pub name: String,
    pub begin: u32,
    pub length: u32,
    pub seed: u64,
    pub origin: IVec3,
    pub radius: i32,
    pub sets: Vec<Set>,
    pub vars: Vec<Binding>,
    pub camera: Track<7>,
    pub pov: Option<(usize, f32)>,
    pub clock: Track<1>,
    pub daylight: Track<1>,
    pub cast: Vec<Role>,
    roles: Names,
    pub events: BTreeMap<u32, Vec<(usize, Cue)>>,
    remesh: Option<u32>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Set {
    Breakwater,
    Loom,
    Ridge,
    Grove,
    Lot,
    Cottage,
    Interior,
    Bridge,
    Gate,
    Farm,
    Portal,
    Meadow(i32, i32),
    Tree(i32, i32, i32),
}

pub(super) enum Cue {
    Paint(IVec3, IVec3, Block),
    Break(IVec3, Block),
    Use(IVec3),
    Lid(IVec3, bool),
    Expect(IVec3, Block),
}

pub(super) enum Part {
    Player(&'static str),
    ActorView(Steps<Model>),
}

#[derive(Clone, Copy)]
pub(super) enum Model {
    Vehicle(VehicleKind),
    Creature(Mob),
    Drop(Stack),
    Projectile(Projectile),
    Dragon,
    Eye,
}

#[derive(Clone, Copy)]
pub(super) enum Prop {
    Held(Option<Stack>),
    Meal(Stack),
}

#[derive(Default)]
struct CueLines {
    model: Option<usize>,
    visible: Option<usize>,
    crouch: Option<usize>,
    bed: Option<usize>,
}

pub(super) struct Role {
    pub name: String,
    pub part: Part,
    pub pose: Track<5>,
    // A cue is active up to, but excluding, the next attachment change.
    rides: Steps<(usize, Option<(usize, usize)>)>,
    pub seats: Steps<rustcraft_voxel::vehicles::Seats>,
    gaze: Track<2>,
    gaze_keys: Vec<(u32, usize)>,
    poses: BTreeMap<u32, usize>,
    lines: BTreeMap<u32, CueLines>,
    pub visible: Steps<bool>,
    pub hearts: Steps<bool>,
    pub prop: Steps<Prop>,
    pub armor: Steps<[u16; 4]>,
    pub crouch: Steps<bool>,
    pub swing: Steps<Option<Expr>>,
    pub bed: Steps<Option<(IVec3, IVec3)>>,
}

pub(super) struct Steps<T>(BTreeMap<u32, T>);

impl<T> Steps<T> {
    fn add(&mut self, frame: u32, value: T) -> Result<()> {
        ensure!(
            self.0.insert(frame, value).is_none(),
            "duplicate cue at frame {frame}"
        );
        Ok(())
    }
    pub fn at(&self, frame: u32) -> Option<(u32, &T)> {
        self.0.range(..=frame).next_back().map(|(&n, v)| (n, v))
    }
}

enum Curve {
    Cut,
    Linear,
    Smooth,
}

pub(super) struct Track<const N: usize>(Vec<(u32, Curve, [Expr; N])>);

impl<const N: usize> Track<N> {
    fn add(&mut self, frame: u32, line: usize, args: &str, vars: &Names) -> Result<()> {
        let (first, rest) = word(args);
        let (curve, args) = match first {
            "linear" => (Curve::Linear, rest),
            "smooth" => (Curve::Smooth, rest),
            "cut" => (Curve::Cut, rest),
            _ => (Curve::Cut, args),
        };
        ensure!(
            self.0.last().map_or(frame == 0, |k| k.0 < frame),
            "start the track at 0 and add keyframes in increasing order"
        );
        self.0.push((frame, curve, expr::parse(line, args, vars)?));
        Ok(())
    }

    pub fn sample(&self, frame: u32, vars: &[f32]) -> Result<[f32; N]> {
        let t = vars[0];
        // Compare integer keys before conversion. Adjacent frames need to
        // select distinct cuts even after f32 loses unit precision.
        let i = self.0.partition_point(|(at, ..)| *at <= frame);
        let (at, _, value) = &self.0[i - 1];
        let mut out = [0.; N];
        for (x, e) in out.iter_mut().zip(value) {
            *x = e.eval(vars)?;
        }
        if let Some((end, curve, next)) = self.0.get(i) {
            let elapsed = if frame < (1 << 24) {
                t - *at as f32
            } else {
                (frame - *at) as f32
            };
            let u = elapsed / (end - at) as f32;
            let a = match curve {
                Curve::Cut => return Ok(out),
                Curve::Linear => u,
                Curve::Smooth => expr::ease(u),
            };
            for (x, e) in out.iter_mut().zip(next) {
                *x += (e.eval(vars)? - *x) * a;
            }
        }
        Ok(out)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

fn word(text: &str) -> (&str, &str) {
    text.split_once(char::is_whitespace)
        .map_or((text, ""), |(head, rest)| (head, rest.trim_start()))
}

fn fields<const N: usize>(text: &str) -> Result<[&str; N]> {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| anyhow::anyhow!("expected {N} arguments, got '{text}'"))
}

pub(super) fn identifier(s: &str) -> Result<()> {
    ensure!(
        s.starts_with(|c: char| c.is_ascii_alphabetic())
            && s.len() <= 48
            && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
        "use a name starting with a letter, followed by letters, numbers or underscores"
    );
    Ok(())
}

fn switch(s: &str) -> Result<bool> {
    match s {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => bail!("expected on or off"),
    }
}

fn block(s: &str) -> Result<Block> {
    static BLOCKS: std::sync::OnceLock<BTreeMap<String, Block>> = std::sync::OnceLock::new();
    let names = BLOCKS.get_or_init(|| {
        Block::ALL
            .iter()
            .copied()
            .map(|b| (format!("{b:?}"), b))
            .collect()
    });
    catalog::state_query(s)
        .or_else(|| names.get(s).copied())
        .with_context(|| format!("unknown block '{s}', use a block name or #state"))
}

fn stack(s: &str) -> Result<Stack> {
    static ITEMS: std::sync::OnceLock<BTreeMap<String, Stack>> = std::sync::OnceLock::new();
    let items = ITEMS.get_or_init(|| {
        catalog::items()
            .into_iter()
            .map(|e| (e.key, e.stack))
            .collect()
    });
    let key = if s.contains(':') {
        s.to_owned()
    } else {
        format!("{s}:0")
    };
    items
        .get(&key)
        .copied()
        .with_context(|| format!("unknown Studio stack '{s}'"))
}

fn model(cmd: &str, spec: &str) -> Result<Model> {
    Ok(match cmd {
        "vehicle" => Model::Vehicle(
            VehicleKind::from_item(stack(spec)?.id)
                .context("expected a placed boat, raft or minecart stack")?,
        ),
        "drop" => Model::Drop(stack(spec)?),
        "mob" if spec == "Dragon" => Model::Dragon,
        "projectile" if spec == "Eye" => Model::Eye,
        "mob" | "young" => Model::Creature(Mob::parse(spec, cmd == "young")?),
        "projectile" => Model::Projectile(
            Projectile::parse(spec)
                .with_context(|| format!("unknown projectile '{spec}'. See actors list"))?,
        ),
        _ => bail!("choose mob, young, projectile or drop"),
    })
}

fn point(x: &str, y: &str, z: &str) -> Result<IVec3> {
    Ok(IVec3::new(x.parse()?, y.parse()?, z.parse()?))
}

impl Script {
    pub fn read(path: &Path) -> Result<String> {
        let file = fs::File::open(path).with_context(|| format!("open {}", path.display()))?;
        capacity::read(&file)
    }

    pub fn parse(text: &str) -> Result<Self> {
        let mut budget = capacity::ParserBudget::new(text.len())?;
        let mut film = Self {
            fps: 30,
            size: [1280, 720],
            samples: 1,
            shutter: 0.,
            start: 0,
            length: 0,
            shots: vec![],
            palettes: Default::default(),
        };
        let mut headers = BTreeSet::new();
        let mut vars = Names::new();
        let mut shots = BTreeSet::new();
        for (i, raw) in text.lines().enumerate() {
            let line = i + 1;
            let text = raw.split("//").next().unwrap().trim();
            if text.is_empty() {
                continue;
            }
            let (cmd, args) = word(text);
            let result = (|| -> Result<()> {
                budget.charge(cmd, text.len())?;
                if cmd == "shot" {
                    ensure!(headers.contains("film"), "start with 'film 1'");
                    let [name, len] = fields(args)?;
                    identifier(name)?;
                    ensure!(shots.insert(name), "duplicate shot '{name}'");
                    let length: u32 = len.parse()?;
                    ensure!(length > 0, "use a positive shot duration");
                    let end = film
                        .length
                        .checked_add(length)
                        .context("film exceeds the 32-bit frame index (4,294,967,295 frames)")?;
                    vars = expr::BUILTINS
                        .iter()
                        .enumerate()
                        .map(|(i, name)| (name.to_string(), i))
                        .collect();
                    film.shots.push(Shot {
                        line,
                        packs: Default::default(),
                        markers: BTreeMap::new(),
                        name: name.into(),
                        begin: film.length,
                        length,
                        seed: 0,
                        origin: IVec3::ZERO,
                        radius: 0,
                        sets: vec![],
                        vars: vec![],
                        camera: Track(vec![]),
                        pov: None,
                        clock: Track(vec![]),
                        daylight: Track(vec![]),
                        cast: vec![],
                        roles: Names::new(),
                        events: BTreeMap::new(),
                        remesh: None,
                    });
                    film.length = end;
                } else if let Some(shot) = film.shots.last_mut() {
                    shot.parse_line(line, cmd, args, &mut vars)?;
                } else {
                    ensure!(!headers.is_empty() || cmd == "film", "start with 'film 1'");
                    ensure!(headers.insert(cmd), "duplicate header '{cmd}'");
                    match cmd {
                        "film" => ensure!(args == "1", "expected film version 1"),
                        "size" => {
                            let [w, h] = fields(args)?;
                            film.size = [w.parse()?, h.parse()?];
                        }
                        "fps" => {
                            film.fps = args.parse()?;
                            ensure!(
                                (1..=i32::MAX as u32).contains(&film.fps),
                                "fps must fit a positive encoder time base"
                            );
                        }
                        "shutter" => {
                            let [count, fraction] = fields(args)?;
                            film.samples = count.parse()?;
                            film.shutter = fraction.parse()?;
                            ensure!(
                                film.samples > 0 && (0.0..=1.).contains(&film.shutter),
                                "use a positive shutter sample count and a fraction between 0 and 1"
                            );
                        }
                        "start" => film.start = args.parse()?,
                        _ => bail!("unknown film header '{cmd}'"),
                    }
                }
                Ok(())
            })();
            result.map_err(|e| anyhow::anyhow!("line {line} ({cmd}): {e:#}"))?;
        }
        capacity::image(film.size, film.samples)?;
        ensure!(!film.shots.is_empty(), "add at least one shot");
        ensure!(film.start < film.length, "start must be within the film");
        for s in &mut film.shots {
            s.check_rides()
                .with_context(|| format!("shot '{}'", s.name))?;
            ensure!(s.radius > 0, "{} needs a world", s.name);
            ensure!(
                !s.camera.is_empty() || s.pov.is_some(),
                "{} needs a camera or pov",
                s.name
            );
            for role in &s.cast {
                ensure!(
                    !role.pose.is_empty() || role.ride(0).is_some(),
                    "{}: missing pose for {}",
                    s.name,
                    role.name
                );
            }
        }
        Ok(film)
    }

    pub fn number(&self, shot: &Shot, frame: u32) -> u32 {
        let pos = shot.begin + frame;
        if pos >= self.start {
            pos - self.start
        } else {
            self.length - (self.start - pos)
        }
    }

    pub fn locate(&self, number: u32) -> (usize, u32) {
        let pos = ((u64::from(number) + u64::from(self.start)) % u64::from(self.length)) as u32;
        let i = self.shots.partition_point(|s| s.begin <= pos) - 1;
        (i, pos - self.shots[i].begin)
    }
}

impl Shot {
    fn role(&self, name: &str) -> Result<usize> {
        self.roles
            .get(name)
            .copied()
            .with_context(|| format!("unknown actor '{name}'"))
    }

    fn check(&self, p: IVec3) -> Result<()> {
        ensure!(
            p.y.unsigned_abs() <= 256
                && p.x.unsigned_abs().max(p.z.unsigned_abs()) <= self.radius as u32 * WIDTH as u32
                && (0..HEIGHT as i32).contains(&(self.origin.y + p.y)),
            "cell {p:?} is outside the stage"
        );
        Ok(())
    }

    fn parse_line(&mut self, line: usize, cmd: &str, args: &str, vars: &mut Names) -> Result<()> {
        if cmd == "world" {
            return self.world(args);
        }
        ensure!(
            self.radius != 0,
            "declare world SEED X Y Z [RADIUS] after shot"
        );
        match cmd {
            "let" => self.bind(args, line, vars),
            "stage" => self.stage(args),
            "remesh" => {
                ensure!(self.remesh.is_none(), "duplicate remesh");
                let interval = args.parse()?;
                ensure!(interval > 0, "remesh needs a positive frame interval");
                self.remesh = Some(interval);
                Ok(())
            }
            "vehicle" | "player" | "mob" | "young" | "drop" | "projectile" => {
                self.add_actor(cmd, args)
            }
            "pov" => self.attach_camera(args),
            _ => self.cue(line, cmd, args, vars),
        }
    }

    pub fn remesh(&self) -> u32 {
        self.remesh.unwrap_or(1)
    }

    fn world(&mut self, args: &str) -> Result<()> {
        ensure!(self.radius == 0, "duplicate world");
        let args = args.split_whitespace().collect::<Vec<_>>();
        ensure!(matches!(args.len(), 4 | 5), "world SEED X Y Z [RADIUS]");
        self.seed = args[0].parse()?;
        self.origin = point(args[1], args[2], args[3])?;
        ensure!(
            self.origin
                .x
                .unsigned_abs()
                .max(self.origin.z.unsigned_abs())
                <= 1_000_000
                && (0..HEIGHT as i32).contains(&self.origin.y),
            "world origin out of bounds"
        );
        self.radius = args.get(4).unwrap_or(&"6").parse()?;
        capacity::stage(self.radius)
    }

    fn bind(&mut self, args: &str, line: usize, vars: &mut Names) -> Result<()> {
        let (name, rhs) = args.split_once('=').context("let NAME = expression")?;
        let (names, binding) = if let Some(angle) = rhs
            .trim()
            .strip_prefix("sincos(")
            .and_then(|s| s.strip_suffix(')'))
        {
            let (s, c) = name
                .split_once(',')
                .context("let sine, cosine = sincos(angle)")?;
            let [value] = expr::parse(line, angle, vars)?;
            (vec![s.trim(), c.trim()], Binding::SinCos(value))
        } else {
            let [value] = expr::parse(line, rhs, vars)?;
            (vec![name.trim()], Binding::Scalar(value))
        };
        for name in names {
            identifier(name)?;
            ensure!(
                vars.insert(name.into(), vars.len()).is_none(),
                "name already in use: {name}"
            );
        }
        self.vars.push(binding);
        Ok(())
    }

    pub fn live_circuit(&self) -> bool {
        matches!(self.sets.last(), Some(Set::Breakwater | Set::Loom))
    }

    fn stage(&mut self, args: &str) -> Result<()> {
        ensure!(
            !self.live_circuit(),
            "build the live circuit after other stages"
        );
        let (name, params) = word(args);
        let set = match name {
            "breakwater" | "loom" => {
                ensure!(params.is_empty(), "unexpected circuit stage arguments");
                self.check(IVec3::new(31, -10, 18))?;
                self.check(IVec3::new(0, 20, 0))?;
                if name == "breakwater" {
                    Set::Breakwater
                } else {
                    Set::Loom
                }
            }
            "meadow" => {
                let [x, z] = fields(params)?;
                let (x, z): (i32, i32) = (x.parse()?, z.parse()?);
                ensure!(x > 0 && z > 0, "use positive meadow half-sizes");
                self.check(IVec3::new(x, -10, z))?;
                self.check(IVec3::new(x, 20, z))?;
                Set::Meadow(x, z)
            }
            "tree" => {
                let [x, z, h] = fields(params)?;
                let (x, z, h): (i32, i32, i32) = (x.parse()?, z.parse()?, h.parse()?);
                ensure!(
                    (3..HEIGHT as i32).contains(&h),
                    "tree must be at least 3 blocks tall and fit the world"
                );
                self.check(IVec3::new(x, h + 1, z))?;
                self.check(IVec3::new(x.abs() + 2, h + 1, z.abs() + 2))?;
                Set::Tree(x, z, h)
            }
            _ => {
                ensure!(params.is_empty(), "unexpected stage arguments");
                self.check(IVec3::new(if name == "bridge" { 35 } else { 22 }, -22, 22))?;
                self.check(IVec3::new(0, 20, 0))?;
                match name {
                    "ridge" => Set::Ridge,
                    "grove" => Set::Grove,
                    "lot" => Set::Lot,
                    "cottage" => Set::Cottage,
                    "interior" => Set::Interior,
                    "bridge" => Set::Bridge,
                    "gate" => Set::Gate,
                    "farm" => Set::Farm,
                    "portal" => Set::Portal,
                    _ => bail!("unknown stage '{name}'"),
                }
            }
        };
        self.sets.push(set);
        Ok(())
    }

    fn add_actor(&mut self, cmd: &str, args: &str) -> Result<()> {
        let (name, kind) = word(args);
        identifier(name)?;
        ensure!(
            self.roles.insert(name.into(), self.cast.len()).is_none(),
            "duplicate actor '{name}'"
        );
        let part = if cmd == "player" {
            Part::Player(match kind {
                "coast" => "coast",
                "keeper" => "",
                "grove" => "grove",
                _ => bail!("choose coast, keeper or grove"),
            })
        } else {
            Part::ActorView(Steps(BTreeMap::from([(0, model(cmd, kind)?)])))
        };
        self.cast.push(Role {
            name: name.into(),
            part,
            pose: Track(vec![]),
            rides: Steps(BTreeMap::new()),
            seats: Steps(BTreeMap::new()),
            gaze: Track(vec![]),
            gaze_keys: vec![],
            poses: BTreeMap::new(),
            lines: BTreeMap::new(),
            visible: Steps(BTreeMap::new()),
            hearts: Steps(BTreeMap::new()),
            prop: Steps(BTreeMap::new()),
            armor: Steps(BTreeMap::new()),
            crouch: Steps(BTreeMap::new()),
            swing: Steps(BTreeMap::new()),
            bed: Steps(BTreeMap::new()),
        });
        Ok(())
    }

    fn attach_camera(&mut self, args: &str) -> Result<()> {
        ensure!(
            self.camera.is_empty() && self.pov.is_none(),
            "choose a camera or a single pov"
        );
        let (name, fov) = word(args);
        let index = self.role(name)?;
        ensure!(
            matches!(self.cast[index].part, Part::Player(_)),
            "pov requires a player"
        );
        let fov = if fov.is_empty() { 70. } else { fov.parse()? };
        check_fov(fov)?;
        self.pov = Some((index, fov));
        Ok(())
    }

    fn cue(&mut self, line: usize, cmd: &str, args: &str, vars: &Names) -> Result<()> {
        let timed = cmd == "at";
        let (frame, cmd, args) = if timed {
            let (n, rest) = word(args);
            let (key, params) = word(rest);
            (n.parse::<u32>().context("at FRAME command")?, key, params)
        } else {
            (0, cmd, args)
        };
        ensure!(
            frame < self.length
                || (frame == self.length
                    && matches!(cmd, "camera" | "pose" | "gaze" | "clock" | "daylight")),
            "frame {frame} outside shot '{}'",
            self.name
        );
        if timed && frame < self.length {
            let marker = self
                .markers
                .entry(frame)
                .or_insert_with(|| (line, String::new()));
            if !marker.1.is_empty() {
                marker.1.push_str(" · ");
            }
            marker.1.push_str(cmd);
        }
        match cmd {
            "camera" => {
                ensure!(self.pov.is_none(), "choose either camera or pov");
                self.camera.add(frame, line, args, vars)?;
            }
            "board" | "leave" | "gaze" => self
                .ride_cue(line, frame, cmd, args, vars)
                .with_context(|| format!("shot '{}' frame {frame}", self.name))?,
            "pack" => self.packs.add(line, frame, self.length, args)?,
            "clock" => self.clock.add(frame, line, args, vars)?,
            "daylight" => self.daylight.add(frame, line, args, vars)?,
            "recast" => {
                let (name, rest) = word(args);
                let (kind, spec) = word(rest);
                let i = self.role(name)?;
                self.cast[i].lines.entry(frame).or_default().model = Some(line);
                let Part::ActorView(track) = &mut self.cast[i].part else {
                    bail!("recast needs a creature, projectile or drop")
                };
                let new = model(kind, spec)?;
                ensure!(
                    matches!(new, Model::Vehicle(_))
                        == matches!(track.at(0).unwrap().1, Model::Vehicle(_)),
                    "recast cannot switch between a vehicle and another actor"
                );
                track.add(frame, new)?;
            }
            "pose" | "show" | "hearts" | "hold" | "wear" | "meal" | "crouch" | "swing"
            | "sleep" | "wake" => self
                .actor_cue(line, frame, cmd, args, vars)
                .with_context(|| format!("shot '{}' frame {frame}", self.name))?,
            "build" => self.build(line, frame, args)?,
            "place" | "break" | "expect" | "use" | "lid" | "fill" => {
                self.edit(line, frame, cmd, args)?
            }
            _ => bail!("unknown command '{cmd}'"),
        }
        Ok(())
    }

    fn actor_cue(
        &mut self,
        line: usize,
        frame: u32,
        cmd: &str,
        args: &str,
        vars: &Names,
    ) -> Result<()> {
        let (name, params) = word(args);
        let i = self.role(name)?;
        if matches!(cmd, "show" | "crouch" | "sleep" | "wake") {
            let lines = self.cast[i].lines.entry(frame).or_default();
            match cmd {
                "show" => lines.visible = Some(line),
                "crouch" => lines.crouch = Some(line),
                _ => lines.bed = Some(line),
            }
        }
        let player = matches!(self.cast[i].part, Part::Player(_));
        ensure!(
            player || matches!(cmd, "pose" | "show" | "hearts"),
            "'{cmd}' requires a player"
        );
        match cmd {
            "pose" => {
                let params = if player || self.cast[i].vehicle(frame).is_some() {
                    params.into()
                } else {
                    format!("{params},0,0")
                };
                let role = &mut self.cast[i];
                if frame > 0 && role.pose.is_empty() && role.ride(0).is_some() {
                    role.pose.add(0, line, "0,0,0,0,0", vars)?;
                }
                role.poses.insert(frame, line);
                role.pose.add(frame, line, &params, vars)?;
            }
            "show" => self.cast[i].visible.add(frame, switch(params)?)?,
            "hearts" => {
                ensure!(!player, "hearts need an adult creature");
                self.cast[i].hearts.add(frame, switch(params)?)?;
            }
            "wear" => {
                let mut armor = [0; 4];
                ensure!(
                    !params.is_empty(),
                    "wear PLAYER ITEM ... or wear PLAYER none"
                );
                if params != "none" {
                    for key in params.split_whitespace() {
                        let id = stack(key)?.id;
                        let slot = rustcraft_survival::equipment(id)
                            .armor_slot()
                            .with_context(|| format!("{key} is not armor"))?;
                        let value = &mut armor[usize::from(slot)];
                        ensure!(*value == 0, "two items occupy the same armor slot");
                        *value = id;
                    }
                }
                self.cast[i].armor.add(frame, armor)?;
            }
            "hold" => {
                let held = if params == "none" {
                    None
                } else {
                    Some(stack(params)?)
                };
                self.cast[i].prop.add(frame, Prop::Held(held))?;
            }
            "meal" => {
                let s = stack(params)?;
                ensure!(
                    consumable_stack(s),
                    "meal needs food, milk or a drinkable bottle"
                );
                self.cast[i].prop.add(frame, Prop::Meal(s))?;
            }
            "crouch" => self.cast[i].crouch.add(frame, switch(params)?)?,
            "swing" => {
                let phase = if params.is_empty() {
                    None
                } else {
                    let [value] = expr::parse(line, params, vars)?;
                    Some(value)
                };
                self.cast[i].swing.add(frame, phase)?;
            }
            "sleep" => {
                let [x, y, z, a, b, c] = fields(params)?;
                let head = point(x, y, z)?;
                let foot = point(a, b, c)?;
                self.check(head)?;
                self.check(foot)?;
                ensure!(
                    head.y == foot.y && (head - foot).length_squared() == 1,
                    "bed cells must be horizontal neighbors"
                );
                self.cast[i].bed.add(frame, Some((head, foot)))?;
            }
            "wake" => {
                ensure!(params.is_empty(), "wake NAME");
                self.cast[i].bed.add(frame, None)?;
            }
            _ => unreachable!(),
        }
        Ok(())
    }

    fn build(&mut self, line: usize, frame: u32, args: &str) -> Result<()> {
        let [name, span] = fields(args)?;
        let span: u32 = span.parse()?;
        ensure!(
            name == "cottage" && (1..=self.length - frame).contains(&span),
            "build cottage FRAMES must fit within shot"
        );
        self.check(IVec3::new(13, -1, 7))?;
        self.check(IVec3::new(0, 9, 0))?;
        sets::cottage(|at, x, y, z, b| {
            let p = IVec3::new(x, y, z);
            let n = frame + (at as u64 * u64::from(span) / 180) as u32;
            self.events
                .entry(n)
                .or_default()
                .push((line, Cue::Paint(p, p, b)));
        });
        Ok(())
    }

    fn edit(&mut self, line: usize, frame: u32, cmd: &str, args: &str) -> Result<()> {
        let cue = match cmd {
            "fill" => {
                let [x, y, z, a, b, c, kind] = fields(args)?;
                let lo = point(x, y, z)?;
                let hi = point(a, b, c)?;
                self.check(lo)?;
                self.check(hi)?;
                ensure!(
                    lo.cmple(hi).all(),
                    "fill needs minimum then maximum coordinates"
                );
                Cue::Paint(lo, hi, block(kind)?)
            }
            "lid" => {
                let [x, y, z, action] = fields(args)?;
                let p = point(x, y, z)?;
                self.check(p)?;
                ensure!(matches!(action, "open" | "close"), "lid X Y Z open|close");
                Cue::Lid(p, action == "open")
            }
            "use" => {
                let [x, y, z] = fields(args)?;
                let p = point(x, y, z)?;
                self.check(p)?;
                Cue::Use(p)
            }
            _ => {
                let [x, y, z, kind] = fields(args)?;
                let p = point(x, y, z)?;
                self.check(p)?;
                let b = block(kind)?;
                match cmd {
                    "break" => {
                        ensure!(b != Block::Air, "cannot break Air");
                        Cue::Break(p, b)
                    }
                    "expect" => Cue::Expect(p, b),
                    _ => Cue::Paint(p, p, b),
                }
            }
        };
        self.events.entry(frame).or_default().push((line, cue));
        Ok(())
    }
}
