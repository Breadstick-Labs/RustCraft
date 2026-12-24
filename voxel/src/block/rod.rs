//! Rod state order is persistent. Each direction contains the eight portable
//! finishes in the same order as solid copper, before and after a strike.
use super::Block;

pub(super) const FACING: [[i32; 3]; 6] = [
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, -1],
    [1, 0, 0],
    [0, 0, 1],
    [-1, 0, 0],
];
const FINISHES: usize = 8;
const POWER: usize = FINISHES * FACING.len();
const WET: usize = 2 * POWER;
const FIRST: usize = Block::LightningRod as usize;
const _: () =
    assert!(Block::WetChargedWaxedOxidizedLightningRodWest as usize + 1 == FIRST + 2 * WET);

const END_RODS: [Block; 6] = [
    Block::EndRod,
    Block::EndRodDown,
    Block::EndRodNorth,
    Block::EndRodEast,
    Block::EndRodSouth,
    Block::EndRodWest,
];

impl Block {
    /// Direction from the wide base to the white tip. End rods have no support requirement.
    pub fn end_rod_facing(self) -> Option<[i32; 3]> {
        if self.launch_id() != 4177 {
            return None;
        }
        END_RODS.iter().position(|&b| b == self).map(|i| FACING[i])
    }

    pub(super) fn end_rod_attached(mount: [i32; 3]) -> Option<Self> {
        FACING
            .iter()
            .position(|&d| d.map(|v| -v) == mount)
            .map(|i| END_RODS[i])
    }

    pub(super) const fn rod_finish(self) -> u8 {
        ((self as usize - FIRST) % FINISHES) as u8
    }

    pub(super) fn rod_with_finish(self, index: u8) -> Self {
        debug_assert!(self.launch_id() == 221 && usize::from(index) < FINISHES);
        Self::ALL[self as usize - usize::from(self.rod_finish()) + usize::from(index)]
    }

    pub const fn rod_facing(self) -> Option<[i32; 3]> {
        if self.launch_id() == 221 {
            Some(FACING[(self as usize - FIRST) / FINISHES % FACING.len()])
        } else {
            None
        }
    }

    pub(super) fn rod_attached(self, mount: [i32; 3]) -> Option<Self> {
        let side = FACING
            .iter()
            .position(|&direction| direction.map(|v| -v) == mount)?;
        let offset = self as usize - FIRST;
        Some(Self::ALL[FIRST + offset / POWER * POWER + side * FINISHES + offset % FINISHES])
    }

    pub const fn rod_powered(self) -> bool {
        self.launch_id() == 221 && (self as usize - FIRST) % WET >= POWER
    }

    pub fn rod_power(self, on: bool) -> Self {
        if self.launch_id() != 221 || on == self.rod_powered() {
            self
        } else if on {
            Self::ALL[self as usize + POWER]
        } else {
            Self::ALL[self as usize - POWER]
        }
    }

    pub(crate) const fn wet_rod(self) -> bool {
        self.launch_id() == 221 && self as usize >= FIRST + WET
    }

    pub(super) fn rod_water(self, wet: bool) -> Self {
        if wet == self.wet_rod() {
            self
        } else if wet {
            Self::ALL[self as usize + WET]
        } else {
            Self::ALL[self as usize - WET]
        }
    }
}

#[test]
fn rod_pose_changes_affect_only_one_saved_field_at_a_time() {
    use super::Patina;
    let mut poses = std::collections::BTreeSet::new();
    for meta in 0..8 {
        let first = Block::from_item(221, meta).unwrap();
        for toward in FACING {
            let attachment = toward.map(|x| -x);
            for wet in [false, true] {
                for pulse in [false, true] {
                    let b = first
                        .attached(attachment)
                        .unwrap()
                        .rod_power(pulse)
                        .with_waterlogged(wet);
                    assert!(poses.insert(b.state_id()));
                    assert_eq!(b.rod_facing(), Some(toward));
                    assert_eq!(b.rod_powered(), pulse);
                    assert_eq!(b.is_waterlogged(), wet);
                    assert_eq!(b.variant(), meta as u8);
                    assert_eq!(b.rod_power(!pulse).rod_power(pulse), b);
                    assert_eq!(b.with_waterlogged(!wet).with_waterlogged(wet), b);
                    for stage in 0..4 {
                        for waxed in [false, true] {
                            let finish = Patina { stage, waxed };
                            let changed = b.with_patina(finish).unwrap();
                            assert_eq!(changed.rod_facing(), Some(toward));
                            assert_eq!(changed.rod_powered(), pulse);
                            assert_eq!(changed.is_waterlogged(), wet);
                            assert_eq!(changed.patina(), Some(finish));
                        }
                    }
                }
            }
        }
        assert!(first.attached([1, 1, 0]).is_none());
    }
    assert_eq!(poses.len(), 192);
    assert!(Block::Stone.rod_facing().is_none());
    assert_eq!(Block::Stone.rod_power(true), Block::Stone);
}
