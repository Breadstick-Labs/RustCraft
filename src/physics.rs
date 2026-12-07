//! Column runs are rigid only where vertical material bonds exist. Shortest support
//! paths carry their loads to bedrock. Unrooted runs move as connected bodies.
use super::*;

const N: usize = W * H;
const LEFT: u8 = 1;
const RIGHT: u8 = 2;
const UP: u8 = 4;
const DOWN: u8 = 8;
const HOT: u8 = 240;
const MELT: u8 = 65;
const FREEZE: u8 = 12;
const DAWN_HEAT: u8 = 28;

// Surface air warms after sunrise and reaches its minimum just before dawn.
// All temperatures use the sandbox heat scale, including nearby lava.
fn air_heat(tick: u32) -> i32 {
    const CURVE: [(u32, i32); 9] = [
        (0, DAWN_HEAT as i32),
        (450, 48),
        (900, 83),
        (1200, 110),
        (1800, 40),
        (2550, 20),
        (3200, 3),
        (3420, 5),
        (DAY_TICKS, DAWN_HEAT as i32),
    ];
    let now = tick % DAY_TICKS;
    let end = CURVE.partition_point(|&(time, _)| time <= now);
    let (a, start) = CURVE[end - 1];
    let (b, finish) = CURVE[end];
    start + (finish - start) * (now - a) as i32 / (b - a) as i32
}
const WATER_DENSITY: i64 = 10;

#[derive(Clone, Copy)]
struct Material {
    density: i64,
    compression: i64,
    shear: i64,
}

fn material(kind: u8) -> Material {
    let (density, compression, shear) = match kind {
        ROCK => (24, 26000, 1100),
        BASALT => (28, 34000, 1450),
        CLAY => (16, 3200, 190),
        GLASS => (22, 2100, 110),
        ICE => (7, 140, 32),
        SAND => (16, i64::MAX, 0),
        GRAVEL => (20, i64::MAX, 0),
        _ => (0, 0, 0),
    };
    Material {
        density,
        compression,
        shear,
    }
}
pub(super) fn solid(k: u8) -> bool {
    matches!(k, ROCK | BASALT | CLAY | ICE | GLASS)
}
fn grain(k: u8) -> bool {
    matches!(k, SAND | GRAVEL)
}
pub(super) fn neighbors(i: usize) -> [(Option<usize>, u8, u8); 4] {
    [
        ((!i.is_multiple_of(W)).then(|| i - 1), LEFT, RIGHT),
        ((i % W + 1 < W).then_some(i + 1), RIGHT, LEFT),
        ((i >= W).then(|| i - W), UP, DOWN),
        ((i + W < N).then_some(i + W), DOWN, UP),
    ]
}

impl World {
    pub(super) fn initialize_physics(&mut self) {
        for i in 0..N {
            self.heat[i] = if self.cells[i] == LAVA {
                HOT
            } else {
                DAWN_HEAT
            };
            self.bonds[i] = 0;
            if solid(self.cells[i]) {
                for (j, bit, _) in neighbors(i) {
                    if j.is_some_and(|j| solid(self.cells[j])) {
                        self.bonds[i] |= bit;
                    }
                }
            }
        }
    }

    fn detach(&mut self, i: usize) {
        for (j, _, opposite) in neighbors(i) {
            if let Some(j) = j {
                self.bonds[j] &= !opposite;
            }
        }
        self.bonds[i] = 0;
    }

    pub(super) fn replace_material(&mut self, i: usize, k: u8) {
        if self.cells[i] == k {
            return;
        }
        self.detach(i);
        self.cells[i] = k;
        self.erosion[i] = 0;
        if k == LAVA {
            self.heat[i] = HOT;
        }
        if matches!(k, ICE | EMPTY) {
            self.heat[i] = 0;
        }
        if solid(k) {
            for (j, bit, opp) in neighbors(i) {
                if let Some(j) = j
                    && solid(self.cells[j])
                {
                    self.bonds[i] |= bit;
                    self.bonds[j] |= opp;
                }
            }
        }
    }

