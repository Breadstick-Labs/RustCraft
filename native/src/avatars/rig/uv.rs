//! Outward-facing box nets. X faces are viewed from the respective side.
//! The crown's far edge is -Z. All coordinate origins are top left.
use super::Vertex;
use glam::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Face {
    NegX,
    PosX,
    Bottom,
    Top,
    Front,
    Back,
}

impl Face {
    pub(crate) const ALL: [Self; 6] = [
        Self::NegX,
        Self::PosX,
        Self::Bottom,
        Self::Top,
        Self::Front,
        Self::Back,
    ];

    pub(crate) fn corner(self, vertex: usize) -> [u16; 2] {
        let (a, b) = [(0, 0), (1, 0), (1, 1), (0, 0), (1, 1), (0, 1)][vertex];
        match self {
            Self::NegX | Self::Bottom | Self::Top => [b, a],
            Self::PosX => [1 - b, 1 - a],
            Self::Front | Self::Back => [a, 1 - b],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Rect(pub [u16; 4]);

impl Rect {
    pub(crate) fn texel(self, corner: [u16; 2]) -> [u16; 2] {
        // 16 bits including a 1/16-texel guard at both ends. Do the
        // arithmetic in 32 bits so the final atlas corner never wraps.
        let [x, y, w, h] = self.0;
        let fixed = |u: u16, n: u16, end: u16| {
            debug_assert!(n > 0 && u + n <= 4096 && end <= 1);
            (u32::from(u) * 16 + 1 + u32::from(end) * (u32::from(n) * 16 - 2)) as u16
        };
        [fixed(x, w, corner[0]), fixed(y, h, corner[1])]
    }
}

pub(crate) fn unpack(region: &[u8; super::STRIDE]) -> ([u16; 2], [u16; 3]) {
    let origin = [
        u16::from_le_bytes([region[16], region[17]]),
        u16::from_le_bytes([region[18], region[19]]),
    ];
    let size = [region[20].into(), region[21].into(), region[22].into()];
    (origin, size)
}

/// The local box net occupies 2(W+D) × (D+H). Keep the measured width
/// independent of the top and side depth. No rescaling a square to a strip.
pub(crate) fn net([x, y]: [u16; 2], [w, h, d]: [u16; 3], face: Face) -> Rect {
    use Face::*;
    Rect(match face {
        PosX => [x, y + d, d, h],
        Front => [x + d, y + d, w, h],
        NegX => [x + d + w, y + d, d, h],
        Back => [x + d + w + d, y + d, w, h],
        Top => [x + d, y, w, d],
        Bottom => [x + d + w, y, w, d],
    })
}

/// Measure in rest space after all local transformations, before pose.
/// Opposite edge lengths are averaged for tapered and bent appendages.
pub(crate) fn extent(part: &[Vertex; 36]) -> [f32; 3] {
    let edge = |a: usize, b: usize| Vec3::from(part[a].pos).distance(part[b].pos.into());
    [
        (edge(1, 6) + edge(0, 7) + edge(2, 11) + edge(5, 8)) * 0.25,
        (edge(0, 1) + edge(5, 2) + edge(6, 7) + edge(11, 8)) * 0.25,
        (edge(5, 0) + edge(2, 1) + edge(8, 7) + edge(11, 6)) * 0.25,
    ]
}
