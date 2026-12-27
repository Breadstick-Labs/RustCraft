//! Model catalog shared by the interactive bench, batch previews and shot scripts.
//! Render snapshot bodies and the End encounter through their in-world paths.
//! Inventory art can look different from the in-world model.
mod actions;
#[cfg(not(target_arch = "wasm32"))]
mod bench;
#[cfg(any(test, not(target_arch = "wasm32")))]
mod coverage;
#[cfg(not(target_arch = "wasm32"))]
pub(super) use coverage::report;
mod display;
mod fish;
mod horse;
mod scutes;
use super::*;
use anyhow::{Context, Result, bail, ensure};
#[cfg(not(target_arch = "wasm32"))]
pub(super) use bench::Workbench;
pub(super) use display::Display;
use rustcraft_survival::{
    dragon::Dragon,
    encounter,
    environment::Weather,
    furnishings::Furnishings,
    life::{
        AllayPose, Creature, Form, GoatPose, ShulkerShell, form,
        horses::TackSlot,
        villagers::{Origin, Outfit, Profession},
    },
};

use crate::avatars::Cast;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mob {
    Fish(rustcraft_survival::fish::Fish),
    Creature {
        kind: Creature,
        young: bool,
        look: Appearance,
    },
}

const SPECIES: &[Creature] = Creature::ALL;
fn species_name(kind: Creature) -> &'static str {
    kind.symbol()
}

mod forms;
use forms::{Appearance, Preset, young_form};

const SUPPORTS: [&str; 6] = ["floor", "ceiling", "north", "south", "west", "east"];

// Frozen instants on the authoritative appearance clock. Keep gallery
// previews static while the user orbits the model or switches packs.
const DIMMED: Form = Form::GlowSquid {
    dark_ticks: 50,
    ink: false,
};
const INK_BURST: Form = Form::GlowSquid {
    dark_ticks: 94,
    ink: true,
};

impl Mob {
    fn new(kind: Creature) -> Self {
        if let Some(fish) = fish::standard(kind) {
            return Self::Fish(fish);
        }
        let look = match kind {
            Creature::Bee => Appearance::single(Form::Bee(form::Bee::default())),
            Creature::Shulker => Appearance::single(Form::Shulker(ShulkerShell::default())),
            Creature::Horse => Appearance::single(Form::Horse(horse::plain())),
            _ => Appearance::choose(kind, false, 0, 0, None, false),
        };
        Self::Creature {
            kind,
            young: false,
            look,
        }
    }

    fn all() -> impl Iterator<Item = Self> {
        SPECIES.iter().copied().map(Self::new).chain([
            Self::Creature {
                kind: Creature::Pig,
                young: false,
                look: Appearance {
                    preset: Preset::Saddled,
                    ..Default::default()
                },
            },
            Self::Creature {
                kind: Creature::Creeper,
                young: false,
                look: Appearance {
                    preset: Preset::Powered,
                    ..Default::default()
                },
            },
            Self::Creature {
                kind: Creature::Zombie,
                young: false,
                look: Appearance::single(Form::Infected(Outfit::newcomer(Origin::Plains))),
            },
        ])
    }

