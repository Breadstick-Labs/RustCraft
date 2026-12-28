//! Installing a column isn't a block edit. Find exposed receivers once,
//! after replay, without ticking every cell in an ocean or loading a neighbor.
use super::*;
use rustcraft_voxel::{ChunkPos, Column, Fluid, WIDTH};
use std::sync::LazyLock;

const WATER: u8 = 1;
const LAVA: u8 = 2;
const WET: u8 = 4;
const HOT: u8 = 8;
const W: i32 = WIDTH as i32;
const RADIUS: u8 = (motion::ACTIVE_RADIUS / W) as u8;
const COLUMNS_PER_TICK: u8 = 4;

// Keep expensive attachment and washability checks out of the scan.
static CELLS: LazyLock<[u8; Block::ALL.len()]> = LazyLock::new(|| {
    let mut cells = [0; Block::ALL.len()];
    for &block in Block::ALL {
        let b = block.effective();
        cells[block as usize] = if b.water_material().is_water() {
            WET
        } else if b.is_fluid() {
            HOT
        } else {
            (u8::from(b == Block::Air || washable(b)) * WATER) | (u8::from(admits_lava(b)) * LAVA)
        };
    }
    cells
});

pub(super) fn accepts(b: Block, water: bool) -> bool {
    CELLS[b as usize] & (if water { WATER } else { LAVA }) != 0
}

struct Outlets<'a> {
    world: &'a World,
    water: &'a mut Updates,
    lava: &'a mut Updates,
    tick: u64,
    revisited: BTreeSet<Cell>,
}

impl Outlets<'_> {
    fn connect(&mut self, from: Cell, fluid: u8, to: Cell, target: u8) {
        let water = fluid == WET;
        if target & (if water { WATER } else { LAVA }) == 0 {
            return;
        }
        // Preserve settled edits in the interior. A seam becomes eligible
        // when its second side arrives, even for bucket-placed sources.
        if self.world.edited_block(from).is_some()
            && ChunkPos::at(from[0], from[2]) == ChunkPos::at(to[0], to[2])
        {
            return;
        }
        // A terminal stream may still fall. It cannot own a horizontal
        // appointment that a new pour on the opposite bank could reuse.
        if from[1] != to[1]
            || self
                .world
                .loaded_block(from)
                .is_some_and(|b| can_spread(self.world.generator(), b.water_material()))
        {
            self.schedule(to, water);
        }
    }

    fn schedule(&mut self, to: Cell, water: bool) {
        let queue = if water {
            &mut self.water
        } else {
            &mut self.lava
        };
        queue.schedule(self.tick + period(self.world.generator(), water) - 1, to);
    }

    // When the supplying column was absent, a dry outlet may already
    // have failed its upstream check. Follow only the downstream arm,
    // strictly increasing distance (at most seven steps), once per cell.
    fn reopen(&mut self, p: Cell, flow: Fluid) {
        if !can_spread(self.world.generator(), flow.host) || !self.revisited.insert(p) {
            return;
        }
        let water = flow.kind == FluidKind::Water;
        for d in SIDES {
            let q = add(p, d);
            let Some(block) = self.world.loaded_block(q) else {
                continue;
            };
            if accepts(block, water) {
                self.schedule(q, water);
            } else if let Some(next) = block.fluid()
                && next.kind == flow.kind
                && !next.is_falling()
                && next.level() > flow.level()
            {
                self.reopen(q, next);
            }
        }
    }

    fn interior(&mut self, c: &Column, x0: i32, z0: i32) {
        let table = &*CELLS;
        for section in c.liquid_sections() {
            for row in section * WIDTH..(section + 1) * WIDTH {
                let y = c.min_y() + row as i32;
                // Decode adjacent rows once. A deep pool has many more
                // wet neighbors than actual outlets.
                let mut prev = [0; WIDTH];
                let mut line = c.map_row(row, 0, table);
                for z in 0..WIDTH {
                    let next = if z + 1 < WIDTH {
                        c.map_row(row, z + 1, table)
                    } else {
                        [0; WIDTH]
                    };
                    if line.iter().any(|&b| b >= WET) {
                        let below = if y > c.min_y() {
                            c.map_row(row - 1, z, table)
                        } else {
                            [0; WIDTH]
                        };
                        for (x, &fluid) in line.iter().enumerate() {
                            if fluid < WET {
                                continue;
                            }
                            let p = [x0 + x as i32, y, z0 + z as i32];
                            self.connect(p, fluid, add(p, [0, -1, 0]), below[x]);
                            if x > 0 {
                                self.connect(p, fluid, add(p, [-1, 0, 0]), line[x - 1]);
                            }
                            if x + 1 < WIDTH {
                                self.connect(p, fluid, add(p, [1, 0, 0]), line[x + 1]);
                            }
                            self.connect(p, fluid, add(p, [0, 0, -1]), prev[x]);
                            self.connect(p, fluid, add(p, [0, 0, 1]), next[x]);
                        }
                    }
                    prev = line;
                    line = next;
                }
            }
        }
    }

    // The final missing face can be a dry wall perpendicular to a cut.
    // Revisit affected generator mouths too, without disturbing the clocks
    // of settled columns whose existing supply is still present.
    fn needs_recheck(&self, p: Cell, d: Cell, flow: Fluid) -> bool {
        let w = self.world;
        // A second source can renew even a vertically supplied fall.
        let source = if flow.kind == FluidKind::Water {
            Block::Water
        } else {
            Block::Lava
        };
        if inlet(w, p, d) == source
            && SIDES
                .into_iter()
                .any(|s| s != d && inlet(w, p, s) == source)
        {
            return true;
        }
        let up = add(p, [0, 1, 0]);
        let changed_feed = if flow.is_falling() {
            w.edited_block(up).is_some()
        } else {
            SIDES
                .into_iter()
                .any(|s| w.edited_block(add(p, s)).is_some())
        };
        if w.edited_block(p).is_none() && !changed_feed {
            return false;
        }
        let above = neighbor(w, up).downward_fluid();
        if flow.is_falling() || above.is_kind(flow.kind) {
            return flow.is_falling() != above.is_kind(flow.kind);
        }
        let mut best = 8;
        for side in SIDES {
            if let Some(other) = inlet(w, p, side).fluid()
                && other.kind == flow.kind
            {
                best = best.min(other.level() % 8);
            }
        }
        best + lateral_cost(w.generator(), flow.kind == FluidKind::Water) != flow.level()
    }

    // Check both directions when the second side arrives. In particular a
    // completely dry newly loaded column can receive a waterfall.
    fn seam(&mut self, a: &Column, b: &Column, x0: i32, z0: i32, d: Cell) {
        let table = &*CELLS;
        for section in a.liquid_sections() {
            for row in section * WIDTH..(section + 1) * WIDTH {
                let y = a.min_y() + row as i32;
                for i in 0..W {
                    let edge = |v| match v {
                        -1 => 0,
                        1 => W - 1,
                        _ => i,
                    };
                    let (x, z) = (edge(d[0]), edge(d[2]));
                    let source = a.get_signed(x as usize, y, z as usize);
                    let fluid = table[source as usize];
                    if fluid < WET {
                        continue;
                    }
                    let target = b.get_signed(edge(-d[0]) as usize, y, edge(-d[2]) as usize);
                    let p = [x0 + x, y, z0 + z];
                    let mouth = add(p, d);
                    // A previously absent wet face can cool lava as soon as
                    // the seam is known, even when it cannot release water.
                    if fluid == HOT && table[target as usize] == WET {
                        self.lava.schedule(self.tick, p);
                    }
                    self.connect(p, fluid, mouth, table[target as usize]);
                    if matches!(source.launch_id(), 8 | 10)
                        && let Some(flow) = source.fluid()
                        && self.needs_recheck(p, d, flow)
                    {
                        self.schedule(p, fluid == WET);
                    }
                    if matches!(target.launch_id(), 8 | 10)
                        && let Some(mouth_flow) = target.fluid()
                        && !mouth_flow.is_falling()
                        && source.fluid().is_some_and(|f| {
                            f.kind == mouth_flow.kind && f.level() % 8 < mouth_flow.level()
                        })
                    {
                        self.reopen(mouth, mouth_flow);
                    }
                }
            }
        }
    }
}

