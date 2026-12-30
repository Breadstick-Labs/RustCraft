//! The state of an individual, independent of its species and equipment.
//! A variant belongs to one family. Display-only cues live in ActorView.
use super::{Actor, Body, Creature, ShotKind, ShulkerShell, Swallowed, horses, villagers};
use crate::fish::{Fish, Puff, Size};
use serde::{Deserialize, Serialize};

mod legacy;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Form {
    /// An unmarked individual. This also preserves the old default size
    /// and health of cubes spawned before explicit sizes were recorded.
    #[default]
    Natural,
    Breed {
        coat: u8,
        voice: u8,
    },
    Wool {
        dye: u8,
        shorn: bool,
    },
    Sheared,
    Goat {
        horns: Horns,
        screaming: bool,
    },
    Horse(horses::Coat),
    Villager {
        outfit: villagers::Outfit,
        exhausted: bool,
    },
    Infected(villagers::Outfit),
    Captain,
    Hanging,
    Transforming,
    Armadillo(Armadillo),
    Bee(Bee),
    Dolphin(Dolphin),
    GlowSquid {
        dark_ticks: u8,
        ink: bool,
    },
    Puffer(Puff),
    Salmon(Size),
    Tropical {
        colors: u8,
    },
    Shulker(ShulkerShell),
    CarriedBlock {
        slot: u8,
    },
    Sulfur(Swallowed),
    Copper {
        stage: u8,
        carrying: bool,
    },
    Constructed,
    Creaking {
        rooted: bool,
        still: bool,
        awake: bool,
    },
    Cube {
        units: u8,
    },
    Wither {
        spawn_ticks: u8,
    },
    Egg {
        color: u8,
    },
    Arrow {
        fire_ticks: u8,
    },
    Fangs {
        yaw: u8,
    },
    Display {
        pose: DisplayPose,
        yaw: u8,
    },
    Rocket {
        meta: u64,
        path: RocketPath,
        fuse: u8,
        sparks: u8,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum RocketPath {
    Rising,
    Straight,
    Attached,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum DisplayPose {
    #[default]
    Standing,
    Crouching,
    Waving,
    Striding,
}

impl DisplayPose {
    pub const ALL: [Self; 4] = [
        Self::Standing,
        Self::Crouching,
        Self::Waving,
        Self::Striding,
    ];
    pub const NAMES: [&'static str; 4] = ["standing", "crouching", "waving", "striding"];
}

impl Form {
    pub fn display_pose(self) -> DisplayPose {
        match self {
            Self::Display { pose, .. } => pose,
            _ => DisplayPose::Standing,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum Horns {
    #[default]
    Both,
    Left,
    Right,
    None,
}

impl Horns {
    pub const ALL: [Self; 4] = [Self::Both, Self::Left, Self::Right, Self::None];
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum Roll {
    #[default]
    Open,
    Closing,
    Closed,
    Opening,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Armadillo {
    pub roll: Roll,
    pub peeking: bool,
    pub brushed: bool,
    pub shed: bool,
    pub fed: bool,
    pub deflected: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bee {
    pub nectar: bool,
    pub angry: bool,
    pub spent: bool,
    pub foraging: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dolphin {
    pub wet: bool,
    pub breaching: bool,
    pub playing: bool,
    pub guiding: bool,
    pub fed: bool,
}

impl From<Fish> for Form {
    fn from(fish: Fish) -> Self {
        match fish {
            Fish::Cod => Self::Natural,
            Fish::Salmon(size) => Self::Salmon(size),
            Fish::Pufferfish(puff) => Self::Puffer(puff),
            Fish::Tropical(t) => Self::Tropical { colors: t.colors },
        }
    }
}

impl Form {
    pub fn coat(self) -> u8 {
        match self {
            Self::Breed { coat, .. } => coat,
            Self::Display { pose, .. } => pose as u8,
            Self::Wool { dye, .. } => dye,
            Self::Goat { horns, .. } => horns as u8,
            Self::Captain | Self::Sheared => 1,
            Self::Copper { stage, .. } => stage,
            _ => 0,
        }
    }

    pub fn voice(self) -> u8 {
        match self {
            Self::Breed { voice, .. } => voice,
            Self::Goat { screaming, .. } => u8::from(screaming),
            _ => 0,
        }
    }

    pub fn breed(kind: Creature, coat: u8, voice: u8) -> Self {
        use Creature::*;
        match kind {
            k if k.is_display() && voice == 0 && usize::from(coat) < DisplayPose::ALL.len() => {
                Self::Display {
                    pose: DisplayPose::ALL[usize::from(coat)],
                    yaw: 0,
                }
            }
            Sheep => Self::Wool {
                dye: coat,
                shorn: false,
            },
            Goat if usize::from(coat) < Horns::ALL.len() && voice < 2 => Self::Goat {
                horns: Horns::ALL[usize::from(coat)],
                screaming: voice == 1,
            },
            Bogged | SnowGolem if coat == 1 => Self::Sheared,
            Pillager | Vindicator if coat == 1 => Self::Captain,
            CopperGolem => Self::Copper {
                stage: coat,
                carrying: false,
            },
            _ if coat == 0 && voice == 0 => Self::Natural,
            _ => Self::Breed { coat, voice },
        }
    }

    pub fn shorn(self) -> bool {
        matches!(self, Self::Wool { shorn: true, .. } | Self::Sheared)
    }

    pub fn swallowed(self) -> Option<Swallowed> {
        if let Self::Sulfur(group) = self {
            Some(group)
        } else {
            None
        }
    }

    pub fn puff(self) -> Puff {
        if let Self::Puffer(puff) = self {
            puff
        } else {
            Puff::Calm
        }
    }

    pub fn fish_colors(self) -> u8 {
        match self {
            Self::Salmon(size) => size as u8,
            Self::Puffer(puff) => puff as u8,
            Self::Tropical { colors } => colors,
            _ => 0,
        }
    }

    pub fn bee(self) -> Bee {
        if let Self::Bee(state) = self {
            state
        } else {
            Bee::default()
        }
    }

    pub fn dolphin(self) -> Dolphin {
        if let Self::Dolphin(state) = self {
            state
        } else {
            Dolphin::default()
        }
    }

    pub fn shell(self) -> ShulkerShell {
        if let Self::Shulker(state) = self {
            state
        } else {
            ShulkerShell::default()
        }
    }

    pub fn armor(self) -> Armadillo {
        if let Self::Armadillo(state) = self {
            state
        } else {
            Armadillo::default()
        }
    }

    pub fn horns(self) -> Horns {
        if let Self::Goat { horns, .. } = self {
            horns
        } else {
            Horns::Both
        }
    }

    pub fn spawn_ticks(self) -> u8 {
        if let Self::Wither { spawn_ticks } = self {
            spawn_ticks
        } else {
            0
        }
    }

    pub fn egg_color(self) -> u8 {
        if let Self::Egg { color } = self {
            color
        } else {
            0
        }
    }

    pub fn fire_ticks(self) -> u8 {
        if let Self::Arrow { fire_ticks } = self {
            fire_ticks
        } else {
            0
        }
    }

    pub fn block_slot(self) -> u8 {
        if let Self::CarriedBlock { slot } = self {
            slot
        } else {
            0
        }
    }

    pub fn horse(self) -> Option<horses::Coat> {
        match self {
            Self::Horse(coat) => Some(coat),
            Self::Natural => horses::Coat::from_code(0),
            _ => None,
        }
    }
}

impl Actor {
    pub fn valid_form(&self) -> bool {
        use Creature::*;
        let kind = match self.body {
            Body::OminousItem { age, delay, .. } => {
                return self.form == Form::Natural && (60..=120).contains(&delay) && age < delay;
            }
            Body::Vehicle(kind, _) => {
                return self.form == Form::Natural && super::cages::valid_vehicle(kind);
            }
            Body::Thrown {
                item: crate::fireworks::ROCKET,
                ..
            } => {
                let Form::Rocket {
                    meta, fuse, sparks, ..
                } = self.form
                else {
                    return false;
                };
                return crate::fireworks::Rocket::read(meta).is_some_and(|r| {
                    (fuse > 0 && fuse <= (1 + r.flight) * 10 + 11 && sparks == 0)
                        || (fuse == 0 && r.stars > 0 && (1..=20).contains(&sparks))
                });
            }
            _ if self.form == Form::Natural => return true,
            Body::Creature(kind) | Body::Young(kind) => kind,
            Body::Thrown { item: 344, .. } => {
                return matches!(self.form, Form::Egg { color: 0..=2 });
            }
            Body::Thrown { item: 262, .. } | Body::Missile { arrow: true, .. } => {
                return matches!(self.form, Form::Arrow { .. });
            }
            Body::Shot {
                kind: ShotKind::Fangs,
                ..
            } => return matches!(self.form, Form::Fangs { .. }),
            _ => return false,
        };
        let adult = matches!(self.body, Body::Creature(_));
        match self.form {
            Form::Natural => true,
            Form::Breed { coat, voice } => {
                !kind.is_display()
                    && !matches!(
                        kind,
                        Goat | Slime
                            | MagmaCube
                            | Bogged
                            | SnowGolem
                            | CopperGolem
                            | IronGolem
                            | Pillager
                            | Vindicator
                    )
                    && usize::from(coat) < kind.coats().len()
                    && (voice == 0 || usize::from(voice) < kind.voices().len())
            }
            Form::Wool { dye, .. } => kind == Sheep && dye < 16,
            Form::Sheared => matches!(kind, SnowGolem | Bogged),
            Form::Goat { .. } => kind == Goat,
            Form::Horse(_) => kind == Horse,
            Form::Villager { .. } => kind == Villager,
            Form::Infected(outfit) => {
                kind == Zombie && (adult || outfit.profession == villagers::Profession::Unemployed)
            }
            Form::Captain => adult && matches!(kind, Pillager | Vindicator),
            Form::Hanging => kind == Bat,
            Form::Transforming => matches!(
                kind,
                Zombie | Drowned | Frostbite | Husk | Skeleton | Hoglin | Piglin | PiglinBrute
            ),
            Form::Armadillo(_) => kind == Creature::Armadillo,
            Form::Bee(bee) => kind == Creature::Bee && !(bee.angry && bee.spent),
            Form::Dolphin(_) => kind == Creature::Dolphin,
            Form::GlowSquid { dark_ticks, ink } => {
                kind == GlowSquid && dark_ticks <= 100 && (!ink || dark_ticks > 80)
            }
            Form::Puffer(_) => kind == Pufferfish,
            Form::Salmon(_) => kind == Salmon,
            Form::Tropical { .. } => kind == TropicalFish,
            Form::Shulker(shell) => {
                kind == Shulker && shell.face < 6 && shell.dye.is_none_or(|n| n < 16)
            }
            Form::CarriedBlock { slot } => adult && kind.held_block(slot).is_some(),
            Form::Sulfur(_) => kind == SulfurCube && adult,
            Form::Copper { stage, .. } => kind == CopperGolem && stage < 4,
            Form::Constructed => kind == IronGolem,
            Form::Creaking { .. } => kind == Creaking,
            Form::Cube { units } => kind.permits_cube_size(units) && adult == (units != 1),
            Form::Wither { spawn_ticks } => kind == Wither && spawn_ticks <= 220,
            Form::Display { .. } => adult && kind.is_display(),
            Form::Arrow { .. } | Form::Egg { .. } | Form::Fangs { .. } | Form::Rocket { .. } => {
                false
            }
        }
    }

    pub fn paint(&mut self, coat: u8) {
        if let Body::Creature(kind) | Body::Young(kind) = self.body {
            self.form = Form::breed(kind, coat, self.form.voice());
        }
    }

    pub fn set_shorn(&mut self, shorn: bool) {
        if matches!(
            self.body,
            Body::Creature(Creature::Sheep) | Body::Young(Creature::Sheep)
        ) {
            self.form = Form::Wool {
                dye: self.form.coat(),
                shorn,
            };
        }
    }

    pub fn set_horns(&mut self, horns: Horns) {
        self.form = Form::Goat {
            horns,
            screaming: self.form.voice() != 0,
        };
    }

    pub fn carry_copper(&mut self, carrying: bool) {
        self.form = Form::Copper {
            stage: self.form.coat(),
            carrying,
        };
    }

    pub fn set_patina(&mut self, stage: u8) {
        let carrying = matches!(self.form, Form::Copper { carrying: true, .. });
        self.form = Form::Copper { stage, carrying };
    }

    pub fn set_transforming(&mut self, shaking: bool) {
        self.form = if shaking {
            Form::Transforming
        } else {
            Form::Natural
        };
    }
}
