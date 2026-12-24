use super::Block;

type Face = [i32; 3];
const UP: Face = [0, 1, 0];
const DOWN: Face = [0, -1, 0];
const SIDES: [Face; 4] = [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Automation {
    pub front: Face,
    pub top: Face,
    pub triggered: bool,
    pub crafting: bool,
}

impl Block {
    pub fn automation(self) -> Option<Automation> {
        let (offset, count) = match self.launch_id() {
            4377 => (self as usize - Self::Dropper as usize, 6),
            4378 => (self as usize - Self::Crafter as usize, 12),
            _ => return None,
        };
        let pose = offset % count;
        let (front, top) = if pose < 4 {
            (SIDES[pose], UP)
        } else if count == 6 {
            ([UP, DOWN][pose - 4], SIDES[0])
        } else {
            (if pose < 8 { UP } else { DOWN }, SIDES[pose % 4])
        };
        Some(Automation {
            front,
            top,
            triggered: (offset / count) & 1 != 0,
            crafting: offset >= count * 2,
        })
    }

    pub fn automation_pose(self, front: Face, top: Face, triggered: bool, crafting: bool) -> Self {
        let face = |v| SIDES.iter().position(|&d| d == v).unwrap_or(0);
        let side = face(front);
        match self.launch_id() {
            4377 => {
                let pose = match front {
                    UP => 4,
                    DOWN => 5,
                    _ => side,
                };
                Self::ALL[Self::Dropper as usize + pose + 6 * usize::from(triggered)]
            }
            4378 => {
                let pose = match front {
                    UP => 4 + face(top),
                    DOWN => 8 + face(top),
                    _ => side,
                };
                Self::ALL[Self::Crafter as usize
                    + pose
                    + 12 * usize::from(triggered)
                    + 24 * usize::from(crafting)]
            }
            _ => self,
        }
    }
}

impl Block {
    pub const fn is_logic_item(id: u16) -> bool {
        matches!(id, 4394..=4400)
    }

    /// Start, Log, Fail, Accept.
    pub fn test_mode(self) -> Option<u8> {
        (self.launch_id() == 4399).then(|| self.pose(Self::TestLog))
    }

    /// Idle, running, passed, required failure, optional failure.
    pub fn test_status(self) -> Option<u8> {
        (self.launch_id() == 4400).then(|| self.pose(Self::TestRunning))
    }

    pub fn command(self) -> Option<(Face, bool)> {
        let base = match self.launch_id() {
            4394 => Self::CommandBlock,
            4395 => Self::ChainCommandBlock,
            4396 => Self::RepeatingCommandBlock,
            _ => return None,
        };
        let pose = self as usize - base as usize;
        let front = match pose % 6 {
            4 => UP,
            5 => DOWN,
            side => SIDES[side],
        };
        Some((front, pose >= 6))
    }

    pub fn command_pose(self, front: Face, conditional: bool) -> Self {
        let base = match self.launch_id() {
            4394 => Self::CommandBlock,
            4395 => Self::ChainCommandBlock,
            4396 => Self::RepeatingCommandBlock,
            _ => return self,
        };
        let pose = match front {
            UP => 4,
            DOWN => 5,
            _ => SIDES.iter().position(|&d| d == front).unwrap_or(0),
        };
        Self::ALL[base as usize + pose + 6 * usize::from(conditional)]
    }

    pub fn jigsaw(self) -> Option<(Face, Face)> {
        if self.launch_id() != 4397 {
            return None;
        }
        let pose = self as usize - Self::Jigsaw as usize;
        Some(match pose {
            0..4 => (SIDES[pose], UP),
            4..8 => (UP, SIDES[pose - 4]),
            _ => (DOWN, SIDES[pose - 8]),
        })
    }

    pub fn jigsaw_pose(front: Face, top: Face) -> Self {
        let side = |v| SIDES.iter().position(|&d| d == v).unwrap_or(0);
        let pose = match front {
            UP => 4 + side(top),
            DOWN => 8 + side(top),
            _ => side(front),
        };
        Self::ALL[Self::Jigsaw as usize + pose]
    }

    /// Data, Save, Load, Corner in order.
    pub fn structure_mode(self) -> Option<u8> {
        (self.launch_id() == 4398).then(|| self.pose(Self::StructureSave))
    }

    pub const fn structure(mode: u8) -> Self {
        assert!(mode < 4);
        Self::StructureBlock.at_pose(Self::StructureSave, mode)
    }
}