    pub(super) fn swap_parcels(&mut self, i: usize, j: usize) {
        self.cells.swap(i, j);
        self.heat.swap(i, j);
        self.erosion.swap(i, j);
        self.bonds.swap(i, j);
    }

    pub(super) fn diffuse_heat(&mut self) {
        let old = &self.heat;
        let mut next = vec![0; N];
        let air = air_heat(self.tick);
        let mut sky_open = [true; W];
        let mut freezing = Vec::new();
        let mut melting = Vec::new();
        for y in 0..H {
            for (x, open) in sky_open.iter_mut().enumerate() {
                let i = y * W + x;
                let kind = self.cells[i];
                let exposed = *open && !matches!(kind, EMPTY | STEAM);
                if exposed {
                    *open = false;
                }
                if kind == LAVA {
                    next[i] = HOT;
                    continue;
                }
                let center = old[i] as u16;
                let left = old[if x > 0 { i - 1 } else { i }] as u16;
                let right = old[if x + 1 < W { i + 1 } else { i }] as u16;
                let up = old[if y > 0 { i - W } else { i }] as u16;
                let down = old[if y + 1 < H { i + W } else { i }] as u16;
                next[i] = ((center * 4 + left + right + up + down + 2) / 8) as u8;
                if exposed {
                    // Higher elevations stay cooler than the basin floor.
                    let target = (air - (72 - y as i32).max(0) / 2).max(0);
                    let temperature = i32::from(next[i]);
                    next[i] = (temperature + (target - temperature) / 5) as u8;
                }
                if kind == WATER
                    && air <= 10
                    && next[i] <= FREEZE
                    && (self.tick % DAY_TICKS + x as u32 * 59).is_multiple_of(193)
                    && (y == 0 || matches!(self.cells[i - W], EMPTY | STEAM))
                    && y + 1 < H
                    && self.cells[i + W] == WATER
                    && ((x > 0 && matches!(self.cells[i - 1], WATER | ICE))
                        || (x + 1 < W && matches!(self.cells[i + 1], WATER | ICE)))
                {
                    freezing.push(i);
                }
                if kind == ICE && next[i] >= MELT {
                    melting.push(i);
                }
            }
        }
        self.heat = next;
        for i in freezing {
            self.replace_material(i, ICE);
            self.heat[i] = FREEZE + 8; // Heat released by solidification.
        }
        for i in melting {
            self.replace_material(i, WATER);
            self.heat[i] -= MELT;
        }
    }

    pub(super) fn resolve_structure(&mut self) {
        let mut water = water_levels(&self.cells);
        let mut graph = Structure::build(self, &water);
        if graph.break_overloads(self) {
            graph = Structure::build(self, &water);
        }
        graph.move_free_bodies(self, &mut water);
    }
}

