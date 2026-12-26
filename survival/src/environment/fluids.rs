//! Delayed, host-authoritative fluids. Resolve one wave against unchanged
//! terrain before applying it so scan order cannot affect speed or branching.
mod install;
use super::*;
use rustcraft_voxel::water::side_open;

// Unseen terrain cannot supply or receive a passive wave. A saved
// edit can still supply a pending outlet before its column is streamed in.
fn neighbor(w: &World, p: Cell) -> Block {
    w.loaded_block(p)
        .or_else(|| w.edited_block(p))
        .unwrap_or(Block::Stone)
}

/// Generated lava has no saved simulation level. Infer only the two
/// shapes a spring can emit, never turn a detached trickle into a source.
fn spring_level(w: &World, p: Cell) -> Option<u8> {
    if w.edited_block(p).is_some() {
        return None;
    }
    if matches!(
        neighbor(w, add(p, [0, 1, 0])),
        Block::Lava | Block::FlowingLava
    ) {
        return Some(8);
    }
    SIDES
        .into_iter()
        .any(|d| neighbor(w, add(p, d)) == Block::Lava)
        .then_some(if w.generator().is_nether() { 1 } else { 2 })
}

/// Direction points from a receiving cell to a potential supply.
fn inlet(w: &mut World, p: Cell, d: Cell) -> Block {
    let source = add(p, d);
    let block = neighbor(w, source);
    if block.is_waterlogged() {
        if !side_open(w, source, d.map(|v| -v)) {
            return block.with_waterlogged(false);
        }
        Block::Water
    } else if block.is_bubble_column() {
        Block::Water
    } else {
        block
    }
}

/// Only fragile blocks can be harvested by a flood. Signs, doors, reeds,
/// rails, ladders and permanent structures still hold back a stream.
pub(crate) fn washable(b: Block) -> bool {
    matches!(
        b,
        Block::BambooShoot | Block::PowderSnow | Block::SoulFire | Block::Frogspawn
    ) || b.is_straw_bed()
        || b.is_meadow()
        || matches!(b.launch_id(), 4253..=4255 | 4367..=4371)
        || b.is_flower_pot()
        || matches!(b.launch_id(), 250 | 4177 | 4301 | 4302 | 4304 | 4305 | 4306)
        || !b.propagule()
            && matches!(b.circuit_id(),
                6 | 30..=32 | 37..=40 | 50 | 51 | 55 | 59 | 69 | 75..=78 | 93 | 94 | 4284 | 104..=106 | 111 | 115 | 158 | 171 | 180 | 188..=192 | 196..=199 | 247 | 248 | 4273 | 4274
            )
}

/// Dry fittings such as plates and open gates can seal an outlet
/// without a solid face. A wave cannot enter until they move again.
pub(super) fn blocks_incoming_water(b: Block) -> bool {
    b != Block::Air && !b.water_material().is_fluid() && !washable(b)
}

/// Unlike plates, a mounted button yields to either liquid. Other
/// water-sensitive parts retain their own lava placement rules.
pub(crate) fn admits_lava(b: Block) -> bool {
    matches!(b, Block::Air | Block::PowderSnow | Block::SoulFire)
        || b.is_straw_bed()
        || b.is_meadow()
        || matches!(b.launch_id(), 4253..=4255 | 4367..=4371)
        || matches!(b.circuit_id(), 75..=77 | 247 | 248)
        || matches!(
            b.launch_id(),
            223 | 249 | 250 | 4176 | 4177 | 4301 | 4302 | 4304 | 4305 | 4306
        )
}

