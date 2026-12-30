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
        // Look over the ridge of the shell, the caps and the wing membrane.
        Actor::Mob(Mob::Creature {
            kind: Creature::Turtle | Creature::Mooshroom | Creature::Phantom,
            ..
        }) => [PI - 0.61, 0.46],
        // Show the weapons side-on, clear of the Vex’s face and the
        // gold guard on the Piglin Brute’s other arm.
        Actor::Mob(Mob::Creature {
            kind: Creature::PiglinBrute | Creature::Vex,
            ..
        }) => [PI + 0.70, 0.22],
        Actor::Mob(Mob::Fish(rustcraft_survival::fish::Fish::Pufferfish(_))) => [PI + 0.64, 0.34],
        // Show the markings down one flank and leave room for the tail.
        Actor::Mob(
            Mob::Fish(_)
            | Mob::Creature {
                kind: Creature::Frog,
                young: true,
                ..
            },
        ) => [PI + 1.1, 0.34],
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Exercise {
    Watch,
    Sit,
    Tempt,
    Flee,
    Prime,
    Cancel,
    Hop,
    Ignite,
    Feign,
    Deliver,
    Dance,
    Roost,
    Breach,
    Ram,
    Curl,
    Shake,
    Beg,
    Bite,
    Pounce,
    Nap,
    Hiss,
    Flight,
    Mimic,
    Lift,
    Offer,
    Rear,
    Leap,
}

