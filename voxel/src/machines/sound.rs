//! Short-lived, server-confirmed sounds. The device owns the transition,
//! so a blocked stroke, a failed click or a steady input stays silent.
use super::{Cell, Machines};
use crate::{Block, GardenSound, wood::Sound};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceSound {
    Lever(bool),
    Button(bool),
    WoodPlate(bool),
    StonePlate(bool),
    WoodDoor(bool),
    IronDoor(bool),
    Hatch(bool),
    Gate(bool),
    Piston(bool),
    Dispense,
    Empty,
    // Appended variants keep every earlier discriminant stable.
    SpeciesDoor(Sound, bool),
    SpeciesHatch(Sound, bool),
    SpeciesGate(Sound, bool),
    WoodFall(Sound),
    WoodButton(Sound, bool),
    SpeciesPlate(Sound, bool),
    WeightedPlate(bool),
    // True is the return to the original horizontal blade.
    Dripleaf(bool),
    GardenFall(GardenSound),
    BeamFall(Sound),
    ChainFall,
    // A living colony rings differently from a dead skeleton.
    CoralFall(bool),
    CopperFall(crate::CopperSound),
    CopperHinge { hatch: bool, open: bool },
    Apiary(ApiarySound),
    TripwireAttach,
    TripwireDetach,
    TripwireClick(bool),
    // True for brick and its cut profiles, false for packed earth.
    MudFall(bool),
    PotFall,
    ResourceFall(ResourceSound),
    CopperBulb(bool),
    SculkSensor(bool),
    SculkShriek,
    SculkBloom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResourceSound {
    Stone,
    Bone,
    Grass,
    Netherite,
    Debris,
    Deepslate,
    GoldOre,
    Glass,
    Cinnabar,
    Sulfur,
    ChiseledSoulshale,
    PackedIce,
    BlueIce,
    Snow,
}

impl ResourceSound {
    /// The source material is shared by contact sounds and damaging falls,
    /// including rotated, upper and waterlogged profiles.
    pub const fn of(block: Block) -> Option<Self> {
        Some(match block.launch_id() {
            4096
            | 4101
            | 4102
            | 4111..=4113
            | 4115..=4121
            | 4148..=4151
            | 4153
            | 4223
            | 4230
            | 4294
            | 4295 => Self::Stone,
            4097 => Self::Bone,
            4098 | 4099 | 4173 => Self::Grass,
            4100 => Self::Netherite,
            4103 => Self::Debris,
            4104..=4109 | 4226 => Self::Deepslate,
            4110 => Self::GoldOre,
            4114 | 4227 => Self::Glass,
            4122..=4134 => Self::Cinnabar,
            4135..=4147 | 4248 | 4249 => Self::Sulfur,
            4152 => Self::ChiseledSoulshale,
            4154..=4158 | 4171 => Self::PackedIce,
            4159..=4162 => Self::Snow,
            4172 => Self::BlueIce,
            4217 | 4219..=4222 => Self::Stone,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApiarySound {
    Enter,
    Exit,
    Shear,
    Work,
    Drip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceEvent {
    pub tick: u64,
    pub at: Cell,
    pub sound: DeviceSound,
}

impl DeviceSound {
    pub(super) fn fixture(b: Block, open: bool) -> Self {
        let group = b.wood_kind().map_or(Sound::Wood, |kind| kind.sound);
        match (b.launch_id(), group) {
            (228 | 229, _) => Self::CopperHinge {
                hatch: b.launch_id() == 229,
                open,
            },
            (71 | 4275, _) => Self::IronDoor(open),
            (64, Sound::Wood) => Self::WoodDoor(open),
            (96, Sound::Wood) => Self::Hatch(open),
            (107, Sound::Wood) => Self::Gate(open),
            (64, _) => Self::SpeciesDoor(group, open),
            (96, _) => Self::SpeciesHatch(group, open),
            (107, _) => Self::SpeciesGate(group, open),
            _ => unreachable!(),
        }
    }

    pub(super) fn button(b: Block, on: bool) -> Self {
        b.wood_kind()
            .map_or(Self::Button(on), |k| Self::WoodButton(k.sound, on))
    }
    pub(super) fn plate(b: Block, on: bool) -> Self {
        match b.wood_kind().map(|k| k.sound) {
            None => Self::WeightedPlate(on),
            Some(Sound::Wood) => Self::WoodPlate(on),
            Some(sound) => Self::SpeciesPlate(sound, on),
        }
    }
    pub fn before_switches(self) -> Self {
        match self {
            Self::WoodButton(_, on) => Self::Button(on),
            Self::SpeciesPlate(_, on) => Self::WoodPlate(on),
            Self::WeightedPlate(on) => Self::StonePlate(on),
            older => older,
        }
    }
    /// Older peers cannot deserialize sounds added with the expanded palette.
    pub const fn requires_block_palette(self) -> bool {
        matches!(
            self,
            Self::TripwireAttach
                | Self::TripwireDetach
                | Self::TripwireClick(_)
                | Self::MudFall(_)
                | Self::PotFall
                | Self::ResourceFall(_)
                | Self::SculkSensor(_)
                | Self::SculkShriek
                | Self::SculkBloom
                | Self::CopperBulb(_)
                | Self::CopperFall(crate::CopperSound::Chain | crate::CopperSound::Bulb)
        )
    }

    pub fn legacy(self) -> Option<Self> {
        Some(match self.before_switches() {
            Self::SpeciesDoor(_, v) => Self::WoodDoor(v),
            Self::SpeciesHatch(_, v) => Self::Hatch(v),
            Self::SpeciesGate(_, v) => Self::Gate(v),
            Self::WoodFall(_)
            | Self::Dripleaf(_)
            | Self::GardenFall(_)
            | Self::BeamFall(_)
            | Self::ChainFall
            | Self::CoralFall(_)
            | Self::CopperFall(_)
            | Self::CopperHinge { .. }
            | Self::Apiary(_)
            | Self::TripwireAttach
            | Self::TripwireDetach
            | Self::TripwireClick(_)
            | Self::MudFall(_)
            | Self::PotFall
            | Self::ResourceFall(_)
            | Self::SculkSensor(_)
            | Self::SculkShriek
            | Self::SculkBloom
            | Self::CopperBulb(_) => return None,
            old => old,
        })
    }
    pub fn pitch(self, seed: u32) -> f32 {
        use DeviceSound::*;
        let mix = seed as f32 / u32::MAX as f32;
        match self {
            Apiary(ApiarySound::Enter) => [0.7, 0.8][seed as usize % 2],
            Apiary(ApiarySound::Exit) => [0.9, 1., 1.1][seed as usize % 3],
            Apiary(ApiarySound::Shear) => [1., 0.8, 0.9][seed as usize % 3],
            Apiary(ApiarySound::Drip) => [0.7, 0.9][seed as usize % 2],
            SculkSensor(_) => 0.8 + 0.2 * mix,
            SculkShriek | SculkBloom => 0.6 + 0.4 * mix,
            CopperBulb(false) => 0.75,
            TripwireAttach => 0.7,
            TripwireDetach => 12. / (11. - 2. * mix),
            TripwireClick(true) | WoodButton(_, true) => 0.6,
            TripwireClick(false) | WoodButton(_, false) => 0.5,
            WoodPlate(true) | SpeciesPlate(_, true) => 0.8,
            WoodPlate(false) | SpeciesPlate(_, false) => 0.7,
            WeightedPlate(true) => 0.75,
            WeightedPlate(false) => 0.65,
            Dripleaf(_) => 0.8 + 0.4 * mix,
            ResourceFall(ResourceSound::Cinnabar | ResourceSound::Sulfur) => 1.,
            GardenFall(GardenSound::SmallDripleaf) => 0.9,
            GardenFall(GardenSound::MossCarpet) => 0.825,
            GardenFall(_) | WoodFall(_) | BeamFall(_) | ChainFall | CoralFall(_)
            | CopperFall(_) | MudFall(_) | PotFall | ResourceFall(_) => 0.75,
            SpeciesGate(Sound::Cherry | Sound::Bamboo, _) => 0.99 + 0.11 * mix,
            WoodDoor(_) | Hatch(_) | Gate(_) | SpeciesDoor(..) | SpeciesHatch(..)
            | SpeciesGate(..) => 0.9 + 0.1 * mix,
            // Two of the five copper-door opening voices ring higher.
            CopperHinge {
                hatch: false,
                open: true,
            } if seed % 5 >= 3 => 0.99 + 0.11 * mix,
            CopperHinge { .. } => 0.9 + 0.1 * mix,
            _ => 1.,
        }
    }

    /// Relative source level, before distance attenuation and the sound slider.
    pub fn volume(self) -> f32 {
        use DeviceSound::*;
        match self {
            SculkSensor(true) => 0.73,
            SculkSensor(false) => 0.62,
            SculkShriek => 1.7,
            SculkBloom => 0.5,
            WoodButton(Sound::Cherry, _) => 0.4,
            TripwireAttach | TripwireDetach | TripwireClick(_) => 0.4,
            ResourceFall(ResourceSound::Cinnabar | ResourceSound::Sulfur) => 1.,
            MudFall(false) => 0.15,
            MudFall(true) => 0.25,
            Lever(_) | Button(_) | WoodPlate(_) | StonePlate(_) | WoodButton(..)
            | SpeciesPlate(..) | WeightedPlate(_) => 0.3,
            SpeciesDoor(Sound::Nether, _) | SpeciesGate(Sound::Nether, _) | SpeciesHatch(..) => 1.,
            WoodDoor(_) | IronDoor(_) | Hatch(_) | Gate(_) | SpeciesDoor(..) | SpeciesGate(..) => {
                0.9
            }
            GardenFall(GardenSound::MossCarpet | GardenSound::SmallDripleaf) => 0.45,
            Piston(_) | WoodFall(_) | GardenFall(_) | BeamFall(_) | ChainFall | CoralFall(_)
            | CopperFall(_) | PotFall | ResourceFall(_) => 0.5,
            Apiary(ApiarySound::Work) => 0.6,
            Apiary(ApiarySound::Drip) => 0.18,
            Apiary(ApiarySound::Shear) => 0.8,
            Apiary(ApiarySound::Enter | ApiarySound::Exit)
            | Dispense
            | Empty
            | Dripleaf(_)
            | CopperBulb(_)
            | CopperHinge { .. } => 1.,
        }
    }
}

impl DeviceEvent {
    const HISTORY: usize = 512;
    pub const WINDOW: u64 = crate::SOUND_WINDOW;
    pub const PER_LISTENER: usize = 32;

    pub fn radius(self) -> f32 {
        match self.sound {
            DeviceSound::Piston(_) | DeviceSound::Apiary(ApiarySound::Drip) => 8.,
            DeviceSound::Apiary(ApiarySound::Enter | ApiarySound::Exit) => 14.,
            DeviceSound::CopperBulb(_) => 6.,
            DeviceSound::Apiary(ApiarySound::Work) | DeviceSound::SculkBloom => 12.,
            _ => 16.,
        }
    }

    pub fn gain(self, feet: [f32; 3]) -> Option<f32> {
        let distance_sq: f32 = self
            .at
            .into_iter()
            .zip(feet)
            .map(|(cell, point)| (cell as f32 + 0.5 - point).powi(2))
            .sum();
        let radius = self.radius();
        (distance_sq < radius * radius).then(|| 1. - distance_sq.sqrt() / radius)
    }
}

impl Machines {
    /// Use the same bounded, per-listener event history for the contact
    /// of a falling actor. This is distinct from a gate or panel moving.
    pub fn landing(&mut self, tick: u64, at: Cell, material: Block) {
        let sound = match material.launch_id() {
            214 | 254 => DeviceSound::ChainFall,
            216 => DeviceSound::CoralFall(material.variant() < 5),
            218..=221 | 224..=229 | 4163..=4170 | 4309..=4316 => {
                DeviceSound::CopperFall(material.copper().unwrap().sound)
            }
            236 | 237 => DeviceSound::WoodFall(Sound::Wood),
            242 => DeviceSound::MudFall(false),
            243..=246 => DeviceSound::MudFall(true),
            249 => DeviceSound::PotFall,
            213 => DeviceSound::BeamFall(material.wood_kind().unwrap().sound),
            5 | 64 | 85 | 96 | 107 | 138 | 141 | 204 | 205 => {
                let Some(wood) = material.wood_kind() else {
                    return;
                };
                DeviceSound::WoodFall(wood.sound)
            }
            _ => {
                let Some(resource) = ResourceSound::of(material) else {
                    return;
                };
                DeviceSound::ResourceFall(resource)
            }
        };
        self.emit(tick, at, sound);
    }
    pub fn apiary(&mut self, tick: u64, at: Cell, sound: ApiarySound) {
        self.emit(tick, at, DeviceSound::Apiary(sound));
    }
    pub fn dripleaf(&mut self, tick: u64, at: Cell, up: bool) {
        self.emit(tick, at, DeviceSound::Dripleaf(up));
    }

    pub fn garden_landing(&mut self, tick: u64, at: Cell, sound: GardenSound) {
        self.emit(tick, at, DeviceSound::GardenFall(sound));
    }

    pub(super) fn emit(&mut self, tick: u64, at: Cell, sound: DeviceSound) {
        if self.sounds.len() >= DeviceEvent::HISTORY {
            self.sounds.pop_front();
        }
        self.sounds.push_back(DeviceEvent { tick, at, sound });
    }

    /// Newest first. Distant activity does not consume the listener's allowance.
    pub fn audible_devices(
        &self,
        now: u64,
        feet: [f32; 3],
    ) -> impl Iterator<Item = DeviceEvent> + '_ {
        self.sounds
            .iter()
            .rev()
            .copied()
            .take_while(move |s| now.wrapping_sub(s.tick) < DeviceEvent::WINDOW)
            .filter(move |s| s.gain(feet).is_some())
            .take(DeviceEvent::PER_LISTENER)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tripwire_and_impact_levels_and_tuning_are_source_relative() {
        use DeviceSound::*;
        for (sound, volume, low, high) in [
            (TripwireAttach, 0.4, 0.7, 0.7),
            (TripwireDetach, 0.4, 12. / 11., 4. / 3.),
            (TripwireClick(true), 0.4, 0.6, 0.6),
            (TripwireClick(false), 0.4, 0.5, 0.5),
            (MudFall(false), 0.15, 0.75, 0.75),
            (MudFall(true), 0.25, 0.75, 0.75),
            (PotFall, 0.5, 0.75, 0.75),
            (ResourceFall(ResourceSound::Stone), 0.5, 0.75, 0.75),
            (ResourceFall(ResourceSound::Bone), 0.5, 0.75, 0.75),
            (ResourceFall(ResourceSound::Grass), 0.5, 0.75, 0.75),
            (ResourceFall(ResourceSound::Netherite), 0.5, 0.75, 0.75),
            (ResourceFall(ResourceSound::Debris), 0.5, 0.75, 0.75),
            (ResourceFall(ResourceSound::Deepslate), 0.5, 0.75, 0.75),
            (ResourceFall(ResourceSound::GoldOre), 0.5, 0.75, 0.75),
            (ResourceFall(ResourceSound::Glass), 0.5, 0.75, 0.75),
            (ResourceFall(ResourceSound::Cinnabar), 1., 1., 1.),
            (ResourceFall(ResourceSound::Sulfur), 1., 1., 1.),
            (
                ResourceFall(ResourceSound::ChiseledSoulshale),
                0.5,
                0.75,
                0.75,
            ),
            (ResourceFall(ResourceSound::PackedIce), 0.5, 0.75, 0.75),
            (ResourceFall(ResourceSound::BlueIce), 0.5, 0.75, 0.75),
            (ResourceFall(ResourceSound::Snow), 0.5, 0.75, 0.75),
        ] {
            assert_eq!(sound.volume(), volume);
            assert_eq!(sound.pitch(0), low);
            assert_eq!(sound.pitch(u32::MAX), high);
            assert_eq!(sound.legacy(), None);
            assert!(sound.requires_block_palette());
            assert_eq!(
                DeviceEvent {
                    sound,
                    at: [0; 3],
                    tick: 1
                }
                .radius(),
                16.
            );
        }
    }

    #[test]
    fn use_one_history_for_multiple_visitors_with_independent_budgets() {
        let mut m = Machines::default();
        let a = [0.5; 3];
        let b = [80.5, 0.5, 0.5];
        for n in 0..600 {
            m.emit(12, [0; 3], DeviceSound::Lever(n % 2 == 0));
        }
        m.emit(13, [80, 0, 0], DeviceSound::Empty);
        assert_eq!(m.sounds.len(), DeviceEvent::HISTORY);
        assert_eq!(m.audible_devices(13, b).count(), 1);
        assert_eq!(m.audible_devices(13, a).count(), DeviceEvent::PER_LISTENER);
        assert_eq!(
            m.audible_devices(19, a).next().unwrap().sound,
            DeviceSound::Lever(false)
        );
        assert_eq!(m.audible_devices(20, a).count(), 0);
        assert_eq!(m.audible_devices(21, b).count(), 0);
    }
}

#[test]
fn garden_device_levels_and_tuning_are_independent_of_the_listener() {
    use DeviceSound::*;
    for up in [true, false] {
        let bend = Dripleaf(up);
        assert_eq!(bend.volume(), 1.);
        assert_eq!(bend.pitch(0), 0.8);
        assert_eq!(bend.pitch(u32::MAX), 1.2);
        assert_eq!(bend.legacy(), None);
    }
    for (material, volume, pitch) in [
        (GardenSound::SmallDripleaf, 0.45, 0.9),
        (GardenSound::MossCarpet, 0.45, 0.825),
        (GardenSound::BigDripleaf, 0.5, 0.75),
        (GardenSound::RootedDirt, 0.5, 0.75),
    ] {
        let sound = GardenFall(material);
        assert_eq!(sound.volume(), volume);
        assert_eq!(sound.pitch(0), pitch);
        assert_eq!(sound.pitch(u32::MAX), pitch);
        assert_eq!(sound.legacy(), None);
    }
}
