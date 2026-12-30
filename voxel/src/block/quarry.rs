//! The item identifies the rock. Pillars turn on the face clicked, and
//! blackstone buttons retain their mounting face and facing while powered.
use super::Block;
use Block::*;

impl Block {
    pub const fn is_quarry(self) -> bool {
        matches!(self.launch_id(), 161..=170 | 173..=179)
    }

    /// Only full, uninfested hosts can shelter a silverfish.
    pub const fn infested(self) -> Option<Self> {
        Some(match self {
            Stone => InfestedStone,
            ChiseledStoneBricks => InfestedChiseledStoneBricks,
            Cobblestone => InfestedCobblestone,
            CrackedStoneBricks => InfestedCrackedStoneBricks,
            Deepslate => InfestedDeepslate,
            MossyStoneBricks => InfestedMossyStoneBricks,
            StoneBricks => InfestedStoneBricks,
            DeepslateX => InfestedDeepslateX,
            DeepslateZ => InfestedDeepslateZ,
            _ => return None,
        })
    }

    /// Preserve the host pose for camouflage. Picking the host for Silk
    /// Touch then normalizes its axis to the portable block.
    pub const fn infested_host(self) -> Option<Self> {
        Some(match self {
            InfestedStone => Stone,
            InfestedChiseledStoneBricks => ChiseledStoneBricks,
            InfestedCobblestone => Cobblestone,
            InfestedCrackedStoneBricks => CrackedStoneBricks,
            InfestedDeepslate => Deepslate,
            InfestedMossyStoneBricks => MossyStoneBricks,
            InfestedStoneBricks => StoneBricks,
            InfestedDeepslateX => DeepslateX,
            InfestedDeepslateZ => DeepslateZ,
            _ => return None,
        })
    }

    /// Upright source and long axis, indexed in XYZ order.
    pub const fn stone_pillar(self) -> Option<(Self, usize)> {
        Some(match self {
            OchreFroglight => (OchreFroglight, 1),
            OchreFroglightX => (OchreFroglight, 0),
            OchreFroglightZ => (OchreFroglight, 2),
            PearlescentFroglight => (PearlescentFroglight, 1),
            PearlescentFroglightX => (PearlescentFroglight, 0),
            PearlescentFroglightZ => (PearlescentFroglight, 2),
            VerdantFroglight => (VerdantFroglight, 1),
            VerdantFroglightX => (VerdantFroglight, 0),
            VerdantFroglightZ => (VerdantFroglight, 2),
            BoneBlock => (BoneBlock, 1),
            BoneBlockX => (BoneBlock, 0),
            BoneBlockZ => (BoneBlock, 2),
            HayBlock => (HayBlock, 1),
            HayBlockX => (HayBlock, 0),
            HayBlockZ => (HayBlock, 2),
            PurpurPillar => (PurpurPillar, 1),
            PurpurPillarX => (PurpurPillar, 0),
            PurpurPillarZ => (PurpurPillar, 2),
            QuartzPillar => (QuartzPillar, 1),
            QuartzPillarX => (QuartzPillar, 0),
            QuartzPillarZ => (QuartzPillar, 2),
            Deepslate => (Deepslate, 1),
            DeepslateX => (Deepslate, 0),
            DeepslateZ => (Deepslate, 2),
            InfestedDeepslate => (InfestedDeepslate, 1),
            InfestedDeepslateX => (InfestedDeepslate, 0),
            InfestedDeepslateZ => (InfestedDeepslate, 2),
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
            OchreFroglight => [OchreFroglightX, OchreFroglightZ],
            PearlescentFroglight => [PearlescentFroglightX, PearlescentFroglightZ],
            VerdantFroglight => [VerdantFroglightX, VerdantFroglightZ],
            BoneBlock => [BoneBlockX, BoneBlockZ],
            HayBlock => [HayBlockX, HayBlockZ],
            PurpurPillar => [PurpurPillarX, PurpurPillarZ],
            QuartzPillar => [QuartzPillarX, QuartzPillarZ],
            Deepslate => [DeepslateX, DeepslateZ],
            InfestedDeepslate => [InfestedDeepslateX, InfestedDeepslateZ],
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
            QuartzBlock | RedSandstone | CutRedSandstone if self.slab().is_some() => (200, 0.8),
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

    // The inventory pose precedes other items in the save registry.
    // Keep the shape and power pairing independent of numeric ordering.
    pub(super) const BUTTONS: [[Self; 2]; 12] = [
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
}
