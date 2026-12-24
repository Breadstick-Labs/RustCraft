//! Only a continuous run between opposing wall hooks is taut. Walk the
//! registered nodes, never generate terrain while searching for a far end.
use super::*;

const AXES: [Cell; 2] = [[1, 0, 0], [0, 0, 1]];

struct Line {
    hooks: [Cell; 2],
    step: Cell,
    distance: i32,
}

impl Line {
    fn wires(&self) -> impl Iterator<Item = Cell> {
        (1..self.distance).map(|i| offset(self.hooks[0], self.step, i))
    }
}

impl Machines {
    fn tripwire_line(&self, p: Cell, step: Cell) -> Option<Line> {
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
        let (a, left) = end(step.map(|v| -v))?;
        let (b, right) = end(step)?;
        let distance = left + right;
        (2..=41).contains(&distance).then_some(Line {
            hooks: [a, b],
            step,
            distance,
        })
    }

    /// Called after registration or just before removal, when the whole
    /// line (if any) is still in the table. Store one bit per attached axis
    /// so cutting a crossing cannot slacken the perpendicular line.
    pub(super) fn tripwire_edit(&mut self, p: Cell, attached: bool, pulse: bool) {
        for (axis, step) in AXES.into_iter().enumerate() {
            let Some(line) = self.tripwire_line(p, step) else {
                continue;
            };
            for q in line.hooks {
                if pulse {
                    self.nodes.get_mut(&q).unwrap().manual = true;
                }
                self.dirty.insert(q);
            }
            for q in line.wires() {
                let mask = &mut self.nodes.get_mut(&q).unwrap().setting;
                if attached {
                    *mask |= 1 << axis;
                } else {
                    *mask &= !(1 << axis);
                }
                self.dirty.insert(q);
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
        if n.pending.is_some_and(|(due, _)| due <= time) {
            n.pending = None;
            if n.id == 248 {
                n.manual = false;
            }
        }
        if n.id == 248 {
            let next = block.with_tripwire_state(n.setting != 0, n.manual);
            if block.tripwire_powered() != n.manual {
                for step in AXES {
                    if let Some(line) = self.tripwire_line(p, step) {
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
        if std::mem::take(&mut n.manual) {
            let due = time.saturating_add(10);
            let previous = n.pending.replace((due, 0));
            if let Some((old, _)) = previous {
                self.cancel_deadline(p, old);
            }
            self.due.entry(due).or_default().insert(p);
        }
        let line = self.tripwire_line(p, step);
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