/// Score all four exits together. The first step and four further steps
/// fit inside an 11x11 square. Equal-distance paths may share an exit or
/// rejoin before the drop, so propagate a bit for each possible first step.
fn downhill_exits(w: &mut World, origin: Cell, water: bool) -> u8 {
    let range = if water || w.generator().is_nether() {
        5
    } else {
        3
    };
    const RANGE: i32 = 5;
    const SPAN: usize = (2 * RANGE + 1) as usize;
    let index =
        |p: Cell| (p[0] - origin[0] + RANGE) as usize + SPAN * (p[2] - origin[2] + RANGE) as usize;
    let check_faces = water && get(w, origin).is_waterlogged();
    let mut seen = [(u8::MAX, 0u8); SPAN * SPAN];
    seen[index(origin)].0 = 0;
    // At most 1 + 4*(1+2+3+4+5) different cells. A wave can score
    // dozens of origins. Keep the small FIFO on the stack.
    let mut queue = [origin; 61];
    let (mut head, mut tail) = (0, 1);
    let mut closest = u8::MAX;
    let mut exits = 0;
    while head < tail {
        let p = queue[head];
        head += 1;
        let (depth, paths) = seen[index(p)];
        if depth > closest {
            break;
        }
        if depth > 0 {
            let below = w.loaded_state(add(p, [0, -1, 0])).effective();
            if below.is_fluid() || install::accepts(below, water) {
                exits |= paths;
                closest = depth;
            }
        }
        if depth == range || depth >= closest {
            continue;
        }
        for (i, d) in SIDES.iter().enumerate() {
            if depth == 0 && check_faces && !side_open(w, origin, *d) {
                continue;
            }
            let q = add(p, *d);
            let entry = &mut seen[index(q)];
            let via = if depth == 0 { 1 << i } else { paths };
            if entry.0 == depth + 1 {
                entry.1 |= via;
            } else if entry.0 == u8::MAX {
                // Blocked neighbors can be approached from multiple sides.
                // Missing columns are not air. Their seam is checked on load.
                entry.0 = 0;
                let Some(block) = w.loaded_block(q) else {
                    continue;
                };
                if install::accepts(block, water) || block.launch_id() == if water { 8 } else { 10 }
                {
                    *entry = (depth + 1, via);
                    queue[tail] = q;
                    tail += 1;
                }
            }
        }
    }
    if exits == 0 { 0b1111 } else { exits }
}

/// A wave sees an immutable fluid map, so neighboring cells can share the
/// results of both the downhill search and the upstream supply check.
#[derive(Default)]
struct FluidPaths {
    exits: HashMap<Cell, u8>,
    supplied: HashMap<Cell, bool>,
}

impl FluidPaths {
    /// Do not let a receding stream fill the very hole that cut its supply.
    /// Follow strictly decreasing levels, at most seven edges, to a live
    /// source or waterfall. Another independently fed arm can still take over.
    fn fed(&mut self, w: &mut World, p: Cell, level: u8) -> bool {
        match level {
            0 => return true,
            8 => return get(w, add(p, [0, 1, 0])).downward_fluid().is_water(),
            _ => {}
        }
        if let Some(&fed) = self.supplied.get(&p) {
            return fed;
        }
        let fed = SIDES.into_iter().any(|d| {
            let q = add(p, d);
            inlet(w, p, d)
                .water_level()
                .is_some_and(|up| up % 8 < level && self.fed(w, q, up))
        });
        self.supplied.insert(p, fed);
        fed
    }
}

impl Environment {
    pub(super) fn water_removed(&mut self, w: &mut World, t: u64, p: Cell) {
        // A wave due at a dry outlet belongs to the supply that scheduled
        // it. If the last inlet closes, a later pour needs its own delay.
        // Keep the deadline for a still-fed outlet or a receding stream.
        self.water.cancel(p);
        for d in SIDES.into_iter().chain([[0, -1, 0]]) {
            let q = add(p, d);
            if self.water.deadline(q).is_some() {
                let block = get(w, q);
                if !block.is_water() && Self::source(w, q, block) != Some(Block::Water) {
                    self.water.cancel(q);
                }
            }
        }

        // Cane roots sit one level above the four possible irrigation cells.
        for d in SIDES {
            let q = add(add(p, d), [0, 1, 0]);
            if neighbor(w, q) == Block::SugarCane {
                self.pending.schedule(t + 1, q);
            }
        }
    }

    /// A piston has already replaced this cell. Invalidate its old stage
    /// without running a second edit on the head or newly pushed block.
    pub(crate) fn piston_displaced(&mut self, w: &mut World, t: u64, p: Cell, b: Block) {
        if matches!(b, Block::Pumpkin | Block::Melon) {
            // Attached stems do not random tick. Repair them before a save
            // can discard the piston's transient change notifications.
            self.repair_neighbor_stems(w, t, p);
        }
        if b.coral().is_some() {
            self.drying.cancel(p);
        }
        if b.water_material().is_water() {
            self.water_removed(w, t, p);
            self.wake_in(w.generator(), t, p);
        } else {
            self.water.cancel(p);
        }
        self.flow.remove(&p);
        self.growth.remove(&p);
        self.crops.remove(&p);
    }

