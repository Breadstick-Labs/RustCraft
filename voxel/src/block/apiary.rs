//! Bee home poses keep level and front independent of the item payload.
use super::Block;

impl Block {
    /// Flowering leaves' placed poses also yield nectar. A flooded propagule
    /// or waterlogged azalea leaf does not satisfy the plant predicate.
    pub const fn bee_plant(self) -> bool {
        use Block::*;
        if self.is_meadow() {
            return matches!(self.launch_id(), 4187 | 4190..=4192 | 4194 | 4196 | 4199);
        }
        if self.chorus_age().is_some() {
            return true;
        }
        if self.launch_id() == 250 {
            return !matches!(self, GoldenDandelion);
        }
        matches!(
            self,
            Flower
                | Torchflower
                | PitcherPlant
                | PitcherPlantUpper
                | OpenEyeblossom
                | Rose
                | CherryLeaves
                | PlacedCherryLeaves
                | FloweringAzalea
                | FloweringAzaleaLeaves
                | PlacedFloweringAzaleaLeaves
                | SporeBlossom
                | MangrovePropagule
                | HangingPropagule0
                | HangingPropagule1
                | HangingPropagule2
                | HangingPropagule3
                | HangingPropagule4
        )
    }

    pub const fn bee_home(self) -> bool {
        matches!(self.launch_id(), 236 | 237)
    }

    pub const fn honey(self) -> Option<u8> {
        if !self.bee_home() {
            return None;
        }
        let i = (self as usize - Self::BeeNest as usize) % 6;
        Some(i as u8)
    }

    /// North, east, south, west. Only the front can be used as an exit.
    pub const fn hive_face(self) -> Option<[i32; 3]> {
        if !self.bee_home() {
            return None;
        }
        let facing = ((self as usize - Self::BeeNest as usize) / 6) % 4;
        Some([[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]][facing])
    }

    pub const fn with_honey(self, level: u8) -> Option<Self> {
        if let Some(current) = self.honey()
            && level <= 5
        {
            Some(Self::ALL[self as usize - current as usize + level as usize])
        } else {
            None
        }
    }

    pub(super) const fn rotate_home(self, turn: u8) -> Self {
        let base = if self.launch_id() == 236 {
            Self::BeeNest
        } else {
            Self::Beehive
        };
        Self::ALL[base as usize + 6 * turn as usize + self.honey().unwrap() as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apiary_all_facings_keep_their_level_and_opposite_exit() {
        for id in [236, 237] {
            let basic = Block::from_launch_id(id).unwrap();
            assert_eq!(basic.honey(), Some(0));
            assert!(basic.with_honey(6).is_none());
            let mut poses = std::collections::BTreeSet::new();
            for dir in [[1, 0, 0], [0, 0, 1], [-1, 0, 0], [0, 0, -1]] {
                for level in 0..=5 {
                    let pose = basic
                        .with_honey(level)
                        .unwrap()
                        .facing(dir.map(|n| n as f32));
                    assert_eq!(pose.honey(), Some(level));
                    assert_eq!(pose.hive_face(), Some(dir.map(|n| -n)));
                    assert_eq!(pose.variant(), 0);
                    assert_eq!(pose.launch_id(), id);
                    assert!(poses.insert(pose.state_id()));
                }
            }
            assert_eq!(poses.len(), 24);
        }
        assert!(Block::HoneycombBlock.honey().is_none());
        assert!(Block::HoneycombBlock.hive_face().is_none());
        assert!(Block::HoneycombBlock.with_honey(0).is_none());
    }
}