impl Exercise {
    pub(super) const ALL: [Self; 27] = [
        Self::Watch,
        Self::Sit,
        Self::Tempt,
        Self::Flee,
        Self::Prime,
        Self::Cancel,
        Self::Hop,
        Self::Ignite,
        Self::Feign,
        Self::Deliver,
        Self::Dance,
        Self::Roost,
        Self::Breach,
        Self::Ram,
        Self::Curl,
        Self::Shake,
        Self::Beg,
        Self::Bite,
        Self::Pounce,
        Self::Nap,
        Self::Hiss,
        Self::Flight,
        Self::Mimic,
        Self::Lift,
        Self::Offer,
        Self::Rear,
        Self::Leap,
    ];

    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Watch => "watch",
            Self::Sit => "sit",
            Self::Tempt => "tempt",
            Self::Flee => "flee",
            Self::Prime => "prime",
            Self::Cancel => "cancel",
            Self::Hop => "hop",
            Self::Ignite => "ignite",
            Self::Feign => "feign",
            Self::Deliver => "deliver",
            Self::Dance => "dance",
            Self::Roost => "roost",
            Self::Breach => "breach",
            Self::Ram => "ram",
            Self::Curl => "curl",
            Self::Shake => "shake",
            Self::Beg => "beg",
            Self::Bite => "bite",
            Self::Pounce => "pounce",
            Self::Nap => "nap",
            Self::Hiss => "hiss",
            Self::Flight => "flight",
            Self::Mimic => "mimic",
            Self::Lift => "lift",
            Self::Offer => "offer",
            Self::Rear => "rear",
            Self::Leap => "leap",
        }
    }

    pub(super) fn supports(self, actor: Actor) -> bool {
        let Actor::Mob(mob) = actor else {
            return false;
        };
        if matches!(self, Self::Hop | Self::Ignite) {
            let Mob::Creature { kind, young, look } = mob else {
                return false;
            };
            let material = look.form.swallowed();
            return if self == Self::Hop {
                matches!(
                    kind,
                    Creature::Slime | Creature::MagmaCube | Creature::SulfurCube
                ) && material.is_none()
            } else {
                !young && material == Some(rustcraft_survival::life::Swallowed::Tnt)
            };
        }
        match mob.body() {
            Body::Creature(Creature::Goat) | Body::Young(Creature::Goat) => {
                matches!(self, Self::Watch | Self::Ram | Self::Leap)
            }
            Body::Creature(Creature::PolarBear) => matches!(self, Self::Watch | Self::Rear),
            Body::Creature(Creature::IronGolem) => {
                matches!(self, Self::Watch | Self::Lift | Self::Offer)
            }
            Body::Creature(Creature::Allay) => {
                matches!(self, Self::Watch | Self::Deliver | Self::Dance)
            }
            Body::Creature(Creature::Dolphin) => {
                matches!(self, Self::Watch | Self::Breach | Self::Ram)
            }
            Body::Young(Creature::Dolphin) => matches!(self, Self::Watch | Self::Breach),
            Body::Creature(Creature::Bat) => matches!(self, Self::Watch | Self::Roost),
            Body::Creature(Creature::Axolotl) | Body::Young(Creature::Axolotl) => {
                matches!(self, Self::Watch | Self::Feign)
            }
            Body::Creature(Creature::Armadillo) | Body::Young(Creature::Armadillo) => {
                matches!(self, Self::Watch | Self::Curl)
            }
            Body::Creature(Creature::Wolf) | Body::Young(Creature::Wolf) => {
                matches!(
                    self,
                    Self::Watch | Self::Sit | Self::Shake | Self::Beg | Self::Bite
                )
            }
            Body::Creature(Creature::Cat) | Body::Young(Creature::Cat) => {
                matches!(
                    self,
                    Self::Watch | Self::Sit | Self::Pounce | Self::Nap | Self::Hiss
                )
            }
            Body::Creature(Creature::Ocelot) | Body::Young(Creature::Ocelot) => {
                matches!(self, Self::Watch | Self::Pounce)
            }
            Body::Creature(Creature::Parrot) => {
                matches!(
                    self,
                    Self::Watch | Self::Sit | Self::Dance | Self::Flight | Self::Mimic
                )
            }
            Body::Creature(Creature::Pig) | Body::Young(Creature::Pig) => {
                matches!(self, Self::Watch | Self::Tempt | Self::Flee)
            }
            Body::Creature(Creature::Creeper) | Body::Young(Creature::Creeper) => {
                matches!(self, Self::Watch | Self::Prime | Self::Cancel)
            }
            Body::Creature(k) | Body::Young(k) if crate::avatars::CreatureModel::hinged(k) => {
                self == Self::Watch
            }
            _ if actions::soldier(actor).is_some() => self == Self::Watch,
            _ => false,
        }
    }

    // Expose the same pose signals as a snapshot. Natural ignition
    // starts at zero. Release the target before the threshold to cancel.
    pub(super) fn pose(self, frame: u32, actor: &mut rustcraft_survival::life::ActorView) {
        use rustcraft_survival::life::MobSignal::*;
        let f = (frame % FRAMES) as u8;
        let phase = f32::from(f) * TAU / FRAMES as f32;
        let watching = (8..=64).contains(&f);
        if self == Self::Watch
            && let Form::Creaking { still, awake, .. } = &mut actor.form
        {
            // Wake on eye contact. The eyes stay lit as the gaze breaks.
            *still = watching;
            *awake = f >= 8;
        }
        let (signal, yaw, pitch) = match self {
            Self::Rear => {
                // Wind up for ten ticks before contact. The second blow
                // comes before a new call can sound.
                let n = f.saturating_sub(18);
                let up = match n {
                    0..=9 | 20..=29 => (n % 20 + 1).min(6),
                    10..=15 | 30..=35 => 15 - n % 20,
                    _ => 0,
                };
                actor.set_bear_pose(if f >= 18 { up } else { 0 }, f >= 18 && n < 6);
                let signal = match f {
                    28..=35 | 48..=55 => Strike((f - 28) % 20),
                    9..=61 => Follow,
                    _ => Rest,
                };
                (signal, 0.13 * phase.sin(), -0.07)
            }
            Self::Offer => {
                actor.set_offering_flower((10..65).contains(&f));
                (Rest, -0.27, -0.24)
            }
            Self::Lift => {
                let signal = match f {
                    28..=37 | 48..=57 => Strike((f - 28) % 20),
                    9..=61 => Follow,
                    _ => Rest,
                };
                (signal, 0.10 * phase.sin(), -0.16)
            }
            Self::Deliver => {
                actor.set_allay(AllayPose {
                    holding: (10..68).contains(&frame),
                    ..Default::default()
                });
                (Follow, 0.32 * phase.sin(), -0.18 * phase.cos())
            }
            Self::Flight | Self::Mimic | Self::Dance
                if matches!(actor.body, Body::Creature(Creature::Parrot)) =>
            {
                use rustcraft_survival::life::ParrotCall::Mob;
                let song = self == Self::Dance && (10..65).contains(&f);
                let side = (self == Self::Mimic).then_some(true);
                let call = match (self, f) {
                    (Self::Mimic, 12..=19) => Some(Mob(Creature::Skeleton)),
                    (Self::Mimic, 46..=53) => Some(Mob(Creature::Creeper)),
                    _ => None,
                };
                *actor = actor.clone().with_parrot_pose(song, side, call);
                if self == Self::Flight && (8..62).contains(&f) {
                    *actor = actor.clone().with_parrot_flight();
                }
                (
                    Rest,
                    0.32 * phase.sin(),
                    if call.is_some() {
                        0.26
                    } else {
                        0.09 * phase.cos()
                    },
                )
            }
            Self::Dance => {
                actor.set_allay(AllayPose {
                    holding: true,
                    dancing: (10..65).contains(&frame),
                    ..Default::default()
                });
                (Rest, 0.25 * phase.sin(), 0.28 * (3. * phase).cos())
            }
            Self::Breach => (Rest, 0., 0.),
            Self::Curl => {
                use form::Roll;
                let phase_tick = frame % 140;
                let roll = match phase_tick {
                    10..=20 => Roll::Closing,
                    21..=100 => Roll::Closed,
                    101..=130 => Roll::Opening,
                    _ => Roll::Open,
                };
                actor.form = Form::Armadillo(form::Armadillo {
                    roll,
                    peeking: (49..=56).contains(&phase_tick),
                    ..Default::default()
                });
                (Rest, 0.26 * phase.sin(), 0.1)
            }
            Self::Pounce | Self::Hiss | Self::Nap => {
                use rustcraft_survival::life::FelinePose::*;
                let (stance, signal) = match (self, f) {
                    (Self::Pounce, 4..=17) => (Stalk, Follow),
                    (Self::Pounce, 18..=27) => (Sprint, Follow),
                    (Self::Pounce, 28..=35 | 48..=55) => (Idle, Strike((f - 28) % 20)),
                    (Self::Pounce, 36..=47) => (Idle, Follow),
                    (Self::Nap, 6..=21) => (Relax, Rest),
                    (Self::Nap, 22..=65) => (Lying, Rest),
                    (Self::Hiss, 14..=21) => (Hiss, Rest),
                    _ => (Idle, Rest),
                };
                if self == Self::Nap {
                    *actor = actor.clone().with_companion_pose(true, false);
                }
                *actor = actor.clone().with_feline_pose(stance);
                (
                    signal,
                    0.29 * phase.sin(),
                    if self == Self::Hiss { 0.35 } else { -0.07 },
                )
            }
            Self::Bite => {
                // Two hits at the ordinary twenty-tick interval.
                let angry = (10..58).contains(&f);
                *actor = actor.clone().with_wolf_pose(false, None, angry, false);
                let signal = match f {
                    22..=29 => Strike(f - 22),
                    42..=49 => Strike(f - 42),
                    _ if angry => Follow,
                    _ => Rest,
                };
                (signal, 0.19 * phase.sin(), 0.11)
            }
            Self::Beg => {
                *actor = actor
                    .clone()
                    .with_wolf_pose(false, None, false, (8..62).contains(&f));
                (Rest, 0.4 * phase.sin(), 0.23)
            }
            Self::Shake => {
                let shake = (10..=50).contains(&f).then(|| f - 10);
                *actor = actor.clone().with_wolf_pose(f <= 50, shake, false, false);
                (Rest, 0., 0.)
            }
            Self::Leap => {
                actor.set_goat_pose(match f {
                    8..=47 => GoatPose::Crouching,
                    48..=62 => GoatPose::Airborne,
                    _ => GoatPose::Standing,
                });
                (Rest, 0., if f < 48 { -0.18 } else { 0.07 })
            }
            Self::Ram
                if matches!(
                    actor.body,
                    Body::Creature(Creature::Goat) | Body::Young(Creature::Goat)
                ) =>
            {
                let signal = match f {
                    10..=29 => Draw(f - 10),
                    30..=42 => Draw(20),
                    43..=50 => Strike(f - 43),
                    _ => Rest,
                };
                (signal, 0., -0.09)
            }
            Self::Ram => {
                actor.form = Form::Dolphin(form::Dolphin {
                    wet: true,
                    ..Default::default()
                });
                let signal = match f {
                    10..=29 => Follow,
                    30..=37 => rustcraft_survival::life::MobSignal::Strike(f - 30),
                    _ => Rest,
                };
                (signal, 0.13 * phase.sin(), 0.06)
            }
            Self::Roost => {
                actor.form = if (14..60).contains(&frame) {
                    Form::Hanging
                } else {
                    Form::Natural
                };
                (Rest, 0.42 * phase.sin(), 0.)
            }
            Self::Feign => {
                actor.set_playing_dead((10..210).contains(&frame));
                (Rest, 0., 0.)
            }
            Self::Ignite if (10..130).contains(&frame) => (
                rustcraft_survival::life::MobSignal::sulfur_fuse((130 - frame) as u8),
                0.,
                0.,
            ),
            Self::Sit => (Rest, 0.5 * phase.sin(), -0.22 + 0.16 * phase.cos()),
            Self::Watch if watching => (Rest, 0.56 * phase.sin(), -0.37 * (2. * phase).cos()),
            Self::Tempt => (Follow, 0.44 * phase.sin(), 0.27 + 0.10 * phase.cos()),
            Self::Flee => (Flee, -0.38 * phase.cos(), -0.14),
            Self::Prime if (10..=39).contains(&f) => (Fuse(f - 10), 0.20, -0.11),
            Self::Cancel if (10..=25).contains(&f) => (Fuse(f - 10), 0.20, -0.11),
            Self::Cancel if (26..40).contains(&f) => (Fuse(40 - f), 0.20, -0.11),
            Self::Prime | Self::Cancel if f < 10 => (Follow, 0.20, -0.11),
            _ => return,
        };
        *actor = actor.clone().with_mob_pose(signal, yaw, pitch, false);
        if self == Self::Sit {
            *actor = actor.clone().with_companion_pose(true, true);
        }
    }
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
    pub(super) kit: rustcraft_survival::life::MobKit,
    pub(super) attack: Option<actions::Attack>,
    pub(super) exercise: Option<Exercise>,
    pub swim: bool,
    pub hover: bool,
    pub curing: bool,
    pub gear: rustcraft_survival::life::horses::Tack,
    pub chest: bool,
    pub goggles: bool,
    pub(super) collar: Option<u8>,
    pub(super) scutes: Option<rustcraft_survival::Stack>,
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
            kit: Default::default(),
            attack: None,
            exercise: None,
            swim: false,
            hover: false,
            curing: false,
            gear: Default::default(),
            chest: false,
            goggles: false,
            collar: None,
            scutes: None,
            field: false,
            night: false,
        }
    }

    // The tadpole and frog have different silhouettes. Follow a change
    // of form only when the camera is still at the previous default.
    pub(super) fn set_actor(&mut self, actor: Actor) {
        if actor != self.actor && [self.yaw, self.pitch] == angles(self.actor)[0].1 {
            [self.yaw, self.pitch] = angles(actor)[0].1;
        }
        self.actor = actor;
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
                "left" | "shell" => display.equip(opt, "")?,
                "chest" if display.actor.can_carry_chest() && !display.chest => {
                    display.chest = true;
                }
                "weapon" | "helmet" | "chest" | "legs" | "boots" => {
                    display.equip(opt, opts.next().context("missing equipment choice")?)?
                }
                "melee" | "throw" | "thrust" | "volley" | "drink" | "cast"
                    if display.attack.is_none() =>
                {
                    display.attack = Some(match opt {
                        "drink" => actions::Attack::Drink,
                        "cast" => actions::Attack::Cast,
                        "volley" => actions::Attack::Volley,
                        "melee" => actions::Attack::Melee,
                        "throw" => actions::Attack::Throw,
                        _ => actions::Attack::Thrust,
                    });
                }
                "shorn" => appearance.push_str(" shorn"),
                "jeb_" => appearance.push_str(" jeb_"),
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
                "saddle"
                    if display.actor.wears(TackSlot::Saddle) && display.gear.saddle.is_none() =>
                {
                    display.gear.saddle = Some(rustcraft_survival::Stack::one(329));
                }
                "goggles" if display.actor.can_harness() && !display.goggles => {
                    display.goggles = true
                }
                "harness" if display.actor.can_harness() && display.gear.armor.is_none() => {
                    let color = opts
                        .next()
                        .and_then(|v| v.parse::<u8>().ok())
                        .filter(|&v| v < 16)
                        .context("choose a harness color from 0 to 15")?;
                    display.gear.armor = Some(horse::harness(color));
                }
                "carpet" if display.actor.can_decorate() && display.gear.armor.is_none() => {
                    let color = opts
                        .next()
                        .and_then(|v| v.parse::<u8>().ok())
                        .filter(|&v| v < 16)
                        .context("choose a carpet color from 0 to 15")?;
                    display.gear.armor = Some(horse::carpet(color));
                }
                "armor" if display.actor.wears(TackSlot::Armor) && display.gear.armor.is_none() => {
                    let material = opts.next().context("choose an armor material")?;
                    display.gear.armor = Some(horse::plate(material, display.actor.nautilus())?);
                }
                "scutes" if display.actor.name() == "Wolf" && display.scutes.is_none() => {
                    display.scutes = Some(scutes::parse(opts.next())?);
                }
                "tint"
                    if (display.actor.wears(TackSlot::Armor) || display.actor.name() == "Wolf")
                        && tint.is_none() =>
                {
                    let value = opts
                        .next()
                        .filter(|s| s.len() == 6 && s.bytes().all(|c| c.is_ascii_hexdigit()))
                        .context("use six RGB hex digits")?;
                    let [_, r, g, b] = u32::from_str_radix(value, 16)?.to_be_bytes();
                    tint = Some([r, g, b]);
                }
                "bonded" => appearance.push_str(" bonded"),
                "collar" if display.collar.is_none() => {
                    let color = opts.next().context("Choose a collar color")?;
                    let index = rustcraft_survival::fish::COLORS
                        .iter()
                        .position(|name| name.replace(' ', "") == color)
                        .context("Unknown collar color")?;
                    display.collar = Some(15 - index as u8);
                }
                "variant" | "voice" | "carrying" => {
                    let value = opts
                        .next()
                        .filter(|s| s.split_whitespace().count() == 1)
                        .context("choose an appearance, carried item or voice from actors list")?;
                    appearance.push_str(&format!(" {opt} {value}"));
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
                "walk" if !display.walk && !display.shoot && display.exercise.is_none() => {
                    display.walk = true
                }
                key if display.exercise.is_none()
                    && !display.walk
                    && Exercise::ALL.iter().any(|e| e.key() == key) =>
                {
                    display.exercise = Exercise::ALL.into_iter().find(|e| e.key() == opt);
                }
                "shoot" if !display.shoot && !display.walk && display.actor.archer() => {
                    display.shoot = true
                }
                "curing" if !display.curing && display.actor.infected() => display.curing = true,
                "frame" if !frame => {
                    display.frame = opts
                        .next()
                        .and_then(|s| s.parse().ok())
                        .context("choose a nonnegative frame number")?;
                    frame = true;
                }
                _ => bail!("Unknown, duplicate or unsupported actor preview option '{opt}'"),
            }
        }
        if young || !appearance.is_empty() {
            let Actor::Mob(mob) = display.actor else {
                bail!("Age and appearance options are unavailable for this model")
            };
            display.set_actor(Actor::Mob(Mob::parse(
                &format!("{}{appearance}", mob.name()),
                young,
            )?));
        }
        if display.collar.is_some() {
            let accepts = match display.actor {
                Actor::Mob(Mob::Creature {
                    kind: kind @ (Creature::Wolf | Creature::Cat),
                    look,
                    ..
                }) => {
                    look.bonded()
                        || display.exercise == Some(Exercise::Sit)
                        || (kind == Creature::Cat && display.exercise == Some(Exercise::Nap))
                }
                _ => false,
            };
            ensure!(
                accepts,
                "Choose a bonded or sitting wolf or cat for a collar"
            );
        }
        // Age can appear after the motion option. Check the resolved body.
        if let Some(exercise) = display.exercise {
            ensure!(
                exercise.supports(display.actor),
                "This form cannot {}",
                exercise.key()
            );
        }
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
        if display.scutes.is_some() {
            ensure!(
                matches!(display.actor, Actor::Mob(Mob::Creature {kind:Creature::Wolf, look,young:false}) if look.bonded() || display.exercise==Some(Exercise::Sit)),
                "Armor requires an adult bonded wolf"
            );
        }
        if let Some(rgb) = tint {
            let message = "tint requires leather horse armor or wolf armor";
            let piece = display
                .scutes
                .as_mut()
                .or(display.gear.armor.as_mut())
                .context(message)?;
            *piece = piece.with_armor_tint(rgb).context(message)?;
        }
        ensure!(
            !display.goggles || display.gear.harness().is_some(),
            "Lowered goggles require a harness"
        );
        ensure!(
            !young || (display.gear == Default::default() && !display.chest),
            "Young mounts cannot wear gear"
        );
        ensure!(
            [
                display.shoot,
                display.walk,
                display.swim,
                display.hover,
                display.exercise.is_some(),
                display.attack.is_some()
            ]
            .into_iter()
            .filter(|&enabled| enabled)
            .count()
                <= 1,
            "Select one motion"
        );
        display.resolve_attack()?;
        ensure!(
            display.frame < display.frames(),
            "Choose a frame from 0 to {}",
            display.frames() - 1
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

    fn rainbow(self) -> bool {
        matches!(self.actor, Actor::Mob(mob) if mob.rainbow())
    }

    pub fn fixed_angle(self) -> bool {
        self.rainbow()
            || self.shoot
            || self.exercise.is_some()
            || self.attack.is_some()
            || self.walk
            || self.swim
            || self.hover
            || self.curing
            || self.actor == Actor::Dragon
            || self.actor == Actor::Projectile(Projectile::Fangs)
    }

    // Preview ticks feed the same instance phase as gameplay. A static
    // turntable keeps the bee still while the camera moves around it.
    pub(super) fn pose_tick(self, now: u64) -> u64 {
        if self.shoot
            || self.exercise.is_some()
            || self.attack.is_some()
            || self.walk
                && (Exercise::Watch.supports(self.actor)
                    || matches!(
                        self.actor,
                        Actor::Mob(Mob::Creature {
                            kind: Creature::SnowGolem,
                            ..
                        })
                    ))
            || self.actor.swims()
            || self.hover
            || self.actor == Actor::Projectile(Projectile::ShulkerBullet)
        {
            now.wrapping_add(u64::from(self.frame))
        } else {
            now
        }
    }

    // These rigs use the difference between two positions. Even on
    // frame zero give them a full approach, so scrubbing across the
    // loop never produces a single, stationary first sample.
    pub(super) fn walking_approach(self) -> Option<u32> {
        (self.walk
            && (matches!(
                self.actor,
                Actor::Mob(Mob::Creature {
                    kind: Creature::Horse
                        | Creature::Spider
                        | Creature::CaveSpider
                        | Creature::Silverfish,
                    ..
                })
            ) || actions::soldier(self.actor).is_some()))
        .then_some(20 + self.frame % 20)
    }

    pub(super) fn frames(self) -> u32 {
        if self.rainbow() {
            400
        } else if let Some(attack) = self.attack {
            attack.period(self.actor)
        } else if self.exercise == Some(Exercise::Feign) {
            220
        } else if matches!(self.exercise, Some(Exercise::Ignite | Exercise::Curl)) {
            140
        } else if self.actor == Actor::Projectile(Projectile::Fangs) {
            22
        } else if self.shoot && matches!(self.actor.name(), "Bogged" | "Parched") {
            70
        } else {
            FRAMES
        }
    }

    // One Bogged release or two regular releases at Hard cadence.
    // Sweep across the target and change
    // elevation. Scrubbing always samples the same pose and projectile.
    pub(super) fn archery(self, cast: &mut Cast, origin: Vec3) {
        use rustcraft_survival::life::{BOW_DRAW_TICKS, MobSignal::*};
        let period = if matches!(self.actor.name(), "Bogged" | "Parched") {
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
        cast.entities[0] = cast.entities[0]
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
            let release_y = if self.actor.name() == "Illusioner" {
                Creature::Illusioner.species().dimensions(false)[2] - 0.1
            } else {
                1.64
            };
            cast.entity(
                (origin + Vec3::Y * release_y).to_array(),
                Projectile::SkeletonArrow.body(velocity.to_array()),
                1,
            );
            if age == 1 {
                cast.entities.last_mut().unwrap().stage_bow_step();
            }
        }
    }

    pub(super) fn blast_age(self) -> Option<u32> {
        let at = match self.exercise? {
            Exercise::Prime => 40,
            Exercise::Ignite => 130,
            _ => return None,
        };
        (self.frame % self.frames())
            .checked_sub(at)
            .filter(|age| *age <= 8)
    }

    // Distance remaining to the preview center at each replay sample.
    // Prime/cancel approach for ten frames, then stay put during the fuse.
    pub(super) fn approach(self, n: u32, young: bool) -> f32 {
        let scale = match (young, self.actor.name()) {
            (true, "Pig" | "Cat" | "Ocelot" | "Goat" | "PolarBear") => 0.5,
            (true, _) if actions::soldier(self.actor).is_some() => 0.5,
            (true, _) => 0.58,
            _ => 1.,
        };
        if self.walk
            && let Some(kind) = actions::soldier(self.actor)
        {
            // Motion::sample uses six radians per block for bow carriers.
            // Motion::soldier instead scales a full leg cycle with the body.
            let distance = if crate::avatars::CreatureModel::archer(kind)
                && self.kit.weapon(kind) == rustcraft_survival::life::Weapon::Bow
            {
                TAU / 6.
            } else {
                1.75 * scale
            };
            return n as f32 * distance / 20.;
        }
        if self.actor.name() == "Goat"
            && matches!(self.exercise, Some(Exercise::Ram | Exercise::Leap))
        {
            return (0..n)
                .map(
                    |i| match (self.exercise, (self.frame + FRAMES - i % FRAMES) % FRAMES) {
                        (Some(Exercise::Ram), 30..=42) => 0.31,
                        (Some(Exercise::Leap), 48..=63) => 0.28125,
                        _ => 0.,
                    },
                )
                .sum();
        }
        if self.exercise == Some(Exercise::Pounce) {
            return (0..n)
                .map(|i| match (self.frame + FRAMES - i % FRAMES) % FRAMES {
                    4..=17 => 0.071,
                    18..=27 => 0.211,
                    _ => 0.,
                })
                .sum();
        }
        let step = 0.064 * scale;
        let steps = match self.exercise {
            Some(
                Exercise::Watch
                | Exercise::Sit
                | Exercise::Hop
                | Exercise::Ignite
                | Exercise::Feign
                | Exercise::Dance
                | Exercise::Deliver
                | Exercise::Curl
                | Exercise::Beg
                | Exercise::Bite
                | Exercise::Hiss
                | Exercise::Nap
                | Exercise::Shake
                | Exercise::Flight
                | Exercise::Mimic
                | Exercise::Lift
                | Exercise::Rear
                | Exercise::Leap
                | Exercise::Offer
                | Exercise::Roost,
            ) => 0,
            Some(Exercise::Flee) => 2 * n,
            Some(Exercise::Prime | Exercise::Cancel) => {
                let f = self.frame % FRAMES;
                f.min(10) - f.saturating_sub(n).min(10)
            }
            _ => n,
        };
        steps as f32 * step
    }

    pub(super) fn companion(self, entity: &mut rustcraft_survival::life::ActorView) {
        if self.actor.nautilus() && self.gear != Default::default() {
            *entity = entity.clone().with_companion_pose(true, false);
        }
        if self.exercise == Some(Exercise::Sit) {
            Exercise::Sit.pose(self.frame, entity);
        }
        if let Some(dye) = self.collar {
            *entity = entity.clone().with_collar_dye(dye);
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
        let (mut cast, mut view) = self.actor.at_origin(seed, self.frame);
        let time = if self.night { 18000 } else { 6000 };
        let daylight = Weather::Clear.daylight(time);
        let furnishings = Furnishings::default();
        let mut mesh = vec![];

        let mut horses = rustcraft_survival::life::horses::HorseView::default();
        let mut fish = rustcraft_survival::life::schools::FishView::default();
        if let Actor::Mob(Mob::Fish(rustcraft_survival::fish::Fish::Tropical(t))) = self.actor {
            fish.patterns.push((cast.entities[0].id, t.pattern));
        }
        if let Some(entity) = cast.entities.first_mut() {
            entity.kit = self.kit;
            self.companion(entity);
            if let Some(piece) = self.scutes {
                crate::avatars::CreatureModel::wolf_armor(piece, entity.seated())
                    .append(&mut mesh, entity.at);
            }
            if let Actor::Mob(Mob::Fish(animal)) = self.actor {
                crate::avatars::CreatureModel::Fish(animal).append(&mut mesh, entity.at);
            } else {
                crate::avatars::append_entity(&mut mesh, entity);
            }
            for layer in crate::avatars::CreatureModel::loadout(entity, [0; 5])
                .into_iter()
                .flatten()
            {
                layer.append(&mut mesh, entity.at);
            }
            if let Body::Creature(kind) | Body::Young(kind) = entity.body
                && kind.tack_mount()
                && (!kind.nautilus() || entity.bonded())
            {
                let look = rustcraft_survival::life::horses::Appearance {
                    id: entity.id,
                    tame: self.chest || self.gear != Default::default() || !kind.horse_mount(),
                    tack: self.gear,
                    cargo_slots: if self.chest { kind.pack_slots() } else { 0 },
                    max_health: kind.species().health,
                    charge: 0,
                    grazing: false,
                    airborne: false,
                    jockey: None,
                    rider: self.goggles.then_some(0),
                };
                for layer in crate::avatars::CreatureModel::tack(kind, &look) {
                    layer.append(&mut mesh, entity.at);
                }
                horses.animals.push(look);
            }
        } else {
            crate::ending::mesh(&mut mesh, &view, seed);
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
            Actor::Projectile(Projectile::Fangs) => 0.,
            Actor::Projectile(_) | Actor::Eye => 1.35,
            Actor::Dragon => 3.,
            _ if self.actor.hovers() => 0.55,
            Actor::Mob(_) => (-lo.y).max(0.),
        };
        let origin = FEET + Vec3::Y * lift(lo);
        // Keep the adult framing when changing size or removing wool. Fitting
        // the child separately would enlarge it until it looked like the adult.
        if let Actor::Mob(Mob::Creature { kind, young, look }) = self.actor
            && (young
                || kind == Creature::Sheep && look.form.shorn()
                || matches!(kind, Creature::Slime | Creature::MagmaCube))
        {
            let mut adult = cast.entities[0].clone();
            adult.body = Body::Creature(kind);
            adult.form = if self.actor.infected() {
                Form::Infected(Outfit::newcomer(Origin::Plains))
            } else {
                Form::Natural
            };
            if matches!(kind, Creature::Slime | Creature::MagmaCube) {
                adult.set_cube_size(4);
            }
            mesh.clear();
            crate::avatars::append_entity(&mut mesh, &adult);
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
                crate::avatars::CreatureModel::Fish(largest).append(&mut mesh, [0.; 3]);
                (lo, hi) = bounds(&mesh);
            }
        }
        let (center, radius) = if self.actor == Actor::Dragon {
            // Hold the camera on the torso. The eight-block wings reach
            // farther as they flap, so reserve space for the whole cycle.
            (Vec3::ZERO, 8.75)
        } else if self.actor == Actor::Projectile(Projectile::Fangs) {
            (Vec3::Y * 0.49, 0.84)
        } else if self.attack == Some(actions::Attack::Cast) {
            actions::spells::bounds(self.actor)
        } else if matches!(
            self.attack,
            Some(actions::Attack::Volley | actions::Attack::Drink)
        ) {
            actions::barrage::bounds(self.actor)
        } else if self.attack.is_some() {
            let tall = self.actor.name() == "WitherSkeleton";
            let long = self.attack != Some(actions::Attack::Melee);
            (
                Vec3::new(
                    0.,
                    if tall { 1.34 } else { 1.12 },
                    if long { -0.52 } else { -0.24 },
                ),
                if tall || long { 1.84 } else { 1.51 },
            )
        } else if self.shoot {
            (Vec3::new(0., 1.08, -0.36), 1.41)
        } else if self.exercise == Some(Exercise::Rear) {
            (Vec3::new(0., 1.24, -0.30), 1.96)
        } else if self.exercise == Some(Exercise::Lift) {
            (Vec3::new(0., 1.86, -0.16), 2.23)
        } else if self.exercise == Some(Exercise::Offer) {
            (Vec3::new(0., 1.35, -0.40), 1.81)
        } else if self.exercise == Some(Exercise::Flight) && self.actor.name() == "Parrot" {
            // Wings animate outside the folded mesh; hold room for the entire flight.
            (Vec3::Y * 0.55, 0.75)
        } else if self.exercise == Some(Exercise::Breach) {
            (Vec3::Y * 1.49, 2.39)
        } else if self.exercise == Some(Exercise::Leap) {
            (Vec3::new(0., 2., -0.15), 2.44)
        } else if self.exercise == Some(Exercise::Ram) && self.actor.name() == "Goat" {
            (Vec3::new(0., 0.75, -0.22), 1.22)
        } else if self.exercise == Some(Exercise::Ram) {
            (Vec3::new(0., 0.32, 0.05), 1.55)
        } else if self.exercise == Some(Exercise::Hop) {
            // Hold a fixed view across the largest hop in each size family.
            let height = match self.actor.name() {
                "MagmaCube" => 6.25,
                "Slime" => 3.34,
                _ => 2.36,
            };
            (Vec3::Y * height * 0.5, height * 0.55 + 0.18)
        } else if matches!(
            self.exercise,
            Some(Exercise::Prime | Exercise::Cancel | Exercise::Ignite)
        ) {
            (Vec3::new(0., 0.83, 0.), 1.32)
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
        let framing = Model {
            center: focus,
            radius,
            size,
            clock: time,
            daylight,
        };
        let listener = match self.actor {
            Actor::Mob(Mob::Creature {
                kind: Creature::Blaze | Creature::Enderman | Creature::Endermite | Creature::Wither,
                ..
            }) => (framing.camera(self).0 - Vec3::Y * 1.62).into(),
            _ if self.actor.glow_squid() => focus.into(),
            _ => [0.; 3],
        };
        let mut village = rustcraft_survival::life::recovery::VillageView::default();
        let carrying = self.actor.name() == "Allay"
            && matches!(self.exercise, Some(Exercise::Deliver | Exercise::Dance));
        if let Some(piece) = self.scutes {
            village.wolf_armor.push((cast.entities[0].id, piece));
        }
        if carrying {
            // Only the visible filter item is shared with observers.
            village
                .allay_items
                .push((cast.entities[0].id, rustcraft_survival::Stack::one(264)));
        }
        if self.curing {
            village
                .patients
                .push(rustcraft_survival::life::recovery::Patient {
                    id: cast.entities[0].id,
                    remaining: 3600 - self.frame as u16,
                    ..Default::default()
                });
        }
        // A scrub can jump across an entire detonation in either direction.
        stage.gpu.actors.clear_preview_bursts();
        let mut update =
            |cast: &Cast, view: &encounter::View, count: usize, tick: u64, burst: Option<u32>| {
                if let Some(age) = burst {
                    stage
                        .gpu
                        .blast_effect(origin.floor().as_ivec3().to_array(), tick - u64::from(age));
                }
                let mirrors = if self.attack == Some(actions::Attack::Cast)
                    && self.actor.name() == "Illusioner"
                    && count > 0
                    && tick.saturating_sub(time) >= 19
                {
                    Some(actions::spells::mirrors(cast))
                } else {
                    None
                };
                stage.gpu.update_actors(
                    &stage.state.device,
                    &stage.state.queue,
                    ActorFrame {
                        cages: Default::default(),
                        local_craft: false,
                        #[cfg(feature = "item-studio")]
                        shot_seats: None,
                        campfires: &[],
                        peers: &[],
                        entities: &cast.entities[..count],
                        courting: &[],
                        leads: &[],
                        village: (self.curing || carrying || self.scutes.is_some())
                            .then_some(&village),
                        horses: Some(&horses),
                        fish: Some(&fish),
                        elixirs: mirrors.as_ref(),
                        notes: &[],
                        devices: Default::default(),
                        listener,
                        view_yaw: 0.,
                        encounter: view,
                        furnishings: &furnishings,
                        daylight,
                        tick,
                        world: &stage.world,
                    },
                );
            };
        // Forget any preceding selection. Replay the short approach so the real
        // gait shader receives the same motion after a scrub and after playback.
        let tick = self.pose_tick(time);
        update(&cast, &Default::default(), 0, tick, None);
        if let Some(dragon) = &mut view.dragon {
            dragon.position = origin.to_array();
        }
        view.eyes.fill(origin.to_array());
        // Horses use a distance-dependent gait. Prime a cycle so that
        // frame zero has the same speed and tail angle as frame nineteen.
        let horse_walk = self.walk && self.actor.name() == "Horse";
        let rehearsal = self.attack.is_some()
            || self.exercise.is_some()
            // The dolphin's tail and body pitch depend on forward speed.
            // Replay the approach even for a direct scrub to frame zero.
            || self.swim && self.actor.name() == "Dolphin"
            || self.walk && Exercise::Watch.supports(self.actor);
        let initial = cast.entities.first().cloned();
        let burst = self.blast_age();
        let steps = if burst.is_some() {
            0
        } else if self.exercise == Some(Exercise::Curl) {
            // Start in the last stable posture before a peek or unroll.
            let frame = self.frame % self.frames();
            frame
                - match frame {
                    101.. => 100,
                    49.. => 48,
                    _ => 0,
                }
        } else if matches!(self.exercise, Some(Exercise::Hop | Exercise::Dance)) {
            self.frame % FRAMES
        } else if let Some(approach) = self.walking_approach() {
            approach
        } else if rehearsal {
            10 + self.frame % 10
        } else if self.walk {
            self.frame % 20
        } else {
            0
        };
        for n in (0..=steps).rev() {
            if self.attack.is_some() {
                cast.entities.truncate(1);
            }
            if let Some(entity) = cast.entities.first_mut() {
                let distance = if rehearsal {
                    // Replay one cycle of motion so jumps and reverse scrubs
                    // include speed, gaze, and the previous fuse sample.
                    entity.clone_from(initial.as_ref().unwrap());
                    let frame = (self.frames() + self.frame % self.frames() - n) % self.frames();
                    if let Some(exercise) = self.exercise {
                        exercise.pose(frame, entity);
                    }
                    if self.attack.is_some() {
                        0.
                    } else {
                        self.approach(n, matches!(entity.body, Body::Young(_)))
                    }
                } else if horse_walk {
                    n as f32 * crate::renderer::motion::Motion::horse_walk_step()
                } else {
                    n as f32 * TAU / 120.
                };
                entity.at = (origin + Vec3::Z * distance).to_array();
                if self.exercise == Some(Exercise::Flight) {
                    let f = (FRAMES + self.frame % FRAMES - n) % FRAMES;
                    let lift = f.saturating_sub(8).min(62u32.saturating_sub(f)).min(8);
                    entity.at[1] += 0.021 * lift as f32;
                }
                if self.exercise == Some(Exercise::Leap) {
                    // A 4.5-block, 16-tick arc at the simulation's 0.08 gravity.
                    let f = (FRAMES + self.frame % FRAMES - n) % FRAMES;
                    let step = f.saturating_sub(47).min(16) as f32;
                    entity.at[1] += 0.04 * step * (16. - step);
                }
                if self.exercise == Some(Exercise::Breach) {
                    let frame = (FRAMES + self.frame % FRAMES - n) % FRAMES;
                    entity.at[1] += entity.stage_breach(frame.saturating_sub(12));
                }
                if self.exercise == Some(Exercise::Hop) {
                    let height = entity.stage_hop((self.frame % FRAMES - n).saturating_sub(7));
                    entity.at[1] += height;
                }
            }
            if let Some(attack) = self.attack {
                let f = (self.frames() + self.frame % self.frames() - n) % self.frames();
                attack.enact(self.actor, f, &mut cast);
            }
            if self.shoot {
                self.archery(&mut cast, origin);
            }
            let time = if rehearsal { tick - u64::from(n) } else { tick };
            let count = if burst.is_some() {
                0
            } else {
                cast.entities.len()
            };
            update(&cast, &view, count, time, burst);
        }
        framing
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
    // The billboard and mesh passes use the same turntable, including
    // the raised viewpoint in a low field shot.
    fn camera(&self, display: Display) -> (Vec3, f32, f32) {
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
        let half = self.radius * padding / display.zoom.exp();
        let distance = half / (fov * 0.5).sin();
        let mut eye = self.center + orbit * Vec3::Z * distance;
        if display.field {
            eye.y = eye.y.max(FEET.y + 0.045);
        }
        (eye, fov, half)
    }

    pub fn draw(&self, stage: &mut Stage, target: &Target, display: Display) {
        let (eye, fov, half) = self.camera(display);
        let projection = if display.parallel {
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
                gpu.actors.draw_translucent(&mut pass, &gpu.pipelines);
            }
        }
        state.queue.submit([encoder.finish()]);
    }
}
