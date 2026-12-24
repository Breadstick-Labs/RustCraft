//! The first six entries also match the saved activator order. Wetness and
//! power are independent of the route, including at an open end.
use super::Block;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RailShape {
    NorthSouth,
    EastWest,
    UpEast,
    UpWest,
    UpSouth,
    UpNorth,
    SouthEast,
    SouthWest,
    NorthEast,
    NorthWest,
}

impl RailShape {
    const ALL: [Self; 10] = [
        Self::NorthSouth,
        Self::EastWest,
        Self::UpEast,
        Self::UpWest,
        Self::UpSouth,
        Self::UpNorth,
        Self::SouthEast,
        Self::SouthWest,
        Self::NorthEast,
        Self::NorthWest,
    ];
}

impl Block {
    fn rail_bank(self) -> Option<(Self, usize)> {
        Some(match self.launch_id() {
            66 => (Self::RailNorthSouth, 10),
            27 => (Self::PoweredRailNorthSouth, 6),
            28 => (Self::DetectorRailNorthSouth, 6),
            211 => (Self::ActivatorRail, 6),
            _ => return None,
        })
    }

    pub(crate) fn rail_shape(self) -> Option<RailShape> {
        let (first, count) = self.rail_bank()?;
        let offset = (self as usize).checked_sub(first as usize)?;
        Some(RailShape::ALL[offset % count])
    }

    pub fn rail_powered(self) -> bool {
        match self {
            Self::ActiveRail | Self::ActiveDetectorRail => true,
            _ if self.launch_id() == 211 => self.activator_powered(),
            _ if matches!(self.launch_id(), 27 | 28) && self.rail_shape().is_some() => {
                let (first, _) = self.rail_bank().unwrap();
                (self as usize - first as usize) % 12 >= 6
            }
            _ => false,
        }
    }

    pub(crate) const fn wet_rail(self) -> bool {
        match self.launch_id() {
            66 => self.state_id() >= Self::WetRailNorthSouth.state_id(),
            27 => self.state_id() >= Self::WetPoweredRailNorthSouth.state_id(),
            28 => self.state_id() >= Self::WetDetectorRailNorthSouth.state_id(),
            _ => false,
        }
    }

    fn track_state(self, shape: RailShape, active: bool, wet: bool) -> Self {
        let (first, count) = self.rail_bank().unwrap();
        debug_assert!((shape as usize) < count);
        let bank = if count == 10 {
            usize::from(wet)
        } else {
            usize::from(active) + 2 * usize::from(wet)
        };
        Self::ALL[first as usize + bank * count + shape as usize]
    }

    pub(crate) fn rail_pose(self, shape: RailShape) -> Self {
        self.track_state(shape, self.rail_powered(), self.is_waterlogged())
    }

    pub(crate) fn rail_power(self, active: bool) -> Self {
        // Unshaped legacy blocks stay unshaped until a track edit resolves them.
        match self.launch_id() {
            27 | 28 | 211 if self.rail_shape().is_some() => {
                self.track_state(self.rail_shape().unwrap(), active, self.is_waterlogged())
            }
            27 if active => Self::ActiveRail,
            27 => Self::PoweredRail,
            28 if active => Self::ActiveDetectorRail,
            28 => Self::DetectorRail,
            _ => self,
        }
    }

    pub(crate) fn rail_water(self, wet: bool) -> Self {
        if wet == self.is_waterlogged() {
            return self;
        }
        self.track_state(
            self.rail_shape().unwrap_or(RailShape::NorthSouth),
            self.rail_powered(),
            wet,
        )
    }
}

#[test]
fn placed_track_preserves_route_and_item_through_water_and_power() {
    assert_eq!(Block::RailNorthSouth.state_id(), 11_697);
    assert_eq!(Block::WetActiveDetectorRailUpNorth.state_id(), 11_764);
    for id in [27, 28, 66, 211] {
        let base = Block::from_item(id, 0).unwrap();
        let count = if id == 66 { 10 } else { 6 };
        for &shape in &RailShape::ALL[..count] {
            let dry = base.rail_pose(shape);
            for wet in [true, false] {
                for active in [true, false] {
                    let b = dry.with_waterlogged(wet).rail_power(active);
                    assert_eq!(b.rail_powered(), active && id != 66);
                    assert_eq!(b.is_waterlogged(), wet);
                    assert_eq!(b.launch_id(), id);
                    assert_eq!(b.variant(), 0);
                    assert!(!b.is_solid());
                    assert_eq!(b.rail_shape(), Some(shape));
                    assert_eq!(b.mining_state().with_waterlogged(false), dry);
                    assert_eq!(Block::from_state_id(b.state_id()), Some(b));
                }
            }
        }
    }
}