    fn name(self) -> &'static str {
        match self {
            Self::Creature {
                kind: Creature::Zombie,
                look:
                    Appearance {
                        form: Form::Infected(_),
                        ..
                    },
                ..
            } => "ZombieVillager",
            Self::Fish(fish) => species_name(fish.kind()),
            Self::Creature { kind, look, .. } => match look.preset {
                Preset::Saddled => "SaddledPig",
                Preset::Powered => "ChargedCreeper",
                _ => species_name(kind),
            },
        }
    }

    pub(super) fn parse(spec: &str, young: bool) -> Result<Self> {
        let mut words = spec.split_whitespace();
        let name = words.next().context("choose a mob species")?;
        let mut mob = Self::all()
            .find(|m| m.name() == name)
            .with_context(|| format!("unknown mob '{name}'. See actors list"))?;
        if let Self::Fish(fish) = mob {
            ensure!(!young, "Fish have no young form");
            return Ok(Self::Fish(fish::parse(fish, words)?));
        }
        if let Self::Creature {
            kind,
            young: age,
            look,
        } = &mut mob
        {
            ensure!(
                !young || (!look.adult_only() && young_form(*kind)),
                "{name} has no young form"
            );
            *age = young;
            if forms::applies(*kind) {
                let preset = look.preset;
                *look = forms::parse(*kind, young, words)?;
                if preset == Preset::Saddled {
                    look.preset = preset;
                }
                return Ok(mob);
            }
            if *kind == Creature::Shulker {
                ensure!(!young, "Shulkers have no young form");
                let mut support = None;
                let mut shell = ShulkerShell::default();
                while let Some(word) = words.next() {
                    match word {
                        "open" if !shell.open => shell.open = true,
                        "dye" if shell.dye.is_none() => {
                            let n = words
                                .next()
                                .and_then(|v| v.parse::<u8>().ok())
                                .filter(|n| *n < 16)
                                .context("dye needs a color from 0 to 15")?;
                            shell.dye = Some(n);
                        }
                        _ if support.is_none() => {
                            let face = SUPPORTS
                                .iter()
                                .position(|s| *s == word)
                                .context("choose floor, ceiling, north, south, west or east")?;
                            support = Some(face as u8);
                        }
                        _ => bail!("choose one support, optionally open and dye 0–15"),
                    }
                }
                shell.face = support.unwrap_or(0);
                look.form = Form::Shulker(shell);
                return Ok(mob);
            }
            if *kind == Creature::Bee {
                let mut bee = form::Bee::default();
                for option in words {
                    match option {
                        "nectar" if !bee.nectar => bee.nectar = true,
                        "angry" if !bee.angry && !bee.spent => bee.angry = true,
                        "spent" if !bee.angry && !bee.spent => bee.spent = true,
                        _ => bail!("choose nectar once and at most one of angry or spent"),
                    }
                }
                look.form = Form::Bee(bee);
                return Ok(mob);
            }
            if *kind == Creature::GlowSquid {
                look.form = match words.next() {
                    Some("dim") => DIMMED,
                    Some("ink") => INK_BURST,
                    None => Form::Natural,
                    Some(opt) => bail!("invalid glow squid appearance '{opt}'. Choose dim or ink"),
                };
                ensure!(
                    words.next().is_none(),
                    "choose only one glow squid appearance"
                );
                return Ok(mob);
            }
            if *kind == Creature::Horse {
                look.form = Form::Horse(horse::parse_coat(words)?);
                return Ok(mob);
            }
            if *kind == Creature::Villager || matches!(look.form, Form::Infected(_)) {
                let (mut biome, mut job) = (None, None);
                while let Some(opt) = words.next() {
                    match opt {
                        "biome" if biome.is_none() => {
                            biome = Some(
                                words
                                    .next()
                                    .and_then(Origin::named)
                                    .context("choose a Villager biome from actors list")?,
                            )
                        }
                        "job" if job.is_none() && !young => {
                            job = Some(
                                words
                                    .next()
                                    .and_then(Profession::named)
                                    .context("choose a Villager job from actors list")?,
                            )
                        }
                        _ => bail!(
                            "invalid or duplicate '{opt}'. Villager takes a biome and adults may have a job"
                        ),
                    }
                }
                if biome.is_some() || job.is_some() {
                    let outfit = Outfit {
                        origin: biome.unwrap_or(Origin::Plains),
                        profession: job.unwrap_or(Profession::Unemployed),
                    };
                    look.form = if *kind == Creature::Villager {
                        Form::Villager {
                            outfit,
                            exhausted: false,
                        }
                    } else {
                        Form::Infected(outfit)
                    };
                }
                return Ok(mob);
            }
            let mut dye = None;
            let mut shorn = false;
            while let Some(opt) = words.next() {
                ensure!(
                    *kind == Creature::Sheep,
                    "{name} takes no appearance options"
                );
                match opt {
                    "shorn" if !shorn => shorn = true,
                    "jeb_" if look.preset != Preset::Rainbow => look.preset = Preset::Rainbow,
                    "dye" if dye.is_none() => {
                        let value: u8 = words
                            .next()
                            .and_then(|n| n.parse().ok())
                            .filter(|&n| n <= 15)
                            .context("dye needs a color from 0 to 15")?;
                        dye = Some(value);
                    }
                    _ => bail!("invalid or duplicate '{opt}'. Use Sheep [dye 0–15] [shorn] [jeb_]"),
                }
            }
            if *kind == Creature::Sheep {
                look.form = Form::Wool {
                    dye: dye.unwrap_or(0),
                    shorn,
                };
            }
        }
        Ok(mob)
    }

    pub(super) fn body(self) -> Body {
        match self {
            Self::Creature {
                kind, young: true, ..
            } => Body::Young(kind),
            Self::Fish(fish) => Body::Creature(fish.kind()),
            Self::Creature { kind, .. } => Body::Creature(kind),
        }
    }

    fn rainbow(self) -> bool {
        matches!(
            self,
            Self::Creature {
                look: Appearance {
                    preset: Preset::Rainbow,
                    ..
                },
                ..
            }
        )
    }

    // Shot scripts and the model bench construct the same public view.
    pub(super) fn configure(self, entity: &mut rustcraft_survival::life::ActorView, tick: u32) {
        entity.form = self.form();
        let Self::Creature { kind, young, look } = self else {
            return;
        };
        match look.preset {
            Preset::Saddled => entity.set_saddled(true),
            Preset::Powered => entity.set_powered(true),
            Preset::Bonded => *entity = entity.clone().with_companion_pose(true, false),
            Preset::Rainbow => entity.set_rainbow_wool(Some(tick)),
            Preset::Cracks(level) => entity.health = [100, 74, 49, 24][usize::from(level)],
            Preset::Plain => {}
        }
        if matches!(kind, Creature::Slime | Creature::MagmaCube) {
            let units = match look.form {
                _ if young => 1,
                Form::Cube { units } => units,
                _ => 4,
            };
            entity.set_cube_size(units);
        }
    }

    pub(super) fn form(self) -> Form {
        match self {
            Self::Fish(fish) => fish.into(),
            Self::Creature { look, .. } => look.form,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Projectile {
    Arrow,
    Snowball,
    Egg,
    Pearl,
    Splash,
    GhastFireball,
    BlazeFireball,
    SkeletonArrow,
    GolemSnowball,
    Spit,
    ShulkerBullet,
    WindCharge,
    Trident,
    IceBall,
    Skull,
    BlueSkull,
    DragonFireball,
    Fangs,
}

impl Projectile {
    pub(super) const ALL: [Self; 18] = [
        Self::Arrow,
        Self::Snowball,
        Self::Egg,
        Self::Pearl,
        Self::Splash,
        Self::GhastFireball,
        Self::BlazeFireball,
        Self::SkeletonArrow,
        Self::GolemSnowball,
        Self::Spit,
        Self::ShulkerBullet,
        Self::WindCharge,
        Self::Trident,
        Self::IceBall,
        Self::Skull,
        Self::BlueSkull,
        Self::DragonFireball,
        Self::Fangs,
    ];

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Arrow => "Arrow",
            Self::Snowball => "Snowball",
            Self::Egg => "Egg",
            Self::Pearl => "Pearl",
            Self::Splash => "Splash",
            Self::GhastFireball => "GhastFireball",
            Self::BlazeFireball => "BlazeFireball",
            Self::SkeletonArrow => "SkeletonArrow",
            Self::GolemSnowball => "GolemSnowball",
            Self::Spit => "Spit",
            Self::ShulkerBullet => "ShulkerBullet",
            Self::WindCharge => "WindCharge",
            Self::Trident => "Trident",
            Self::IceBall => "IceBall",
            Self::Skull => "Skull",
            Self::BlueSkull => "BlueSkull",
            Self::DragonFireball => "DragonFireball",
            Self::Fangs => "Fangs",
        }
    }

    pub(super) fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.name() == name)
    }

    pub(super) fn body(self, velocity: [f32; 3]) -> Body {
        let item = match self {
            Self::WindCharge
            | Self::Trident
            | Self::Spit
            | Self::IceBall
            | Self::Skull
            | Self::BlueSkull
            | Self::DragonFireball
            | Self::Fangs => {
                use rustcraft_survival::life::ShotKind;
                let kind = match self {
                    Self::WindCharge => ShotKind::WindCharge,
                    Self::Trident => ShotKind::Trident,
                    Self::IceBall => ShotKind::IceBall,
                    Self::Spit => ShotKind::Spit,
                    Self::Skull => ShotKind::Skull,
                    Self::BlueSkull => ShotKind::BlueSkull,
                    Self::DragonFireball => ShotKind::DragonFireball,
                    Self::Fangs => ShotKind::Fangs,
                    _ => unreachable!(),
                };
                return Body::Shot {
                    kind,
                    velocity: if self == Self::Fangs {
                        [0.; 3]
                    } else {
                        velocity
                    },
                };
            }
            Self::ShulkerBullet => return Body::ShulkerBullet { velocity },
            Self::SkeletonArrow | Self::GolemSnowball => {
                return Body::Missile {
                    velocity,
                    arrow: self == Self::SkeletonArrow,
                };
            }
            Self::Arrow => 262,
            Self::Snowball => 332,
            Self::Egg => 344,
            Self::Pearl => 368,
            Self::Splash => 373,
            Self::GhastFireball => 51,
            Self::BlazeFireball => 377,
        };
        Body::Thrown { velocity, item }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Actor {
    Mob(Mob),
    Projectile(Projectile),
    Dragon,
    Eye,
}

impl Actor {
    fn can_carry_chest(self) -> bool {
        matches!(self, Self::Mob(Mob::Creature {kind, young:false, ..}) if kind.pack_slots()>0)
    }

    fn can_harness(self) -> bool {
        matches!(
            self,
            Self::Mob(Mob::Creature {
                kind: Creature::HappyGhast,
                young: false,
                ..
            })
        )
    }

    fn can_decorate(self) -> bool {
        matches!(self,Self::Mob(Mob::Creature{kind,young:false,..}) if TackSlot::can_decorate(kind))
    }

    fn nautilus(self) -> bool {
        matches!(self, Self::Mob(Mob::Creature { kind, .. }) if kind.nautilus())
    }

    fn wears(self, slot: TackSlot) -> bool {
        matches!(self,Self::Mob(Mob::Creature{kind,young:false,..}) if slot.allowed(kind))
    }

    fn all() -> impl Iterator<Item = Self> {
        Mob::all()
            .map(Self::Mob)
            .chain([Self::Dragon])
            .chain(Projectile::ALL.into_iter().map(Self::Projectile))
            .chain([Self::Eye])
    }

    fn is_mob(self) -> bool {
        matches!(self, Self::Mob(_) | Self::Dragon)
    }

    fn parse(key: &str) -> Result<Self> {
        Self::all()
            .find(|actor| actor.key() == key)
            .with_context(|| {
                format!("Unknown actor '{key}'. Use mob:NAME or projectile:NAME from actors list")
            })
    }

    fn name(self) -> &'static str {
        match self {
            Self::Mob(m) => m.name(),
            Self::Projectile(p) => p.name(),
            Self::Dragon => "Dragon",
            Self::Eye => "Eye",
        }
    }

    fn key(self) -> String {
        let group = if self.is_mob() { "mob" } else { "projectile" };
        format!("{group}:{}", self.name())
    }

    fn title(self) -> String {
        match self {
            Self::Dragon => "Ender Dragon".into(),
            Self::Eye => "Flying Eye".into(),
            Self::Projectile(Projectile::Pearl) => "Ender pearl".into(),
            Self::Projectile(Projectile::Splash) => "Splash potion".into(),
            _ => {
                let mut words = String::new();
                for c in self.name().chars() {
                    if c.is_uppercase() && !words.is_empty() {
                        words.push(' ');
                    }
                    words.push(c);
                }
                words
            }
        }
    }

    // Measure the model at the origin before moving it onto the turntable.
    fn at_origin(self, seed: u64, frame: u32) -> (Cast, encounter::View) {
        let mut cast = Cast::default();
        let mut view = encounter::View::default();
        match self {
            Self::Mob(Mob::Fish(fish)) => {
                let mut display = rustcraft_survival::life::schools::FishView::default();
                cast.entities.push(display.staged(fish, 1, [0.; 3]));
            }
            Self::Mob(mob) => {
                let health = match mob.body() {
                    Body::Creature(kind) | Body::Young(kind) => kind.species().health,
                    _ => 1,
                };
                cast.entity([0.; 3], mob.body(), health);
                mob.configure(&mut cast.entities[0], frame);
            }
            Self::Projectile(p) => {
                cast.entity([0.; 3], p.body([0., 0., -1.]), 1);
                if matches!(p, Projectile::WindCharge | Projectile::Fangs) {
                    let period = if p == Projectile::Fangs { 22 } else { 20 };
                    for _ in 0..frame % period {
                        cast.entities[0].stage_bow_step();
                    }
                    cast.entities[0].at = [0.; 3];
                }
            }
            Self::Dragon => {
                view.dragon = Some(Dragon::staged(
                    seed,
                    [0.; 3],
                    [0., 0., -1.],
                    u64::from(frame),
                ));
            }
            Self::Eye => view.eyes.push([0.; 3]),
        }
        (cast, view)
    }

    fn infected(self) -> bool {
        matches!(
            self,
            Self::Mob(Mob::Creature {
                kind: Creature::Zombie,
                look: Appearance {
                    form: Form::Infected(_),
                    ..
                },
                ..
            })
        )
    }

    fn archer(self) -> bool {
        matches!(
            self,
            Self::Mob(Mob::Creature {
                kind: Creature::Skeleton
                    | Creature::Stray
                    | Creature::Bogged
                    | Creature::Parched
                    | Creature::Illusioner,
                young: false,
                ..
            })
        )
    }

    fn bee(self) -> bool {
        matches!(
            self,
            Self::Mob(Mob::Creature {
                kind: Creature::Bee,
                ..
            })
        )
    }

    fn moving(self, movement: rustcraft_survival::life::species::Movement) -> bool {
        matches!(self, Self::Mob(Mob::Creature { kind, .. }) if kind.species().movement == movement)
    }

    fn hovers(self) -> bool {
        self.moving(rustcraft_survival::life::species::Movement::Fly)
            || self.bee()
            || matches!(
                self,
                Self::Mob(Mob::Creature {
                    kind: Creature::HappyGhast,
                    ..
                })
            )
    }

    fn young_name(self) -> Option<&'static str> {
        let Self::Mob(Mob::Creature { kind, .. }) = self else {
            return None;
        };
        match kind {
            Creature::Slime | Creature::MagmaCube => Some("Small"),
            Creature::Frog => Some("Tadpole"),
            Creature::HappyGhast => Some("Ghastling"),
            Creature::Sniffer => Some("Snifflet"),
            Creature::Turtle => Some("Hatchling"),
            _ => None,
        }
    }

    fn glow_squid(self) -> bool {
        matches!(
            self,
            Self::Mob(Mob::Creature {
                kind: Creature::GlowSquid,
                ..
            })
        )
    }

    fn swims(self) -> bool {
        self.moving(rustcraft_survival::life::species::Movement::Swim)
            || self.glow_squid()
            || matches!(
                self,
                Self::Mob(
                    Mob::Fish(_)
                        | Mob::Creature {
                            kind: Creature::Frog,
                            young: true,
                            ..
                        }
                )
            )
    }

    fn walks(self) -> bool {
        use rustcraft_survival::life::species::Movement;
        // A cube has no stride. Empty cubes expose the vertical Hop
        // exercise, and a swallowed block prevents even that jump.
        if matches!(
            self,
            Self::Mob(Mob::Creature {
                kind: Creature::Slime | Creature::MagmaCube | Creature::SulfurCube,
                ..
            })
        ) {
            return false;
        }
        if actions::soldier(self).is_some() {
            return true;
        }
        if let Self::Mob(Mob::Creature { kind, .. }) = self
            && kind as usize > Creature::Shulker as usize
        {
            return matches!(
                kind.species().movement,
                Movement::Walk | Movement::Amphibious | Movement::Hop | Movement::Skim
            );
        }
        matches!(
            self,
            Self::Mob(
                Mob::Creature {
                    kind: Creature::Frog,
                    young: false,
                    ..
                } | Mob::Creature {
                    kind: Creature::Sniffer
                        | Creature::Turtle
                        | Creature::Chicken
                        | Creature::Creeper
                        | Creature::Zombie
                        | Creature::Skeleton
                        | Creature::Bogged
                        | Creature::Stray
                        | Creature::Villager
                        | Creature::Pigman
                        | Creature::Enderman
                        | Creature::Spider
                        | Creature::CaveSpider
                        | Creature::Silverfish
                        | Creature::SnowGolem
                        | Creature::Cow
                        | Creature::Horse
                        | Creature::Mooshroom
                        | Creature::Sheep
                        | Creature::Pig
                        | Creature::Wolf,
                    ..
                }
            )
        )
    }

    fn snippet(self) -> String {
        match self {
            Self::Mob(mob) => {
                let form = if matches!(mob.body(), Body::Young(_)) {
                    "young"
                } else {
                    "mob"
                };
                let mut line = format!("{form} fern {}", mob.name());
                if let Mob::Fish(fish) = mob {
                    line.push_str(&fish::snippet(fish));
                } else if mob.name() == "Shulker" {
                    let shell = mob.form().shell();
                    line.push_str(&format!(" {}", SUPPORTS[usize::from(shell.face)]));
                    if shell.open {
                        line.push_str(" open");
                    }
                    if let Some(dye) = shell.dye {
                        line.push_str(&format!(" dye {dye}"));
                    }
                } else if self.bee() {
                    let bee = mob.form().bee();
                    for (active, word) in [
                        (bee.nectar, " nectar"),
                        (bee.angry, " angry"),
                        (bee.spent, " spent"),
                    ] {
                        if active {
                            line.push_str(word);
                        }
                    }
                } else if self.glow_squid() {
                    match mob.form() {
                        DIMMED => line.push_str(" dim"),
                        INK_BURST => line.push_str(" ink"),
                        _ => (),
                    }
                } else if let Mob::Creature {
                    kind: Creature::Villager | Creature::Zombie,
                    young,
                    look:
                        Appearance {
                            form: Form::Villager { outfit, .. } | Form::Infected(outfit),
                            ..
                        },
                } = mob
                {
                    line.push_str(&format!(" biome {}", outfit.origin.name()));
                    if !young {
                        line.push_str(&format!(" job {}", outfit.profession.name()));
                    }
                } else if matches!(
                    mob,
                    Mob::Creature {
                        kind: Creature::Horse,
                        ..
                    }
                ) {
                    let [coat, marks] = horse::names(mob.form().horse().unwrap());
                    line.push_str(&format!(" coat {coat} marking {marks}"));
                } else if let Mob::Creature { kind, young, look } = mob
                    && forms::applies(kind)
                {
                    forms::write(&mut line, kind, young, look);
                } else {
                    if mob.form().coat() != 0 {
                        line.push_str(&format!(" dye {}", mob.form().coat()));
                    }
                    if mob.form().shorn() {
                        line.push_str(" shorn");
                    }
                    if mob.rainbow() {
                        line.push_str(" jeb_");
                    }
                }
                let y = if matches!(
                    mob,
                    Mob::Creature {
                        kind: Creature::Ghast
                            | Creature::Shulker
                            | Creature::HappyGhast
                            | Creature::GlowSquid
                            | Creature::Bee,
                        ..
                    }
                ) {
                    1
                } else {
                    0
                };
                line.push_str(&format!("\npose fern 0, {y}, 0"));
                line
            }
            Self::Projectile(p) => format!("projectile orb {}\npose orb -1, 1.2, 0", p.name()),
            Self::Dragon => "mob D Dragon\npose D 0, 6, -2".into(),
            Self::Eye => "projectile E Eye\npose E -1, 1.2, 0".into(),
        }
    }

    fn shot(self) -> String {
        let (field, camera, end) = match self {
            Self::Mob(Mob::Creature {
                kind: Creature::HappyGhast,
                young: false,
                ..
            }) => (
                12,
                "camera -5, 4, -9 | 0, 3, 0 | 43\nat 60 camera smooth 5, 4, -9 | 0, 3, 0 | 43",
                "",
            ),
            Self::Mob(
                Mob::Creature {
                    kind: Creature::Frog,
                    ..
                }
                | Mob::Creature {
                    kind: Creature::Turtle,
                    young: true,
                    ..
                },
            ) => (
                8,
                "camera -0.7, 0.6, -1.3 | 0, 0.18, 0 | 43\nat 60 camera smooth 0.7, 0.6, -1.3 | 0, 0.18, 0 | 43",
                "",
            ),
            Self::Mob(_) => (
                8,
                "camera -3, 1.8, -5.5 | 0, 1.05, 0 | 43\nat 60 camera smooth 3, 1.6, -5.5 | 0, 1.05, 0 | 43",
                "",
            ),
            Self::Dragon => (
                22,
                "camera -8, 10, 16 | 0, 6, 0 | 42\nat 60 camera smooth 7, 8, 18 | 0, 6, 0 | 42",
                "\nat 60 pose D linear 0, 6, 2",
            ),
            Self::Projectile(_) | Self::Eye => (
                8,
                "camera 0, 1.6, 3 | 0, 1.2, 0 | 43",
                if self == Self::Eye {
                    "\nat 60 pose E linear 1, 1.2, 0"
                } else {
                    "\nat 60 pose orb linear 1, 1.2, 0"
                },
            ),
        };
        format!(
            "film 1\nsize 960 540\nfps 30\n\nshot Study 60\nworld 16427 805 69 -660 2\nstage meadow {field} {field}\n{camera}\n{}{end}\n",
            self.snippet()
        )
    }
}

