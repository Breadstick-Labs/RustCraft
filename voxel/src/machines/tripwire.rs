//! Walk registered nodes between opposing hooks. Even a broken span can
//! be rechecked at its deadline without loading the intervening terrain.
use super::*;

const AXES: [Cell; 2] = [[1, 0, 0], [0, 0, 1]];

struct Line {
    hooks: [Cell; 2],
    step: Cell,
    distance: i32,
}

impl Line {
    fn between(ends: [Option<(Cell, i32)>; 2], step: Cell) -> Option<Self> {
        let [Some((a, left)), Some((b, right))] = ends else {
            return None;
        };
        let distance = left + right;
        (2..=41).contains(&distance).then_some(Self {
            hooks: [a, b],
            step,
            distance,
        })
    }

    fn wires(&self) -> impl Iterator<Item = Cell> {
        (1..self.distance).map(|i| offset(self.hooks[0], self.step, i))
    }
}

impl Machines {
    fn tripwire_ends(&self, p: Cell, step: Cell) -> [Option<(Cell, i32)>; 2] {
        let end = |d: Cell| {
            for i in 0..=41 {
                let q = offset(p, d, i);
                let n = self.nodes.get(&q)?;
                match n.id {
                    248 => continue,
                    247 if n.attachment == d => return Some((q, i)),
                    // When starting at a hook, search from its front.
                    247 if i == 0 && n.attachment == d.map(|x| -x) => continue,
                    _ => return None,
                }
            }
            None
        };
        [end(step.map(|v| -v)), end(step)]
    }

    /// A crossing retains tension from the perpendicular line. Skip a gap
    /// or replacement when the break pulse expires.
    fn tension(&mut self, line: &Line, attached: bool) {
        let bit = if line.step[0] != 0 { 1 } else { 2 };
        for q in line.wires() {
            if let Some(n) = self.nodes.get_mut(&q)
                && n.id == 248
            {
                if attached {
                    n.setting |= bit;
                } else {
                    n.setting &= !bit;
                }
                self.dirty.insert(q);
            }
        }
    }

    /// The saved distance lets either hook release both halves even after
    /// a second cut. Older saves already slackened the wire at break time
    /// and carry a distance of zero, so only their hook needs releasing.
    fn release_cut(&mut self, hook: Cell) {
        let n = &self.nodes[&hook];
        if !n.manual && n.pending.is_none() {
            return;
        }
        let step = n.attachment.map(|v| -v);
        let distance = i32::from(n.setting);
        let line = Line {
            hooks: [hook, offset(hook, step, distance)],
            step,
            distance,
        };
        for q in line.hooks {
            if let Some(n) = self.nodes.get_mut(&q)
                && n.id == 247
            {
                n.manual = false;
                n.setting = 0;
                if let Some((due, _)) = n.pending.take() {
                    self.cancel_deadline(q, due);
                }
                self.dirty.insert(q);
            }
        }
        self.tension(&line, false);
    }

    /// Called after registration or just before removal. The ordinary break
    /// pulse holds the old span taut until a recheck. Reconnecting the gap,
    /// removing a hook or cutting another segment forces that recheck now.
    pub(super) fn tripwire_edit(&mut self, p: Cell, attached: bool, pulse: bool) {
        for step in AXES {
            let ends = self.tripwire_ends(p, step);
            for (hook, _) in ends.into_iter().flatten() {
                self.release_cut(hook);
            }
            let Some(line) = Line::between(ends, step) else {
                continue;
            };
            for q in line.hooks {
                if pulse {
                    let n = self.nodes.get_mut(&q).unwrap();
                    n.manual = true;
                    n.setting = line.distance as u8;
                }
                self.dirty.insert(q);
            }
            if !pulse {
                self.tension(&line, attached);
            }
        }
    }

    pub fn is_tripwire(&self, p: Cell) -> bool {
        self.nodes
            .get(&p)
            .is_some_and(|n| matches!(n.id, 247 | 248))
    }

    /// Terrain updates can replace a circuit part without a drop. Defer
    /// removal until after mining has had a chance to disarm the wire.
    pub fn check_tripwire(&mut self, p: Cell) {
        if self.is_tripwire(p) {
            self.dirty.insert(p);
        }
    }

    /// Only a successful cut with shears bypasses the break pulse.
    pub fn shear_tripwire(&mut self, p: Cell) {
        if self.nodes.get(&p).is_some_and(|n| n.id == 248) {
            self.detach_node(p, true);
            self.wake(p);
        }
    }

    pub(super) fn drive_tripwire(&mut self, w: &mut World, p: Cell, block: Block, time: u64) {
        let n = self.nodes.get_mut(&p).unwrap();
        let due = n.pending.is_some_and(|(due, _)| due <= time);
        if n.id == 248 {
            if due {
                n.pending = None;
                n.manual = false;
            }
            let next = block.with_tripwire_state(n.setting != 0, n.manual);
            if block.tripwire_powered() != n.manual {
                for step in AXES {
                    if let Some(line) = Line::between(self.tripwire_ends(p, step), step) {
                        self.dirty.extend(line.hooks);
                    }
                }
            }
            if block != next && w.set_tripwire_pose(p, next) {
                self.changed.insert(p);
            }
            return;
        }

        // A break can occur between ticks, including just before a save.
        // Start the ten-tick pulse on the edge that first publishes it.
        let step = block.support().unwrap().map(i32::abs);
        if due {
            self.release_cut(p);
        } else if std::mem::take(&mut n.manual) {
            let due = time.saturating_add(10);
            let previous = n.pending.replace((due, 0));
            if let Some((old, _)) = previous {
                self.cancel_deadline(p, old);
            }
            self.due.entry(due).or_default().insert(p);
        }
        let line = Line::between(self.tripwire_ends(p, step), step);
        let powered = self.nodes[&p].pending.is_some()
            || line
                .as_ref()
                .is_some_and(|line| line.wires().any(|q| self.nodes[&q].manual));
        let next = block.with_tripwire_state(line.is_some(), powered);
        if block != next && w.set_tripwire_pose(p, next) {
            self.changed.insert(p);
            // Only hooks make a sound. A break pulse ends with the hook
            // folding up and losing power together. Play a single release.
            let sound = if block.tripwire_powered() != powered {
                DeviceSound::TripwireClick(powered)
            } else if next.tripwire_attached() {
                DeviceSound::TripwireAttach
            } else {
                DeviceSound::TripwireDetach
            };
            self.emit(time, p, sound);
        }
        let n = self.nodes.get_mut(&p).unwrap();
        let level = if powered { 15 } else { 0 };
        if n.signal != level {
            n.signal = level;
            self.wake_neighbors(p, true);
        }
    }
}
