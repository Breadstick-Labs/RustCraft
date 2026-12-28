//! Service a local wave even when distant retries overwhelm the queue.
//! Preserve the single ordered (tick, x, y, z) set and its saved format.
use super::*;
use std::ops::Bound::{Excluded, Included};

pub(super) const BUDGET: usize = 96;

#[derive(Default)]
pub(super) struct Wave {
    missed: usize,
    reserved: Vec<Cell>,
}

impl Wave {
    // Merge the reserved cells back into the original commit order.
    pub(super) fn pop(&mut self, q: &mut Updates, t: u64, slots: usize) -> Option<Cell> {
        if let Some(&p) = self.reserved.last()
            && (slots == self.reserved.len()
                || q.live().due.first().is_none_or(|&front| front > (t, p)))
        {
            self.reserved.pop()
        } else {
            q.pop(t)
        }
    }

    pub(super) fn miss(&mut self, q: &mut Updates, t: u64, players: &[Point], slots: usize) {
        self.missed += 1;
        if self.missed != BUDGET / 2 || slots == 0 {
            return;
        }
        // At least half the budget always goes to the oldest work.
        // Split the remaining seeks across players with a rotating start.
        let count = players.len();
        for i in 0..count.min(slots) {
            let center = players[(t as usize).wrapping_add(i) % count];
            let share = slots / count + usize::from(i < slots % count);
            self.reserve(q, t, center, share);
        }
        self.reserved.sort_unstable_by(|a, b| b.cmp(a));
    }

    fn reserve(&mut self, q: &mut Updates, t: u64, player: Point, limit: usize) {
        let [x, _, z] = player.map(|n| n.floor() as i32);
        let range = |c: i32| {
            c.saturating_sub(motion::ACTIVE_RADIUS)..=c.saturating_add(motion::ACTIVE_RADIUS)
        };
        let xs = range(x);
        let zs = range(z);
        let mut first = Included((t, [*xs.start(), i32::MIN, i32::MIN]));
        let last = Included((t, [*xs.end(), i32::MAX, i32::MAX]));
        // Skip complete remote Z runs in one seek. Bound even empty probes.
        for _ in 0..limit {
            let Some(&(_, p @ [x, y, z])) = q.live().due.range((first, last)).next() else {
                break;
            };
            first = if z < *zs.start() {
                Included((t, [x, y, *zs.start()]))
            } else if z > *zs.end() {
                Excluded((t, [x, y, i32::MAX]))
            } else {
                self.reserved.push(p);
                q.cancel(p);
                Excluded((t, p))
            };
        }
    }
}
