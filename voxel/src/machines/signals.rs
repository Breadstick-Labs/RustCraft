//! Changes to controls and previously scheduled outputs share a clock edge.
//! Lines settle before any receiver can observe them, including the inputs
//! of timers. An edit made by a receiver starts another round of settling.
use super::*;

const WORK_PER_TICK: usize = 8192;

enum Phase {
    Drive,
    Propagate,
    Invert,
    Notify,
    Sample,
}

impl Machines {
    // An upper door half or the space above a piston or dispenser
    // does not turn a passing line toward the device.
    fn upper_powered(&self, w: &mut World, p: Cell) -> bool {
        let above = offset(p, [0, 1, 0], 1);
        NEIGHBORS.into_iter().any(|d| {
            if d == [0, -1, 0] {
                return false;
            }
            let q = offset(above, d, 1);
            if d[1] == 0
                && let Some(node) = self.nodes.get(&q)
                && node.id == 55
            {
                return node.signal > 0 && self.wire_end(w, q, above);
            }
            self.power(w, q, above) > 0
        })
    }

    pub(super) fn enqueue(&mut self, p: Cell, id: u16) {
        match id {
            28 | 69 | 70 | 72 | 77 | 221 | 4290 | 247 | 248 => self.dirty.insert(p),
            27 | 55 | 211 => self.lines.insert(p),
            _ => self.receivers.insert(p),
        };
    }

    fn next_signal(&mut self, time: u64) -> Option<(Cell, Phase)> {
        // Charge each elapsed deadline to the work budget. Avoid moving a
        // whole backlog to a coordinate-sorted queue ahead of older timers.
        if let Some(mut batch) = self.due.first_entry()
            && *batch.key() <= time
        {
            let p = batch.get_mut().pop_first();
            if batch.get().is_empty() {
                batch.remove();
            }
            if let Some(p) = p {
                return Some((p, Phase::Drive));
            }
        }
        if let Some(p) = self.dirty.pop_first() {
            Some((p, Phase::Drive))
        } else if let Some(p) = self.lines.pop_first() {
            Some((p, Phase::Propagate))
        } else if let Some((_, p)) = self.inverters.pop_first() {
            Some((p, Phase::Invert))
        } else if let Some(p) = self.inverter_outputs.pop_first() {
            Some((p, Phase::Notify))
        } else {
            self.receivers.pop_first().map(|p| (p, Phase::Sample))
        }
    }

    pub(super) fn tick_signals(&mut self, w: &mut World, time: u64, push: &mut push::Contact<'_>) {
        for _ in 0..WORK_PER_TICK {
            let Some((p, phase)) = self.next_signal(time) else {
                break;
            };
            let Some(n) = self.nodes.get(&p) else {
                continue;
            };
            let id = n.id;
            let block = if matches!(id, 247 | 248) {
                w.edited_block(p).unwrap_or_else(|| read(w, p))
            } else if matches!(id, 55 | 69 | 77) {
                // An adjacent update can wake dust or a switch across an unloaded
                // seam. Sample its saved pose without generating terrain.
                // A real power edge still goes through the normal write.
                w.loaded_block(p)
                    .or_else(|| w.edited_block(p))
                    .unwrap_or_else(|| read(w, p))
            } else {
                read(w, p)
            };
            if tag(block) != id {
                self.remove_node(p);
                self.wake(p);
                continue;
            }
            if block.sculk_listener() {
                self.tick_sculk(w, p, block, time);
                continue;
            }
            match phase {
                Phase::Drive => self.drive(w, p, block, time),
                Phase::Propagate if matches!(id, 27 | 55 | 211) => self.propagate(w, p, id, block),
                Phase::Invert if id == 76 => self.invert(w, p, block, time),
                Phase::Notify => self.wake_neighbors(p, true),
                Phase::Sample if block.is_wood_shelf() => self.sample_shelf(w, p, block),
                Phase::Sample if id == 66 => {
                    let powered = self.adjacent(w, p) > 0;
                    let path = crate::vehicles::RailPath::at(p, block, |q| read(w, q));
                    if let Some(new) = path.switch(block, powered) {
                        // An unrelated rail placed against a full curve
                        // can make a potential switch, but must not throw it.
                        if n.manual != powered {
                            self.nodes.get_mut(&p).unwrap().manual = powered;
                            if new != block {
                                self.write(w, p, new);
                            }
                        }
                    } else {
                        self.remove_node(p);
                    }
                }
                Phase::Sample if id == 4276 => (), // Constant weak source.
                Phase::Sample if matches!(id, 27 | 55 | 211) => {
                    // Only publish a line's final terrain state. In particular,
                    // avoid invalidating the light cache for a steady handoff.
                    self.transition(w, p, id, n.signal != 0, time);
                }
                Phase::Sample if matches!(id, 76 | 93) => {
                    // A placed torch can be bright even when its mount was
                    // powered before registration and it never turned on.
                    let lit = block.launch_id() == 76 || block == Block::PoweredRepeater;
                    if lit != (n.signal != 0) {
                        self.transition(w, p, id, !lit, time);
                    }
                    self.sample_timer(w, p, block, time);
                }
                Phase::Sample if matches!(id, 28 | 69 | 70 | 72 | 77 | 221 | 4290 | 247 | 248) => {
                    self.drive(w, p, block, time)
                }
                Phase::Sample if matches!(id, 4284..=4287) => self.sample_sensor(w, p, block, time),
                Phase::Sample => self.sample_receiver(w, p, id, time, push),
                Phase::Propagate | Phase::Invert => self.enqueue(p, id),
            }
        }
    }

