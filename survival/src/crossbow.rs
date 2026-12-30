//! The loaded arrow travels with the tool through transfers and repairs.
//! Bits 19..24 normally hold two armor-only ranks. They do not overlap
//! the low 13 wear bits, prior work at 13..18 or Unbreaking at 58..60.
use crate::{
    Stack,
    alchemy::{Delivery, Formula, SPECTRAL, TIPPED},
};

const SHIFT: u32 = 19;
const PAYLOAD: u64 = 63 << SHIFT;

// A crossbow breaks at 465, so only nine low bits are wear. The two
// highest spare wear bits tag a rocket. Its 44 component bits fit around
// the existing work tag (13..18) and Unbreaking rank (58..60).
const ROCKET_TAG: u64 = 3 << 11;
const CHARGE: u64 = (15 << 9) | (((1u64 << 39) - 1) << SHIFT) | (7 << 61);

impl Stack {
    pub(crate) fn projectiles() -> impl Iterator<Item = Self> {
        [Self::one(262), Self::one(SPECTRAL)]
            .into_iter()
            .chain(Formula::all().map(|f| f.stack(Delivery::Tipped)))
    }

    pub fn charged_crossbow() -> Self {
        let mut tool = Self::one(532);
        tool.load_arrow(Self::one(262));
        tool
    }

    pub(crate) fn bolt_bits(self) -> u64 {
        if self.id != 532 {
            0
        } else if self.meta & ROCKET_TAG == ROCKET_TAG {
            self.meta & CHARGE
        } else {
            self.meta & PAYLOAD
        }
    }

    pub fn loaded_arrow(self) -> Option<Self> {
        let bits = self.bolt_bits();
        if bits & ROCKET_TAG == ROCKET_TAG {
            let meta =
                (bits >> SHIFT & ((1u64 << 39) - 1)) | (bits >> 61) << 39 | (bits >> 9 & 3) << 42;
            return Self::checked(crate::fireworks::ROCKET, meta, 1);
        }
        match bits >> SHIFT {
            0 => None,
            1 => Some(Self::one(262)),
            2 => Some(Self::one(SPECTRAL)),
            n => Some(Formula::from_index(n - 3)?.stack(Delivery::Tipped)),
        }
    }

    pub(crate) fn load_arrow(&mut self, arrow: Stack) {
        debug_assert_eq!(self.id, 532);
        self.unload_arrow();
        if arrow.id == crate::fireworks::ROCKET {
            debug_assert!(arrow.valid());
            self.meta |= ROCKET_TAG
                | (arrow.meta & ((1u64 << 39) - 1)) << SHIFT
                | (arrow.meta >> 39 & 7) << 61
                | (arrow.meta >> 42) << 9;
            return;
        }
        let code = match arrow.id {
            262 => 1,
            SPECTRAL => 2,
            TIPPED => arrow.meta + 3,
            _ => unreachable!(),
        };
        debug_assert!(code <= 63);
        self.meta = self.meta & !PAYLOAD | (code << SHIFT);
    }

    pub(crate) fn unload_arrow(&mut self) {
        self.meta &= !self.bolt_bits();
    }

    pub(crate) fn valid_crossbow(self) -> bool {
        let wear = u64::from(self.damage());
        let unbreaking = self.meta >> 58 & 7;
        unbreaking <= 3
            && (self.bolt_bits() == 0 || self.loaded_arrow().is_some())
            && self.meta == wear | self.work_tag() | self.bolt_bits() | unbreaking << 58
    }
}

#[test]
fn crossbow_preserves_each_projectile_without_mutating_ranks() {
    let mut s = Stack::one(532);
    s.meta = 464 | (23 << 13) | (3 << 58);
    let unloaded = s;
    for arrow in Stack::projectiles() {
        s.load_arrow(arrow);
        assert!(s.valid() && s.valid_for_transfer());
        assert_eq!(s.loaded_arrow(), Some(arrow));
        assert_eq!(s.spells().level(34), 3);
        let round: Stack = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(round, s);
        s.enchant(s.spells());
        assert_eq!(round, s);
        s.unload_arrow();
        assert_eq!(s, unloaded);
    }
    for meta in [465, 1 << 15, PAYLOAD, 1 << 36, 4 << 58] {
        let bad = Stack { meta, ..s };
        assert!(!bad.valid() && !bad.valid_for_transfer());
    }
}
