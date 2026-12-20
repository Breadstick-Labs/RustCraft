//! Store collision growth once for every body checked against this edit.
//! Check direct growth and growth beside a turning stair. Farther
//! down each column the side mask stays constant. As soon as the post flag
//! agrees again, all remaining rows receive identical cover.
use super::{Block, Bounds, SIDES, Shape, WallForm, row_links, wall_stack};
use crate::shape::resolve;

type Cell = [i32; 3];

#[derive(Clone, Copy, Default)]
pub struct WallGrowth {
    arms: [Option<Arm>; 4],
    // A stair cannot itself be a post. Reuse its slot for the receiver.
    turns: [Option<u8>; 4],
    steps: [u8; 4],
    posts: [Option<(u8, u8)>; 5],
}

#[derive(Clone, Copy)]
enum Arm {
    Single(Bounds),
    // A lone clear pane or bar has a cross. Losing its only link can
    // add the three other arms at once. Store just the new sides.
    Cross(Block, u8),
}

impl Arm {
    fn shape(self) -> Shape {
        let mut out = Shape::empty();
        match self {
            Self::Single(b) => out.add(b.min, b.max),
            Self::Cross(block, mask) => {
                let cross = crate::shape::at(block, [Block::Air; 4], true);
                for (i, b) in cross.parts().iter().enumerate() {
                    if mask & (1 << i) != 0 {
                        out.add(b.min, b.max);
                    }
                }
            }
        }
        out
    }
}

// An adjacent stair can turn when a step of the same half joins it.
// Only a face that changes between partial and full can affect a post.
// At most one exposed contact changes per turn. The other changing
// faces point at stairs, so a single receiver slot suffices.
fn turned_neighbor(
    p: Cell,
    side: usize,
    stair: Block,
    placed: Block,
    added: &mut u8,
    read: &mut impl FnMut(Cell) -> Block,
) -> Option<(usize, Block)> {
    let step = stair.stair()?;
    if step.upper != placed.stair()?.upper {
        return None;
    }
    let before = crate::shape::horizontal(p, read);
    let mut after = before;
    after[side ^ 1] = placed;
    let old = step.octants(before);
    let new = step.octants(after);
    *added = new & !old;
    if old == new {
        return None;
    }
    before.into_iter().enumerate().find(|&(j, b)| {
        (b.is_wall() || matches!(b.launch_id(), 85 | 101 | 102 | 113 | 160))
            && crate::shape::full_face_with(stair, SIDES[j ^ 1], before)
                != crate::shape::full_face_with(stair, SIDES[j ^ 1], after)
    })
}

fn column([x, y, z]: Cell, i: usize) -> Cell {
    let [dx, dy, dz] = SIDES.get(i).copied().unwrap_or([0, -1, 0]);
    [x + dx, y + dy, z + dz]
}

// A lone clear pane or iron bar already reaches every side. Only test
// pieces of the new outline which extend into a previously open side.
fn added_arm(block: Block, before: Shape, after: Shape, i: usize) -> Option<Arm> {
    if matches!(block.launch_id(), 101 | 102) && after.parts().len() == 1 + SIDES.len() {
        let mut mask = 0;
        for (j, b) in after.parts().iter().enumerate() {
            if !before.parts().contains(b) {
                mask |= 1 << j;
            }
        }
        return (mask != 0).then_some(Arm::Cross(block, mask));
    }
    let axis = if i < 2 { 0 } else { 2 };
    let reaches = |b: &Bounds| {
        if i.is_multiple_of(2) {
            b.max[axis] == 16
        } else {
            b.min[axis] == 0
        }
    };
    if before.parts().iter().any(reaches) {
        return None;
    }
    after.parts().iter().copied().find(reaches).map(Arm::Single)
}

impl WallGrowth {
    pub fn project(at: Cell, block: Block, read: impl FnMut(Cell) -> Block) -> Self {
        Self::project_with_stair_mask(at, block, read).0
    }

    /// Return the placed stair's octants alongside its effects on the
    /// adjacent steps and barriers. Share the same reads with the preview.
    pub fn project_with_stair_mask(
        at: Cell,
        block: Block,
        mut read: impl FnMut(Cell) -> Block,
    ) -> (Self, Option<u8>) {
        let mut out = Self::default();
        if !(0..crate::HEIGHT as i32).contains(&at[1]) {
            return (out, None);
        }
        let neighbors = crate::shape::horizontal(at, &mut read);
        let mask = block.stair().map(|s| s.octants(neighbors));
        for i in 0..5 {
            let mut p = column(at, i);
            if p[1] < 0 {
                continue;
            }
            let mut b = neighbors.get(i).copied().unwrap_or_else(|| read(p));
            let mut side = i;
            if i < 4 && mask.is_some() && b.stair().is_some() {
                let Some((turn, receiver)) =
                    turned_neighbor(p, i, b, block, &mut out.steps[i], &mut read)
                else {
                    continue;
                };
                out.turns[i] = Some(turn as u8);
                side = turn;
                p = column(p, turn);
                b = receiver;
            }
            if i < 4 && matches!(b.launch_id(), 85 | 101 | 102 | 113 | 160) {
                if block.is_wall() || mask.is_some() || matches!(b.launch_id(), 85 | 113) {
                    let old = resolve(b, p, true, &mut read);
                    let new = resolve(b, p, true, |q| if q == at { block } else { read(q) });
                    out.arms[i] = added_arm(b, old, new, side);
                }
                // A lone pane can lose arms and change the cap below it.
                p[1] -= 1;
                if p[1] < 0 || !read(p).is_wall() {
                    continue;
                }
            } else if !b.is_wall() {
                continue;
            }
            let mut old = wall_stack(p, &mut read, |_, _| {});
            let mut new = wall_stack(p, |q| if q == at { block } else { read(q) }, |_, _| {});
            if p[1] == at[1] && old.arms != new.arms {
                out.arms[i] = added_arm(b, old.geometry(true), new.geometry(true), side);
            }
            if old.post || !new.post {
                continue;
            }
            let top = p[1] as u8;
            let mut bottom = top;
            while p[1] > 0 {
                p[1] -= 1;
                if !read(p).is_wall() {
                    break;
                }
                let arms = row_links(p, &mut read);
                old = old.cover().below(arms);
                new = new.cover().below(arms);
                if old.post || !new.post {
                    break;
                }
                bottom -= 1;
            }
            out.posts[i] = Some((bottom, top));
        }
        (out, mask)
    }

    pub fn blocked(self, at: Cell, mut test: impl FnMut(Cell, &Shape) -> bool) -> bool {
        for (i, added) in self.steps.into_iter().enumerate() {
            if added != 0 && test(column(at, i), &crate::shape::octants(added)) {
                return true;
            }
        }
        let receiver = |i| {
            let p = column(at, i);
            match self.turns.get(i).copied().flatten() {
                Some(j) => column(p, usize::from(j)),
                None => p,
            }
        };
        for (i, arm) in self.arms.into_iter().enumerate() {
            if let Some(arm) = arm
                && test(receiver(i), &arm.shape())
            {
                return true;
            }
        }
        let post = WallForm {
            arms: 0,
            high: 0,
            post: true,
        }
        .geometry(true);
        for (i, rows) in self.posts.into_iter().enumerate() {
            if let Some((bottom, top)) = rows {
                let [x, _, z] = receiver(i);
                if (bottom..=top).any(|y| test([x, i32::from(y), z], &post)) {
                    return true;
                }
            }
        }
        false
    }
}
