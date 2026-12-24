//! Pale garden poses. A heart stores its origin independently of its current
//! activity. A harvested heart always places as a new, player-made heart.
use super::Block;
impl Block {
    /// Optional pale garden ground cover for new terrain versions.
    pub fn pale_bloom(ground: Block, above: Block, bits: u64) -> Option<Block> {
        (matches!(ground, Self::Grass | Self::PaleMossBlock)
            && above == Self::Air
            && (bits >> 24).is_multiple_of(12))
        .then_some(Self::ClosedEyeblossom)
    }

    pub const fn is_eyeblossom(self) -> bool {
        matches!(
            self,
            Self::ClosedEyeblossom
                | Self::OpenEyeblossom
                | Self::PottedClosedEyeblossom
                | Self::PottedOpenEyeblossom
        )
    }

    /// Axis in world X/Y/Z order, phase (0 uprooted, 1 dormant, 2 awake), natural.
    pub const fn heart(self) -> Option<(usize, u8, bool)> {
        if self.launch_id() != 4307 {
            return None;
        }
        let n = self.pose(Self::CreakingHeartX) as usize;
        Some(([1, 0, 2][n % 3], (n / 3 % 3) as u8, n >= 9))
    }

    pub const fn creaking_heart(axis: usize, phase: u8, natural: bool) -> Self {
        assert!(axis < 3 && phase < 3);
        let pose = [1, 0, 2][axis] + phase * 3 + natural as u8 * 9;
        Self::CreakingHeart.at_pose(Self::CreakingHeartX, pose)
    }

    pub fn is_pale_timber(self) -> bool {
        matches!(self.launch_id(), 17 | 151..=153) && self.variant() == 8
    }

    /// Offsets to supports, in mask order.
    pub const RESIN_SUPPORTS: [[i32; 3]; 6] = [
        [-1, 0, 0],
        [1, 0, 0],
        [0, -1, 0],
        [0, 1, 0],
        [0, 0, -1],
        [0, 0, 1],
    ];

    pub fn resin_face(offset: [i32; 3]) -> Option<u8> {
        Self::RESIN_SUPPORTS
            .iter()
            .position(|&d| d == offset)
            .map(|i| 1 << i)
    }

    pub const fn resin_faces(self) -> u8 {
        if self.launch_id() != 4308 {
            return 0;
        }
        ((self.state_id() - Self::ResinClump.state_id()) % 63 + 1) as u8
    }

    pub const fn resin_clump(mask: u8, wet: bool) -> Self {
        assert!(mask != 0 && mask < 64);
        Self::ALL[Self::ResinClump as usize + mask as usize - 1 + wet as usize * 63]
    }
}
