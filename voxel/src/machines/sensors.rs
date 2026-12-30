//! Delayed inputs are sampled after lines settle. A detector wakes on
//! game time while the sun follows the independently adjustable day clock.
use super::*;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Sun {
    offset: u64,
    rain: bool,
    thunder: bool,
}

impl Sun {
    fn level(self, w: &mut World, p: Cell, time: u64, inverted: bool) -> u8 {
        if w.generator().is_nether() {
            return if inverted { 15 } else { 0 };
        }
        if w.generator().is_end() {
            return if inverted { 15 - w.sky_at(p) } else { 0 };
        }
        // Ease the celestial angle near noon. Inverted mode uses only
        // internal skylight, without the ordinary panel's angular response.
        let day = (time.wrapping_add(self.offset) % 24000) as f64 / 24000.;
        let phase = (day - 0.25).rem_euclid(1.);
        let eased = (1. - (phase * std::f64::consts::PI).cos()) / 2.;
        let turn = (2. * phase + eased) / 3.;
        let angle = (turn - turn.round()) * std::f64::consts::TAU;
        let mut daylight = (2. * angle.cos() + 0.5).clamp(0., 1.);
        if self.rain || self.thunder {
            daylight *= 11. / 16.;
        }
        if self.thunder {
            daylight *= 11. / 16.;
        }
        let sky = w.sky_at(p).saturating_sub(((1. - daylight) * 11.) as u8);
        if inverted {
            15 - sky
        } else {
            (f64::from(sky) * (angle * 0.8).cos()).round() as u8
        }
    }
}

fn needs_reading(b: Block) -> bool {
    matches!(
        b.launch_id(),
        23 | 28
            | 54
            | 61
            | 62
            | 84
            | 117
            | 120
            | 210
            | 239
            | 241
            | 4250
            | 4290
            | 4294
            | 4295
            | 4327
            | 4328
            | 4337..=4366 | 4377 | 4378 | 4394..=4396
    )
}

impl Machines {
    /// Terrain and structure blocks can predate their circuit. Register
    /// adjacent inputs and level-sensitive loads even when the first edit
    /// removes their source, without loading another column.
    pub(super) fn register_sensors(&mut self, w: &World, p: Cell) {
        for d in NEIGHBORS {
            let q = offset(p, d, 1);
            if self.nodes.contains_key(&q) {
                continue;
            }
            if let Some(b) = w.loaded_block(q).or_else(|| w.edited_block(q))
                && (matches!(b.launch_id(), 4275 | 4277 | 4284 | 4285)
                    || b.observer_face() == Some(d.map(|v| -v)))
            {
                if b.launch_id() == 4284 {
                    self.comparators.insert(q);
                }
                self.nodes.insert(q, Node::new(b));
            }
        }
    }

    /// Retain a watched edge even if the cell is restored before the
    /// receiver phase. A signal-only wake with no pose change is silent.
    pub fn sensor_change(&mut self, p: Cell, b: Block) {
        if self.nodes.is_empty() {
            return;
        }
        for d in NEIGHBORS {
            let q = offset(p, d, 1);
            if let Some(n) = self.nodes.get_mut(&q)
                && n.facing == d
            {
                if n.id == 4286 && n.watched.is_none_or(|(id, _)| id != b.state_id()) {
                    n.watched = None;
                    self.receivers.insert(q);
                } else if n.id == 4284 {
                    self.receivers.insert(q);
                }
            }
            if d[1] == 0 && !self.comparators.is_empty() {
                let r = offset(q, d, 1);
                if self.comparators.contains(&r) {
                    self.receivers.insert(r);
                }
            }
        }
    }

    pub fn set_sun(&mut self, time: u64, day: u64, rain: bool, thunder: bool) {
        self.sun = Sun {
            offset: day.wrapping_sub(time),
            rain,
            thunder,
        };
    }

    /// Only the survival host owns inventory metadata and slot limits.
    /// Read directly behind the comparator or through one conductor.
    pub fn comparator_sources(&self, w: &mut World) -> Vec<(Cell, Block)> {
        self.comparators
            .iter()
            .filter_map(|&p| {
                let n = self.nodes.get(&p)?;
                let mut q = offset(p, n.facing, -1);
                let mut b = read(w, q);
                if !needs_reading(b) && crate::shape::conducts_redstone(b) {
                    q = offset(q, n.facing, -1);
                    b = read(w, q);
                }
                needs_reading(b).then_some((q, b))
            })
            .collect()
    }