pub(super) fn listing() -> serde_json::Value {
    use serde_json::json;
    let mut mobs = Vec::new();
    let mut projectiles = Vec::new();
    for actor in Actor::all() {
        let mut row = json!({"name":actor.name(),"key":actor.key()});
        #[cfg(target_arch = "wasm32")]
        {
            row["title"] = json!(actor.title());
        }
        if actor.is_mob() {
            row["young"] = json!(false);
            if let Actor::Mob(Mob::Creature { kind, look, .. }) = actor {
                row["young"] = json!(young_form(kind) && !look.adult_only());
                if forms::applies(kind) {
                    forms::describe(&mut row, kind);
                }
            }
            row["fleece"] = json!(matches!(
                actor,
                Actor::Mob(Mob::Creature {
                    kind: Creature::Sheep,
                    ..
                })
            ));
            row["walk"] = json!(actor.walks());
            if actor.swims() {
                row["swim"] = json!(true);
            }
            for exercise in display::Exercise::ALL {
                if exercise.supports(actor) {
                    row[exercise.key()] = json!(true);
                    if matches!(exercise, display::Exercise::Feign | display::Exercise::Curl) {
                        let mut display = Display::new(actor);
                        display.exercise = Some(exercise);
                        row[format!("{}_frames", exercise.key())] = json!(display.frames());
                    }
                }
            }
            if actor.name() == "SulfurCube" {
                // The selector enables ignition only for an adult carrying TNT.
                row["ignite"] = json!(true);
                row["ignite_frames"] = json!(140);
            }
            if row["fleece"] == true {
                row["rainbow_frames"] = json!(400);
                #[cfg(target_arch = "wasm32")]
                {
                    row["colors"] = json!(rustcraft_survival::fish::COLORS);
                }
            }
            if let Actor::Mob(Mob::Fish(fish)) = actor {
                fish::properties(fish, &mut row);
            }
            if let Some(name) = actor.young_name() {
                row["young_name"] = json!(name);
            }
            actions::describe(actor, &mut row);
            if actor.archer() {
                let mut attack = Display::new(actor);
                attack.shoot = true;
                row["shoot"] = json!(true);
                row["shoot_frames"] = json!(attack.frames());
            }
            if actor.hovers() {
                row["hover"] = json!(true);
            }
            if actor.name() == "Shulker" {
                row["young"] = json!(false);
                row["shell_dyes"] = json!(rustcraft_survival::fish::COLORS);
                row["appearances"] = json!(
                    SUPPORTS
                        .iter()
                        .flat_map(|side| [side.to_string(), format!("{side} open")])
                        .collect::<Vec<_>>()
                );
            }
            if actor.bee() {
                row["appearances"] =
                    json!(["nectar", "angry", "nectar angry", "spent", "nectar spent"]);
            }
            if actor.glow_squid() {
                row["appearances"] = json!(["dim", "ink"]);
            }
            if actor.name() == "Horse" {
                row["coats"] = json!(horse::COATS);
                row["markings"] = json!(horse::MARKINGS);
            }
            if actor.can_carry_chest() {
                row["chest"] = json!(true);
            }
            if actor.can_harness() {
                row["harness"] = json!(rustcraft_survival::fish::COLORS);
                row["goggles"] = json!(true);
            }
            if actor.can_decorate() {
                row["carpet"] = json!(rustcraft_survival::fish::COLORS);
            }
            if actor.wears(TackSlot::Armor) {
                row["armor"] = json!(horse::plates(actor.nautilus()));
            }
            if actor.wears(TackSlot::Saddle) {
                row["saddle"] = json!(true);
            }
            if actor.infected() {
                row["curing"] = json!(true);
            }
            if actor.infected()
                || matches!(
                    actor,
                    Actor::Mob(Mob::Creature {
                        kind: Creature::Villager,
                        ..
                    })
                )
            {
                row["biomes"] = json!(Origin::ALL);
                row["professions"] = json!(Profession::ALL);
            }
            mobs.push(row);
        } else {
            if actor == Actor::Projectile(Projectile::Fangs) {
                row["frames"] = json!(Display::new(actor).frames());
            }
            projectiles.push(row);
        }
    }
    json!({"format":1,"size":display::SIZE,"frames":display::FRAMES,"fps":20,"mobs":mobs,"projectiles":projectiles})
}

#[cfg(not(target_arch = "wasm32"))]
fn save(stage: &mut Stage, display: Display, path: &Path) -> Result<()> {
    ensure!(
        path.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("png")),
        "Choose a .png file"
    );
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    let pixels = display.image(stage)?;
    pixels.write_to(&mut temp, image::ImageFormat::Png)?;
    temp.persist_noclobber(path)
        .context("Choose a new file in an existing directory")?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn preview(
    config: &WgpuConfiguration,
    art: &Art,
    key: &str,
    options: &[OsString],
    path: &Path,
) -> Result<()> {
    let display = Display::parse(key, options)?;
    let state = export::headless(config)?;
    let mut stage = Stage::new(&egui::Context::default(), state, art);
    save(&mut stage, display, path)
}

#[cfg(test)]
mod tests;
