//! Physical and harvest properties are shared across every pose of one material.
//! The first pose is also the portable block. Additional poses follow the batch's
//! base IDs to preserve the saved order of all older blocks.
use super::Block;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GardenTool {
    None,
    Shovel,
    Hoe,
    Axe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GardenDrop {
    SelfBlock,
    Soil,
    Clip,
    ClipOrSilk,
    Berries,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum GardenSound {
    RootedDirt,
    Gravel,
    Grass,
    Moss,
    MossCarpet,
    Azalea,
    FloweringAzalea,
    AzaleaLeaves,
    HangingRoots,
    SporeBlossom,
    LeafLitter,
    CaveVines,
    SmallDripleaf,
    BigDripleaf,
}

#[derive(Clone, Copy, Debug)]
pub struct GardenMaterial {
    pub base: Block,
    /// Hundredths of one hardness unit. These plants use the same blast resistance.
    pub hardness: u16,
    pub tool: GardenTool,
    pub burns: bool,
    pub drop: GardenDrop,
    pub sound: GardenSound,
    pub(crate) map_color: crate::maps::GardenColor,
}

const FIRST: u16 = Block::RootedDirt.launch_id();
const LAST: u16 = Block::BigDripleaf.launch_id();
const COUNT: usize = (LAST - FIRST + 1) as usize;
include!(concat!(env!("OUT_DIR"), "/garden.rs"));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tilt {
    Flat,
    Unstable,
    Partial,
    Full,
    Stem,
}

impl Block {
    /// Generated stems have no planting event to initialize an age counter.
    /// Their first seven stages live in terrain. At maturity they rejoin
    /// the original stem used by harvested and player-planted crops.
    pub const fn stem_at(self, age: u8) -> Self {
        assert!(age <= 7);
        let (young, mature) = match self.launch_id() {
            104 => (Self::PumpkinStem0, Self::PumpkinStem),
            105 => (Self::MelonStem0, Self::MelonStem),
            _ => panic!("expected a straight stem"),
        };
        if age == 7 {
            mature
        } else {
            Self::ALL[young as usize + age as usize]
        }
    }

    /// An unposed stem defers to its saved counter, defaulting to mature.
    pub const fn young_stem_age(self) -> Option<u8> {
        if matches!(self, Self::PumpkinStem | Self::MelonStem) {
            return None;
        }
        let first = match self.launch_id() {
            104 => Self::PumpkinStem0,
            105 => Self::MelonStem0,
            _ => return None,
        };
        Some((self.state_id() - first.state_id()) as u8)
    }

    pub const fn is_leaves(self) -> bool {
        matches!(self.launch_id(), 18 | 193 | 194)
    }

    pub const fn is_garden(self) -> bool {
        matches!(self.launch_id(), FIRST..=LAST)
    }

    /// West, east, north, south, in the same order as shape::horizontal.
    pub const MOSS_SIDES: [[i32; 3]; 4] = [[-1, 0, 0], [1, 0, 0], [0, 0, -1], [0, 0, 1]];

    /// Upper pale moss remembers which edges grew. The original fringe
    /// allows every supported side until the next neighbor update.
    pub const fn moss_fringe(mask: u8) -> Option<Self> {
        match mask {
            1..=14 => Some(Self::PaleMossCarpet.at_pose(Self::PaleMossFringe1, mask)),
            15 => Some(Self::PaleMossFringe),
            _ => None,
        }
    }

    pub const fn moss_fringe_mask(self) -> u8 {
        if matches!(self, Self::PaleMossFringe) {
            15
        } else if self.launch_id() == 189 {
            self.pose(Self::PaleMossFringe1)
        } else {
            0
        }
    }

    pub const fn garden(self) -> Option<&'static GardenMaterial> {
        if self.is_garden() {
            Some(&MATERIALS[(self.launch_id() - FIRST) as usize])
        } else {
            None
        }
    }

    // For a portable base the ordinal is zero. Its non-portable states
    // form one consecutive run starting at the second pose.
    pub(super) const fn pose(self, second: Self) -> u8 {
        if self.state_id() < second.state_id() {
            0
        } else {
            (self.state_id() - second.state_id() + 1) as u8
        }
    }

    pub(super) const fn at_pose(self, second: Self, pose: u8) -> Self {
        if pose == 0 {
            self
        } else {
            Self::ALL[second as usize + pose as usize - 1]
        }
    }

    pub(crate) const fn wet_garden(self) -> bool {
        match self.launch_id() {
            193..=195 => matches!(
                self,
                Self::WetHangingRoots
                    | Self::WetAzaleaLeaves
                    | Self::WetPlacedAzaleaLeaves
                    | Self::WetFloweringAzaleaLeaves
                    | Self::WetPlacedFloweringAzaleaLeaves
            ),
            200 => self.state_id() >= Self::WetSmallDripleaf.state_id(),
            201 => self.state_id() >= Self::WetBigDripleaf.state_id(),
            _ => false,
        }
    }

    pub(super) const fn garden_water(self, wet: bool) -> Self {
        if self.wet_garden() == wet {
            return self;
        }
        match self.launch_id() {
            193 => Self::AzaleaLeaves.at_pose(
                Self::PlacedAzaleaLeaves,
                self.pose(Self::PlacedAzaleaLeaves) ^ 2,
            ),
            194 => Self::FloweringAzaleaLeaves.at_pose(
                Self::PlacedFloweringAzaleaLeaves,
                self.pose(Self::PlacedFloweringAzaleaLeaves) ^ 2,
            ),
            195 => {
                if wet {
                    Self::WetHangingRoots
                } else {
                    Self::HangingRoots
                }
            }
            200 => Self::SmallDripleaf.at_pose(
                Self::SmallDripleafEast,
                self.pose(Self::SmallDripleafEast) ^ 8,
            ),
            201 => Self::BigDripleaf.at_pose(
                Self::BigDripleafEast,
                self.pose(Self::BigDripleafEast) % 20 + if wet { 20 } else { 0 },
            ),
            _ => self,
        }
    }

    pub const fn berries(self) -> bool {
        self.launch_id() == 199 && self.state_id() >= Self::FruitCaveVines.state_id()
    }

    pub const fn cave_age(self) -> Option<u8> {
        if self.launch_id() != 199 {
            return None;
        }
        match self.pose(Self::CaveVines1) % 27 {
            26 => None,
            age => Some(age),
        }
    }

    pub const fn cave_vine(age: Option<u8>, berries: bool) -> Self {
        let pose = match age {
            None => 26,
            Some(n @ 0..=25) => n,
            _ => panic!("invalid cave vine age"),
        };
        Self::CaveVines.at_pose(Self::CaveVines1, pose + if berries { 27 } else { 0 })
    }

    /// Clockwise quarter turns from north.
    pub const fn plant_turn(self) -> Option<u8> {
        let second = match self.launch_id() {
            // The original lantern always had its face on the south side.
            91 => {
                return Some(match self {
                    Self::JackOLanternNorth => 0,
                    Self::JackOLanternEast => 1,
                    Self::JackOLantern => 2,
                    _ => 3,
                });
            }
            4256 => Self::CarvedPumpkinEast,
            4273 => Self::AttachedMelonStemEast,
            4274 => Self::AttachedPumpkinStemEast,
            4192 => Self::PinkPetalsEast,
            4199 => Self::WildflowersEast,
            4254 => Self::CocoaEast,
            198 => Self::LeafLitterEast,
            200 => Self::SmallDripleafEast,
            201 => Self::BigDripleafEast,
            _ => return None,
        };
        Some(self.pose(second) % 4)
    }

    pub const fn carved_pumpkin(turn: u8) -> Self {
        Self::CarvedPumpkin.at_pose(Self::CarvedPumpkinEast, turn % 4)
    }

    pub const fn jack_o_lantern(turn: u8) -> Self {
        [
            Self::JackOLanternNorth,
            Self::JackOLanternEast,
            Self::JackOLantern,
            Self::JackOLanternWest,
        ][(turn % 4) as usize]
    }

    /// Point a mature stem at its fruit, clockwise from north.
    pub const fn attached_stem(self, turn: u8) -> Self {
        match self {
            Self::MelonStem => {
                Self::AttachedMelonStem.at_pose(Self::AttachedMelonStemEast, turn % 4)
            }
            Self::PumpkinStem => {
                Self::AttachedPumpkinStem.at_pose(Self::AttachedPumpkinStemEast, turn % 4)
            }
            _ => panic!("not a fruit stem"),
        }
    }

    pub const fn litter_count(self) -> Option<u8> {
        if self.launch_id() == 198 {
            Some(1 + self.pose(Self::LeafLitterEast) / 4)
        } else {
            None
        }
    }

    pub const fn litter(turn: u8, count: u8) -> Self {
        assert!(count >= 1 && count <= 4);
        Self::LeafLitter.at_pose(Self::LeafLitterEast, (count - 1) * 4 + turn % 4)
    }

    pub const fn small_upper(self) -> bool {
        self.launch_id() == 200 && self.pose(Self::SmallDripleafEast) & 4 != 0
    }

    pub const fn small_leaf(turn: u8, upper: bool, wet: bool) -> Self {
        Self::SmallDripleaf.at_pose(
            Self::SmallDripleafEast,
            turn % 4 + 4 * upper as u8 + 8 * wet as u8,
        )
    }

    pub const fn tilt(self) -> Option<Tilt> {
        if self.launch_id() != 201 {
            return None;
        }
        Some(match self.pose(Self::BigDripleafEast) / 4 % 5 {
            0 => Tilt::Flat,
            1 => Tilt::Unstable,
            2 => Tilt::Partial,
            3 => Tilt::Full,
            _ => Tilt::Stem,
        })
    }

    pub const fn big_leaf(turn: u8, tilt: Tilt, wet: bool) -> Self {
        Self::BigDripleaf.at_pose(
            Self::BigDripleafEast,
            turn % 4 + 4 * tilt as u8 + 20 * wet as u8,
        )
    }
}

#[test]
fn young_stems_append_age_states_without_new_items() {
    use Block::*;
    assert_eq!(PumpkinStem0.state_id(), 11_765);
    assert_eq!(MelonStem6.state_id(), 11_778);
    for stem in [PumpkinStem, MelonStem] {
        for age in 0..=7 {
            let b = stem.stem_at(age);
            assert_eq!(b.crop_age(), (age < 7).then_some(age));
            assert_eq!(b.stem_at(7), stem);
            assert_eq!(b.launch_id(), stem.launch_id());
            assert_eq!(b.variant(), 0);
            assert!(!b.is_solid());
            assert!(b.ticks_as_plant());
            assert_eq!(Block::from_state_id(b.state_id()), Some(b));
        }
    }
}
