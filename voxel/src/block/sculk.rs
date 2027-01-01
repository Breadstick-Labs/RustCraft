//! In saved sensor poses, the low bit is water, then phase, then input direction.
//! Veins store one water bit per nonempty mask. A portable vein starts on the floor.
use super::Block;
type Face = [i32; 3];
const FACES: [Face; 6] = [
    [0, -1, 0],
    [0, 1, 0],
    [0, 0, -1],
    [1, 0, 0],
    [0, 0, 1],
    [-1, 0, 0],
];

impl Block {
    /// All wool shapes dampen an event at its source. Only full wool
    /// blocks screen a vibration passing between a source and a listener.
    pub const fn dampens_vibrations(self) -> bool {
        matches!(self.launch_id(), 35 | 147 | 148 | 171)
    }

    pub(crate) const fn sculk_listener(self) -> bool {
        matches!(self.launch_id(), 4329 | 4331..=4333)
    }

    const fn sculk_pose(self) -> usize {
        let base = match self.launch_id() {
            4329 => Self::CalibratedSculkSensor,
            4332 => Self::SculkSensor,
            4333 => Self::SculkShrieker,
            4334 => Self::SculkVein,
            _ => return 0,
        };
        self as usize - base as usize
    }

    pub(crate) const fn wet_sculk(self) -> bool {
        self.sculk_pose() % 2 == 1
    }

    pub const fn sculk_active(self) -> bool {
        match self.launch_id() {
            4329 | 4332 | 4333 => self.sculk_pose() % 6 / 2 == 1,
            4331 => matches!(self, Self::SculkCatalystBloom),
            _ => false,
        }
    }

    pub(crate) fn sculk_phase(self, phase: usize) -> Self {
        match self.launch_id() {
            4329 | 4332 | 4333 => {
                Self::ALL[self as usize - self.sculk_pose() % 6 / 2 * 2 + 2 * phase]
            }
            4331 if phase == 1 => Self::SculkCatalystBloom,
            4331 => Self::SculkCatalyst,
            _ => self,
        }
    }

    pub fn sculk_input(self) -> Option<Face> {
        (self.launch_id() == 4329).then(|| FACES[2 + self.sculk_pose() / 6])
    }

    pub(super) fn turn_sculk(self, turn: u8) -> Self {
        Self::ALL
            [Self::CalibratedSculkSensor as usize + 6 * usize::from(turn) + self.sculk_pose() % 6]
    }

    pub fn sculk_faces(self) -> impl Iterator<Item = Face> {
        let mask = if self.launch_id() == 4334 {
            self.sculk_pose() / 2 + 1
        } else {
            0
        };
        FACES
            .into_iter()
            .enumerate()
            .filter_map(move |(i, d)| (mask & (1 << i) != 0).then_some(d))
    }

    pub fn sculk_vein(faces: impl IntoIterator<Item = Face>, wet: bool) -> Option<Self> {
        let mut mask = 0usize;
        for d in faces {
            mask |= 1 << FACES.iter().position(|&face| face == d)?;
        }
        Some(Self::ALL[Self::SculkVein as usize + mask.checked_sub(1)? * 2 + wet as usize])
    }
}
