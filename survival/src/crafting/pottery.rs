//! One item identity per pot. Back, left, right and front, low to high.
//! Keep existing patterns on their three-bit encoding. Use five-bit fields
//! only when a newer sherd needs them, so every design stacks uniquely.
use crate::Stack;

// Append only. The first six entries already have saved three-bit patterns.
pub(super) const MATERIALS: [u16; 10] = [336, 680, 681, 693, 694, 695, 696, 697, 698, 699];
const ORIGINAL: usize = 6;
const PATTERN: u64 = 1 << 12;
const EXTENDED: u64 = 1 << 20;

/// Exercise each side in both saved layouts. One newer neighbour forces
/// the wide layout even when the side being varied is an old sherd.
pub(crate) fn pot_designs() -> impl Iterator<Item = Stack> {
    [MATERIALS[0], MATERIALS[ORIGINAL]]
        .into_iter()
        .flat_map(|fill| {
            [1, 3, 5, 7].into_iter().flat_map(move |side| {
                MATERIALS.into_iter().map(move |id| {
                    let mut grid = [None; 9];
                    for i in [1, 3, 5, 7] {
                        grid[i] = Some(Stack::one(if side == i { id } else { fill }));
                    }
                    craft(&grid).expect("pot design")
                })
            })
        })
}

pub(super) fn accepts(stack: Stack) -> bool {
    stack.meta == 0 && MATERIALS.contains(&stack.id) && stack.valid()
}

/// The recipe has already checked the diamond and the four ingredients.
/// Use the actual grid order even when the shape also matches mirrored.
pub(super) fn craft(slots: &[Option<Stack>; 9]) -> Option<Stack> {
    let mut pot = Stack::one(4328);
    let mut indices = [0; 4];
    for (index, i) in indices.iter_mut().zip([1, 3, 5, 7]) {
        let item = slots[i]?;
        *index = MATERIALS.iter().position(|&id| id == item.id)?;
    }
    if indices != [0; 4] {
        let (marker, width) = if indices.iter().any(|&i| i >= ORIGINAL) {
            (EXTENDED, 5)
        } else {
            (PATTERN, 3)
        };
        pot.meta = marker;
        for (side, index) in indices.into_iter().enumerate() {
            pot.meta |= (index as u64) << (width * side);
        }
    }
    Some(pot)
}

impl Stack {
    /// Material item IDs in crafting grid order (back, left, right, front).
    pub fn pot_sides(self) -> Option<[u16; 4]> {
        if self.id != 4328 {
            return None;
        }
        if self.meta == 0 {
            return Some([MATERIALS[0]; 4]);
        }
        let (width, extended) = if (PATTERN + 1..2 * PATTERN).contains(&self.meta) {
            (3, false)
        } else if (EXTENDED + 1..2 * EXTENDED).contains(&self.meta) {
            (5, true)
        } else {
            return None;
        };
        let mut sides = [0; 4];
        let mut newer = false;
        for (side, id) in sides.iter_mut().enumerate() {
            let index = ((self.meta >> (width * side)) & ((1 << width) - 1)) as usize;
            *id = *MATERIALS.get(index)?;
            newer |= index >= ORIGINAL;
        }
        (extended == newer).then_some(sides)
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
