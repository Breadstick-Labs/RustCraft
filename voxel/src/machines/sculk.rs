//! Listeners are indexed by the loaded column, including template placements.
//! Only a listener with a pending or previous reaction needs saved machine state.
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Vibration {
    tick: u64,
    distance_squared: u32,
    frequency: u8,
    player: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    owner: Option<u64>,
}

impl World {
    pub fn sculk_near(&self, source: Cell) -> impl Iterator<Item = (Cell, Block, u32)> + '_ {
        let center = crate::ChunkPos::at(source[0], source[2]);
        (center.x - 1..=center.x + 1)
            .flat_map(move |x| {
                (center.z - 1..=center.z + 1).flat_map(move |z| {
                    let pos = crate::ChunkPos { x, z };
                    self.loaded(pos)
                        .into_iter()
                        .flat_map(move |c| c.sculk_cells(pos))
                })
            })
            .filter_map(move |p| {
                let distance = (0..3)
                    .map(|i| p[i].abs_diff(source[i]).min(17).pow(2))
                    .sum::<u32>();
                if distance > 256 {
                    return None;
                }
                Some((p, self.loaded_block(p)?, distance))
            })
    }
}

// Walk the center ray in order of face crossings. Compare odd half-cell
// distances by cross multiplication, so diagonal ties are deterministic.
fn muffled(w: &World, source: Cell, target: Cell) -> bool {
    let delta: Cell = std::array::from_fn(|i| target[i] - source[i]);
    let mut cell = source;
    while cell != target {
        let Some(axis) = (0..3).filter(|&i| cell[i] != target[i]).min_by(|&i, &j| {
            let crossed = |a: usize| 2 * (cell[a] - source[a]).abs() + 1;
            (crossed(i) * delta[j].abs()).cmp(&(crossed(j) * delta[i].abs()))
        }) else {
            break;
        };
        cell[axis] += delta[axis].signum();
        if w.loaded_block(cell).is_some_and(|b| b.launch_id() == 35) {
            return true;
        }
    }
    false
}

impl Machines {
    /// A sneaking player suppresses an event before the sensor tests
    /// occlusion or its calibration. Do not enqueue or consume a vibration.
    pub fn listens_for_player(&self, w: &World, source: Cell) -> bool {
        w.sculk_near(source).any(|(p, b, distance)| {
            matches!(b.launch_id(), 4329 | 4332)
                && (b.launch_id() == 4329 || distance <= 64)
                && self.nodes.get(&p).is_none_or(|n| n.vibration.is_none())
        })
    }

    /// Comparator output is the active frequency, independent of wire distance.
    pub fn sculk_frequency(&self, p: Cell) -> u8 {
        self.nodes
            .get(&p)
            .filter(|n| matches!(n.id, 4329 | 4332) && n.signal != 0)
            .map_or(0, |n| n.setting)
    }

    pub fn sculk_placed(&mut self, w: &mut World, p: Cell, time: u64) {
        let b = read(w, p);
        if matches!(b.launch_id(), 4329 | 4332) {
            self.nodes.entry(p).or_insert_with(|| Node::new(b));
            self.write(w, p, b.sculk_phase(2));
            self.arm(p, time + 10, 0);
        }
    }

    /// Frequencies 1 through 15 are game events, not audible device sounds.
    pub fn vibrate(&mut self, w: &mut World, source: Cell, time: u64, frequency: u8, player: bool) {
        self.send_vibration(w, source, time, frequency, player, None);
    }

    /// Preserve the actor through flight, resonance and sensor delay. Older
    /// events can still run a device but cannot implicate a nearby player.
    pub fn vibrate_from(
        &mut self,
        w: &mut World,
        source: Cell,
        time: u64,
        frequency: u8,
        owner: Option<u64>,
    ) {
        self.send_vibration(w, source, time, frequency, owner.is_some(), owner);
    }

    fn send_vibration(
        &mut self,
        w: &mut World,
        source: Cell,
        time: u64,
        frequency: u8,
        player: bool,
        owner: Option<u64>,
    ) {
        if !(1..=15).contains(&frequency) {
            return;
        }
        let listeners = w
            .sculk_near(source)
            .filter(|&(_, b, d)| match b.launch_id() {
                4329 => true,
                4332 => d <= 64,
                _ => false,
            })
            .collect::<Vec<_>>();
        for (p, b, distance_squared) in listeners {
            if b != b.sculk_phase(0) || muffled(w, source, p) {
                continue;
            }
            if let Some(n) = self.nodes.get(&p) {
                if let Some(event) = &n.vibration {
                    if event.tick != time
                        || event.distance_squared < distance_squared
                        || (event.distance_squared == distance_squared
                            && event.frequency >= frequency)
                    {
                        continue;
                    }
                } else if n.pending.is_some() {
                    continue;
                }
            }
            if let Some(d) = b.sculk_input() {
                let input = self.power(w, offset(p, d, 1), p);
                if input != 0 && input != frequency {
                    continue;
                }
            }
            let n = self.nodes.entry(p).or_insert_with(|| Node::new(b));
            if let Some((due, _)) = n.pending.take() {
                self.cancel_deadline(p, due);
            }
            let distance = (distance_squared as f32).sqrt();
            let range = if b.launch_id() == 4329 { 16. } else { 8. };
            let strength = (15 - (15. * distance / range) as u8).max(1);
            self.nodes.get_mut(&p).unwrap().vibration = Some(Box::new(Vibration {
                tick: time,
                distance_squared,
                frequency,
                player,
                owner,
            }));
            self.arm(p, time + (distance as u64).max(1), strength);
        }
    }

