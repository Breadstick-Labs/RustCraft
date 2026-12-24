use super::Block;

impl Block {
    pub const fn nylium(self) -> bool {
        matches!(self, Self::CrimsonNylium | Self::WarpedNylium)
    }
    /// Vertical step from support to tip. The two tips with age zero
    /// double as portable items. Body segments carry no growth clock.
    pub const fn nether_vine(self) -> i32 {
        if self.launch_id() != 158 {
            return 0;
        }
        match self {
            Self::WeepingVines => -1,
            Self::TwistingVines => 1,
            b if b.state_id() >= Self::TwistingVinesPlant.state_id() => 1,
            b if b.state_id() >= Self::WeepingVinesPlant.state_id() => -1,
            _ => 0,
        }
    }
    pub const fn vine_age(self) -> Option<u8> {
        match self {
            Self::WeepingVines | Self::TwistingVines => Some(0),
            Self::WeepingVinesPlant | Self::TwistingVinesPlant => None,
            b => match b.nether_vine() {
                -1 => Some((b.state_id() - Self::WeepingVinesPlant.state_id()) as u8),
                1 => Some((b.state_id() - Self::TwistingVinesPlant.state_id()) as u8),
                _ => None,
            },
        }
    }
    pub const fn vine_segment(dy: i32, age: Option<u8>) -> Self {
        let (tip, stem) = match dy {
            -1 => (Self::WeepingVines, Self::WeepingVinesPlant),
            1 => (Self::TwistingVines, Self::TwistingVinesPlant),
            _ => panic!("not a vine direction"),
        };
        match age {
            Some(0) => tip,
            None => stem,
            Some(n) if n <= 25 => Self::ALL[stem as usize + n as usize],
            _ => panic!("invalid vine age"),
        }
    }
}

#[test]
fn underground_plants_survive_portable_and_world_round_trips() {
    for (id, n) in [(157, 5), (158, 7)] {
        for meta in 0..n {
            let b = Block::from_item(id, meta).unwrap();
            assert_eq!(b.variant() as u64, meta);
            assert_eq!(b.is_solid(), id == 157);
            assert_eq!(b.emission() == 15, b == Block::Shroomlight);
        }
        assert!(Block::from_item(id, n).is_none());
    }
    for dy in [-1, 1] {
        for age in (0..=25).map(Some).chain([None]) {
            let b = Block::vine_segment(dy, age);
            assert_eq!(b.nether_vine(), dy);
            assert_eq!(b.vine_age(), age);
            assert_eq!(b.ticks_as_plant(), matches!(age, Some(0..=24)));
            assert_eq!(Block::from_state_id(b.state_id()), Some(b));
            assert_eq!(
                Block::from_item(158, u64::from(b.variant())),
                Some(Block::vine_segment(dy, Some(0)))
            );
        }
    }
}
