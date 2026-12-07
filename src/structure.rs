//! Column runs are rigid only where vertical material bonds exist. Shortest support
//! paths carry their loads to bedrock. Unrooted runs move as connected bodies.
use crate::geology::{
    BASALT, CLAY, DOWN, EMPTY, GLASS, GRAVEL, ICE, LAVA, LEFT, RIGHT, ROCK, SAND, STEAM, UP, WATER,
    grain, neighbors, solid,
};
use crate::world::{CELL_COUNT, H, W, World};

mod water;
use water::{Water, water_levels};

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

impl World {
    pub(crate) fn resolve_structure(&mut self) {
        let mut water = water_levels(&self.cells);
        let mut graph = Structure::build(self, &water);
        if graph.break_overloads(self) {
            graph = Structure::build(self, &water);
        }
        graph.move_free_bodies(self, &mut water);
    }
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
                let on_bed =
                    base + W >= CELL_COUNT || solid(w.cells[base + W]) || grain(w.cells[base + W]);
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
                && (below >= CELL_COUNT || solid(w.cells[below]) || grain(w.cells[below]))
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
                bottom.checked_add(W).filter(|&j| j < CELL_COUNT)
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
