//! Delayed, host-authoritative fluids. Resolve one wave against unchanged
//! terrain before applying it so scan order cannot affect speed or branching.
mod backlog;
mod install;
mod reactions;
pub(super) use reactions::Reactions;
pub(super) mod legacy;
use super::*;
use rustcraft_voxel::{FluidKind, water::side_open_at};

fn period(g: Generator, water: bool) -> u64 {
    if water {
        5
    } else if g.is_nether() {
        10
    } else {
        30
    }
}

fn lateral_cost(g: Generator, water: bool) -> u8 {
    if water || g.is_nether() { 1 } else { 2 }
}

// The last shallow cell can still pour down, but cannot advance across
// the floor. Don't reserve a horizontal turn for a dry bank beside it.
fn can_spread(g: Generator, b: Block) -> bool {
    b.fluid()
        .is_some_and(|f| f.amount() > lateral_cost(g, f.kind == FluidKind::Water))
}

// Unseen terrain cannot supply or receive a passive wave. A saved
// edit can still supply a pending outlet before its column is streamed in.
fn neighbor(w: &World, p: Cell) -> Block {
    w.loaded_block(p)
        .or_else(|| w.edited_block(p))
        .unwrap_or(Block::Stone)
}

/// Direction points from a receiving cell to a potential supply.
fn inlet(w: &World, p: Cell, d: Cell) -> Block {
    let source = add(p, d);
    let block = w.loaded_block(source).unwrap_or(Block::Stone);
    open_inlet(w, source, d, block)
}