    fn drive(&mut self, w: &mut World, p: Cell, block: Block, time: u64) {
        let id = tag(block);
        if matches!(id, 4284..=4287) {
            if id == 4284 {
                self.receivers.insert(p);
            } else {
                self.sample_sensor(w, p, block, time);
            }
            return;
        }
        if matches!(id, 247 | 248) {
            self.drive_tripwire(w, p, block, time);
            return;
        }
        let node = self.nodes.get_mut(&p).unwrap();
        if node.crafting_until.is_some_and(|due| due <= time) {
            node.crafting_until = None;
            if let Some(pose) = block.automation() {
                self.write(
                    w,
                    p,
                    block.automation_pose(pose.front, pose.top, pose.triggered, false),
                );
            }
        }
        let node = self.nodes.get_mut(&p).unwrap();
        let due = node.pending.filter(|&(due, _)| due <= time);
        if id == 76 && due.is_some() {
            self.inverters.insert((p[1], p));
            return;
        }
        if id == 4277 {
            // Recheck the input once all same-tick changes have propagated.
            self.receivers.insert(p);
            return;
        }
        if due.is_some() {
            node.pending = None;
        }
        let next = match id {
            28 | 69 | 70 | 72 | 77 | 221 | 4290 => {
                if due.is_some() {
                    node.manual = false;
                    node.detector_rise = None;
                }
                if !node.manual {
                    0
                } else if matches!(block.launch_id(), 207 | 208) {
                    block.weigh(node.pending.map_or(0, |(_, count)| count))
                } else {
                    15
                }
            }
            93 if let Some((_, level)) = due => {
                // Deliver the previously sampled edge first. Sample the next
                // input (including any side lock) only after lines settle.
                self.receivers.insert(p);
                level
            }
            4377 | 4378 if due.is_some() => {
                self.effects.push(Effect::Automate { at: p });
                self.receivers.insert(p);
                return;
            }
            23 if due.is_some() => {
                // A committed action survives a short input. A separate rise
                // on its deadline can now start another four-tick delay.
                self.transition(w, p, id, true, time);
                self.receivers.insert(p);
                return;
            }
            _ => {
                // Burnout recovery, moved devices and older saves with one
                // undifferentiated dirty set all re-enter the correct phase.
                self.enqueue(p, id);
                return;
            }
        };
        if node.signal != next {
            node.signal = next;
            self.transition(w, p, id, next != 0, time);
            self.wake_neighbors(p, true);
        }
    }

    fn invert(&mut self, w: &mut World, p: Cell, block: Block, time: u64) {
        // Unlike a repeater, a torch rechecks its mount on the deadline.
        // An input ending on that tick does not produce an output pulse.
        // Defer wire updates until every simultaneous inverter has sampled.
        let node = self.nodes.get_mut(&p).unwrap();
        let Some((_, level)) = node.pending.take() else {
            return;
        };
        let mount = offset(p, node.attachment, 1);
        self.receivers.insert(p);
        if (self.power(w, mount, p) == 0) != (level > 0) {
            return;
        }
        let node = self.nodes.get_mut(&p).unwrap();
        if level == 0 {
            let wall = block.support().is_some();
            let window = if wall { 60 } else { 100 };
            node.torch_switches
                .retain(|&off| time.saturating_sub(off) <= window);
            node.torch_switches.push(time);
            if node.torch_switches.len() == 8 {
                // A newly mounted torch schedules a recovery check after
                // eight seconds. Preserve launch torches' older clock.
                let due = if wall {
                    node.pending = Some((time + 160, 15));
                    time + 160
                } else {
                    node.torch_switches[0] + 101
                };
                self.due.entry(due).or_default().insert(p);
            }
        }
        node.signal = level;
        self.transition(w, p, 76, level != 0, time);
        self.inverter_outputs.insert(p);
    }