// Each connected pool supplies a free surface. Use a horizontal water surface
// where possible so a thin incoming stream does not pressurize the whole lake.
struct Pool {
    level: usize,
    outlets: std::collections::BinaryHeap<usize>,
}
struct Water {
    ids: Vec<usize>,
    pools: Vec<Pool>,
}
impl Water {
    fn level(&self, i: usize) -> usize {
        self.pools.get(self.ids[i]).map_or(H, |p| p.level)
    }
    fn redistribute(&mut self, w: &mut World, leading: usize, trailing: usize) {
        if w.cells[trailing] != WATER {
            return;
        }
        let Some(pool) = self.pools.get_mut(self.ids[leading]) else {
            return;
        };
        if trailing / W >= pool.level {
            return;
        }
        while let Some(outlet) = pool.outlets.pop() {
            if w.cells[outlet] != EMPTY || w.cells[outlet + W] != WATER {
                continue;
            }
            if outlet / W <= trailing / W {
                return;
            }
            w.swap_parcels(outlet, trailing);
            if outlet >= W && w.cells[outlet - W] == EMPTY {
                pool.outlets.push(outlet - W);
            }
            break;
        }
    }
}
fn water_levels(cells: &[u8]) -> Water {
    let mut levels = vec![usize::MAX; N];
    let mut pools = Vec::new();
    let mut pool = Vec::new();
    for start in 0..N {
        if cells[start] != WATER || levels[start] != usize::MAX {
            continue;
        }
        pool.clear();
        pool.push(start);
        levels[start] = pools.len();
        let mut cursor = 0;
        let mut level = H;
        let mut outlets = std::collections::BinaryHeap::new();
        while cursor < pool.len() {
            let i = pool[cursor];
            cursor += 1;
            if i >= W && cells[i - W] == EMPTY {
                outlets.push(i - W);
            }
            if i % W + 1 < W && cells[i + 1] == WATER {
                level = level.min(i / W);
            }
            for (j, _, _) in neighbors(i) {
                if let Some(j) = j
                    && cells[j] == WATER
                    && levels[j] == usize::MAX
                {
                    levels[j] = pools.len();
                    pool.push(j);
                }
            }
        }
        if level == H {
            level = start / W;
        }
        pools.push(Pool { level, outlets });
    }
    Water { ids: levels, pools }
}

struct Run {
    x: usize,
    top: usize,
    bottom: usize,
    kind: u8,
    mass: i64,
    lift: i64,
    raised_lift: i64,
    edges: Vec<usize>,
    depth: usize,
}
impl Run {
    fn base(&self) -> usize {
        self.bottom * W + self.x
    }
}

#[derive(Clone, Copy)]
struct Joint {
    // a is on the left or above b. Horizontal joints always have intact bonds.
    a: usize,
    b: usize,
    start: usize,
    end: usize,
    horizontal: bool,
    bonded: bool,
    capacity: i64,
}
impl Joint {
    fn other(self, id: usize) -> usize {
        if id == self.a { self.b } else { self.a }
    }
    fn supports(self, from: usize) -> bool {
        self.bonded || from == self.b
    }
    fn cost(self, from: usize) -> usize {
        if !self.horizontal && from == self.b {
            return 1;
        }
        let resistance = 1 + 8000 / (self.capacity.max(1) as usize);
        if self.horizontal {
            4 + resistance
        } else {
            16 + resistance
        }
    }
    fn sever(self, w: &mut World) {
        if self.horizontal {
            for i in (self.start..=self.end).step_by(W) {
                w.bonds[i] &= !RIGHT;
                w.bonds[i + 1] &= !LEFT;
            }
        } else {
            w.bonds[self.start] &= !DOWN;
            w.bonds[self.start + W] &= !UP;
        }
    }
}

struct Structure {
    runs: Vec<Run>,
    joints: Vec<Joint>,
    rooted: Vec<usize>,
}
impl Structure {
    fn connect(&mut self, joint: Joint) {
        let id = self.joints.len();
        self.runs[joint.a].edges.push(id);
        self.runs[joint.b].edges.push(id);
        self.joints.push(joint);
    }