fn open_inlet(w: &World, source: Cell, d: Cell, block: Block) -> Block {
    if block.is_waterlogged() {
        if !side_open_at(source, d.map(|v| -v), |q| neighbor(w, q)) {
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
fn downhill_exits(w: &World, origin: Cell, water: bool) -> u8 {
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
            if depth == 0 && check_faces && !side_open_at(origin, *d, |q| neighbor(w, q)) {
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
    fn fed(&mut self, w: &World, p: Cell, level: u8, kind: FluidKind) -> bool {
        match level {
            0 => return true,
            8 => {
                return neighbor(w, add(p, [0, 1, 0]))
                    .downward_fluid()
                    .is_kind(kind);
            }
            _ => {}
        }
        if let Some(&fed) = self.supplied.get(&p) {
            return fed;
        }
        let fed = SIDES.into_iter().any(|d| {
            let q = add(p, d);
            inlet(w, p, d).fluid().is_some_and(|up| {
                up.kind == kind && up.level() % 8 < level && self.fed(w, q, up.level(), kind)
            })
        });
        self.supplied.insert(p, fed);
        fed
    }
}

fn flowing(b: Block, water: bool) -> bool {
    b.launch_id() == if water { 8 } else { 10 }
}

// Does an independent supply already own this receiver's appointment?
fn other_supply(w: &World, p: Cell, kind: FluidKind, changed: Cell) -> bool {
    let above = add(p, [0, 1, 0]);
    let mut paths = FluidPaths::default();
    above != changed && neighbor(w, above).downward_fluid().is_kind(kind)
        || SIDES.into_iter().any(|d| {
            let q = add(p, d);
            if q == changed {
                return false;
            }
            // A receding arm can still be deep enough to spread. Keep its
            // turn only if it could actually fill the dry receiver.
            let supply = inlet(w, p, d);
            can_spread(w.generator(), supply)
                && supply
                    .fluid()
                    .is_some_and(|f| f.kind == kind && paths.fed(w, q, f.level(), kind))
        })
}

// A bucket can leave one reusable turn at its exact cell. Once it has
// expired, retry an explicit air edit only for a real inlet. A saved
// inlet in an evicted column keeps the turn but cannot spread here.
fn retry_outlet(w: &World, p: Cell, source: Block) -> bool {
    if w.edited_block(p) != Some(Block::Air) {
        return true;
    }
    let water = source == Block::Water;
    let above = neighbor(w, add(p, [0, 1, 0])).downward_fluid();
    above == source
        || flowing(above, water)
        || SIDES.into_iter().any(|d| {
            let q = add(p, d);
            let b = open_inlet(w, q, d, neighbor(w, q));
            b == source || flowing(b, water) && can_spread(w.generator(), b)
        })
}

impl Environment {
    pub(super) fn liquid_removed(&mut self, w: &World, t: u64, p: Cell, old: Block, empty: bool) {
        let (queue, kind) = if old.is_lava() {
            (&mut self.lava, FluidKind::Lava)
        } else {
            (&mut self.water, FluidKind::Water)
        };
        // A wave due at a dry outlet belongs to the supply that scheduled
        // it. If the last inlet closes, a later pour needs its own delay.
        // Keep the deadline for a still-fed outlet or a receding stream.
        // The source's own appointment still applies to a bucket poured
        // back at this exact location. An empty cell cannot emit a wave.
        if !empty || !matches!(old, Block::Water | Block::Lava) {
            queue.cancel(p);
        }
        let water = kind == FluidKind::Water;
        let due = t + period(w.generator(), water);
        for d in SIDES.into_iter().chain([[0, -1, 0]]) {
            let q = add(p, d);
            // A cut starts the drain clock just as a pour starts a new wave.
            if w.loaded_block(q).is_some_and(|next| flowing(next, water)) {
                queue.schedule(due, q);
                continue;
            }
            if queue.deadline(q).is_some() {
                let block = neighbor(w, q);
                if !block.water_material().is_kind(kind) && !other_supply(w, q, kind, p) {
                    queue.cancel(q);
                }
            }
        }

        if kind != FluidKind::Water {
            return;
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
        if b.water_material().is_fluid() {
            self.liquid_removed(w, t, p, b, false);
            self.wake_in(w.generator(), t, p);
        } else {
            self.water.cancel(p);
            self.lava.cancel(p);
        }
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

    // Start each new front at the accepted edit. The general neighbor
    // queue also services crops, devices and attachments, so its 96th
    // visit may precede the next liquid in the same ring by a whole tick.
    pub(super) fn wake_outlets(&mut self, w: &World, t: u64, p: Cell, b: Block) {
        let water = b.is_water();
        let (queue, kind) = if water {
            (&mut self.water, FluidKind::Water)
        } else {
            (&mut self.lava, FluidKind::Lava)
        };
        let mut due = t + period(w.generator(), water);
        if b.is_water_source() || b == Block::Lava {
            if let Some(turn) = queue.deadline(p)
                && turn < due
                && !other_supply(w, p, kind, p)
            {
                if t < turn {
                    due = turn;
                } else {
                    // No players may have been present to consume this turn.
                    queue.cancel(p);
                }
            }
            queue.schedule(due, p);
        }
        let lateral = can_spread(w.generator(), b);
        for d in SIDES.into_iter().chain([[0, -1, 0]]) {
            let q = add(p, d);
            let Some(next) = w.loaded_block(q) else {
                continue;
            };
            if !w.contains_y(q[1]) {
                continue;
            }
            if d[1] == 0 && flowing(next, water) {
                // Even the last thin cell can withdraw supply from a stream.
                queue.schedule(due, q);
            } else if (d[1] == -1 || lateral)
                && (install::accepts(next, water) || !water && d[1] == -1 && next.is_water())
            {
                // Moving the source next door does not transfer its turn.
                // An independent inlet, however, still owns its earlier wave.
                if queue.deadline(q).is_some_and(|old| old < due) && !other_supply(w, q, kind, p) {
                    queue.cancel(q);
                }
                queue.schedule(due, q);
            }
        }
    }

    pub(super) fn schedule_fluid(&mut self, w: &World, t: u64, p: Cell, block: Block) {
        // A dry receiver can have two independent candidates. Water
        // draining into a trench must not reserve its bank against lava.
        let b = block.water_material();
        let above = neighbor(w, add(p, [0, 1, 0])).downward_fluid();
        let horizontal = |kind| {
            SIDES.into_iter().any(|d| {
                let supply = inlet(w, p, d);
                supply.is_kind(kind) && can_spread(w.generator(), supply)
            })
        };
        let water = b.is_water()
            || (install::accepts(b, true) && (above.is_water() || horizontal(FluidKind::Water)));
        let lava = b.is_lava()
            || (above.is_lava() && block.is_water())
            || (install::accepts(b, false) && (above.is_lava() || horizontal(FluidKind::Lava)));
        let water_due = t + period(w.generator(), true) - 1;
        if water {
            self.water.schedule(water_due, p);
        }
        let due = t + period(w.generator(), false) - 1;
        if lava {
            self.lava.schedule(due, p);
        }
        // Filling a hole changes the eligible outlets beside its inlet,
        // which are not direct neighbors of the changed floor.
        if b.is_fluid() && can_spread(w.generator(), b) {
            let (queue, delay) = if b.is_water() {
                (&mut self.water, water_due)
            } else {
                (&mut self.lava, due)
            };
            for d in SIDES {
                let q = add(p, d);
                if let Some(next) = w.loaded_block(q)
                    && (install::accepts(next, b.is_water()) || flowing(next, b.is_water()))
                {
                    queue.schedule(delay, q);
                }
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
        let mut due = Vec::new();
        let mut paths = FluidPaths::default();
        for source in [Block::Water, Block::Lava] {
            let renew = if source == Block::Water {
                rules.water_source_conversion
            } else {
                rules.lava_source_conversion
            };
            let queue = if source == Block::Water {
                &mut self.water
            } else {
                &mut self.lava
            };
            let mut wave = backlog::Wave::default();
            for slots in (1..=backlog::BUDGET).rev() {
                let Some(p) = wave.pop(queue, t, slots) else {
                    break;
                };
                if let Some(block) = motion::scheduled_block(w, players, p) {
                    due.push((p, block, source, renew));
                } else {
                    wave.miss(queue, t, players, slots - 1);
                    if retry_outlet(w, p, source) {
                        queue.schedule(t + 100, p);
                    }
                }
            }
        }
        // A headless restore may make more of the scheduled columns live.
        // Finish admission before any outlet reads the shared snapshot.
        let changes: Vec<_> = due
            .into_iter()
            .filter_map(|(p, block, source, renew)| {
                Self::flow_change(w, p, block, source, renew, &mut paths)
                    .map(|next| (p, block, next))
            })
            .collect();
        for (p, old, material) in changes {
            // Water wins an exact tie. Preserve earlier reactions and
            // pickups, but a two-part harvest can leave an empty receiver
            // whose independent pour was already due. Fill the air without
            // harvesting the second half or starting another wave.
            let Some(current) = w.loaded_block(p) else {
                continue;
            };
            if current != old
                && !(current == Block::Air
                    && material.is_fluid()
                    && install::accepts(old, material.is_water()))
            {
                continue;
            }
            if matches!(
                material,
                Block::Stone | Block::Basalt | Block::Cobblestone | Block::Obsidian
            ) {
                self.harden(w, t, p, old, material);
            } else {
                self.set(w, t, p, material);
            }
        }
    }

    fn flow_change(
        w: &World,
        p: Cell,
        block: Block,
        source: Block,
        renew: bool,
        paths: &mut FluidPaths,
    ) -> Option<Block> {
        let down = add(p, [0, -1, 0]);
        // Waterlogged blocks emit through open faces. Their own cell
        // cannot be replaced by flowing water or an incoming lava fall.
        if block.is_waterlogged() {
            return None;
        }
        let water = source == Block::Water;
        let above = neighbor(w, add(p, [0, 1, 0])).downward_fluid();
        if !water && block.is_water() {
            // Only the downward lava appointment can harden the water.
            return above.is_lava().then_some(Block::Stone);
        }
        if block != source && !flowing(block, water) && !install::accepts(block, water) {
            return None;
        }
        if block.is_lava()
            && let Some(product) = reactions::cooled(w, p, block)
        {
            return Some(product);
        }
        if block.water_material() == source {
            return None;
        }
        // Supported lateral sources renew even under a vertical feed.
        let supplies = SIDES.map(|d| inlet(w, p, d));
        if renew && supplies.iter().filter(|&&b| b == source).count() >= 2 {
            let floor = neighbor(w, down);
            if floor.water_material() == source || blocks_incoming_water(floor) {
                return Some(source);
            }
        }
        let level = if above == source || flowing(above, water) {
            Some(8)
        } else {
            let mut best = 8;
            for (i, d) in SIDES.into_iter().enumerate() {
                let q = add(p, d);
                let b = supplies[i];
                if b != source && !flowing(b, water) {
                    continue;
                }
                // Downward priority governs spreading into new space.
                // Digging under a settled stream doesn't disconnect the
                // existing levels on its far side from their supply.
                if !flowing(block, water) {
                    let below = neighbor(w, add(q, [0, -1, 0]));
                    if (admits_lava(below)
                        || water && washable(below)
                        || b != source && matches!(below.launch_id(), 8 | 10))
                        && !neighbor(w, q).is_lower_slab()
                        && !neighbor(w, q).is_lower_stair()
                    {
                        continue;
                    }
                }
                let supply = b.fluid().expect("matching source or flow");
                let step = supply.level() % 8;
                if step >= best || step >= 7 {
                    continue;
                }
                // A receding front borrows from the remaining fluid on
                // either side, losing depth each wave. Only a new receiver
                // needs a live upstream path to avoid refilling a dry cut.
                if !supply.is_source()
                    && !flowing(block, water)
                    && !paths.fed(w, q, supply.level(), supply.kind)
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
            let new = best + lateral_cost(w.generator(), water);
            // An unavailable side may be the missing upstream arm.
            // Preserve an established horizontal flow until the seam can
            // either confirm the supply or propagate the cut.
            if block
                .fluid()
                .is_some_and(|f| !f.is_falling() && new > f.level())
                && SIDES
                    .into_iter()
                    .any(|d| w.loaded_block(add(p, d)).is_none())
            {
                return None;
            }
            (new < 8).then_some(new)
        };
        if let Some(level) = level {
            let next = if water {
                Block::water(level)
            } else {
                Block::lava(level)
            };
            (block != next).then_some(next)
        } else {
            flowing(block, water).then_some(Block::Air)
        }
    }
}
