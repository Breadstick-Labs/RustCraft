//! Placed state is separate from the drop and inventory metadata. Tables keep
//! the append-only material bytes independent of turning, toggling and picking.
use super::Block;

const SIDES: [[i32; 3]; 4] = [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]];
impl Block {
    // Each direction has lower closed/open, then upper closed/open.
    const DOORS: [[Self; 4]; 8] = [
        [
            Self::WoodDoor,
            Self::OpenWoodDoor,
            Self::UpperWoodDoor,
            Self::UpperOpenWoodDoor,
        ],
        [
            Self::WoodDoorEast,
            Self::OpenWoodDoorEast,
            Self::UpperWoodDoorEast,
            Self::UpperOpenWoodDoorEast,
        ],
        [
            Self::WoodDoorSouth,
            Self::OpenWoodDoorSouth,
            Self::UpperWoodDoorSouth,
            Self::UpperOpenWoodDoorSouth,
        ],
        [
            Self::WoodDoorWest,
            Self::OpenWoodDoorWest,
            Self::UpperWoodDoorWest,
            Self::UpperOpenWoodDoorWest,
        ],
        [
            Self::IronDoor,
            Self::OpenIronDoor,
            Self::UpperIronDoor,
            Self::UpperOpenIronDoor,
        ],
        [
            Self::IronDoorEast,
            Self::OpenIronDoorEast,
            Self::UpperIronDoorEast,
            Self::UpperOpenIronDoorEast,
        ],
        [
            Self::IronDoorSouth,
            Self::OpenIronDoorSouth,
            Self::UpperIronDoorSouth,
            Self::UpperOpenIronDoorSouth,
        ],
        [
            Self::IronDoorWest,
            Self::OpenIronDoorWest,
            Self::UpperIronDoorWest,
            Self::UpperOpenIronDoorWest,
        ],
    ];
    const LADDERS: [Self; 4] = [
        Self::Ladder,
        Self::LadderEast,
        Self::LadderSouth,
        Self::LadderWest,
    ];
    const LIGHTS: [Self; 4] = [
        Self::WallTorchNorth,
        Self::WallTorchEast,
        Self::WallTorchSouth,
        Self::WallTorchWest,
    ];
    const GATES: [[Self; 2]; 2] = [
        [Self::FenceGate, Self::OpenGate],
        [Self::CrossGate, Self::OpenCrossGate],
    ];

    fn door(self) -> Option<(usize, usize)> {
        if !matches!(self.launch_id(), 64 | 71) {
            return None;
        }
        Self::DOORS
            .iter()
            .enumerate()
            .find_map(|(dir, row)| row.iter().position(|&b| b == self).map(|part| (dir, part)))
    }
    pub(super) fn turn_to(self, turn: usize) -> Self {
        if let Some((row, part)) = self.door() {
            return Self::DOORS[row / 4 * 4 + turn][part];
        }
        if self.launch_id() == 107 {
            return Self::GATES[turn % 2][usize::from(self.is_open_gate())];
        }
        self
    }
    pub fn attached(self, offset: [i32; 3]) -> Option<Self> {
        if self.launch_id() == 50 && offset == [0, -1, 0] {
            return Some(Self::Torch);
        }
        let row = match self.launch_id() {
            50 => Self::LIGHTS,
            65 => Self::LADDERS,
            _ => return Some(self),
        };
        SIDES.iter().position(|&d| d == offset).map(|i| row[i])
    }
    pub fn support(self) -> Option<[i32; 3]> {
        match self.launch_id() {
            50 if self == Self::Torch => Some([0, -1, 0]),
            50 | 65 => Some(SIDES[self.rotation()]),
            _ => None,
        }
    }
    pub(crate) fn rotation(self) -> usize {
        match self.launch_id() {
            50 => Self::LIGHTS.iter().position(|&b| b == self).unwrap_or(0),
            65 => Self::LADDERS.iter().position(|&b| b == self).unwrap_or(0),
            64 | 71 => self.door().map_or(0, |(i, _)| i % 4),
            107 => usize::from(Self::GATES[1].contains(&self)),
            _ => 0,
        }
    }
    pub(crate) fn door_state(self, upper: bool, open: bool) -> Self {
        if let Some((i, _)) = self.door() {
            return Self::DOORS[i][usize::from(upper) * 2 + usize::from(open)];
        }
        if self.launch_id() == 107 {
            return Self::GATES[self.rotation()][usize::from(open)];
        }
        if self.launch_id() == 96 {
            return if open {
                Self::OpenTrapdoor
            } else {
                Self::Trapdoor
            };
        }
        self
    }
    pub fn is_upper_door(self) -> bool {
        self.door().is_some_and(|(_, part)| part >= 2)
    }
    pub fn is_open_door(self) -> bool {
        self.door().is_some_and(|(_, part)| part % 2 == 1)
    }
    pub fn is_open_gate(self) -> bool {
        matches!(self, Self::OpenGate | Self::OpenCrossGate)
    }
}
