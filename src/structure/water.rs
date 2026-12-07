//! Pool surfaces and fluid redistribution for submerged bodies.
use crate::geology::{EMPTY, WATER, neighbors};
use crate::world::{CELL_COUNT, H, W, World};
use std::collections::BinaryHeap;

// Each connected pool supplies a free surface. Use a horizontal water surface
// where possible so a thin incoming stream does not pressurize the whole lake.
struct Pool {
    level: usize,
    outlets: BinaryHeap<usize>,
}

pub(super) struct Water {
    ids: Vec<usize>,
    pools: Vec<Pool>,
}

impl Water {
    pub(super) fn level(&self, i: usize) -> usize {
        self.pools.get(self.ids[i]).map_or(H, |p| p.level)
    }

    pub(super) fn redistribute(&mut self, w: &mut World, leading: usize, trailing: usize) {
        if w.cells[trailing] != WATER {
            return;
        }
        let Some(pool) = self.pools.get_mut(self.ids[leading]) else {
            return;
        };
        if trailing / W >= pool.level {
            return;
        }
        while let Some(outlet) = pool.outlets.pop() {
            if w.cells[outlet] != EMPTY || w.cells[outlet + W] != WATER {
                continue;
            }
            if outlet / W <= trailing / W {
                return;
            }
            w.swap_parcels(outlet, trailing);
            if outlet >= W && w.cells[outlet - W] == EMPTY {
                pool.outlets.push(outlet - W);
            }
            break;
        }
    }
}

pub(super) fn water_levels(cells: &[u8]) -> Water {
    let mut levels = vec![usize::MAX; CELL_COUNT];
    let mut pools = Vec::new();
    let mut pool = Vec::new();
    for start in 0..CELL_COUNT {
        if cells[start] != WATER || levels[start] != usize::MAX {
            continue;
        }
        pool.clear();
        pool.push(start);
        levels[start] = pools.len();
        let mut cursor = 0;
        let mut level = H;
        let mut outlets = BinaryHeap::new();
        while cursor < pool.len() {
            let i = pool[cursor];
            cursor += 1;
            if i >= W && cells[i - W] == EMPTY {
                outlets.push(i - W);
            }
            if i % W + 1 < W && cells[i + 1] == WATER {
                level = level.min(i / W);
            }
            for (j, _, _) in neighbors(i) {
                if let Some(j) = j
                    && cells[j] == WATER
                    && levels[j] == usize::MAX
                {
                    levels[j] = pools.len();
                    pool.push(j);
                }
            }
        }
        if level == H {
            level = start / W;
        }
        pools.push(Pool { level, outlets });
    }
    Water { ids: levels, pools }
}