    fn build(w: &World, water: &Water) -> Self {
        let mut g = Self {
            runs: Vec::new(),
            joints: Vec::new(),
            rooted: Vec::new(),
        };
        let mut prev = 0..0;
        for x in 0..W {
            let start = g.runs.len();
            let mut y = 0;
            while y < H {
                let top = y;
                let kind = w.cells[y * W + x];
                y += 1;
                if !solid(kind) && !grain(kind) {
                    continue;
                }
                while y < H
                    && w.cells[y * W + x] == kind
                    && (grain(kind) || w.bonds[y * W + x] & UP != 0)
                {
                    y += 1;
                }
                let bottom = y - 1;
                let len = (y - top) as i64;
                let mut level = H;
                // Water across a lower face or along the side of a stacked run
                // supplies lift up to the run's own displaced volume.
                for (j, _, _) in neighbors(bottom * W + x) {
                    if let Some(j) = j
                        && j / W >= bottom
                    {
                        level = level.min(water.level(j));
                    }
                }
                let lift = |bottom_edge: usize| {
                    WATER_DENSITY * len.min(bottom_edge.saturating_sub(level) as i64)
                };
                let id = g.runs.len();
                g.runs.push(Run {
                    x,
                    top,
                    bottom,
                    kind,
                    mass: material(kind).density * len,
                    lift: lift(y),
                    raised_lift: lift(bottom),
                    edges: Vec::new(),
                    depth: usize::MAX,
                });
                if y == H {
                    g.runs[id].depth = 0;
                    g.rooted.push(id);
                }
                if id > start && g.runs[id - 1].bottom + 1 == top {
                    let i = (top - 1) * W + x;
                    let strength = material(g.runs[id - 1].kind)
                        .shear
                        .min(material(kind).shear);
                    g.connect(Joint {
                        a: id - 1,
                        b: id,
                        start: i,
                        end: i,
                        horizontal: false,
                        bonded: w.bonds[i] & DOWN != 0 && strength > 0,
                        capacity: strength,
                    });
                }
            }
            let end = g.runs.len();
            let (mut a, mut b) = (prev.start, start);
            while a < prev.end && b < end {
                let (lo, hi) = (
                    g.runs[a].top.max(g.runs[b].top),
                    g.runs[a].bottom.min(g.runs[b].bottom),
                );
                if lo <= hi && solid(g.runs[a].kind) && solid(g.runs[b].kind) {
                    let first = lo * W + x - 1;
                    let last = hi * W + x - 1;
                    let count = (first..=last)
                        .step_by(W)
                        .filter(|&i| w.bonds[i] & RIGHT != 0)
                        .count();
                    if count > 0 {
                        let strength = material(g.runs[a].kind)
                            .shear
                            .min(material(g.runs[b].kind).shear);
                        g.connect(Joint {
                            a,
                            b,
                            start: first,
                            end: last,
                            horizontal: true,
                            bonded: true,
                            capacity: count as i64 * strength,
                        });
                    }
                }
                let ay = g.runs[a].bottom;
                let by = g.runs[b].bottom;
                if ay <= by {
                    a += 1;
                }
                if by <= ay {
                    b += 1;
                }
            }
            prev = start..end;
        }
        // Prefer compression and broad, strong joints. A veneer of ice must
        // not become the preferred load path around a massive rock arch.
        use std::cmp::Reverse;
        let mut frontier = std::collections::BinaryHeap::new();
        for id in g.rooted.drain(..) {
            frontier.push(Reverse((0, id)));
        }
        while let Some(Reverse((depth, id))) = frontier.pop() {
            if depth != g.runs[id].depth {
                continue;
            }
            g.rooted.push(id);
            for n in 0..g.runs[id].edges.len() {
                let e = g.joints[g.runs[id].edges[n]];
                let j = e.other(id);
                let candidate = depth + e.cost(id);
                if e.supports(id) && candidate < g.runs[j].depth {
                    g.runs[j].depth = candidate;
                    frontier.push(Reverse((candidate, j)));
                }
            }
        }
        g.release_buoyant_contacts(w, water);
        g
    }

