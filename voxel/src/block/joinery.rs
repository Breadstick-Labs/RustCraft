//! Decode the original oak poses before indexing appended wood species.
//! The low bits retain the same part and swing order as the original tables.
use super::Block;
use Block::*;

impl Block {
    pub(super) fn fixture_kind(self) -> Option<u8> {
        Some(match self.launch_id() {
            72 => self.wood_plate_kind(),
            85 => self.fence_slot() / 2,
            206 => self.wood_button_kind(),
            107 => self.gate_slot() / 8,
            64 => self.door_slot() / 32,
            96 => self.hatch_slot() / 32,
            _ => return None,
        } as u8)
    }

    const fn fence_slot(self) -> usize {
        if self as u16 == Fence as u16 {
            0
        } else {
            self as usize - WetOakFence as usize + 1
        }
    }
    pub(super) const fn wood_fence(kind: usize, wet: bool) -> Self {
        let slot = kind * 2 + wet as usize;
        if slot == 0 {
            Fence
        } else {
            Self::ALL[WetOakFence as usize + slot - 1]
        }
    }
    pub(super) const fn gate_slot(self) -> usize {
        match self {
            FenceGate => 0,
            OpenGate => 1,
            CrossGate => 2,
            OpenCrossGate => 3,
            _ => self as usize - OakGateSouth as usize + 4,
        }
    }
    pub(super) const fn gate(kind: usize, turn: usize, open: bool) -> Self {
        let slot = 8 * kind + (turn % 4) * 2 + open as usize;
        if slot < 4 {
            [FenceGate, OpenGate, CrossGate, OpenCrossGate][slot]
        } else {
            Self::ALL[OakGateSouth as usize + slot - 4]
        }
    }
    pub(super) const fn door_slot(self) -> usize {
        match self {
            WoodDoor | IronDoor => 0,
            OpenWoodDoor | OpenIronDoor => 1,
            UpperWoodDoor | UpperIronDoor => 2,
            UpperOpenWoodDoor | UpperOpenIronDoor => 3,
            _ if self.launch_id() == 71 => {
                if (self as usize) < IronLeftDoorNorth as usize {
                    self as usize - IronDoorEast as usize + 4
                } else {
                    self as usize - IronLeftDoorNorth as usize + 16
                }
            }
            WoodDoorEast
            | OpenWoodDoorEast
            | UpperWoodDoorEast
            | UpperOpenWoodDoorEast
            | WoodDoorSouth
            | OpenWoodDoorSouth
            | UpperWoodDoorSouth
            | UpperOpenWoodDoorSouth
            | WoodDoorWest
            | OpenWoodDoorWest
            | UpperWoodDoorWest
            | UpperOpenWoodDoorWest => self as usize - WoodDoorEast as usize + 4,
            _ => self as usize - OakLeftDoorNorth as usize + 16,
        }
    }
    pub(super) const fn wood_door(
        kind: usize,
        turn: usize,
        left: bool,
        upper: bool,
        open: bool,
    ) -> Self {
        let slot =
            kind * 32 + left as usize * 16 + (turn % 4) * 4 + upper as usize * 2 + open as usize;
        match slot {
            0..=3 => [WoodDoor, OpenWoodDoor, UpperWoodDoor, UpperOpenWoodDoor][slot],
            4..=15 => Self::ALL[WoodDoorEast as usize + slot - 4],
            _ => Self::ALL[OakLeftDoorNorth as usize + slot - 16],
        }
    }
    pub const fn left_hinge(self) -> bool {
        if let Some(p) = self.copper_fixture() {
            return !p.hatch && !p.right;
        }
        matches!(self.launch_id(), 64 | 71) && self.door_slot() & 16 != 0
    }
    /// Wood and iron share the same hinge, heading and half layout. Each
    /// retained its four original north-facing states in the launch palette.
    pub(super) const fn door_pose(self, turn: usize, left: bool, upper: bool, open: bool) -> Self {
        if self.launch_id() == 64 {
            return Self::wood_door(self.door_slot() / 32, turn, left, upper, open);
        }
        let slot = (turn % 4) * 4 + upper as usize * 2 + open as usize;
        if left {
            Self::ALL[IronLeftDoorNorth as usize + slot]
        } else if slot < 4 {
            [IronDoor, OpenIronDoor, UpperIronDoor, UpperOpenIronDoor][slot]
        } else {
            Self::ALL[IronDoorEast as usize + slot - 4]
        }
    }
    pub fn with_hinge(self, left: bool) -> Self {
        if let Some(mut p) = self.copper_fixture()
            && !p.hatch
        {
            p.right = !left;
            return p.block().unwrap();
        }
        if matches!(self.launch_id(), 64 | 71) {
            self.door_pose(
                self.rotation(),
                left,
                self.is_upper_door(),
                self.is_open_door(),
            )
        } else {
            self
        }
    }