    pub fn sculk_step(&mut self, w: &mut World, p: Cell, time: u64) {
        self.start_shriek(w, p, time, 0);
    }

    /// Called before the first phase or water change hides the terrain origin.
    /// A placed block, including one in exactly the same cell, has an edit.
    pub fn retain_shrieker(&mut self, w: &World, p: Cell) -> Option<u8> {
        let block = w.loaded_block(p)?;
        if block.launch_id() != 4333 {
            return None;
        }
        if w.edited_block(p).is_none() {
            self.nodes
                .entry(p)
                .or_insert_with(|| Node::new(block))
                .warning
                .get_or_insert(0);
        }
        self.nodes.get(&p).and_then(|n| n.warning)
    }

    pub fn start_shriek(&mut self, w: &mut World, p: Cell, time: u64, rank: u8) {
        let block = read(w, p);
        if block.launch_id() == 4333 && !block.sculk_active() {
            self.retain_shrieker(w, p);
            let n = self.nodes.entry(p).or_insert_with(|| Node::new(block));
            if let Some(level) = &mut n.warning {
                *level = rank.min(4);
            }
            n.vibration = None;
            self.shriek(w, p, block, time);
        }
    }

    fn shriek(&mut self, w: &mut World, p: Cell, block: Block, time: u64) {
        if let Some((due, _)) = self.nodes.get_mut(&p).unwrap().pending.take() {
            self.cancel_deadline(p, due);
        }
        self.write(w, p, block.sculk_phase(1));
        if !block.is_waterlogged() {
            self.emit(time, p, DeviceSound::SculkShriek)
        }
        self.arm(p, time + 90, 0);
    }

    pub fn sculk_bloom(&mut self, w: &mut World, p: Cell, time: u64) {
        let block = read(w, p);
        if block.launch_id() != 4331 {
            return;
        }
        let n = self.nodes.entry(p).or_insert_with(|| Node::new(block));
        if let Some((due, _)) = n.pending.take() {
            self.cancel_deadline(p, due);
        }
        self.write(w, p, Block::SculkCatalystBloom);
        self.emit(time, p, DeviceSound::SculkBloom);
        self.arm(p, time + 8, 0);
    }

    pub(super) fn tick_sculk(&mut self, w: &mut World, p: Cell, b: Block, time: u64) {
        let n = self.nodes.get_mut(&p).unwrap();
        let Some((_, power)) = n.pending.filter(|&(due, _)| due <= time) else {
            return;
        };
        n.pending = None;
        if b.launch_id() == 4333 {
            let owner = n.vibration.take().and_then(|v| v.owner);
            if b.sculk_active() {
                if let Some(rank @ 1..=4) = n.warning {
                    n.warning = Some(0);
                    self.effects.push(Effect::FinishShriek { at: p, rank });
                }
                self.write(w, p, b.sculk_phase(0));
            } else if let Some(owner) = owner {
                self.effects.push(Effect::RelayShriek { at: p, owner });
            } else {
                self.sculk_step(w, p, time);
            }
            return;
        }
        if let Some(event) = n.vibration.take() {
            n.setting = event.frequency;
            n.signal = power;
            // Terrain sensors can fire without a placement edit to register
            // an adjacent comparator or observer before the phase change.
            self.register_sensors(w, p);
            // Change the phase first so this receiver cannot listen to its
            // own crystal while relaying the original event across a seam.
            self.write(w, p, b.sculk_phase(1));
            for d in NEIGHBORS {
                let q = offset(p, d, 1);
                if w.loaded_block(q) == Some(Block::AmethystBlock) {
                    self.send_vibration(w, q, time, event.frequency, event.player, event.owner);
                }
            }
            self.arm(p, time + if b.launch_id() == 4329 { 10 } else { 30 }, 0);
            self.register_generated_loads(w, p);
            self.wake_neighbors(p, true);
            if !b.is_waterlogged() {
                self.emit(time, p, DeviceSound::SculkSensor(true))
            }
            if event.player {
                for (q, shriek, d) in w.sculk_near(p) {
                    if d <= 64
                        && shriek.launch_id() == 4333
                        && !shriek.sculk_active()
                        && !muffled(w, p, q)
                    {
                        let n = self.nodes.entry(q).or_insert_with(|| Node::new(shriek));
                        if n.pending.is_none() {
                            n.vibration = Some(event.clone());
                            self.arm(q, time + u64::from(d.isqrt()), 0);
                        }
                    }
                }
            }
        } else if n.signal != 0 {
            n.signal = 0;
            self.write(w, p, b.sculk_phase(2));
            self.arm(p, time + 10, 0);
            self.wake_neighbors(p, true);
            if !b.is_waterlogged() {
                self.emit(time, p, DeviceSound::SculkSensor(false))
            }
        } else {
            self.write(w, p, b.sculk_phase(0));
        }
    }
}
