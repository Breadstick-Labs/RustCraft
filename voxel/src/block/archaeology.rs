//! Generated sand retains its loot source and first brushed face through
//! replication and reload. Neither travels on an inventory stack.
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

    pub const fn is_warm_ruin_sand(self) -> bool {
        self.state_id() >= Self::WarmRuinSand.state_id()
            && self.state_id() <= Self::WarmRuinSand3West.state_id()
    }

    // Both sources store a fresh block followed by six faces per stage.
    const fn generated_sand_base(self) -> Option<Self> {
        if self.is_well_sand() {
            Some(Self::DesertWellSand)
        } else if self.is_warm_ruin_sand() {
            Some(Self::WarmRuinSand)
        } else {
            None
        }
    }

    pub const fn dusted(self) -> Option<u8> {
        let id = self.state_id();
        if let Some(base) = self.generated_sand_base() {
            return Some((id - base.state_id()).div_ceil(6) as u8);
        }
        match self.launch_id() {
            4335 => Some((id - Self::SuspiciousSand.state_id()) as u8),
            4336 => Some((id - Self::SuspiciousGravel.state_id()) as u8),
            _ => None,
        }
    }

    pub const fn brush_face(self) -> Option<[i32; 3]> {
        match self.generated_sand_base() {
            Some(base) if self.state_id() != base.state_id() => {
                Some(FACES[(self as usize - base as usize - 1) % 6])
            }
            _ => None,
        }
    }

    pub fn with_dust(self, stage: u8, face: [i32; 3]) -> Option<Self> {
        if stage > 3 {
            return None;
        }
        let stage = usize::from(stage);
        let id = match self.generated_sand_base() {
            Some(base) if stage == 0 => base as usize,
            Some(base) => {
                let face = FACES.iter().position(|&d| d == face)?;
                base as usize + 1 + (stage - 1) * 6 + face
            }
            None => match self.launch_id() {
                4335 => Self::SuspiciousSand as usize + stage,
                4336 => Self::SuspiciousGravel as usize + stage,
                _ => return None,
            },
        };
        Some(Self::ALL[id])
    }
}
