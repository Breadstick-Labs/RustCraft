//! Fixed camera and exercise frames shared by the window and clean PNG export.
use super::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub(super) const SIZE: [u32; 2] = [1024, 768];
pub(super) const FRAMES: u32 = 80;

// Parallel projection exposes the dimensions of the far side without
// foreshortening. The fifth view keeps a 2:1 diamond on the ground.
const ISO: [f32; 2] = [PI + PI / 4., PI / 6.];

pub(super) fn angles(actor: Actor) -> [(&'static str, [f32; 2]); 5] {
    // A higher, straighter view lets the dragon's far wing clear the shoulder.
    let angle = match actor {
        Actor::Dragon => [PI - 0.44, 0.50],
        Actor::Mob(Mob::Fish(rustcraft_survival::fish::Fish::Pufferfish(_))) => [PI + 0.64, 0.34],
        // Show the markings down one flank and leave room for the tail.
        Actor::Mob(Mob::Fish(_)) => [PI + 1.1, 0.34],
        _ => [PI - 0.70, 0.22],
    };
    [
        ("Angle", angle),
        ("Front", [PI, 0.]),
        ("Side", [FRAC_PI_2, 0.]),
        ("Back", [0., 0.]),
        ("Iso", ISO),
    ]
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::renderer::studio) struct Display {
    pub(super) actor: Actor,
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub parallel: bool,
    pub frame: u32,
    pub walk: bool,
    pub shoot: bool,
    pub swim: bool,
    pub hover: bool,
    pub curing: bool,
    pub gear: rustcraft_survival::life::horses::Tack,
    pub field: bool,
    pub night: bool,
}

impl Display {
    pub(super) fn new(actor: Actor) -> Self {
        let [yaw, pitch] = angles(actor)[0].1;
        Self {
            actor,
            yaw,
            pitch,
            zoom: 0.,
            parallel: false,
            frame: 0,
            walk: false,
            shoot: false,
            swim: false,
            hover: false,
            curing: false,
            gear: Default::default(),
            field: false,
            night: false,
        }
    }

    pub fn parse(key: &str, options: &[OsString]) -> Result<Self> {
        let mut display = Self::new(Actor::parse(key)?);
        let mut young = false;
        let mut tint = None;
        let mut appearance = String::new();
        let mut angle = false;
        let mut frame = false;
        let mut opts = options.iter().map(|s| s.to_str().unwrap_or(""));
        while let Some(opt) = opts.next() {
            match opt {
                "young" if !young => young = true,
                "shorn" => appearance.push_str(" shorn"),
                "open" | "floor" | "ceiling" | "north" | "south" | "west" | "east"
                    if display.actor.name() == "Shulker" =>
                {
                    appearance.push_str(&format!(" {opt}"))
                }
                "nectar" | "angry" | "spent" if display.actor.bee() => {
                    appearance.push_str(&format!(" {opt}"))
                }
                "hover" if !display.hover && display.actor.hovers() => display.hover = true,
                "dim" | "ink" if display.actor.glow_squid() => {
                    appearance.push_str(&format!(" {opt}"))
                }
                "size" | "puff" | "preset" | "pattern" | "base" | "accent"
                    if matches!(display.actor, Actor::Mob(Mob::Fish(_))) =>
                {
                    let value = opts
                        .next()
                        .filter(|s| s.split_whitespace().count() == 1)
                        .context("Choose a value from actors list")?;
                    appearance.push_str(&format!(" {opt} {value}"));
                }
                "saddle" if display.actor.name() == "Horse" && display.gear.saddle.is_none() => {
                    display.gear.saddle = Some(rustcraft_survival::Stack::one(329));
                }
                "armor" if display.actor.name() == "Horse" && display.gear.armor.is_none() => {
                    display.gear.armor = Some(horse::plate(
                        opts.next().context("choose a horse armor material")?,
                    )?);
                }
                "tint" if display.actor.name() == "Horse" && tint.is_none() => {
                    let value = opts
                        .next()
                        .filter(|s| s.len() == 6 && s.bytes().all(|c| c.is_ascii_hexdigit()))
                        .context("use six RGB hex digits")?;
                    tint = Some(u64::from_str_radix(value, 16)? + 1);
                }
                "coat" | "marking" if display.actor.name() == "Horse" => {
                    let value = opts
                        .next()
                        .filter(|s| s.split_whitespace().count() == 1)
                        .context("choose a horse coat or marking from actors list")?;
                    appearance.push_str(&format!(" {opt} {value}"));
                }
                "biome" | "job" => {
                    let value = opts
                        .next()
                        .filter(|v| v.split_whitespace().count() == 1)
                        .context("choose a Villager biome or job from actors list")?;
                    appearance.push_str(&format!(" {opt} {value}"));
                }
                "dye" => {
                    let n = opts
                        .next()
                        .and_then(|s| s.parse::<u8>().ok())
                        .context("dye needs a wool color from 0 to 15")?;
                    appearance.push_str(&format!(" dye {n}"));
                }
                "iso" if !angle => {
                    [display.yaw, display.pitch] = ISO;
                    display.parallel = true;
                    angle = true;
                }
                "front" | "side" | "back" if !angle => {
                    display.yaw = match opt {
                        "front" => PI,
                        "side" => FRAC_PI_2,
                        _ => 0.,
                    };
                    display.pitch = 0.;
                    angle = true;
                }
                "field" if !display.field => display.field = true,
                "night" if !display.night => display.night = true,
                "swim" if !display.swim => display.swim = true,
                "walk" if !display.walk && !display.shoot => display.walk = true,
                "shoot" if !display.shoot && !display.walk && display.actor.archer() => {
                    display.shoot = true
                }
                "curing" if !display.curing && display.actor.infected() => display.curing = true,
                "frame" if !frame => {
                    display.frame = opts
                        .next()
                        .and_then(|s| s.parse().ok())
                        .filter(|&n| n < FRAMES)
                        .context("choose a frame from 0 to 79")?;
                    frame = true;
                }
                _ => bail!("Unknown, duplicate or unsupported actor preview option '{opt}'"),
            }
        }
        if young || !appearance.is_empty() {
            let Actor::Mob(mob) = display.actor else {
                bail!("Age and appearance options are unavailable for this model")
            };
            display.actor = Actor::Mob(Mob::parse(&format!("{}{appearance}", mob.name()), young)?);
        }
        // Age can appear after the motion option. Check the resolved body.
        ensure!(
            !display.shoot || display.actor.archer(),
            "This form cannot shoot"
        );
        ensure!(
            !display.swim || display.actor.swims(),
            "This form cannot swim"
        );
        ensure!(
            !display.walk || display.actor.walks(),
            "This form cannot walk"
        );
        if let Some(meta) = tint {
            display
                .gear
                .armor
                .as_mut()
                .filter(|s| s.id == 512)
                .context("tint requires leather horse armor")?
                .meta = meta;
        }
        ensure!(
            !young || display.gear == Default::default(),
            "Foals cannot wear a saddle or armor"
        );
        Ok(display)
    }

    pub fn preset(&mut self, angle: [f32; 2]) {
        [self.yaw, self.pitch] = angle;
        self.parallel = angle == ISO;
        self.zoom = 0.;
        if !self.fixed_angle() {
            self.frame = 0;
        }
    }

    pub fn fixed_angle(self) -> bool {
        self.shoot
            || self.walk
            || self.swim
            || self.hover
            || self.curing
            || self.actor == Actor::Dragon
    }

    // Preview ticks feed the same instance phase as gameplay. A static
    // turntable keeps the bee still while the camera moves around it.
    pub(super) fn pose_tick(self, now: u64) -> u64 {
        if self.shoot
            || self.actor.swims()
            || self.hover
            || self.actor == Actor::Projectile(Projectile::ShulkerBullet)
        {
            now.wrapping_add(u64::from(self.frame))
        } else {
            now
        }
    }

    pub(super) fn frames(self) -> u32 {
        if self.shoot && self.actor.name() == "Bogged" {
            70
        } else {
            FRAMES
        }
    }

    // One Bogged release or two regular releases at Hard cadence.
    // Sweep across the target and change
    // elevation. Scrubbing always samples the same pose and projectile.
    pub(super) fn archery(self, life: &mut Life, origin: Vec3) {
        use rustcraft_survival::life::{BOW_DRAW_TICKS, MobSignal::*};
        let period = if self.actor.name() == "Bogged" {
            70
        } else {
            40
        };
        let cycle = (self.frame % period) as u8;
        let signal = match cycle {
            t if (30 - BOW_DRAW_TICKS..30).contains(&t) => Draw(t - (30 - BOW_DRAW_TICKS)),
            30..=37 => Strike(cycle - 30),
            _ => Rest,
        };
        let phase = (self.frame % self.frames()) as f32 * TAU / self.frames() as f32;
        let yaw = 0.35 * phase.cos();
        let pitch = 0.23 * phase.sin();
        life.entities[0] = life.entities[0]
            .clone()
            .with_mob_pose(signal, yaw, pitch, false);
        if let Strike(age @ 0..=1) = signal {
            // The actor keeps tracking. Both samples use the release angle.
            let release = (self.frame - u32::from(age)) % self.frames();
            let phase = release as f32 * TAU / self.frames() as f32;
            let velocity = Quat::from_rotation_y(-0.35 * phase.cos())
                * Quat::from_rotation_x(0.23 * phase.sin())
                * Vec3::NEG_Z
                * 1.6;
            life.entity(
                (origin + Vec3::Y * 1.64).to_array(),
                Projectile::SkeletonArrow.body(velocity.to_array()),
                1,
            );
            if age == 1 {
                life.entities.last_mut().unwrap().stage_bow_step();
            }
        }
    }

    fn orbit(self) -> f32 {
        self.yaw
            + if self.fixed_angle() {
                0.
            } else {
                TAU * self.frame as f32 / FRAMES as f32
            }
    }

    // Frame the actual mesh, including appendages below the origin and special
    // layers. Use a fixed bounding sphere so rotation never pumps the zoom.
    pub fn stage(self, stage: &mut Stage) -> Model {
        let seed = stage.world.seed();
        let (mut life, mut view) = self.actor.at_origin(seed, self.frame);
        life.time = if self.night { 18000 } else { 6000 };
        let mut mesh = vec![];
        let ornate = stage.gpu.actors.ornate;
        let mut horses = rustcraft_survival::life::horses::HorseView::default();
        let mut fish = rustcraft_survival::life::schools::FishView::default();
        if let Actor::Mob(Mob::Fish(rustcraft_survival::fish::Fish::Tropical(t))) = self.actor {
            fish.patterns.push((life.entities[0].id, t.pattern));
        }
        if let Some(entity) = life.entities.first() {
            if let Actor::Mob(Mob::Fish(animal)) = self.actor {
                crate::avatars::CreatureModel::Fish(animal)
                    .append_with_style(&mut mesh, entity.at, ornate);
            } else {
                crate::avatars::append_entity(&mut mesh, entity, ornate);
            }
            if self.actor.name() == "Horse" {
                let look = rustcraft_survival::life::horses::Appearance {
                    id: entity.id,
                    tame: self.gear != Default::default(),
                    tack: self.gear,
                    max_health: 30,
                    charge: 0,
                    grazing: false,
                    airborne: false,
                    rider: None,
                };
                for layer in crate::avatars::CreatureModel::tack(&look) {
                    layer.append_with_style(&mut mesh, entity.at, ornate);
                }
                horses.animals.push(look);
            }
        } else {
            crate::ending::mesh_with_style(&mut mesh, &view, seed, ornate);
        }
        let bounds = |mesh: &[crate::terrain::Vertex]| {
            mesh.iter().fold(
                (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
                |(low, high), vertex| {
                    let pos = Vec3::from(vertex.pos);
                    (low.min(pos), high.max(pos))
                },
            )
        };
        let (mut lo, mut hi) = bounds(&mesh);
        let size = hi - lo;
        let lift = |lo: Vec3| match self.actor {
            Actor::Projectile(_) | Actor::Eye => 1.35,
            Actor::Dragon => 3.,
            _ if self.actor.hovers() => 0.55,
            Actor::Mob(_) => (-lo.y).max(0.),
        };
        let origin = FEET + Vec3::Y * lift(lo);
        // Keep the adult framing when changing size or removing wool. Fitting
        // the child separately would enlarge it until it looked like the adult.
        if let Actor::Mob(Mob::Creature {
            kind,
            young,
            fleece,
        }) = self.actor
            && (young || kind == Creature::Sheep && fleece & 16 != 0)
        {
            let mut adult = life.entities[0].clone();
            adult.body = Body::Creature(kind);
            adult.fleece = u8::from(self.actor.infected());
            mesh.clear();
            crate::avatars::append_entity(&mut mesh, &adult, ornate);
            (lo, hi) = bounds(&mesh);
        }
        // Keep size and inflation visible instead of refitting each form.
        if let Actor::Mob(Mob::Fish(animal)) = self.actor {
            use rustcraft_survival::fish::{Fish, Puff, Size};
            let largest = match animal {
                Fish::Salmon(_) => Fish::Salmon(Size::Large),
                Fish::Pufferfish(_) => Fish::Pufferfish(Puff::Full),
                _ => animal,
            };
            if largest != animal {
                mesh.clear();
                crate::avatars::CreatureModel::Fish(largest)
                    .append_with_style(&mut mesh, [0.; 3], ornate);
                (lo, hi) = bounds(&mesh);
            }
        }
        let (center, radius) = if self.actor == Actor::Dragon {
            // Hold the camera on the torso. The eight-block wings reach
            // farther as they flap, so reserve space for the whole cycle.
            (Vec3::ZERO, 8.75)
        } else if self.shoot {
            (Vec3::new(0., 1.08, -0.36), 1.41)
        } else {
            let center = (lo + hi) * 0.5;
            let radius = mesh
                .iter()
                .map(|v| (Vec3::from(v.pos) - center).length_squared())
                .fold(0., f32::max)
                .sqrt();
            (center, radius)
        };
        let focus = FEET + Vec3::Y * lift(lo) + center;
        let mut village = rustcraft_survival::life::recovery::VillageView::default();
        if self.curing {
            village
                .patients
                .push(rustcraft_survival::life::recovery::Patient {
                    id: life.entities[0].id,
                    remaining: 3600 - self.frame as u16,
                    ..Default::default()
                });
        }
        let mut update = |life: &Life, view: &encounter::View, count: usize| {
            stage.gpu.update_actors(
                &stage.state.device,
                &stage.state.queue,
                ActorFrame {
                    campfires: &[],
                    peers: &[],
                    entities: &life.entities[..count],
                    courting: &[],
                    leads: &[],
                    village: self.curing.then_some(&village),
                    horses: Some(&horses),
                    fish: Some(&fish),
                    elixirs: None,
                    notes: &[],
                    listener: if self.actor.glow_squid() {
                        focus.into()
                    } else {
                        [0.; 3]
                    },
                    view_yaw: 0.,
                    encounter: view,
                    furnishings: &life.furnishings,
                    daylight: life.daylight(),
                    tick: self.pose_tick(life.time),
                    world: &stage.world,
                },
            );
        };
        // Forget any preceding selection. Replay the short approach so the real
        // gait shader receives the same motion after a scrub and after playback.
        update(&life, &Default::default(), 0);
        if let Some(dragon) = &mut view.dragon {
            dragon.position = origin.to_array();
        }
        view.eyes.fill(origin.to_array());
        // Horses use a distance-dependent gait. Prime a cycle so that
        // frame zero has the same speed and tail angle as frame nineteen.
        let horse_walk = self.walk && self.actor.name() == "Horse";
        let steps = if horse_walk {
            20 + self.frame % 20
        } else if self.walk {
            self.frame % 20
        } else {
            0
        };
        for n in (0..=steps).rev() {
            if let Some(entity) = life.entities.first_mut() {
                let distance = if horse_walk {
                    n as f32 * crate::renderer::motion::Motion::horse_walk_step()
                } else {
                    n as f32 * TAU / 120.
                };
                entity.at = (origin + Vec3::Z * distance).to_array();
            }
            if self.shoot {
                self.archery(&mut life, origin);
            }
            update(&life, &view, life.entities.len());
        }
        Model {
            center: focus,
            radius,
            size,
            clock: life.time,
            daylight: life.daylight(),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn image(self, stage: &mut Stage) -> Result<image::RgbaImage> {
        let model = self.stage(stage);
        let state = stage.state.clone();
        export::Readback::new(&state, SIZE).scene(&state, |target| model.draw(stage, target, self))
    }
}

pub(in crate::renderer::studio) struct Model {
    pub(super) center: Vec3,
    pub(super) radius: f32,
    pub size: Vec3,
    clock: u64,
    daylight: f32,
}

impl Model {
    pub fn draw(&self, stage: &mut Stage, target: &Target, display: Display) {
        let pitch = if display.field {
            display.pitch.max(0.)
        } else {
            display.pitch
        };
        let orbit = Quat::from_rotation_y(display.orbit()) * Quat::from_rotation_x(-pitch);
        let fov = 32_f32.to_radians();
        // The dragon sphere already includes clearance around both wingtips.
        let padding = if display.actor == Actor::Dragon {
            1.02
        } else {
            1.16
        };
        let distance = self.radius * padding / ((fov * 0.5).sin() * display.zoom.exp());
        let mut eye = self.center + orbit * Vec3::Z * distance;
        if display.field {
            eye.y = eye.y.max(FEET.y + 0.045);
        }
        let projection = if display.parallel {
            let half = self.radius * padding / display.zoom.exp();
            let width = half * target.aspect;
            Mat4::orthographic_rh(-width, width, -half, half, 0.01, 150.)
        } else {
            Mat4::perspective_rh(fov, target.aspect, 0.01, 150.)
        };
        let scene = Landscape {
            view: projection * Mat4::look_at_rh(eye, self.center, Vec3::Y),
            eye,
            clock: self.clock,
            daylight: self.daylight,
            hand: None,
            player_offset: None,
            vision: Default::default(),
            clouds: false,
            medium: Block::Air,
            resolution: 100,
            benchmark_drawn: None,
            dimension: Default::default(),
            radius: 8,
            damage: 0.,
            target: None,
            light: None,
        };
        let state = &stage.state;
        let gpu = &mut stage.gpu;
        scene.upload_view(gpu, &state.device, &state.queue, 1.);
        let mut encoder = state.device.create_command_encoder(&Default::default());
        {
            let mut pass = target.begin(&mut encoder);
            if display.field {
                scene.draw(gpu, &mut pass);
            } else {
                pass.set_bind_group(0, &gpu.bindings.group, &[]);
                gpu.actors.draw(&mut pass, &gpu.pipelines);
            }
        }
        state.queue.submit([encoder.finish()]);
    }
}
