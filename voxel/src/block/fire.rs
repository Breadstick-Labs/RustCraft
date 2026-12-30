//! Normal flames store their age. Visible attachments follow the current
//! supporting blocks, so replacing a neighbour cannot leave a floating sheet.
use super::Block;

impl Block {
    pub const fn fire_age(self) -> Option<u8> {
        match self {
            Self::Fire => Some(0),
            flame if flame.launch_id() == 51 => Some((flame as u16 - Self::Fire1 as u16 + 1) as u8),
            _ => None,
        }
    }

    pub const fn fire(age: u8) -> Option<Self> {
        match age {
            0 => Some(Self::Fire),
            1..=15 => Some(Self::ALL[Self::Fire1 as usize + age as usize - 1]),
            _ => None,
        }
    }

    /// Common fuel check for active flames, sparks and visible attachments.
    pub fn feeds_fire(self) -> bool {
        !self.is_waterlogged()
            && !self.nether_wood()
            && (matches!(
                self.launch_id(),
                5 | 17 | 18 | 151
                    ..=154
                        | 31
                        | 35
                        | 46
                        | 47
                        | 53
                        | 85
                        | 106
                        | 107
                        | 138
                        | 141
                        | 147
                        | 148
                        | 171
                        | 204
                        | 205
                        | 236
                        | 237
                        | 4289
                        | 4290
                        | 250
                        | 4305
                        | 4306
                        | 4369
                        | 4370
                        | 4379
                        | 4096
                        | 4098
                        | 4099
                        | 4287
                        | 4173
                        | 4253
                        | 4278
                        | 4304
                        | 4354..=4366
            ) || self.is_meadow()
                || self.stalk().is_some()
                || self.garden().is_some_and(|m| m.burns)
                || self.slab().is_some_and(|s| s.lower == Block::WoodenSlab))
    }
}

#[test]
fn fire_age_round_trips_and_only_normal_flames_can_age() {
    for age in 0u8..=15 {
        let b = Block::fire(age).unwrap();
        assert_eq!(b.fire_age(), Some(age));
        assert!(b.is_fire() && !b.is_solid());
        assert_eq!(b.emission(), 15);
        assert_eq!(b.mining_state(), Block::Fire);
        for reverse in [false, true] {
            let e = b.property_edits(reverse);
            assert_eq!(e.len(), 1);
            assert_eq!(e[0].key, "age");
            assert_eq!(e[0].value, age.to_string());
            assert_eq!(
                e[0].next,
                Block::fire((age + if reverse { 15 } else { 1 }) % 16)
            );
        }
    }
    assert_eq!(Block::fire(16), None);
    assert_eq!(Block::fire(255), None);
    assert_eq!(Block::SoulFire.fire_age(), None);
    assert!(Block::SoulFire.is_fire() && !Block::SoulFire.is_solid());
    assert_eq!(Block::SoulFire.emission(), 10);
    assert!(!Block::Campfire.is_fire());
}