    fn propagate(&mut self, w: &mut World, p: Cell, id: u16, block: Block) {
        let next = if id == 55 {
            if block.is_wire_dot() && self.wire_connected(w, p) {
                // Once joined, disconnected dust should return to a cross.
                // A new arm can power receivers even at the same strength.
                self.write(w, p, Block::wire_state(false, block.wire_lit()));
                self.wake_neighbors(p, true);
            }
            self.dust(w, p)
        } else if self.adjacent(w, p) > 0 {
            15
        } else {
            // Power travels up to eight links of the same rail type.
            crate::vehicles::RailPath::at(p, block, |q| read(w, q))
                .edges()
                .filter_map(|edge| self.nodes.get(&offset(p, edge, 1)))
                .filter(|n| n.id == id && n.signal >= 8)
                .map(|n| n.signal - 1)
                .max()
                .unwrap_or(0)
        };
        if (block.wire_lit() || block.rail_powered()) != (next != 0) {
            self.receivers.insert(p);
        }
        let node = self.nodes.get_mut(&p).unwrap();
        let previous = node.signal;
        if previous != next {
            node.signal = next;
            self.wake_neighbors(p, true);
        }
        if id == 55 && (next > 0 || previous > 0) {
            self.wake_wire_loads(p, Some(w));
        }
    }

    pub(super) fn arm(&mut self, p: Cell, due: u64, target: u8) {
        self.nodes.get_mut(&p).unwrap().pending = Some((due, target));
        self.due.entry(due).or_default().insert(p);
    }

    pub(super) fn cancel_deadline(&mut self, p: Cell, due: u64) {
        if let Some(batch) = self.due.get_mut(&due) {
            batch.remove(&p);
            if batch.is_empty() {
                self.due.remove(&due);
            }
        }
    }

    fn locked(&self, p: Cell, [x, _, z]: Cell) -> bool {
        let side = [z, 0, -x];
        [-1, 1].into_iter().any(|sign| {
            let q = offset(p, side, sign);
            self.nodes.get(&q).is_some_and(|n| {
                matches!(n.id, 93 | 4284) && n.signal > 0 && offset(q, n.facing, 1) == p
            })
        })
    }

    fn sample_timer(&mut self, w: &mut World, p: Cell, block: Block, time: u64) {
        let node = self.nodes.get_mut(&p).unwrap();
        let (id, facing, attachment, setting, prev, pending) = (
            node.id,
            node.facing,
            node.attachment,
            node.setting,
            node.signal,
            node.pending,
        );
        let high = if id == 76 {
            let wall = block.support().is_some();
            if wall && node.torch_switches.len() == 8 && pending.is_some() {
                // Don't cancel the burnout check on intervening updates.
                return;
            }
            let window = if wall { 60 } else { 100 };
            node.torch_switches
                .retain(|&off| time.saturating_sub(off) <= window);
            node.torch_switches.len() < 8 && self.power(w, offset(p, attachment, 1), p) == 0
        } else {
            self.power(w, offset(p, facing, -1), p) != 0
        };
        let locked = id == 93 && self.locked(p, facing);
        let desired = if high { 15 } else { 0 };
        if let Some((due, level)) = pending {
            // A repeater holds a short high until it can produce a full
            // pulse. Short lows and short inverter glitches can be cancelled.
            // A side lock holds the output, discarding uncommitted work.
            let captured_rise = id == 93 && level != 0;
            if locked || (level != desired && !captured_rise) {
                self.nodes.get_mut(&p).unwrap().pending = None;
                self.cancel_deadline(p, due);
            }
        } else if !locked && desired != prev {
            let delay = if id == 93 {
                2 * u64::from(setting + 1)
            } else {
                2
            };
            self.arm(p, time + delay, desired);
        }
    }

