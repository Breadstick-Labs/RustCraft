//! Immutable rest-space address used in the baker and renderer.
//! 6-byte signed center, 3 extents, 1 joint and 6 named marking selectors.
//! All sizes and positions use 32 model units to a block.
pub const STRIDE: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct BoxKey {
    pub center: [i16; 3],
    pub extent: [u8; 3],
    pub joint: u8,
    pub faces: [u8; 6],
}

impl BoxKey {
    pub fn bytes(self) -> [u8; 16] {
        let mut bytes = [0; 16];
        for (i, v) in self.center.into_iter().enumerate() {
            bytes[2 * i..2 * i + 2].copy_from_slice(&v.to_le_bytes());
        }
        bytes[6..9].copy_from_slice(&self.extent);
        bytes[9] = self.joint;
        bytes[10..16].copy_from_slice(&self.faces);
        bytes
    }
}