    pub fn update_readings(&mut self, readings: HashMap<Cell, u8>) {
        if self.readings != readings {
            self.receivers.extend(&self.comparators);
            self.readings = readings;
        }
    }

    /// An item frame faces away from the comparator on the opposite
    /// side of its support. Only a change in an observed frame queues work.
    pub fn update_frame_readings(&mut self, any: bool, lookup: impl Fn(Cell, Cell) -> Option<u8>) {
        if !any && self.frame_readings.is_empty() {
            return;
        }
        let mut next = HashMap::new();
        if any {
            for &p in &self.comparators {
                let Some(node) = self.nodes.get(&p) else {
                    continue;
                };
                let q = offset(p, node.facing, -2);
                if let Some(level) = lookup(q, node.facing.map(|n| -n)) {
                    next.insert(p, level.min(8));
                }
            }
        }
        if self.frame_readings != next {
            self.receivers.extend(&self.comparators);
            self.frame_readings = next;
        }
    }

    fn measurement(&self, q: Cell, b: Block, facing: Cell) -> Option<u8> {
        if b.is_wood_shelf() {
            let [x, _, z] = b.shelf_right();
            if facing != [z, 0, -x] {
                return Some(0);
            }
        }
        if needs_reading(b) {
            return self.readings.get(&q).copied();
        }
        if matches!(b.launch_id(), 4329 | 4332) {
            return Some(self.sculk_frequency(q));
        }
        b.copper_bulb()
            .map(|bulb| bulb.comparator_output())
            .or_else(|| b.copper_statue().map(|statue| statue.comparator_output()))
            .or_else(|| b.compost_level())
            .or_else(|| b.cauldron_level())
            .or_else(|| b.anchor_charges().map(|_| b.emission()))
            .or_else(|| b.powder_level())
            .or_else(|| b.honey())
            .or_else(|| b.cake_slices().map(|s| s * 2))
    }

    fn comparison(&self, w: &mut World, p: Cell, b: Block) -> u8 {
        let facing = self.nodes[&p].facing;
        let rear = offset(p, facing, -1);
        let block = read(w, rear);
        let input = self.measurement(rear, block, facing).unwrap_or_else(|| {
            let power = self.power(w, rear, p);
            if power < 15 && crate::shape::conducts_redstone(block) {
                let beyond = offset(rear, facing, -1);
                let target = read(w, beyond);
                if target == Block::Air
                    && let Some(&value) = self.frame_readings.get(&p)
                {
                    return value;
                }
                return self.measurement(beyond, target, facing).unwrap_or(power);
            }
            power
        });
        let side = [facing[2], 0, -facing[0]];
        let strongest = [-1, 1].map(|sign| {
            let q = offset(p, side, sign);
            // A solid redstone block also powers a side before registration.
            if self.test_source == Some(q)
                || w.loaded_block(q).or_else(|| w.edited_block(q)) == Some(Block::RedstoneBlock)
            {
                return 15;
            }
            match self.nodes.get(&q) {
                Some(n) if matches!(n.id, 55 | 4276) || n.powered_support(q) == Some(p) => n.signal,
                _ => 0,
            }
        });
        let side = strongest[0].max(strongest[1]);
        if b.comparator_subtracts() {
            input.saturating_sub(side)
        } else if side > input {
            0
        } else {
            input
        }
    }

    pub(super) fn watched_state(&self, w: &mut World, q: Cell) -> (u16, u8) {
        // Some shapes carry additional properties in the saved node.
        let detail = self.nodes.get(&q).map_or(0, |n| match n.id {
            55 => n.signal,
            25 | 93 => n.setting | u8::from(n.signal > 0) << 7,
            23 | 210 => u8::from(n.signal > 0),
            _ => 0,
        });
        (read(w, q).state_id(), detail)
    }

    fn publish_sensor(&mut self, w: &mut World, p: Cell, b: Block, level: u8) {
        let n = self.nodes.get_mut(&p).unwrap();
        let changed = n.signal != level || read(w, p) != b;
        n.signal = level;
        if changed {
            self.write(w, p, b);
            self.register_generated_loads(w, p);
            self.wake_neighbors(p, true);
        }
    }