    // A shelf only depends on its left neighbor's position and whether the
    // right neighbor is powered. Propagate changes one edge at a time under
    // the ordinary tick budget, including splits and rows longer than three.
    fn sample_shelf(&mut self, w: &mut World, p: Cell, b: Block) {
        let on = self.adjacent(w, p) != 0;
        self.nodes.get_mut(&p).unwrap().signal = if on { 15 } else { 0 };
        let sides = [-1, 1].map(|n| offset(p, b.shelf_right(), n));
        let [left, right] = sides.map(|q| {
            w.edited_block(q)
                .filter(|s| s.is_wood_shelf() && s.storage_turn() == b.storage_turn())
                .map_or(0, Block::shelf_power)
        });
        let power = match (on, left, right) {
            (false, _, _) => 0,
            (true, 3, _) | (true, 2, 0) => 4,
            (true, 2, _) => 3,
            (true, _, 0) => 1,
            _ => 2,
        };
        if power != b.shelf_power() {
            self.write(
                w,
                p,
                Block::wood_shelf(
                    b.wood_kind().unwrap().meta,
                    b.storage_turn(),
                    power,
                    b.is_waterlogged(),
                ),
            );
            for q in sides {
                if self
                    .nodes
                    .get(&q)
                    .is_some_and(|n| matches!(n.id, 4354..=4366))
                {
                    self.receivers.insert(q);
                }
            }
        }
    }

    fn sample_receiver(
        &mut self,
        w: &mut World,
        p: Cell,
        id: u16,
        time: u64,
        push: &mut push::Contact<'_>,
    ) {
        let n = &self.nodes[&p];
        let (facing, mut prev, pending) = (n.facing, n.signal, n.pending);
        if id == 228 {
            // Patina can change without a power edge. Refresh ownership
            // only for a complete matched pair, never for an orphan.
            let block = read(w, p);
            let Some((top, expected)) = block.door_partner(p) else {
                return;
            };
            if block.is_upper_door() || read(w, top) != expected {
                return;
            }
            if n.door_top != Some(expected.state_id()) {
                self.nodes.get_mut(&p).unwrap().door_top = Some(expected.state_id());
            }
        }
        if matches!(id, 29 | 33) && prev != 0 {
            let head = offset(p, facing, 1);
            let block = read(w, head);
            if block == Block::PistonHead {
                // Qualify a pre-1.5 head in place, without replaying the stroke.
                self.nodes.get_mut(&p).unwrap().pushed = None;
                self.write(w, head, Block::piston_head(facing));
            } else if block.head_direction() != Some(facing) {
                let base = self.nodes.get_mut(&p).unwrap();
                base.signal = 0;
                base.pushed = None;
                prev = 0;
            }
        }
        let next = match id {
            123 => self.adjacent(w, p),
            23 | 4377 | 64 | 71 | 228 => {
                if self.adjacent(w, p) > 0 || self.upper_powered(w, p) {
                    15
                } else {
                    0
                }
            }
            29 | 33 => {
                let receiver = self.nodes.get(&p);
                let directly_powered = NEIGHBORS
                    .into_iter()
                    .any(|d| d != facing && self.input_power(w, p, d, receiver) != 0);
                if directly_powered || self.upper_powered(w, p) {
                    15
                } else {
                    0
                }
            }
            _ => {
                if self.adjacent(w, p) > 0 {
                    15
                } else {
                    0
                }
            }
        };
        if id == 4277 {
            // Immediate light, four game ticks of afterglow. Re-powering
            // cancels the old deadline even on the tick it would expire.
            match pending {
                Some((due, _)) if next > 0 || due <= time => {
                    self.nodes.get_mut(&p).unwrap().pending = None;
                    self.cancel_deadline(p, due);
                }
                Some(_) => return,
                None if next == 0 && prev > 0 => {
                    self.arm(p, time + 4, 0);
                    return;
                }
                None => {}
            }
        }
        if next == prev {
            return;
        }
        // A blocked stroke leaves the piston retracted for a later retry.
        if matches!(id, 29 | 33) && !self.piston(w, p, next > 0, time, push) {
            return;
        }
        self.nodes.get_mut(&p).unwrap().signal = next;
        if matches!(
            id,
            23 | 25 | 123 | 210 | 4163 | 4277 | 4288 | 4320..=4326 | 4377 | 4378
        ) {
            // These loads can change observable properties without supplying power. An adjacent
            // piston can still retry on any direct neighbour notification.
            for d in NEIGHBORS {
                let q = offset(p, d, 1);
                if self
                    .nodes
                    .get(&q)
                    .is_some_and(|n| matches!(n.id, 29 | 33 | 4286))
                {
                    self.receivers.insert(q);
                }
            }
        } else {
            self.wake_neighbors(p, false);
        }
        if matches!(id, 23 | 4377 | 4378) {
            if id != 23 {
                let b = read(w, p);
                if let Some(pose) = b.automation() {
                    self.write(
                        w,
                        p,
                        b.automation_pose(pose.front, pose.top, next > 0, pose.crafting),
                    );
                }
            }
            if pending.is_none() && next > 0 {
                self.arm(p, time + 4, next);
            }
        } else {
            self.transition(w, p, id, next > 0, time);
        }
    }
}