    /// Horizontal edge occupied by a closed door or open hatch, or
    /// the direction toward which a gate opens.
    pub fn fixture_side(self) -> Option<[i32; 3]> {
        matches!(self.launch_id(), 64 | 71 | 96 | 107 | 228 | 229 | 4275)
            .then(|| [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]][self.rotation()])
    }
    /// Keep a damaged save from erasing a different door or a replacement.
    pub fn door_partner(self, [x, y, z]: [i32; 3]) -> Option<([i32; 3], Self)> {
        if !matches!(self.launch_id(), 64 | 71 | 228) {
            return None;
        }
        let upper = self.is_upper_door();
        Some((
            [x, y + if upper { -1 } else { 1 }, z],
            self.door_state(!upper, self.is_open_door()),
        ))
    }
    pub(super) const fn hatch_slot(self) -> usize {
        match self {
            Trapdoor => 0,
            OpenTrapdoor => 1,
            TrapdoorNorth | OpenTrapdoorNorth | TrapdoorEast | OpenTrapdoorEast | TrapdoorSouth
            | OpenTrapdoorSouth | TrapdoorWest | OpenTrapdoorWest => {
                self as usize - TrapdoorNorth as usize
            }
            _ => self as usize - UpperOakTrapdoorNorth as usize + 8,
        }
    }
    pub(super) const fn hatch(
        kind: usize,
        turn: usize,
        upper: bool,
        open: bool,
        wet: bool,
    ) -> Self {
        let slot =
            kind * 32 + wet as usize * 16 + upper as usize * 8 + (turn % 4) * 2 + open as usize;
        if slot < 8 {
            Self::ALL[TrapdoorNorth as usize + slot]
        } else {
            Self::ALL[UpperOakTrapdoorNorth as usize + slot - 8]
        }
    }
    // One iron finish. Low bits store swing, half, two bits of heading,
    // power and water in the same order as the copper hatch.
    pub(super) const fn iron_slot(self) -> usize {
        self as usize - Self::IronTrapdoor as usize
    }
    pub const fn iron_hatch_powered(self) -> bool {
        self.launch_id() == 4275 && self.iron_slot() & 16 != 0
    }
    pub fn iron_hatch(turn: usize, upper: bool, open: bool, powered: bool, wet: bool) -> Self {
        let slot = usize::from(open)
            + 2 * usize::from(upper)
            + 4 * (turn % 4)
            + 16 * usize::from(powered)
            + 32 * usize::from(wet);
        Self::ALL[Self::IronTrapdoor as usize + slot]
    }
    pub const fn is_upper_hatch(self) -> bool {
        if self.launch_id() == 4275 {
            return self.iron_slot() & 2 != 0;
        }
        if let Some(p) = self.copper_fixture() {
            return p.hatch && p.upper;
        }
        self.launch_id() == 96 && self.hatch_slot() & 8 != 0
    }
    pub fn upper_hatch(self, upper: bool) -> Self {
        self.mounted_hatch(self.rotation(), upper)
    }
    pub fn mounted_hatch(self, turn: usize, upper: bool) -> Self {
        if let Some(mut p) = self.copper_fixture()
            && p.hatch
        {
            p.upper = upper;
            p.turn = (turn % 4) as u8;
            return p.block().unwrap();
        }
        if self.launch_id() == 4275 {
            return Self::iron_hatch(
                turn,
                upper,
                self.is_open_trapdoor(),
                self.iron_hatch_powered(),
                self.wet_fixture(),
            );
        }
        if self.launch_id() != 96 {
            return self;
        }
        Self::hatch(
            self.hatch_slot() / 32,
            turn,
            upper,
            self.is_open_trapdoor(),
            self.wet_fixture(),
        )
    }
    pub(crate) const fn wet_fixture(self) -> bool {
        match self.launch_id() {
            85 => self.fence_slot() & 1 != 0,
            96 => self.hatch_slot() & 16 != 0,
            229 => self.copper_fixture().unwrap().wet,
            4275 => self.iron_slot() & 32 != 0,
            _ => false,
        }
    }
    pub(super) fn fixture_water(self, wet: bool) -> Self {
        match self.launch_id() {
            4275 => Self::iron_hatch(
                self.rotation(),
                self.is_upper_hatch(),
                self.is_open_trapdoor(),
                self.iron_hatch_powered(),
                wet,
            ),
            85 => Self::wood_fence(self.fence_slot() / 2, wet),
            96 if self.wet_fixture() != wet => Self::hatch(
                self.hatch_slot() / 32,
                self.rotation(),
                self.is_upper_hatch(),
                self.is_open_trapdoor(),
                wet,
            ),
            _ => self,
        }
    }
}
