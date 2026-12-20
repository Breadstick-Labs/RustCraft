//! Store collision growth once for every body checked against this edit.
//! Only the four immediate neighbors can grow a new horizontal arm. Farther
//! down each column the side mask stays constant. As soon as the post flag
//! agrees again, all remaining rows receive identical cover.
use super::{Block, Bounds, SIDES, Shape, WallForm, row_links, wall_stack};
use crate::shape::resolve;

type Cell = [i32; 3];

#[derive(Clone, Copy, Default)]
pub struct WallGrowth {
    arms: [Option<Bounds>; 4],
    posts: [Option<(u8, u8)>; 5],
}

fn column([x, y, z]: Cell, i: usize) -> Cell {
    let [dx, dy, dz] = SIDES.get(i).copied().unwrap_or([0, -1, 0]);
    [x + dx, y + dy, z + dz]
}

// A lone clear pane or iron bar already reaches every side. Only test
// pieces of the new outline which extend into a previously open side.
fn added_arm(before: Shape, after: Shape, i: usize) -> Option<Bounds> {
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
    after.parts().iter().copied().find(reaches)
}

impl WallGrowth {
    pub fn project(at: Cell, block: Block, mut read: impl FnMut(Cell) -> Block) -> Self {
        let mut out = Self::default();
        if !(0..crate::HEIGHT as i32).contains(&at[1]) {
            return out;
        }
        for i in 0..5 {
            let mut p = column(at, i);
            if p[1] < 0 {
                continue;
            }
            let b = read(p);
            if i < 4 && matches!(b.launch_id(), 85 | 101 | 102 | 113 | 160) {
                if block.is_wall() || matches!(b.launch_id(), 85 | 113) {
                    let old = resolve(b, p, true, &mut read);
                    let new = resolve(b, p, true, |q| if q == at { block } else { read(q) });
                    out.arms[i] = added_arm(old, new, i);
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
                out.arms[i] = added_arm(old.geometry(true), new.geometry(true), i);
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
        out
    }

    pub fn blocked(self, at: Cell, mut test: impl FnMut(Cell, &Shape) -> bool) -> bool {
        for (i, arm) in self.arms.into_iter().enumerate() {
            if let Some(bounds) = arm {
                let mut shape = Shape::empty();
                shape.add(bounds.min, bounds.max);
                if test(column(at, i), &shape) {
                    return true;
                }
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
                let [x, _, z] = column(at, i);
                if (bottom..=top).any(|y| test([x, i32::from(y), z], &post)) {
                    return true;
                }
            }
        }
        false
    }
}
