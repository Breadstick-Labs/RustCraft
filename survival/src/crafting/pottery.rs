//! One item identity per pot. Back, left, right and front, low to high.
//! Keep existing patterns on their three-bit encoding. Use five-bit fields
//! only when a newer sherd needs them, so every design stacks uniquely.
use crate::Stack;

// Append only. The first six entries already have saved three-bit patterns.
pub(super) const MATERIALS: [u16; 24] = [
    336, 680, 681, 693, 694, 695, 696, 697, 698, 699, 730, 731, 732, 733, 734, 735, 736, 737, 738,
    739, 740, 741, 742, 743,
];
const _: () = assert!(MATERIALS.len() <= 32);
const ORIGINAL: usize = 6;
const PATTERN: u64 = 1 << 12;
const EXTENDED: u64 = 1 << 20;

/// Exercise each side in both saved layouts. One newer neighbour forces
/// the wide layout even when the side being varied is an old sherd.
pub(crate) fn pot_designs() -> impl Iterator<Item = Stack> {
    // Preserve all eighty published examples, including their row numbers.
    // Append the new material group only after visiting both fills.
    let (previous, additions) = MATERIALS.split_at(10);
    [previous, additions].into_iter().flat_map(|materials| {
        [MATERIALS[0], MATERIALS[ORIGINAL]]
            .into_iter()
            .flat_map(move |fill| {
                [1, 3, 5, 7].into_iter().flat_map(move |side| {
                    materials.iter().map(move |&id| {
                        let mut grid = [None; 9];
                        for i in [1, 3, 5, 7] {
                            grid[i] = Some(Stack::one(if side == i { id } else { fill }));
                        }
                        craft(&grid).expect("pot design")
                    })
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
    Stack::pot([slots[1]?.id, slots[3]?.id, slots[5]?.id, slots[7]?.id])
}

impl Stack {
    pub(crate) fn pot(sides: [u16; 4]) -> Option<Self> {
        let mut pot = Stack::one(4328);
        let mut indices = [0; 4];
        for (index, item) in indices.iter_mut().zip(sides) {
            *index = MATERIALS.iter().position(|&id| id == item)?;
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

#[test]
fn every_four_sided_design_has_one_ordered_encoding() {
    let mut seen = vec![false; 2 * EXTENDED as usize];
    for mut index in 0..MATERIALS.len().pow(4) {
        let sides = std::array::from_fn(|_| {
            let id = MATERIALS[index % MATERIALS.len()];
            index /= MATERIALS.len();
            id
        });
        let mut grid = [None; 9];
        for (spot, id) in [1, 3, 5, 7].into_iter().zip(sides) {
            grid[spot] = Some(Stack::one(id));
        }
        let pot = craft(&grid).unwrap();
        assert!(!std::mem::replace(&mut seen[pot.meta as usize], true));
        assert_eq!(pot.pot_sides(), Some(sides));
    }
    assert_eq!(seen.into_iter().filter(|v| *v).count(), 331_776);
}
