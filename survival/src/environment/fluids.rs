//! Delayed, host-authoritative fluids. Resolve one wave against unchanged
//! terrain before applying it so scan order cannot affect speed or branching.
mod install;
use super::*;
use rustcraft_voxel::water::open_face;

// Unseen terrain cannot supply or receive a passive wave. A saved
// edit can still supply a pending outlet before its column is streamed in.
fn neighbor(w: &World, p: Cell) -> Block {
    w.loaded_block(p)
        .or_else(|| w.edited_block(p))
        .unwrap_or(Block::Stone)
}

/// Direction points from a receiving cell to a potential supply.
fn inlet(w: &mut World, p: Cell, d: Cell) -> Block {
    let source = add(p, d);
    let block = neighbor(w, source);
    if block.is_waterlogged() {
        if !open_face(source, d.map(|v| -v), |p| neighbor(w, p)) {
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
    let check_faces = water && neighbor(w, origin).is_waterlogged();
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
            let below = neighbor(w, add(p, [0, -1, 0]));
            if (if water {
                below.water_material().is_water()
            } else {
                below.is_lava()
            }) || install::accepts(below, water)
            {
                exits |= paths;
                closest = depth;
            }
        }
        if depth == range || depth >= closest {
            continue;
        }
        for (i, d) in SIDES.iter().enumerate() {
            if depth == 0 && check_faces && !open_face(origin, *d, |p| neighbor(w, p)) {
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
    fn fed(&mut self, w: &mut World, p: Cell, level: u8, water: bool) -> bool {
        match level {
            0 => return true,
            8 => {
                let above = neighbor(w, add(p, [0, 1, 0])).downward_fluid();
                return if water {
                    above.is_water()
                } else {
                    above.is_lava()
                };
            }
            _ => {}
        }
        if let Some(&fed) = self.supplied.get(&p) {
            return fed;
        }
        let fed = SIDES.into_iter().any(|d| {
            let q = add(p, d);
            let b = inlet(w, p, d);
            let supply = if water {
                b.water_level()
            } else {
                b.lava_level()
            };
            supply.is_some_and(|up| up % 8 < level && self.fed(w, q, up, water))
        });
        self.supplied.insert(p, fed);
        fed
    }
}

// Side contact and water from above harden the lava cell. A lava
// fall into water is handled separately by the receiving water cell.
fn cooling(w: &World, p: Cell, block: Block) -> Option<Block> {
    if !block.is_lava() {
        return None;
    }
    let basalt = neighbor(w, add(p, [0, -1, 0])) == Block::SoulSoil;
    for d in [[0, 1, 0]].into_iter().chain(SIDES) {
        let adjacent = neighbor(w, add(p, d));
        if adjacent.water_material().is_water() {
            return Some(if block == Block::Lava {
                Block::Obsidian
            } else {
                Block::Cobblestone
            });
        }
        if basalt && adjacent == Block::BlueIce {
            return Some(Block::Basalt);
        }
    }
    None
}

impl Environment {
    // A pour must cool before another player can scoop the same lava.
    // Check only live contacts. Seam admission handles the distant side.
    pub(super) fn cool_contacts(&mut self, w: &mut World, t: u64, p: Cell, b: Block) {
        let mut check = |q| {
            if let Some(old) = w.loaded_block(q)
                && let Some(new) = cooling(w, q, old)
            {
                self.replace_with_wakes(w, t, q, old, new, true);
            }
        };
        if b.is_lava() {
            check(p);
        } else if b.water_material().is_water() || b == Block::BlueIce {
            for d in SIDES.into_iter().chain([[0, -1, 0]]) {
                check(add(p, d));
            }
        } else if b == Block::SoulSoil {
            check(add(p, [0, 1, 0]));
        }
    }

    /// Before 1.6 lava distance lived only in the per-dimension checkpoint.
    /// Upgrade the matching edits once, without loading distant terrain or
    /// changing the saved deadlines. Ignore stale entries for replaced cells.
    pub(super) fn upgrade_lava(&mut self, w: &mut World) {
        use rustcraft_voxel::{ChunkPos, WIDTH};
        for (p @ [x, y, z], level) in std::mem::take(&mut self.flow) {
            if w.edited_block(p) != Some(Block::FlowingLava) || !(2..=8).contains(&level) {
                continue;
            }
            let width = WIDTH as i32;
            let index =
                ((y - w.min_y()) * width + z.rem_euclid(width)) * width + x.rem_euclid(width);
            w.apply_edits(ChunkPos::at(x, z), &[(index as u32, Block::lava(level))]);
            self.mark(p);
        }
    }

    pub(super) fn water_removed(&mut self, w: &mut World, t: u64, p: Cell) {
        // A wave due at a dry outlet belongs to the supply that scheduled
        // it. If the last inlet closes, a later pour needs its own delay.
        // Keep the deadline for a still-fed outlet or a receding stream.
        self.water.cancel(p);
        for d in SIDES.into_iter().chain([[0, -1, 0]]) {
            let q = add(p, d);
            if self.water.deadline(q).is_some() {
                let block = neighbor(w, q);
                if !block.is_water() && !Self::supplied_by(w, q, block, Block::Water) {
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
        if b.is_lava() {
            self.lava_removed(w, p);
            self.wake_loaded(w, t, p);
        } else {
            self.lava.cancel(p);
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
        for source in [Block::Water, Block::Lava] {
            if !Self::supplied_by(w, p, block, source) {
                continue;
            }
            let (queue, delay) = if source == Block::Water {
                (&mut self.water, 5)
            } else {
                (
                    &mut self.lava,
                    if w.generator().is_nether() { 10 } else { 30 },
                )
            };
            let due = t + delay - 1;
            queue.schedule(due, p);
            // Filling the cell below a source can open its side outlets.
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
    }

    // A dry cell can have *both* clocks. A water arm draining down a
    // hole must not veto a slower lava inlet on the opposite side.
    fn supplied_by(w: &mut World, p: Cell, block: Block, source: Block) -> bool {
        let water = source == Block::Water;
        let same = |b: Block| if water { b.is_water() } else { b.is_lava() };
        if block.water_material().is_fluid() {
            return same(block.water_material());
        }
        if !install::accepts(block, water) {
            return false;
        }
        same(neighbor(w, add(p, [0, 1, 0])).downward_fluid())
            || SIDES.into_iter().any(|d| same(inlet(w, p, d)))
    }

    pub(super) fn lava_removed(&mut self, w: &mut World, p: Cell) {
        self.lava.cancel(p);
        for d in SIDES.into_iter().chain([[0, -1, 0]]) {
            let q = add(p, d);
            if self.lava.deadline(q).is_some()
                && !Self::supplied_by(w, q, neighbor(w, q), Block::Lava)
            {
                self.lava.cancel(q);
            }
        }
    }

    pub(super) fn tick_fluids(
        &mut self,
        w: &mut World,
        t: u64,
        players: &[Point],
        rules: crate::rules::ServerRules,
    ) {
        // Evaluate against the same terrain before committing. Otherwise, a
        // row of already awake cells can fill in one tick in coordinate order.
        let mut changes = BTreeMap::new();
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
                // A checkpoint can resume exactly on the deadline, before
                // the adjacent edited column has streamed back in. Only
                // restore known receivers. Never generate an unseen outlet.
                let block = match w.loaded_block(p) {
                    Some(b) => b,
                    None if w.edited_block(p).is_some() => get(w, p),
                    None => {
                        queue.schedule(t + 20, p);
                        continue;
                    }
                };
                if Self::supplied_by(w, p, block, source)
                    && let Some(change) = Self::flow_change(w, p, block, source, &mut paths, rules)
                {
                    // A vertical inlet wins over a simultaneous horizontal wave.
                    // Otherwise retain the first (water) proposal.
                    if source == Block::Lava && neighbor(w, add(p, [0, 1, 0])).is_lava() {
                        changes.insert(p, (block, change));
                    } else {
                        changes.entry(p).or_insert((block, change));
                    }
                }
            }
        }
        for (p, (before, material)) in changes {
            // Washing out one half of a bed or plant clears its partner.
            // That outlet still gets this wave. Keep earlier cooling and
            // sponge absorption intact.
            let current = w.loaded_block(p);
            if current == Some(before) || current == Some(Block::Air) && washable(before) {
                self.set(w, t, p, material);
            }
        }
    }

    fn flow_change(
        w: &mut World,
        p: Cell,
        block: Block,
        source: Block,
        paths: &mut FluidPaths,
        rules: crate::rules::ServerRules,
    ) -> Option<Block> {
        let down = add(p, [0, -1, 0]);
        // Waterlogged blocks emit through open faces. Their own cell
        // cannot be replaced by flowing water or an incoming lava fall.
        if block.is_waterlogged() {
            return None;
        }
        let water = source == Block::Water;
        let flowing = |b: Block| b.launch_id() == if water { 8 } else { 10 };
        if let Some(product) = cooling(w, p, block) {
            return Some(product);
        }
        let above = neighbor(w, add(p, [0, 1, 0])).downward_fluid();
        if block.is_water() && above.is_lava() {
            // Lava entering from overhead hardens the receiving water cell.
            return Some(Block::Stone);
        }
        if block.water_material() == source {
            return None;
        }
        // Renewal is decided before a same-kind feed from above.
        let renewable = if water {
            rules.water_source_conversion
        } else {
            rules.lava_source_conversion
        };
        if renewable
            && SIDES
                .into_iter()
                .filter(|&d| inlet(w, p, d) == source)
                .take(2)
                .count()
                == 2
        {
            let floor = neighbor(w, down);
            if floor.water_material() == source || blocks_incoming_water(floor) {
                return Some(source);
            }
        }
        let level = if above == source || flowing(above) {
            Some(8)
        } else {
            let mut best = 8;
            for (i, d) in SIDES.into_iter().enumerate() {
                let q = add(p, d);
                let b = inlet(w, p, d);
                if b != source && !flowing(b) {
                    continue;
                }
                let below = neighbor(w, add(q, [0, -1, 0]));
                if (admits_lava(below)
                    || water && washable(below)
                    || b != source && matches!(below.launch_id(), 8 | 10))
                    && !neighbor(w, q).is_lower_slab()
                    && !neighbor(w, q).is_lower_stair()
                    && SIDES
                        .into_iter()
                        .filter(|&dir| inlet(w, q, dir) == source)
                        .take(3)
                        .count()
                        < 3
                {
                    continue;
                }
                let level = if water {
                    b.water_level()
                } else {
                    b.lava_level()
                }?;
                let step = level % 8;
                if step >= best || step >= 7 {
                    continue;
                }
                // Existing downhill flow can recede one step per wave. Only
                // new or reversing flow has to prove it can draw from above.
                let old = if water {
                    block.water_level()
                } else {
                    block.lava_level()
                };
                if b != source
                    && old.is_none_or(|old| step >= old)
                    && !paths.fed(w, q, level, water)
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
            let new = best
                + if source == Block::Water || w.generator().is_nether() {
                    1
                } else {
                    2
                };
            (new < 8).then_some(new)
        };
        let next = match level {
            Some(n) if water => Block::water(n),
            Some(n) => Block::lava(n),
            None if flowing(block) => Block::Air,
            None => return None,
        };
        // Missing columns cannot prove the loss of an inlet. When the
        // seam reopens, admission schedules a fresh supply check.
        if flowing(block)
            && next == Block::Air
            && SIDES.into_iter().any(|d| {
                let q = add(p, d);
                w.loaded_block(q).is_none() && w.edited_block(q).is_none()
            })
        {
            return None;
        }
        (block != next).then_some(next)
    }
}

#[test]
fn legacy_lava_upgrade_rewrites_only_matching_edits_and_preserves_due_ticks() {
    let mut w = World::with_generator(72, Generator::Tall);
    let p = [-17, -12, 35];
    w.set(-17, -12, 35, Block::FlowingLava);
    w.set(-16, -12, 35, Block::Stone);
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut w = World::from_bytes(&bytes).unwrap();
    let mut env = Environment::default();
    env.flow.insert(p, 6);
    env.flow.insert([-16, -12, 35], 8);
    env.lava.schedule(45, p);
    let mut env: Environment = serde_json::from_slice(&serde_json::to_vec(&env).unwrap()).unwrap();
    env.tick(&mut w, 1, &[]);
    assert_eq!(w.loaded_count(), 0);
    assert_eq!(env.lava.deadline(p), Some(45));
    assert_eq!(env.take_changes(), [p]);
    assert!(env.flow.is_empty());
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    let w = World::from_bytes(&bytes).unwrap();
    assert_eq!(w.edited_block(p), Some(Block::LavaFlow6));
    assert_eq!(w.edited_block([-16, -12, 35]), Some(Block::Stone));
}
