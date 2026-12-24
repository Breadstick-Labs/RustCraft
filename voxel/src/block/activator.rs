//! Activator rails remember their axis even after every neighbor is gone.
//! Six shapes occur in each powered/unpowered and wet/dry group.
use super::Block;

impl Block {
    pub fn activator(east_west: bool, rise: Option<[i32; 2]>, powered: bool, wet: bool) -> Self {
        let shape = match rise {
            Some([1, 0]) => 2,
            Some([-1, 0]) => 3,
            Some([0, 1]) => 4,
            Some([0, -1]) => 5,
            _ => usize::from(east_west),
        };
        Self::ALL[Self::ActivatorRail as usize
            + shape
            + 6 * usize::from(powered)
            + 12 * usize::from(wet)]
    }

    pub const fn activator_powered(self) -> bool {
        self.launch_id() == 211 && (self as usize - Self::ActivatorRail as usize) % 12 >= 6
    }

    pub(crate) const fn wet_activator(self) -> bool {
        self.launch_id() == 211 && self as usize >= Self::WetActivatorRail as usize
    }

    pub const fn activator_along_x(self) -> bool {
        self.launch_id() == 211
            && matches!((self as usize - Self::ActivatorRail as usize) % 6, 1..=3)
    }

    pub const fn activator_rise(self) -> Option<[i32; 2]> {
        if self.launch_id() != 211 {
            return None;
        }
        match (self as usize - Self::ActivatorRail as usize) % 6 {
            2 => Some([1, 0]),
            3 => Some([-1, 0]),
            4 => Some([0, 1]),
            5 => Some([0, -1]),
            _ => None,
        }
    }

    pub(crate) fn activator_state(self, powered: bool, wet: bool) -> Self {
        Self::activator(
            self.activator_along_x(),
            self.activator_rise(),
            powered,
            wet,
        )
    }
}

#[test]
fn wet_and_dry_routes_use_one_item_and_do_not_alias_panes() {
    let mut poses = std::collections::BTreeSet::new();
    assert_eq!(Block::from_item(211, 0), Some(Block::ActivatorRail));
    assert_eq!(Block::from_item(211, 1), None);
    for &b in Block::ALL.iter().filter(|b| b.launch_id() == 211) {
        let variant = Block::activator(
            b.activator_along_x(),
            b.activator_rise(),
            b.activator_powered(),
            b.is_waterlogged(),
        );
        assert_eq!(b, variant);
        assert_eq!(b.variant(), 0);
        assert_eq!(b.emission(), 0);
        assert_eq!(
            b.with_waterlogged(!b.is_waterlogged())
                .with_waterlogged(b.is_waterlogged()),
            b
        );
        assert_eq!(
            b.mining_state(),
            b.activator_state(false, b.is_waterlogged())
        );
        assert!(poses.insert(b.state_id()));
    }
    assert_eq!(poses.len(), 24);
    assert_eq!(
        poses.first().copied(),
        Some(Block::DisabledHopperEast.state_id() + 1)
    );
    assert_eq!(
        poses.last().copied(),
        Some(Block::WetActiveActivatorRailUpNorth.state_id())
    );
    for meta in 0..16 {
        let pane = Block::from_item(160, meta).unwrap().with_waterlogged(true);
        assert_eq!(pane.variant(), meta as u8);
    }
}
