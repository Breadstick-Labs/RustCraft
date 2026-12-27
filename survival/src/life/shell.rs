//! Legacy shell palette and geometry lookup. Live actors keep the fields below.
//! Preserve all undyed faces (0–5, plus bit 3 for an open lid). Each dye
//! has twelve poses of its own, beginning at 16.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ShulkerShell {
    pub face: u8,
    pub open: bool,
    pub dye: Option<u8>,
}

impl ShulkerShell {
    pub fn decode(value: u8) -> Self {
        if (16..208).contains(&value) {
            let index = value - 16;
            Self {
                face: index % 6,
                open: index % 12 >= 6,
                dye: Some(index / 12),
            }
        } else {
            let face = value & 7;
            Self {
                face: if face < 6 { face } else { 0 },
                open: value & 8 != 0,
                dye: None,
            }
        }
    }

    pub fn encode(self) -> u8 {
        let face = if self.face < 6 { self.face } else { 0 };
        match self.dye {
            Some(color @ 0..=15) => 16 + 12 * color + 6 * u8::from(self.open) + face,
            _ => face | (u8::from(self.open) << 3),
        }
    }
}

#[test]
fn shulker_shells_share_no_codes_and_keep_the_original_undyed_poses() {
    let mut used = [false; 256];
    for dye in std::iter::once(None).chain((0..16).map(Some)) {
        for face in 0..6 {
            for open in [false, true] {
                let shell = ShulkerShell { face, open, dye };
                let n = shell.encode();
                assert_eq!(ShulkerShell::decode(n), shell);
                assert!(!std::mem::replace(&mut used[usize::from(n)], true));
                if dye.is_none() {
                    assert_eq!(n, face | if open { 8 } else { 0 });
                }
            }
        }
    }
    for n in 0..=255 {
        assert!(used[usize::from(ShulkerShell::decode(n).encode())]);
    }
}