    pub(crate) fn uproot(&mut self, w: &mut World, t: u64, p: Cell, b: Block) {
        if b != Block::Air && get(w, p) == b {
            self.harvest(w.seed(), t, p, b);
            self.set(
                w,
                t,
                p,
                if b.is_waterlogged() {
                    Block::Water
                } else {
                    Block::Air
                },
            );
        }
    }

    /// Capture maturity before replacing the plant and clearing its stage.
    /// Floods and support loss pass through the same host-side pickup queue.
    pub(super) fn harvest(&mut self, seed: u64, t: u64, p: Cell, b: Block) {
        if b.chorus_age().is_some() {
            // Only a direct hit harvests a flower. Floods and severed branches do not.
            return;
        }
        let age = self.crop_age(p, b);
        let roll = crate::mining::HarvestRoll::new(seed, t, p);
        if let Some(stack) = crate::mining::extra_drop(b, age, roll) {
            self.detached.push((p, stack));
        }
        let base = crate::mining::harvest_state(b, 0, false, true).and_then(|info| info.drop);
        if let Some(stack) = roll.product(b, age, Default::default(), base) {
            self.detached.push((p, stack));
        }
    }

    pub(super) fn schedule_fluid(&mut self, w: &mut World, t: u64, p: Cell, block: Block) {
        // One tick has passed since the edit. Keep slow updates independent
        // of attachment checks, so a busy neighbor can't speed up the flow.
        let (queue, delay) = match Self::source(w, p, block) {
            Some(Block::Water) => (&mut self.water, 5),
            Some(Block::Lava) if w.generator().is_nether() => (&mut self.lava, 10),
            Some(Block::Lava) => (&mut self.lava, 30),
            _ => return,
        };
        let due = t + delay - 1;
        queue.schedule(due, p);
        // The block below may just have filled. Its direct neighbors do not
        // include the four outlets beside this source or waterfall.
        if block.water_material().is_fluid() {
            for d in SIDES {
                let q = add(p, d);
                let Some(b) = w.loaded_block(q) else { continue };
                if matches!(b.launch_id(), 0 | 8 | 10) || washable(b) {
                    queue.schedule(due, q);
                }
            }
        }
    }

    fn source(w: &mut World, p: Cell, block: Block) -> Option<Block> {
        Some(match block {
            b if b.water_material().is_water() => Block::Water,
            Block::Lava | Block::FlowingLava => Block::Lava,
            b if b == Block::Air || washable(b) => {
                let up = get(w, add(p, [0, 1, 0])).downward_fluid();
                if admits_lava(b) && matches!(up, Block::Lava | Block::FlowingLava) {
                    Block::Lava
                } else if up.is_water() || SIDES.iter().any(|&d| inlet(w, p, d).is_water()) {
                    Block::Water
                } else if admits_lava(b)
                    && SIDES.iter().any(|&d| {
                        matches!(neighbor(w, add(p, d)), Block::Lava | Block::FlowingLava)
                    })
                {
                    Block::Lava
                } else {
                    return None;
                }
            }
            _ => return None,
        })
    }

    pub(super) fn tick_fluids(&mut self, w: &mut World, t: u64, players: &[Point]) {
        // Evaluate against the same terrain before committing. Otherwise, a
        // row of already awake cells can fill in one tick in coordinate order.
        let mut changes = Vec::new();
        let mut paths = FluidPaths::default();
        for source in [Block::Water, Block::Lava] {
            for _ in 0..96 {
                let queue = if source == Block::Water {
                    &mut self.water
                } else {
                    &mut self.lava
                };
                let Some(p) = queue.pop(t) else { break };
                if !motion::nearby(players, p) {
                    queue.schedule(t + 100, p);
                    continue;
                }
                let block = get(w, p);
                if Self::source(w, p, block) == Some(source)
                    && let Some(change) = self.flow_change(w, p, block, source, &mut paths)
                {
                    changes.push((p, change));
                }
            }
        }
        for (p, (material, level)) in changes {
            let changed = self.set(w, t, p, material);
            if let Some(level) = level
                && self.flow.insert(p, level) != Some(level)
                && !changed
            {
                self.wake_in(w.generator(), t, p);
            }
        }
    }

