use super::Block;

impl Block {
    // Each color has 12 consecutive saved poses. Only the first is portable.
    const fn candle_pose(self) -> Option<u16> {
        if matches!(self.launch_id(), 4200..=4216) {
            Some((self.state_id() - Self::Candle.state_id()) % 12)
        } else {
            None
        }
    }

    /// Cluster size and ignition. A waterlogged cluster is always unlit.
    pub const fn candle(self) -> Option<(u8, bool)> {
        match self.candle_pose() {
            Some(pose) => Some((1 + (pose % 4) as u8, pose >= 4 && pose < 8)),
            None => None,
        }
    }

    pub(crate) const fn wet_candle(self) -> bool {
        matches!(self.candle_pose(), Some(8..))
    }

    pub fn with_candles(self, count: u8, lit: bool, wet: bool) -> Option<Self> {
        let base = self.state_id() - self.candle_pose()?;
        if !(1..=4).contains(&count) || lit && wet {
            return None;
        }
        let offset = u16::from(count - 1) + 4 * u16::from(lit) + 8 * u16::from(wet);
        Self::from_state_id(base + offset)
    }

    /// Direct ignition keeps the facing, smoke signal, wax color and cluster size.
    pub fn ignite_fixture(self) -> Option<Self> {
        if self.is_campfire() {
            return (!self.campfire_lit() && !self.is_waterlogged())
                .then(|| self.with_campfire_lit(true));
        }
        self.ignite_candle()
    }

    pub fn ignite_candle(self) -> Option<Self> {
        if let Some((id, lit)) = self.cake_candle() {
            return if lit {
                None
            } else {
                Self::candle_cake(id, true)
            };
        }
        let (count, lit) = self.candle()?;
        if lit || self.is_waterlogged() {
            return None;
        }
        self.with_candles(count, true, false)
    }

    /// Centers (x, wax height, z) in sixteenths. The wick extends one unit above the wax.
    pub const fn candle_wicks(self) -> &'static [(u8, u8, u8)] {
        match self.candle() {
            Some((1, _)) => &[(8, 6, 8)],
            Some((2, _)) => &[(6, 5, 8), (10, 6, 7)],
            Some((3, _)) => &[(8, 3, 10), (6, 5, 8), (9, 6, 7)],
            Some((4, _)) => &[(7, 3, 9), (10, 5, 9), (6, 5, 6), (9, 6, 6)],
            _ if self.cake_candle().is_some() => &[(8, 14, 8)],
            _ => &[],
        }
    }
}
