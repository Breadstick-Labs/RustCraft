//! A seat or frame occupies an attachment cell, leaving terrain unchanged.
//! The same small records back the save, the local scene and remote views.
use super::*;
use crate::Stack;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cushion {
    pub color: u8,
    /// Height of the support, in sixteenths of the block below the key.
    pub height: u8,
    pub(crate) rider: Option<u64>,
}

impl Cushion {
    /// Upright torso above bent legs. The seat anchor is the top of the upholstery.
    pub const EYE_HEIGHT: f32 = 1.07;

    pub fn base(self, [x, y, z]: Cell) -> Point {
        [
            x as f32 + 0.5,
            y as f32 - 1. + f32::from(self.height) / 16.,
            z as f32 + 0.5,
        ]
    }
    pub fn seated(self, cell: Cell) -> Point {
        let [x, y, z] = self.base(cell);
        [x, y + 0.1875, z]
    }

    pub fn item(self) -> Stack {
        Stack::one(800 + u16::from(self.color))
    }
}

impl Stack {
    pub const fn is_cushion(self) -> bool {
        matches!(self.id, 800..=815)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemFrame {
    /// Unit direction from the supporting block to the display cell.
    pub normal: [i8; 3],
    pub glow: bool,
    pub rotation: u8,
    pub item: Option<Stack>,
}
impl ItemFrame {
    pub fn item_form(self) -> Stack {
        Stack::one(if self.glow { 839 } else { 838 })
    }

    pub fn signal(self) -> u8 {
        if self.item.is_some() {
            self.rotation + 1
        } else {
            0
        }
    }

    pub(crate) fn support(self, p: Cell) -> Cell {
        std::array::from_fn(|i| p[i] - i32::from(self.normal[i]))
    }

    fn valid(self) -> bool {
        self.normal
            .into_iter()
            .map(|x| u16::from(x.unsigned_abs()))
            .sum::<u16>()
            == 1
            && self.rotation < 8
            && self
                .item
                .map_or(self.rotation == 0, |s| s.count == 1 && s.valid())
    }
}

impl Furnishings {
    pub(crate) fn occupied(&self, p: Cell) -> bool {
        self.paintings.contains_key(&p)
            || self.cushions.contains_key(&p)
            || self.frames.contains_key(&p)
    }

    pub(crate) fn valid_decorations(&self) -> bool {
        let in_bounds = |&[x, y, z]: &Cell| {
            x.unsigned_abs().max(z.unsigned_abs()) < 16_000_000 && (-64..320).contains(&y)
        };
        self.cushions.iter().all(|(p, s)| {
            in_bounds(p)
                && s.color < 16
                && matches!(s.height, 1..=16)
                && !self.paintings.contains_key(p)
                && !self.frames.contains_key(p)
        }) && self
            .frames
            .iter()
            .all(|(p, f)| in_bounds(p) && f.valid() && !self.paintings.contains_key(p))
    }

    pub fn valid_display_view(&self) -> bool {
        self.cushions.len() <= NEARBY_LIMIT
            && self.frames.len() <= NEARBY_LIMIT
            && self.valid_decorations()
            && self.cushions.values().all(|seat| seat.rider.is_none())
            && self
                .frames
                .values()
                .filter_map(|f| f.item)
                .all(|s| s.public_cargo() == s)
    }
}