    pub(super) fn toggle_sensor(&mut self, w: &mut World, p: Cell, b: Block, time: u64) {
        self.nodes.entry(p).or_insert_with(|| Node::new(b));
        if let Some(face) = b.comparator_output_face() {
            self.comparators.insert(p);
            self.write(
                w,
                p,
                Block::comparator(face, !b.comparator_subtracts(), b.sensor_power() != 0),
            );
            self.emit(time, p, DeviceSound::Lever(!b.comparator_subtracts()));
        } else {
            let inverted = !b.daylight_inverted();
            let power = self.sun.level(w, p, time, inverted);
            self.publish_sensor(w, p, Block::daylight_detector(inverted, power), power);
        }
        self.wake(p);
    }

    /// The normal coordinate lies on the face. The larger of the two
    /// tangential distances selects a square ring around the bullseye.
    pub fn hit_target(
        &mut self,
        w: &mut World,
        p: Cell,
        at: [f32; 3],
        arrow: bool,
        time: u64,
    ) -> bool {
        let b = read(w, p);
        if b.launch_id() != 4287 || at.iter().any(|v| !v.is_finite()) {
            return false;
        }
        let n = self.nodes.entry(p).or_insert_with(|| Node::new(b));
        if n.id != 4287 || n.pending.is_some() {
            return false;
        }
        let mut distances: [f32; 3] = std::array::from_fn(|i| (at[i] - p[i] as f32 - 0.5).abs());
        distances.sort_by(f32::total_cmp);
        let level = ((0.5 - distances[1]) * 30.).ceil().clamp(1., 15.) as u8;
        self.arm(p, time + if arrow { 20 } else { 8 }, 0);
        self.publish_sensor(w, p, Block::target(level), level);
        true
    }

    pub(super) fn sample_sensor(&mut self, w: &mut World, p: Cell, b: Block, time: u64) {
        let n = &self.nodes[&p];
        let (facing, signal, pending) = (n.facing, n.signal, n.pending);
        let due = pending.is_some_and(|(due, _)| due <= time);
        if due {
            self.nodes.get_mut(&p).unwrap().pending = None;
        }
        match tag(b) {
            4284 => {
                let level = self.comparison(w, p, b);
                if due {
                    self.publish_sensor(
                        w,
                        p,
                        Block::comparator(facing, b.comparator_subtracts(), level > 0),
                        level,
                    );
                } else if pending.is_none() && level != signal {
                    self.arm(p, time + 2, level);
                }
            }
            4285 if pending.is_none() || due => {
                let level = self.sun.level(w, p, time, b.daylight_inverted());
                self.publish_sensor(
                    w,
                    p,
                    Block::daylight_detector(b.daylight_inverted(), level),
                    level,
                );
                self.arm(p, time + 20 - time % 20, 0);
            }
            4286 => {
                let eyes = facing.map(|d| -d);
                let state = self.watched_state(w, offset(p, eyes, 1));
                let prior = self.nodes.get_mut(&p).unwrap().watched.replace(state);
                if let Some((_, level)) = pending.filter(|_| due) {
                    self.publish_sensor(w, p, Block::observer(eyes, level != 0), level);
                    if level != 0 {
                        self.arm(p, time + 2, 0);
                    } else if prior != Some(state) {
                        // The watched edge and this falling edge may be due together.
                        // A repeater driving first must produce the same next pulse as
                        // a repeater driving second, regardless of coordinate order.
                        self.arm(p, time + 2, 15);
                    }
                } else if pending.is_none() {
                    if signal != 0 {
                        self.arm(p, time + 2, 0);
                    } else if prior != Some(state) {
                        self.arm(p, time + 2, 15);
                    }
                }
            }
            4287 if due || pending.is_none() && signal != 0 => {
                self.publish_sensor(w, p, Block::Target, 0);
            }
            _ => {}
        }
    }
}

#[test]
fn passage_anchor_measurements_include_zero() {
    let machines = Machines::default();
    for (n, power) in [0, 3, 7, 11, 15].into_iter().enumerate() {
        let b = Block::respawn_anchor(n as u8).unwrap();
        assert_eq!(machines.measurement([0; 3], b, [1, 0, 0]), Some(power));
        assert_eq!(Instrument::above(b), Instrument::Drum);
    }
}