    // A resting contact transmits compression only. When cargo is removed
    // from a sunken raft, water pressure can lift it off the lake bed.
    fn release_buoyant_contacts(&mut self, w: &World, water: &Water) {
        let mut checked = vec![false; self.runs.len()];
        let mut visited = vec![usize::MAX; self.runs.len()];
        let mut assembly = Vec::new();
        let mut released = false;
        for seed in 0..self.runs.len() {
            let r = &self.runs[seed];
            if checked[seed] || r.kind != ICE || r.depth == usize::MAX || r.lift <= r.mass {
                continue;
            }
            assembly.clear();
            assembly.push(seed);
            checked[seed] = true;
            visited[seed] = seed;
            let mut q = 0;
            let mut mass = 0;
            let mut surface = H;
            while q < assembly.len() {
                let id = assembly[q];
                q += 1;
                let r = &self.runs[id];
                mass += r.mass;
                if r.kind == ICE {
                    for (j, _, _) in neighbors(r.base()) {
                        if let Some(j) = j {
                            surface = surface.min(water.level(j));
                        }
                    }
                }
                for &edge in &r.edges {
                    let joint = self.joints[edge];
                    let j = joint.other(id);
                    if visited[j] != seed && joint.supports(id) {
                        visited[j] = seed;
                        checked[j] = true;
                        assembly.push(j);
                    }
                }
            }
            let supported_lift = |r: &Run, raise: usize| {
                let base = r.base();
                let on_bed = base + W >= N || solid(w.cells[base + W]) || grain(w.cells[base + W]);
                if r.kind == ICE && on_bed {
                    let wet = (r.bottom + 1 - raise)
                        .saturating_sub(surface)
                        .min(r.bottom + 1 - r.top);
                    wet as i64 * WATER_DENSITY
                } else if raise == 1 {
                    r.raised_lift
                } else {
                    r.lift
                }
            };
            if assembly
                .iter()
                .map(|&id| supported_lift(&self.runs[id], 1))
                .sum::<i64>()
                < mass
            {
                continue;
            }
            for &id in &assembly {
                let r = &mut self.runs[id];
                r.lift = supported_lift(r, 0);
                r.raised_lift = supported_lift(r, 1);
                r.depth = usize::MAX;
            }
            released = true;
        }
        if released {
            self.rooted.retain(|&id| self.runs[id].depth != usize::MAX);
        }
    }

    fn break_overloads(&self, w: &mut World) -> bool {
        let mut loads: Vec<_> = self.runs.iter().map(|r| r.mass - r.lift).collect();
        let mut changed = false;
        for &id in self.rooted.iter().rev() {
            let r = &self.runs[id];
            let force = loads[id].max(0);
            let below = r.base() + W;
            if force > material(r.kind).compression
                && (below >= N || solid(w.cells[below]) || grain(w.cells[below]))
            {
                // A crushed foot must have lateral clearance to extrude.
                for (j, _, _) in neighbors(r.base()).into_iter().take(2) {
                    if let Some(j) = j
                        && matches!(w.cells[j], EMPTY | WATER | STEAM)
                    {
                        w.detach(r.base());
                        w.swap_parcels(r.base(), j);
                        changed = true;
                        break;
                    }
                }
            }
            let parents = r.edges.iter().map(|&e| self.joints[e]).filter(|e| {
                let p = e.other(id);
                self.runs[p].depth.checked_add(e.cost(p)) == Some(r.depth) && e.supports(p)
            });
            let count = parents.clone().count() as i64;
            for (n, e) in parents.enumerate() {
                let share = force / count + i64::from((n as i64) < force % count);
                if (e.horizontal || id == e.b) && share > e.capacity {
                    e.sever(w);
                    changed = true;
                } else {
                    loads[e.other(id)] += share;
                }
            }
        }
        changed
    }

    fn move_free_bodies(&self, w: &mut World, water: &mut Water) {
        let mut seen = vec![false; self.runs.len()];
        let mut body = Vec::new();
        for start in 0..self.runs.len() {
            if self.runs[start].depth != usize::MAX || seen[start] {
                continue;
            }
            body.clear();
            body.push(start);
            seen[start] = true;
            let mut q = 0;
            while q < body.len() {
                let id = body[q];
                q += 1;
                for &edge in &self.runs[id].edges {
                    let j = self.joints[edge].other(id);
                    if !seen[j] && self.runs[j].depth == usize::MAX {
                        seen[j] = true;
                        body.push(j);
                    }
                }
            }
            if body.iter().all(|&i| grain(self.runs[i].kind)) {
                continue;
            }
            self.move_body(w, &mut body, water);
        }
    }

