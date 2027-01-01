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

    /// (Ignition, burn) weights. Ignition attracts a flame to adjacent air.
    /// Burn is the chance of losing this block on a direct hit, out of 300
    /// horizontally or 250 vertically.
    pub fn fire_odds(self) -> (u8, u8) {
        if self.is_waterlogged() || self.nether_wood() {
            return (0, 0);
        }
        match self.launch_id() {
            // Logs and stems, then worked wood and roots.
            17 | 151..=153 | 204 | 4096 => (5, 5),
            5 | 53 | 85 | 107 | 138 | 141 | 154 | 205 | 237 | 4289 => (5, 20),
            187 | 189 | 190 => (5, 100),
            4287 => (15, 20),
            199 => (15, 60),
            46 | 106 | 4278 => (15, 100),
            47 | 236 | 4290 | 4354..=4366 => (30, 20),
            18 | 35 | 147 | 148 | 191..=195 | 4098 | 4173 => (30, 60),
            171 | 4099 => (60, 20),
            4379 => (60, 60),
            31 | 32 | 37 | 250 | 4253 | 4305 | 4306 | 4369 | 4370 => (60, 100),
            _ if self.stalk().is_some() => (60, 60),
            _ if self.is_meadow() || self.garden().is_some_and(|m| m.burns) => (60, 100),
            _ if self.slab().is_some_and(|s| s.lower == Block::WoodenSlab) => (5, 20),
            _ => (0, 0),
        }
    }

    /// Common fuel check for active flames, sparks and visible attachments.
    pub fn feeds_fire(self) -> bool {
        self.fire_odds().0 != 0
    }
}

#[test]
fn water_and_fire_resistant_materials_switch_off_both_fire_weights() {
    for &block in Block::ALL {
        let (ignite, burn) = block.fire_odds();
        assert_eq!(ignite > 0, burn > 0, "{block:?}");
        assert!(ignite <= 60 && burn <= 100, "{block:?}");
        if block.is_waterlogged() || block.nether_wood() {
            assert_eq!((ignite, burn), (0, 0), "{block:?}");
        }
    }
    assert_eq!(Block::BambooShoot.fire_odds(), (0, 0));
    assert_eq!(Block::Bamboo.fire_odds(), (60, 60));
    assert_eq!(Block::DeadBush.fire_odds(), (60, 100));
    assert_eq!(Block::DriedKelpBlock.fire_odds(), (30, 60));
    assert_eq!(Block::HayBlock.fire_odds(), (60, 20));
    assert_eq!(Block::Beehive.fire_odds(), (5, 20));
    assert_eq!(Block::BeeNest.fire_odds(), (30, 20));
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