// On a reload an active edge can be behind unrelated installations.
// Reserve at most one claim per liquid for the next scheduled wave.
fn scheduled_seam(
    world: &mut World,
    center: ChunkPos,
    tick: u64,
    queue: &mut Updates,
    water: bool,
) -> Option<ChunkPos> {
    let end = tick.saturating_add(period(world.generator(), water));
    let next = (tick, [i32::MIN; 3])..=(end, [i32::MAX; 3]);
    let near =
        |q: ChunkPos| center.x.abs_diff(q.x).max(center.z.abs_diff(q.z)) <= u32::from(RADIUS);
    // Bound the lookahead even when thousands of cells share a deadline.
    for &(_, [x, _, z]) in queue.live().due.range(next).take(16) {
        let at = ChunkPos::at(x, z);
        if !near(at) {
            continue;
        }
        for [dx, _, dz] in SIDES {
            let side = ChunkPos::at(x.saturating_add(dx), z.saturating_add(dz));
            if side != at
                && near(side)
                && let Some(pos) = world
                    .take_fresh_column(at, 0)
                    .or_else(|| world.take_fresh_column(side, 0))
            {
                return Some(pos);
            }
        }
    }
    None
}

impl Environment {
    pub(in crate::environment) fn activate_liquids(
        &mut self,
        world: &mut World,
        tick: u64,
        players: &[Point],
    ) {
        // Bound work even when many chunks arrive in one frame. Rotate the
        // starting player so one explorer can't starve the others.
        let mut remaining = COLUMNS_PER_TICK;
        for i in 0..players.len() {
            let [x, _, z] = players[(tick as usize).wrapping_add(i) % players.len()];
            let center = ChunkPos::at(x.floor() as i32, z.floor() as i32);
            for claim in 0..COLUMNS_PER_TICK {
                let urgent = match claim {
                    1 => scheduled_seam(world, center, tick, &mut self.water, true),
                    2 => scheduled_seam(world, center, tick, &mut self.lava, false),
                    _ => None,
                };
                let Some(pos) = urgent.or_else(|| world.take_fresh_column(center, RADIUS)) else {
                    break;
                };
                let (x, z) = (pos.x * W, pos.z * W);
                let c = world.loaded(pos).expect("claimed resident column");
                let mut outlets = Outlets {
                    world,
                    water: &mut self.water,
                    lava: &mut self.lava,
                    tick,
                    revisited: BTreeSet::new(),
                };
                outlets.interior(c, x, z);
                for d in SIDES {
                    let (nx, nz) = (x + d[0] * W, z + d[2] * W);
                    if let Some(side) = world.loaded(ChunkPos::at(nx, nz)) {
                        outlets.seam(c, side, x, z, d);
                        outlets.seam(side, c, nx, nz, d.map(|v| -v));
                    }
                }
                remaining -= 1;
                if remaining == 0 {
                    return;
                }
            }
        }
    }
}
