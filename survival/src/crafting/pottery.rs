//! One item identity per pot. Low to high, the four 3-bit fields are
//! back, left, right and front. Append new materials only. The marker
//! distinguishes a pattern from invalid legacy variant numbers.
use crate::Stack;

const MATERIALS: [u16; 6] = [336, 680, 681, 693, 694, 695];
const PATTERN: u64 = 1 << 12;

pub(super) fn accepts(stack: Stack) -> bool {
    stack.meta == 0 && MATERIALS.contains(&stack.id) && stack.valid()
}

/// The recipe has already checked the diamond and the four ingredients.
/// Use the actual grid order even when the shape also matches mirrored.
pub(super) fn craft(slots: &[Option<Stack>; 9]) -> Option<Stack> {
    let mut pot = Stack::one(4328);
    for (side, i) in [1, 3, 5, 7].into_iter().enumerate() {
        let item = slots[i]?;
        let index = MATERIALS.iter().position(|&id| id == item.id)?;
        pot.meta |= (index as u64) << (3 * side);
    }
    if pot.meta != 0 {
        pot.meta |= PATTERN;
    }
    Some(pot)
}

impl Stack {
    /// Material item IDs in crafting grid order (back, left, right, front).
    pub fn pot_sides(self) -> Option<[u16; 4]> {
        if self.id != 4328 || (self.meta != 0 && !(PATTERN + 1..2 * PATTERN).contains(&self.meta)) {
            return None;
        }
        let mut sides = [0; 4];
        for (side, id) in sides.iter_mut().enumerate() {
            *id = *MATERIALS.get(((self.meta >> (3 * side)) & 7) as usize)?;
        }
        Some(sides)
    }

    /// Material item IDs in north, east, south, west order. A pot's
    /// storage_turn follows the placer's look, away from the front.
    pub fn pot_faces(self, turn: u8) -> Option<[u16; 4]> {
        if turn >= 4 {
            return None;
        }
        let [back, left, right, front] = self.pot_sides()?;
        let mut faces = [back, right, front, left];
        faces.rotate_right(turn.into());
        Some(faces)
    }
}
