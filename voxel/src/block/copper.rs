//! Portable copper uses a four-stage palette followed by the same four waxed
//! finishes. Ore and raw storage are minerals and never participate in aging.
use super::Block;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CopperSound {
    Stone,
    Deepslate,
    Copper,
    Grate,
    Chain,
    Bulb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Patina {
    /// Fresh, exposed, weathered, oxidized.
    pub stage: u8,
    pub waxed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CopperMaterial {
    /// Hundredths, matching the digging work table.
    pub hardness: u16,
    /// Zero for hand harvest, one for any pickaxe and two for stone or better.
    pub pick_level: u8,
    pub resistance: u8,
    pub map_color: u8,
    pub ore: bool,
    pub sound: CopperSound,
    pub finish: Option<Patina>,
}

const fn mineral(
    hardness: u16,
    resistance: u8,
    map_color: u8,
    ore: bool,
    sound: CopperSound,
) -> CopperMaterial {
    CopperMaterial {
        hardness,
        pick_level: 2,
        resistance,
        map_color,
        ore,
        sound,
        finish: None,
    }
}

const MINERALS: [CopperMaterial; 3] = [
    mineral(300, 3, 175, true, CopperSound::Stone),
    mineral(450, 3, 224, true, CopperSound::Deepslate),
    mineral(500, 6, 167, false, CopperSound::Stone),
];
const COLOR: [u8; 4] = [167, 223, 174, 182];

impl Patina {
    const fn from_index(finish: u8) -> Self {
        Self {
            stage: finish & 3,
            waxed: finish >= 4,
        }
    }
}

/// Four terrain poses per portable finish. The input indicator can be
/// dark while the lamp stays lit, and vice versa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CopperBulb {
    pub finish: u8,
    pub lit: bool,
    pub powered: bool,
}

impl CopperBulb {
    pub const fn block(self) -> Option<Block> {
        if self.finish >= 8 {
            return None;
        }
        let offset = self.finish as usize * 4 + self.lit as usize * 2 + self.powered as usize;
        Some(Block::ALL[Block::CopperBulb as usize + offset])
    }

    pub const fn comparator_output(self) -> u8 {
        if self.lit { 15 } else { 0 }
    }
}

impl Block {
    pub const fn copper_bulb(self) -> Option<CopperBulb> {
        if !matches!(self.launch_id(), 4163..=4170) {
            return None;
        }
        let offset = self.state_id() - Self::CopperBulb.state_id();
        Some(CopperBulb {
            finish: (offset / 4) as u8,
            lit: offset & 2 != 0,
            powered: offset & 1 != 0,
        })
    }

    pub const fn is_copper_addition(self) -> bool {
        matches!(self.launch_id(), 218..=229)
    }

    pub const fn copper(self) -> Option<CopperMaterial> {
        // Lanterns weather like copper but keep the lantern material, including
        // the fractional blast resistance, harp instrument and lantern sounds.
        if self.is_copper_lantern() {
            return None;
        }
        let index = self.state_id();
        if index >= Self::CopperOre.state_id() && index <= Self::RawCopperBlock.state_id() {
            return Some(MINERALS[(index - Self::CopperOre.state_id()) as usize]);
        }
        if let Some(finish) = self.patina() {
            let tint = COLOR[finish.stage as usize];
            let (hardness, pick_level, map_color, sound) = match self.launch_id() {
                4163..=4170 => (300, 2, tint, CopperSound::Bulb),
                254 => (500, 1, 0, CopperSound::Chain),
                226 => (500, 1, 0, CopperSound::Copper),
                228 | 4309..=4316 => (300, 0, tint, CopperSound::Copper),
                227 => (300, 2, tint, CopperSound::Grate),
                _ => (300, 2, tint, CopperSound::Copper),
            };
            return Some(CopperMaterial {
                hardness,
                pick_level,
                resistance: 6,
                map_color,
                ore: false,
                sound,
                finish: Some(finish),
            });
        }
        None
    }

    pub(super) const fn lattice_finish(self) -> Option<u8> {
        if matches!(self.launch_id(), 226 | 227) {
            Some(((self.state_id() - Self::CopperBars.state_id()) % 8) as u8)
        } else {
            None
        }
    }

    pub(crate) const fn wet_lattice(self) -> bool {
        matches!(self.launch_id(), 226 | 227) && self.state_id() >= Self::WetCopperBars.state_id()
    }

    pub(super) fn lattice_water(self, wet: bool) -> Self {
        let start = match (self.launch_id(), wet) {
            (226, false) => Self::CopperBars,
            (226, true) => Self::WetCopperBars,
            (227, false) => Self::CopperGrate,
            (227, true) => Self::WetCopperGrate,
            _ => return self,
        };
        Self::ALL[start as usize + usize::from(self.lattice_finish().unwrap())]
    }

    pub const fn patina(self) -> Option<Patina> {
        let finish = match self.launch_id() {
            219 => (self.state_id() - Self::CopperBlock.state_id()) as u8,
            220 => ((self.state_id() - Self::CutCopper.state_id()) % 8) as u8,
            221 => self.rod_finish(),
            224 => self.slab().unwrap().meta,
            225 => self.stair().unwrap().meta(),
            226 | 227 => self.lattice_finish().unwrap(),
            241 => self.chest_finish(),
            254 => self.chain_finish(),
            4163..=4170 => self.copper_bulb().unwrap().finish,
            228 | 229 => self.copper_fixture().unwrap().finish,
            id @ 4309..=4316 => (id - 4309) as u8,
            id @ 4179..=4186 => (id - 4179) as u8,
            _ => return None,
        };
        Some(Patina::from_index(finish))
    }

    /// Change only the surface, retaining the material and any other properties.
    pub fn with_patina(self, finish: Patina) -> Option<Self> {
        self.patina()?;
        if finish.stage > 3 {
            return None;
        }
        let index = finish.stage + 4 * u8::from(finish.waxed);
        if let Some(mut statue) = self.copper_statue() {
            statue.finish = index;
            return statue.block();
        }
        if let Some(mut bulb) = self.copper_bulb() {
            bulb.finish = index;
            return bulb.block();
        }
        if self.is_copper_chain() {
            let start = self as usize - usize::from(self.chain_finish());
            return Some(Self::ALL[start + usize::from(index)]);
        }
        if self.launch_id() == 241 {
            return Some(
                Self::from_item(241, index.into())?
                    .chest_pose(self.chest_turn(), self.chest_side()),
            );
        }
        if self.launch_id() == 221 {
            return Some(self.rod_with_finish(index));
        }
        if let Some(stair) = self.stair() {
            let next = Self::from_item(self.launch_id(), u64::from(index))?.stair()?;
            return Some(next.block(stair.facing, stair.upper, stair.wet));
        }
        if self.launch_id() == 224 {
            let next = Self::from_item(224, u64::from(index))?.slab()?;
            let half = if self.is_upper_slab() {
                next.upper
            } else if self.is_lower_slab() {
                next.lower
            } else {
                return Some(next.double);
            };
            return Some(half.with_waterlogged(self.is_waterlogged()));
        }
        if let Some(mut panel) = self.copper_fixture() {
            panel.finish = index;
            return panel.block();
        }
        if self.lattice_finish().is_some() {
            return Some(
                Self::from_item(self.launch_id(), u64::from(index))?
                    .lattice_water(self.wet_lattice()),
            );
        }
        if let Some(hanging) = self.lantern_hanging() {
            return Some(Self::copper_lantern_pose(
                index,
                hanging,
                self.wet_lantern(),
            ));
        }
        let shape = self.variant() / 8;
        Self::from_item(self.launch_id(), u64::from(shape * 8 + index))
    }

    pub const fn can_oxidize(self) -> bool {
        matches!(
            self.patina(),
            Some(Patina {
                stage: 0..=2,
                waxed: false
            })
        )
    }
}
