//! Project the whole edit before showing a preview or consuming anything.
use super::{Block, Cell, World, replaceable, shape};

#[derive(Clone, Copy)]
pub(crate) struct WallEdit {
    pub placed: Block,
    pub form: shape::WallForm,
    growth: shape::WallGrowth,
}

impl WallEdit {
    pub fn blocked(self, at: Cell, mut test: impl FnMut(Cell, &shape::Shape) -> bool) -> bool {
        test(at, &self.form.geometry(true)) || self.growth.blocked(at, test)
    }
}

pub(crate) fn wall_edit(w: &mut World, material: Block, at: Cell) -> Option<WallEdit> {
    let [x, y, z] = at;
    if !material.is_wall() || !(0..rustcraft_voxel::HEIGHT as i32).contains(&y) {
        return None;
    }
    let old = w.get(x, y, z);
    if !replaceable(old) {
        return None;
    }
    let placed = material.with_waterlogged(old == Block::Water);
    let mut read = |[x, y, z]: Cell| w.get(x, y, z);
    Some(WallEdit {
        placed,
        form: shape::wall_stack(at, &mut read, |_, _| {}),
        growth: shape::WallGrowth::project(at, placed, read),
    })
}
