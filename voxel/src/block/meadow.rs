//! Portable meadow plants and their non-portable world poses.
use super::Block;

impl Block {
    pub const fn is_meadow(self) -> bool {
        matches!(self.launch_id(), 4187..=4199)
    }

    /// True for the upper cell, false for the lower. Tall dry grass occupies
    /// one cell, as does the historical TallGrass (31:0) in existing saves.
    pub const fn meadow_half(self) -> Option<bool> {
        match self.launch_id() {
            4368 | 4369 => match self {
                Self::PitcherCrop3 | Self::PitcherCrop4 | Self::PitcherPlant => Some(false),
                Self::PitcherCrop3Upper | Self::PitcherCrop4Upper | Self::PitcherPlantUpper => {
                    Some(true)
                }
                _ => None,
            },
            4189..=4191 | 4194 | 4196 | 4198 => {
                Some(self.state_id() >= Self::LargeFernUpper.state_id())
            }
            _ => None,
        }
    }

    pub fn meadow_partner(self, [x, y, z]: [i32; 3]) -> Option<([i32; 3], Self)> {
        let upper = self.meadow_half()?;
        let other = match self {
            Self::PitcherCrop3 => Self::PitcherCrop3Upper,
            Self::PitcherCrop4 => Self::PitcherCrop4Upper,
            Self::PitcherCrop3Upper => Self::PitcherCrop3,
            Self::PitcherCrop4Upper => Self::PitcherCrop4,
            Self::PitcherPlant => Self::PitcherPlantUpper,
            Self::LargeFern => Self::LargeFernUpper,
            Self::Lilac => Self::LilacUpper,
            Self::Peony => Self::PeonyUpper,
            Self::RoseBush => Self::RoseBushUpper,
            Self::Sunflower => Self::SunflowerUpper,
            Self::DoubleTallGrass => Self::DoubleTallGrassUpper,
            _ if upper => Self::from_launch_id(self.launch_id())?,
            _ => return None,
        };
        Some(([x, y + if upper { -1 } else { 1 }, z], other))
    }

    pub const fn flower_count(self) -> Option<u8> {
        let second = match self.launch_id() {
            4192 => Self::PinkPetalsEast,
            4199 => Self::WildflowersEast,
            _ => return None,
        };
        Some(1 + self.pose(second) / 4)
    }

    /// Retain the species when adding flowers. Turns run clockwise from north.
    pub const fn flower_patch(self, turn: u8, count: u8) -> Self {
        let (base, second) = match self.launch_id() {
            4192 => (Self::PinkPetals, Self::PinkPetalsEast),
            4199 => (Self::Wildflowers, Self::WildflowersEast),
            _ => panic!("not a flower patch"),
        };
        assert!(count >= 1 && count <= 4);
        base.at_pose(second, (count - 1) * 4 + turn % 4)
    }

    pub const fn dry_grass(self) -> bool {
        matches!(self, Self::ShortDryGrass | Self::TallDryGrass)
    }
}

impl Block {
    /// Sample at most once per game tick. The caller checks for air at the
    /// candidate cell and animates the particle for the returned tick count.
    /// A roof does not suppress particles when the internal light is low.
    pub fn firefly_spawn(
        self,
        tick: u64,
        [x, y, z]: [i32; 3],
        internal_light: u8,
    ) -> Option<([i32; 3], u16)> {
        if self != Self::FireflyBush || internal_light > 13 {
            return None;
        }
        let draw = crate::climate::hash(tick, x.into(), y.into(), z.into());
        if draw % 10 >= 7 {
            return None;
        }
        let offset = |bits: u64| (bits % 11) as i32 - 5;
        Some((
            [
                x.checked_add(offset(draw >> 8))?,
                y.checked_add(((draw >> 16) % 6) as i32)?,
                z.checked_add(offset(draw >> 24))?,
            ],
            200 + ((draw >> 32) % 101) as u16,
        ))
    }
}
