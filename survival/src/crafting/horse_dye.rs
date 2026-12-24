//! Leather horse armor and wolf armor can share the table or personal grid with
//! one to eight dyes. Each occupied dye slot provides one color.
use crate::{Stack, life::horses::Armor};

// Historical dye metadata runs from black to white. Armor pigments
// are distinct from both the wool shades and the item art palette.
const PIGMENTS: [u32; 16] = [
    0x1D1D21, 0xB02E26, 0x5E7C16, 0x835432, 0x3C44AA, 0x8932B8, 0x169C9C, 0x9D9D97, 0x474F52,
    0xF38BAA, 0x80C71F, 0xFED83D, 0x3AB3DA, 0xC74EBD, 0xF9801D, 0xF9FFFE,
];

pub(crate) fn pigment(dye: Stack) -> Option<[u8; 3]> {
    if dye.id != 351 || !dye.valid() {
        return None;
    }
    let [_, r, g, b] = PIGMENTS.get(usize::try_from(dye.meta).ok()?)?.to_be_bytes();
    Some([r, g, b])
}

pub(super) fn mix(slots: &[Option<Stack>; 9]) -> Option<Stack> {
    let mut leather = None;
    let mut colors = [[0; 3]; 8];
    let mut count = 0;
    for &stack in slots.iter().flatten() {
        if (stack.id == Armor::Leather as u16 || stack.id == 703) && leather.is_none() {
            leather = Some(stack);
        } else {
            *colors.get_mut(count)? = pigment(stack)?;
            count += 1;
        }
    }
    let mut piece = leather?;
    if piece.id != 703 {
        return Armor::dye(piece, &colors[..count]);
    }
    if !piece.valid() {
        return None;
    }
    // Reuse the common RGB + 1 pigment representation without including
    // anvil work or wear in the color mix.
    let color = piece.wolf_color_bits();
    let swatch = Stack {
        meta: color >> 13,
        ..Stack::one(Armor::Leather as u16)
    };
    let dyed = Armor::dye(swatch, &colors[..count])?;
    piece.meta = (piece.meta ^ color) | (dyed.meta << 13);
    Some(piece)
}
