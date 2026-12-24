use super::Block;

impl Block {
    pub const fn is_campfire(self) -> bool {
        self.state_id() >= Self::Campfire.state_id()
            && self.state_id() <= Self::WetSignalSoulCampfireWest.state_id()
    }

    // Each family has three heat states (lit, unlit, waterlogged), each
    // with four facings, repeated for the signal-fire poses.
    const fn campfire_offset(self) -> usize {
        if self.is_campfire() {
            (self as usize - Self::Campfire as usize) % 24
        } else {
            0
        }
    }

    pub const fn campfire_turn(self) -> usize {
        self.campfire_offset() % 4
    }

    pub const fn campfire_signal(self) -> bool {
        self.campfire_offset() >= 12
    }

    pub const fn campfire_lit(self) -> bool {
        self.is_campfire() && self.campfire_offset() % 12 < 4
    }

    pub(crate) const fn wet_campfire(self) -> bool {
        self.campfire_offset() % 12 >= 8
    }

    pub const fn campfire_pose(self, turn: usize, lit: bool, signal: bool, wet: bool) -> Self {
        if !self.is_campfire() {
            return self;
        }
        let base = self as usize - self.campfire_offset();
        let heat = if wet {
            8
        } else if lit {
            0
        } else {
            4
        };
        Self::ALL[base + 12 * signal as usize + heat + turn % 4]
    }

    pub const fn with_campfire_lit(self, lit: bool) -> Self {
        self.campfire_pose(
            self.campfire_turn(),
            lit,
            self.campfire_signal(),
            self.wet_campfire(),
        )
    }

    pub const fn with_campfire_signal(self, signal: bool) -> Self {
        self.campfire_pose(
            self.campfire_turn(),
            self.campfire_lit(),
            signal,
            self.wet_campfire(),
        )
    }
}
