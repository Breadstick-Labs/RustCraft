use crate::Stack;

impl Stack {
    /// Zero-based potency of an ominous bottle. A plain bottle grants level I.
    pub const fn omen_amplifier(self) -> Option<u8> {
        match (self.id, self.meta) {
            (677, 0..=4) => Some(self.meta as u8),
            _ => None,
        }
    }
}

#[test]
fn omen_amplifier_only_accepts_the_five_bottle_levels() {
    let bottle = Stack::one(677);
    for meta in 0..=4 {
        assert_eq!(Stack { meta, ..bottle }.omen_amplifier(), Some(meta as u8));
    }
    for meta in [5, 256, u64::MAX] {
        assert_eq!(Stack { meta, ..bottle }.omen_amplifier(), None);
    }
    for id in [335, 373, 620, 676, 678] {
        assert_eq!(Stack::one(id).omen_amplifier(), None);
    }
}
