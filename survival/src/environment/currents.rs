//! Source water retains its identity as a fluid while the host changes its current.
use super::*;
use std::collections::VecDeque;

impl Environment {
    pub(super) fn schedule_current(&mut self, w: &mut World, t: u64, p: Cell, block: Block) {
        if !block.is_water_source() {
            return;
        }
        let below = get(w, add(p, [0, -1, 0]));
        let next = below.bubbles_above().unwrap_or(Block::Water);
        if block != next {
            // The neighbor check itself runs one tick after the supporting edit.
            self.currents
                .schedule(t + if block.is_bubble_column() { 4 } else { 19 }, p);
        }
    }

    pub(super) fn tick_currents(&mut self, w: &mut World, t: u64, players: &[Point]) {
        for _ in 0..96 {
            let Some(mut p) = self.currents.pop(t) else {
                break;
            };
            if !motion::nearby(players, p) {
                self.currents.schedule(t + 100, p);
                continue;
            }
            let next = get(w, add(p, [0, -1, 0]))
                .bubbles_above()
                .unwrap_or(Block::Water);
            // Commit a whole run together. An obstruction, waterlogged block
            // or flowing cell terminates it, even if another pool lies above.
            while w.contains_y(p[1]) {
                let b = get(w, p);
                if !b.is_water_source() || b == next {
                    break;
                }
                self.set(w, t, p, next);
                p[1] += 1;
            }
        }
    }

    pub(super) fn absorb(&mut self, w: &mut World, t: u64, origin: Cell) {
        let mut queue = VecDeque::from([(origin, 0)]);
        let mut count = 0;
        while let Some((p, depth)) = queue.pop_front() {
            for d in ADJ {
                let q = add(p, d);
                let block = get(w, q);
                let replacement = if block.is_water() || block.requires_water() {
                    Block::Air
                } else if block.is_waterlogged() && block != Block::WetBarrier {
                    block.with_waterlogged(false)
                } else {
                    continue;
                };
                // Editing on discovery also marks a cell visited for every
                // other path. Retain the pose of drained fittings.
                if self.set(w, t, q, replacement) {
                    if block.requires_water() {
                        self.harvest(w.seed(), t, q, block);
                    }
                    if count == 0 {
                        self.set(w, t, origin, Block::WetSponge);
                    }
                    count += 1;
                    if count == 118 {
                        return;
                    }
                    if depth < 5 {
                        queue.push_back((q, depth + 1));
                    }
                }
            }
        }
    }
}

#[test]
fn operator_blocks_sponge_cannot_drain_a_barrier() {
    let mut w = World::new(23);
    let mut env = Environment::default();
    w.set(0, 110, 0, Block::Sponge);
    w.set(1, 110, 0, Block::WetBarrier);
    w.set(-1, 110, 0, Block::WetLight3);
    env.absorb(&mut w, 0, [0, 110, 0]);
    assert_eq!(w.get(0, 110, 0), Block::WetSponge);
    assert_eq!(w.get(1, 110, 0), Block::WetBarrier);
    assert_eq!(w.get(-1, 110, 0), Block::Light3);
}
