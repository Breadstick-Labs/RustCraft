//! Only the well has an item to reveal. Its first brushed face survives
//! replication and reload, but never travels on an inventory stack.
use super::Block;

const FACES: [[i32; 3]; 6] = [
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, -1],
    [1, 0, 0],
    [0, 0, 1],
    [-1, 0, 0],
];

impl Block {
    pub const fn brush_host(self) -> Option<Self> {
        match self.launch_id() {
            4335 => Some(Self::Sand),
            4336 => Some(Self::Gravel),
            _ => None,
        }
    }

    pub const fn is_well_sand(self) -> bool {
        self.state_id() >= Self::DesertWellSand.state_id()
            && self.state_id() <= Self::DesertWellSand3West.state_id()
    }

    pub const fn dusted(self) -> Option<u8> {
        let id = self.state_id();
        match self.launch_id() {
            4335 if self.is_well_sand() => {
                Some((id - Self::DesertWellSand.state_id()).div_ceil(6) as u8)
            }
            4335 => Some((id - Self::SuspiciousSand.state_id()) as u8),
            4336 => Some((id - Self::SuspiciousGravel.state_id()) as u8),
            _ => None,
        }
    }

    pub const fn brush_face(self) -> Option<[i32; 3]> {
        if self.is_well_sand() && self.state_id() != Self::DesertWellSand.state_id() {
            Some(FACES[(self as usize - Self::DesertWellSand1Up as usize) % 6])
        } else {
            None
        }
    }

    pub fn with_dust(self, stage: u8, face: [i32; 3]) -> Option<Self> {
        if stage > 3 {
            return None;
        }
        let stage = usize::from(stage);
        let id = match self.launch_id() {
            4335 if self.is_well_sand() && stage == 0 => Self::DesertWellSand as usize,
            4335 if self.is_well_sand() => {
                let face = FACES.iter().position(|&d| d == face)?;
                Self::DesertWellSand1Up as usize + (stage - 1) * 6 + face
            }
            4335 => Self::SuspiciousSand as usize + stage,
            4336 => Self::SuspiciousGravel as usize + stage,
            _ => return None,
        };
        Some(Self::ALL[id])
    }
}