    fn flow_change(
        &self,
        w: &mut World,
        p: Cell,
        block: Block,
        source: Block,
        paths: &mut FluidPaths,
    ) -> Option<(Block, Option<u8>)> {
        let down = add(p, [0, -1, 0]);
        // Waterlogged blocks emit through open faces. Their own cell
        // cannot be replaced by flowing water or an incoming lava fall.
        if block.is_waterlogged() {
            return None;
        }
        let water = source == Block::Water;
        let flowing = |b: Block| b.launch_id() == if water { 8 } else { 10 };
        if source == Block::Lava
            && block.is_fluid()
            && SIDES
                .into_iter()
                .chain([[0, 1, 0]])
                .any(|d| neighbor(w, add(p, d)).water_material().is_water())
        {
            return Some((
                if block == Block::Lava {
                    Block::Obsidian
                } else {
                    Block::Cobblestone
                },
                None,
            ));
        }
        let above = get(w, add(p, [0, 1, 0])).downward_fluid();
        if block.is_water() && matches!(above, Block::Lava | Block::FlowingLava) {
            // Lava entering from overhead hardens the receiving water cell.
            return Some((Block::Stone, None));
        }
        if source == Block::Lava
            && block.is_fluid()
            && get(w, down) == Block::SoulSoil
            && SIDES
                .into_iter()
                .chain([[0, 1, 0]])
                .any(|d| neighbor(w, add(p, d)) == Block::BlueIce)
        {
            return Some((Block::Basalt, None));
        }
        if block.water_material() == source {
            return None;
        }
        let level = if above == source || flowing(above) {
            Some(8)
        } else {
            let mut nsource = 0;
            let mut best = 8;
            for (i, d) in SIDES.into_iter().enumerate() {
                let q = add(p, d);
                let b = inlet(w, p, d);
                if b == source {
                    nsource += 1;
                } else if !flowing(b) {
                    continue;
                }
                let below = get(w, add(q, [0, -1, 0]));
                if (admits_lava(below)
                    || water && washable(below)
                    || b != source && matches!(below.launch_id(), 8 | 10))
                    && !get(w, q).is_lower_slab()
                    && !get(w, q).is_lower_stair()
                {
                    continue;
                }
                let step = if b == source {
                    0
                } else {
                    b.water_level()
                        .or_else(|| self.flow.get(&q).copied())
                        .or_else(|| spring_level(w, q))
                        .unwrap_or(7)
                        % 8
                };
                if step >= best || step >= 7 {
                    continue;
                }
                // Existing downhill flow can recede one step per wave. Only
                // new or reversing flow has to prove it can draw from above.
                if water
                    && b != Block::Water
                    && block.water_level().is_none_or(|old| step >= old)
                    && !paths.fed(w, q, b.water_level().unwrap())
                {
                    continue;
                }
                // SIDES lists opposite directions in pairs. The exit from
                // q toward p is the reverse of the search direction.
                if !block.is_fluid()
                    && *paths
                        .exits
                        .entry(q)
                        .or_insert_with(|| downhill_exits(w, q, water))
                        & (1 << (i ^ 1))
                        == 0
                {
                    continue;
                }
                best = step;
            }
            if nsource >= 2 && source == Block::Water && {
                let floor = get(w, down);
                floor.water_material().is_water_source() || blocks_incoming_water(floor)
            } {
                return Some((Block::Water, None));
            }
            let new = best
                + if source == Block::Water || w.generator().is_nether() {
                    1
                } else {
                    2
                };
            (new < 8).then_some(new)
        };
        if let Some(level) = level {
            if water {
                let next = Block::water(level);
                (block != next).then_some((next, None))
            } else {
                (block != Block::FlowingLava || self.flow.get(&p) != Some(&level))
                    .then_some((Block::FlowingLava, Some(level)))
            }
        } else if flowing(block) {
            Some((Block::Air, None))
        } else {
            None
        }
    }
}