    fn move_body(&self, w: &mut World, body: &mut [usize], water: &mut Water) {
        let mut mass = 0;
        let mut lift = 0;
        let mut raised_lift = 0;
        let mut min_x = W;
        let mut max_x = 0;
        for &id in body.iter() {
            let r = &self.runs[id];
            mass += r.mass;
            lift += r.lift;
            raised_lift += r.raised_lift;
            min_x = min_x.min(r.x);
            max_x = max_x.max(r.x);
        }
        // Remove uniform acceleration. Remaining force must be transmitted
        // across the raft's cross-section and can tear an unevenly loaded seam.
        if lift > 0 && max_x > min_x {
            let mut imbalance = vec![0i64; max_x - min_x + 1];
            let mut strength = vec![0i64; imbalance.len()];
            for &id in body.iter() {
                let r = &self.runs[id];
                imbalance[r.x - min_x] += r.mass * lift - r.lift * mass;
                for &edge in &r.edges {
                    let e = self.joints[edge];
                    if e.horizontal && e.a == id {
                        strength[r.x - min_x] += e.capacity;
                    }
                }
            }
            let mut shear = 0;
            for x in min_x..max_x {
                shear += imbalance[x - min_x];
                if strength[x - min_x] > 0 && shear.abs() > strength[x - min_x] * mass {
                    for &id in body.iter().filter(|&&id| self.runs[id].x == x) {
                        for &edge in &self.runs[id].edges {
                            let e = self.joints[edge];
                            if e.horizontal && e.a == id {
                                e.sever(w);
                            }
                        }
                    }
                    return;
                }
            }
        }
        let down = mass > lift;
        if !down && (raised_lift < mass || lift == 0) {
            return;
        }
        // Consecutive runs in the same column form one moving interval,
        // including loose cargo. Test every leading face before changing cells.
        body.sort_unstable();
        let mut spans: Vec<(usize, usize)> = Vec::new();
        for &id in body.iter() {
            let r = &self.runs[id];
            let first = r.top * W + r.x;
            if let Some(last) = spans.last_mut()
                && last.1 + W == first
            {
                last.1 = r.base();
                continue;
            }
            spans.push((first, r.base()));
        }
        for &(top, bottom) in &spans {
            let dest = if down {
                bottom.checked_add(W).filter(|&j| j < N)
            } else {
                top.checked_sub(W)
            };
            if !dest.is_some_and(|i| matches!(w.cells[i], EMPTY | WATER | LAVA | STEAM)) {
                return;
            }
        }
        for (top, bottom) in spans {
            let column = (top..bottom + 1).step_by(W);
            if down {
                for i in column.rev() {
                    w.swap_parcels(i, i + W);
                }
                water.redistribute(w, bottom + W, top);
            } else {
                for i in column {
                    w.swap_parcels(i, i - W);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn blank() -> World {
        let mut w = World::island();
        w.cells.fill(EMPTY);
        w.initialize_physics();
        w
    }
    fn rect(w: &mut World, x: usize, y: usize, width: usize, height: usize, k: u8) {
        for row in y..y + height {
            for col in x..x + width {
                w.replace_material(row * W + col, k);
            }
        }
    }
    fn count(w: &World, k: u8) -> usize {
        w.cells.iter().filter(|&&c| c == k).count()
    }
    fn iceberg() -> World {
        let mut w = blank();
        rect(&mut w, 0, 160, W, H - 160, WATER);
        rect(&mut w, 210, 150, 40, 10, ICE);
        w
    }
    fn top_y(w: &World, k: u8) -> usize {
        w.cells.iter().position(|&c| c == k).unwrap() / W
    }

    #[test]
    fn each_structural_material_falls_as_a_shape_even_at_a_side_wall() {
        let mut w = blank();
        for (i, k) in [ROCK, CLAY, BASALT, GLASS, ICE].into_iter().enumerate() {
            rect(&mut w, i * 10, 25, 5, 3, k);
        }
        w.resolve_structure();
        for (i, k) in [ROCK, CLAY, BASALT, GLASS, ICE].into_iter().enumerate() {
            assert_eq!(w.cells[25 * W + i * 10], EMPTY);
            for y in 26..29 {
                for x in i * 10..i * 10 + 5 {
                    assert_eq!(w.cells[y * W + x], k);
                }
            }
        }
    }

    #[test]
    fn pillars_and_overhangs_have_finite_capacity() {
        let mut w = blank();
        rect(&mut w, 51, 245, 3, 11, ROCK);
        rect(&mut w, 51, 244, 18, 1, ROCK);
        let stable = w.cells.clone();
        w.resolve_structure();
        assert_eq!(w.cells, stable);
        rect(&mut w, 51, 245, 3, 1, EMPTY);
        w.resolve_structure();
        assert_eq!(w.cells[245 * W + 68], ROCK);
        // One thin glass joint cannot carry a long unsupported span.
        rect(&mut w, 260, 230, 3, H - 230, ROCK);
        rect(&mut w, 263, 230, 30, 1, GLASS);
        w.resolve_structure();
        assert_eq!(w.cells[231 * W + 292], GLASS);
        // An ice foot extrudes under a heavy rock column, but two feet share the load.
        for (x, width) in [(100, 1), (160, 2)] {
            rect(&mut w, x, H - 1, width, 1, ICE);
            rect(&mut w, x, H - 5, 2, 4, ROCK);
        }
        w.resolve_structure();
        assert_ne!(w.cells[(H - 1) * W + 100], ICE);
        assert_eq!(w.cells[(H - 1) * W + 160], ICE);
    }

    #[test]
    fn cold_raft_settles_deeper_under_cargo_and_conserves_water() {
        let mut w = iceberg();
        let water = count(&w, WATER);
        for _ in 0..14 {
            w.resolve_structure();
        }
        let height = top_y(&w, ICE);
        assert!((155..160).contains(&height), "raft top {height}");
        rect(&mut w, 210, height - 1, 40, 1, GRAVEL);
        for _ in 0..10 {
            w.resolve_structure();
        }
        assert!(top_y(&w, ICE) > height);
        assert_eq!(top_y(&w, GRAVEL) + 1, top_y(&w, ICE));
        assert_eq!(count(&w, WATER), water);
        assert_eq!(count(&w, ICE), 400);
    }

    #[test]
    fn unloading_a_sunken_raft_releases_the_bed_contact() {
        let mut w = blank();
        rect(&mut w, 0, 105, W, H - 105, WATER);
        rect(&mut w, 103, H - 5, 10, 5, ICE);
        rect(&mut w, 103, H - 9, 10, 4, GRAVEL);
        w.resolve_structure();
        assert_eq!(top_y(&w, ICE), H - 5);
        rect(&mut w, 103, H - 9, 10, 4, WATER);
        w.resolve_structure();
        assert_eq!(top_y(&w, ICE), H - 6);
    }

    #[test]
    fn fully_submerged_ice_rises() {
        let mut w = blank();
        rect(&mut w, 0, 100, W, 156, WATER);
        rect(&mut w, 20, 145, 5, 5, ICE);
        w.resolve_structure();
        assert_eq!(top_y(&w, ICE), 144);
    }

    #[test]
    fn unevenly_loaded_ice_fractures_before_melting_and_replays() {
        let mut w = iceberg();
        // Already immersed, with deep water on both sides.
        rect(&mut w, 0, 150, 210, 10, WATER);
        rect(&mut w, 250, 150, W - 250, 10, WATER);
        rect(&mut w, 210, 137, 4, 13, GRAVEL);
        let before = w.bonds.clone();
        let mut cold = w.clone();
        cold.resolve_structure();
        assert_ne!(cold.bonds, before);
        assert_eq!(count(&cold, ICE), 400);
        let fractured = (210..249)
            .find(|&x| cold.bonds[155 * W + x] & RIGHT == 0)
            .unwrap();
        // Heat only the left edge. The distant overloaded seam must still break.
        for y in 150..160 {
            w.heat[y * W + 210] = HOT;
        }
        let mut lab = Lab::from_world(World::island());
        lab.world = w.clone();
        lab.frames = VecDeque::from([w]);
        lab.step();
        assert_eq!(lab.world.bonds[155 * W + fractured] & RIGHT, 0);
        assert!(count(&lab.world, ICE) < 400);
        for _ in 0..18 {
            lab.step();
        }
        let after = lab.world.clone();
        lab.seek(0);
        for _ in 0..19 {
            lab.step();
        }
        assert_eq!(lab.world, after);
    }

    #[test]
    fn warm_stone_continues_to_melt_ice_after_lava_is_covered() {
        let mut w = blank();
        rect(&mut w, 20, 100, 5, 5, LAVA);
        for _ in 0..25 {
            w.diffuse_heat();
        }
        rect(&mut w, 20, 100, 5, 5, ROCK);
        rect(&mut w, 25, 100, 1, 5, ICE);
        for _ in 0..12 {
            w.diffuse_heat();
        }
        assert!(count(&w, WATER) > 0);
    }

    #[test]
    fn nighttime_freeze_depends_on_exposure_and_local_heat() {
        let mut w = blank();
        // Three pools at the same height: exposed, sheltered, and warmed from below.
        for x in [60, 110, 160] {
            rect(&mut w, x, 95, 12, 3, WATER);
        }
        rect(&mut w, 105, 75, 22, 4, ROCK);
        rect(&mut w, 157, 98, 18, 1, ROCK);
        rect(&mut w, 157, 99, 18, 3, LAVA);
        rect(&mut w, 200, 55, 1, 1, WATER);
        let water = count(&w, WATER);
        for tick in 3040..3340 {
            w.tick = tick;
            w.diffuse_heat();
        }
        assert!((61..71).any(|x| w.cells[95 * W + x] == ICE));
        for x in (111..121).chain(161..171) {
            assert_eq!(w.cells[95 * W + x], WATER);
        }
        assert_eq!(w.cells[55 * W + 200], WATER);
        assert_eq!(count(&w, WATER) + count(&w, ICE), water);
        // Opening the roof exposes the sheltered pool to the same predawn air.
        rect(&mut w, 105, 75, 22, 4, EMPTY);
        for tick in 3040..3340 {
            w.tick = tick;
            w.diffuse_heat();
        }
        assert!((111..121).any(|x| w.cells[95 * W + x] == ICE));
        let frozen = count(&w, ICE);
        for tick in 1000..1350 {
            w.tick = tick;
            w.diffuse_heat();
        }
        assert!(count(&w, ICE) < frozen);
        assert_eq!(count(&w, WATER) + count(&w, ICE), water);
    }

    #[test]
    fn rewind_across_a_predawn_freeze_repeats_the_thermal_state() {
        let mut lab = Lab::from_world(World::island());
        lab.world = blank();
        rect(&mut lab.world, 100, H - 4, 24, 4, WATER);
        rect(&mut lab.world, 99, H - 5, 1, 5, ROCK);
        rect(&mut lab.world, 124, H - 5, 1, 5, ROCK);
        let start = 3150;
        lab.world.tick = start;
        lab.latest = start;
        lab.frames = VecDeque::from([lab.world.clone()]);
        for _ in 0..100 {
            lab.step();
        }
        assert!(lab.world.cells.contains(&ICE));
        let after = lab.world.clone();
        lab.seek(start);
        assert!(!lab.world.cells.contains(&ICE));
        for _ in 0..100 {
            lab.step();
        }
        assert!(lab.world == after);
    }

    #[test]
    fn original_chambers_hold_under_their_starting_load() {
        let mut w = World::island();
        let original = w.bonds.clone();
        for _ in 0..8 {
            w.resolve_structure();
        }
        assert_eq!(
            original
                .iter()
                .zip(&w.bonds)
                .filter(|(a, b)| a != b)
                .count(),
            0
        );
    }
}
