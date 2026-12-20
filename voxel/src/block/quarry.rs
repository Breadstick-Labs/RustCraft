//! The item identifies the rock. Pillars turn on the face clicked, and
//! blackstone buttons retain their mounting face and facing while powered.
use super::Block;
use Block::*;

impl Block {
    pub const fn is_quarry(self) -> bool {
        matches!(self.launch_id(), 161..=170 | 173..=179)
    }

    /// Upright source and long axis, indexed in XYZ order.
    pub const fn stone_pillar(self) -> Option<(Self, usize)> {
        Some(match self {
            QuartzPillar => (QuartzPillar, 1),
            QuartzPillarX => (QuartzPillar, 0),
            QuartzPillarZ => (QuartzPillar, 2),
            Deepslate => (Deepslate, 1),
            DeepslateX => (Deepslate, 0),
            DeepslateZ => (Deepslate, 2),
            CalcitePillar => (CalcitePillar, 1),
            CalcitePillarX => (CalcitePillar, 0),
            CalcitePillarZ => (CalcitePillar, 2),
            Basalt => (Basalt, 1),
            BasaltX => (Basalt, 0),
            BasaltZ => (Basalt, 2),
            PolishedBasalt => (PolishedBasalt, 1),
            PolishedBasaltX => (PolishedBasalt, 0),
            PolishedBasaltZ => (PolishedBasalt, 2),
            _ => return None,
        })
    }

    pub(super) fn orient_pillar(self, offset: [i32; 3]) -> Option<Self> {
        let (base, _) = self.stone_pillar()?;
        let horizontal = match base {
            QuartzPillar => [QuartzPillarX, QuartzPillarZ],
            Deepslate => [DeepslateX, DeepslateZ],
            CalcitePillar => [CalcitePillarX, CalcitePillarZ],
            Basalt => [BasaltX, BasaltZ],
            PolishedBasalt => [PolishedBasaltX, PolishedBasaltZ],
            _ => unreachable!(),
        };
        Some(if offset[0] != 0 {
            horizontal[0]
        } else if offset[2] != 0 {
            horizontal[1]
        } else {
            base
        })
    }

    /// The uncut face material used by map, art, sound and mining.
    pub fn quarry_source(self) -> Option<Self> {
        if !self.is_quarry() {
            return None;
        }
        if let Some(slab) = self.slab() {
            return Some(slab.source);
        }
        if let Some(stair) = self.stair() {
            return Some(stair.source());
        }
        if matches!(self.launch_id(), 178 | 179) {
            return Some(PolishedBlackstone);
        }
        Some(
            self.wall_source()
                .or_else(|| self.stone_pillar().map(|(base, _)| base))
                .unwrap_or(self),
        )
    }

    /// Hardness in hundredths and blast resistance of the dry material.
    /// Several slabs are harder than a full block cut from the same stone.
    pub fn quarry_strength(self) -> Option<(u16, f32)> {
        if matches!(self.launch_id(), 178 | 179) {
            return Some((50, 0.5));
        }
        let rock = self.quarry_source()?;
        Some(match rock {
            RedSand => (50, 0.5),
            NetherQuartzOre => (300, 3.),
            SmoothQuartz | SmoothRedSandstone | PolishedBlackstone => (200, 6.),
            QuartzBlock | RedSandstone | CutRedSandstone if self.slab().is_some() => (200, 6.),
            QuartzBlock | QuartzPillar | QuartzBricks | ChiseledQuartzBlock | RedSandstone
            | ChiseledRedSandstone | CutRedSandstone => (80, 0.8),
            Basalt | PolishedBasalt | SmoothBasalt => (125, 4.2),
            Calcite | CalcitePillar | PolishedCalcite | PolishedCalciteBricks => (75, 0.75),
            Deepslate => (300, 6.),
            _ if rock.launch_id() == 167 => (350, 6.),
            _ if self.launch_id() == 175 => (200, 6.),
            _ => (150, 6.),
        })
    }

    /// Circuits share the original stone timing, power and sensor rules.
    /// The placed block and stack keep their own material IDs.
    pub const fn circuit_id(self) -> u16 {
        match self.launch_id() {
            178 => 77,
            179 => 70,
            id => id,
        }
    }

    // The inventory pose precedes other items in the save registry.
    // Keep the shape and power pairing independent of numeric ordering.
    const BUTTONS: [[Self; 2]; 12] = [
        [
            PolishedBlackstoneButton,
            DownPolishedBlackstoneButtonFloorNorth,
        ],
        [
            PolishedBlackstoneButtonFloorEast,
            DownPolishedBlackstoneButtonFloorEast,
        ],
        [
            PolishedBlackstoneButtonFloorSouth,
            DownPolishedBlackstoneButtonFloorSouth,
        ],
        [
            PolishedBlackstoneButtonFloorWest,
            DownPolishedBlackstoneButtonFloorWest,
        ],
        [
            PolishedBlackstoneButtonWallNorth,
            DownPolishedBlackstoneButtonWallNorth,
        ],
        [
            PolishedBlackstoneButtonWallEast,
            DownPolishedBlackstoneButtonWallEast,
        ],
        [
            PolishedBlackstoneButtonWallSouth,
            DownPolishedBlackstoneButtonWallSouth,
        ],
        [
            PolishedBlackstoneButtonWallWest,
            DownPolishedBlackstoneButtonWallWest,
        ],
        [
            PolishedBlackstoneButtonCeilingNorth,
            DownPolishedBlackstoneButtonCeilingNorth,
        ],
        [
            PolishedBlackstoneButtonCeilingEast,
            DownPolishedBlackstoneButtonCeilingEast,
        ],
        [
            PolishedBlackstoneButtonCeilingSouth,
            DownPolishedBlackstoneButtonCeilingSouth,
        ],
        [
            PolishedBlackstoneButtonCeilingWest,
            DownPolishedBlackstoneButtonCeilingWest,
        ],
    ];

    pub(crate) fn button_pose(self) -> usize {
        Self::BUTTONS
            .iter()
            .position(|pair| pair.contains(&self))
            .expect("blackstone button")
    }

    pub(crate) fn pressed_button(self) -> bool {
        Self::BUTTONS[self.button_pose()][1] == self
    }

    pub(crate) fn button_power(self, on: bool) -> Self {
        Self::blackstone_button(self.button_pose(), on)
    }

    pub(super) fn blackstone_button(pose: usize, on: bool) -> Self {
        Self::BUTTONS[pose][usize::from(on)]
    }
}
