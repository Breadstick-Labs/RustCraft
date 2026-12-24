//! A placement negotiates its two ends with adjacent rails. Reading a track
//! checks which ends still meet without changing the saved shape.
use super::{Block, CARDINAL, Cell, RailBend, World, rail};
use crate::{block::RailShape, machines::read, shape::supports_trail};

type Links = [Option<i32>; 4];

#[derive(Clone, Copy)]
pub struct RailPath {
    // Height of the adjacent rail's floor relative to ours, E W S N.
    pub(super) links: Links,
    pub bend: Option<RailBend>,
    shape: RailShape,
}

fn side([x, y, z]: Cell, i: usize, dy: i32) -> Cell {
    let [dx, dz] = CARDINAL[i];
    [x + dx, y + dy, z + dz]
}

impl RailShape {
    fn ports(self) -> [bool; 4] {
        use RailShape::*;
        let mut ports = [false; 4];
        let pair = match self {
            EastWest | UpWest | UpEast => [0, 1],
            NorthSouth | UpNorth | UpSouth => [2, 3],
            SouthEast => [0, 2],
            SouthWest => [1, 2],
            NorthEast => [0, 3],
            NorthWest => [1, 3],
        };
        for i in pair {
            ports[i] = true;
        }
        ports
    }

    fn high(self) -> Option<usize> {
        use RailShape::*;
        match self {
            UpEast => Some(0),
            UpWest => Some(1),
            UpSouth => Some(2),
            UpNorth => Some(3),
            _ => None,
        }
    }

    fn accepts(self, i: usize, dy: i32) -> bool {
        self.ports()[i] && (self.high() == Some(i)) == (dy == 1)
    }

    fn straight(x: bool) -> Self {
        if x { Self::EastWest } else { Self::NorthSouth }
    }

    fn choose(b: Block, links: Links, hint: Self, powered: bool) -> Self {
        use RailShape::*;
        let [e, w, s, n] = links.map(|v| v.is_some());
        let (x, z) = (e || w, s || n);
        if !x && !z {
            return hint;
        }
        // A junction favors south/east until powered. A real ramp
        // needs the opposite low end, never a corner on its high side.
        if x && z && b.launch_id() == 66 && !links.contains(&Some(1)) {
            return match (e && !(powered && w), s && !(powered && n)) {
                (true, true) => SouthEast,
                (true, false) => NorthEast,
                (false, true) => SouthWest,
                (false, false) => NorthWest,
            };
        }
        let along_x = if x && z && !links.contains(&Some(1)) {
            hint == EastWest
        } else if let Some(high) = [1, 0, 2, 3].into_iter().find(|&i| links[i] == Some(1)) {
            return [UpEast, UpWest, UpSouth, UpNorth][high];
        } else {
            x
        };
        Self::straight(along_x)
    }
}

fn neighbors([x, y, z]: Cell, b: Block, read: &mut impl FnMut(Cell) -> Block) -> Links {
    CARDINAL.map(|[dx, dz]| {
        let q = [x + dx, y, z + dz];
        let side = read(q);
        if rail(side) {
            return Some(0);
        }
        // Both floors must survive the same attachment test used for placement.
        let dy = if side.is_solid() { 1 } else { -1 };
        let next = read([q[0], y + dy, q[2]]);
        if !rail(next)
            || !supports_trail(read([x, y - 1, z]), b)
            || !supports_trail(read([q[0], y + dy - 1, q[2]]), next)
            || (dy > 0 && read([x, y + 1, z]).is_solid())
        {
            return None;
        }
        Some(dy)
    })
}

// Old saves and generated mine galleries have no shape field. Keep those
// readable without rewriting untouched chunks or depending on load order.
fn legacy(mut links: Links, b: Block) -> Links {
    // Only one high edge per ramp. Break ties west, east, south, north
    // so reloads and clients receiving edits in any order agree.
    let rise = [1, 0, 2, 3].into_iter().find(|&i| links[i] == Some(1));
    if let Some(up) = rise {
        for (i, edge) in links.iter_mut().enumerate() {
            if i != up && (i != (up ^ 1) || *edge == Some(1)) {
                *edge = None;
            }
        }
    } else if b.launch_id() != 66 && links[..2].iter().any(Option::is_some) {
        // A powered or detector rail stays straight and prefers east-west
        // when neighbors on both axes compete for a connection.
        links[2..].fill(None);
    }
    links
}

fn incoming(p: Cell, b: Block, read: &mut impl FnMut(Cell) -> Block) -> Links {
    let mut links = neighbors(p, b, read);
    for (i, link) in links.iter_mut().enumerate() {
        let Some(dy) = *link else { continue };
        let q = side(p, i, dy);
        let other = read(q);
        let accepts = if let Some(shape) = other.rail_shape() {
            shape.accepts(i ^ 1, -dy)
        } else {
            legacy(neighbors(q, other, read), other)[i ^ 1] == Some(-dy)
        };
        if !accepts {
            *link = None;
        }
    }
    links
}

fn junction(b: Block, links: Links) -> bool {
    b.launch_id() == 66
        && links.iter().flatten().count() == 3
        && links.iter().flatten().all(|dy| *dy == 0)
}

impl RailPath {
    /// The preview and final edit use the same route. A full neighbor that
    /// does not already face us cannot be stolen by a parallel line.
    pub fn place(w: &mut World, p: Cell, b: Block, look: [f32; 3]) -> Block {
        let mut links = neighbors(p, b, &mut |q| read(w, q));
        for (i, edge) in links.iter_mut().enumerate() {
            let Some(dy) = *edge else { continue };
            let q = side(p, i, dy);
            let other = read(w, q);
            let prior = Self::at(q, other, |r| read(w, r));
            if !prior.shape.ports()[i ^ 1] && prior.connected().iter().flatten().count() == 2 {
                *edge = None;
            }
        }
        let hint = RailShape::straight(look[0].abs() > look[2].abs());
        b.rail_pose(RailShape::choose(b, links, hint, false))
    }

    fn connected(self) -> Links {
        std::array::from_fn(|i| self.links[i].filter(|&dy| self.shape.accepts(i, dy)))
    }

    /// Only the selected ends get a chance to adjust. In particular the
    /// fourth side of a one-block-wide loop cannot cause a cascade.
    pub(crate) fn join(w: &mut World, p: Cell, b: Block) -> Vec<(Cell, Block)> {
        let mut changes = Vec::new();
        let Some(shape) = b.rail_shape() else {
            return changes;
        };
        for (i, edge) in neighbors(p, b, &mut |q| read(w, q)).into_iter().enumerate() {
            let Some(dy) = edge.filter(|&dy| shape.accepts(i, dy)) else {
                continue;
            };
            let q = side(p, i, dy);
            let other = read(w, q);
            let prior = Self::at(q, other, |r| read(w, r));
            let mut links = prior.connected();
            if links[i ^ 1].is_some() || links.iter().flatten().count() >= 2 {
                continue;
            }
            links[i ^ 1] = Some(-dy);
            let new = other.rail_pose(RailShape::choose(other, links, RailShape::EastWest, false));
            if new != other {
                changes.push((q, new));
            }
        }
        changes
    }

    pub(crate) fn switch(self, b: Block, powered: bool) -> Option<Block> {
        if !junction(b, self.links) {
            return None;
        }
        Some(b.rail_pose(RailShape::choose(b, self.links, self.shape, powered)))
    }

    /// Upgrade legacy track beside an edit while its original connections
    /// are still present. A broken end of a saved bend never straightens.
    pub fn prepare_edit(
        w: &mut World,
        p: Cell,
        old: Block,
        new: Block,
        mut changed: impl FnMut(Cell),
    ) -> Block {
        if old.launch_id() == new.launch_id() {
            // Filling a previously unshaped rail must not rotate it to
            // the default direction of the waterlogged block.
            if rail(new) && old.rail_shape().is_none() && new.is_waterlogged() {
                let path = Self::at(p, old, |r| read(w, r));
                return new.rail_pose(path.shape);
            }
            return new;
        }
        if rail(new) && new.rail_shape().is_none() {
            return new;
        }
        let mut upgrades = Vec::new();
        for i in 0..4 {
            for dy in -1..=1 {
                let q = side(p, i, dy);
                let b = read(w, q);
                if rail(b) && b.rail_shape().is_none() {
                    let path = Self::at(q, b, |r| read(w, r));
                    upgrades.push((q, b.rail_pose(path.shape)));
                }
            }
        }
        for (q @ [x, y, z], b) in upgrades {
            if w.set(x, y, z, b) {
                changed(q);
            }
        }
        new
    }

    /// Breaking just the upper rail leaves the grade intact. Removing
    /// its support flattens the foot even if the upper rail is gone.
    pub fn settle_ramps(w: &mut World, p: Cell, mut changed: impl FnMut(Cell)) {
        for i in 0..4 {
            let q @ [x, y, z] = side(p, i, 0);
            // All explicit slopes are saved edits. Avoid generating any
            // neighboring chunks when an unrelated block is broken.
            let Some(b) = w.edited_block(q) else { continue };
            if b.rail_shape().and_then(RailShape::high) == Some(i ^ 1)
                && w.set(x, y, z, b.rail_pose(RailShape::straight(i < 2)))
            {
                changed(q);
            }
        }
    }

    /// Rider controls add a small impulse toward walking input. A player
    /// on foot can transfer their full walking speed through contact.
    pub(super) fn propel(self, v: &mut super::Vehicle, mut push: [f32; 2]) {
        const RIDER_LIMIT: f32 = 1. / 20.;
        const RIDER_ACCELERATION: f32 = 0.012;
        for (axis, d) in push.iter_mut().enumerate() {
            if self.links[axis * 2..axis * 2 + 2]
                .iter()
                .all(Option::is_none)
            {
                *d = 0.;
            }
        }
        let speed = push[0].hypot(push[1]);
        if !speed.is_finite() || speed < 0.001 {
            return;
        }
        let rider = v.rider.is_some();
        let impulse = if rider {
            RIDER_ACCELERATION
        } else {
            speed.min(0.4)
        };
        if v.speed > 0. && push[0] * v.dir[0] + push[1] * v.dir[1] < -0.001 {
            v.speed = (v.speed - impulse).max(0.);
            return;
        }
        if v.speed == 0. {
            v.dir = push.map(|d| d / speed);
        }
        let target = if rider {
            (v.speed + impulse).min(RIDER_LIMIT)
        } else {
            impulse
        };
        // A nudge must never cap momentum from another source.
        v.speed = v.speed.max(target);
    }

    pub fn in_world(w: &mut super::World, p: Cell) -> Option<Self> {
        let b = w.get(p[0], p[1], p[2]);
        rail(b).then(|| Self::at(p, b, |[x, y, z]| w.get(x, y, z)))
    }

    // A tick can cross one edge, including a bend at the top of a ramp.
    // Sample the new position on the actual destination piece that tick.
    pub(super) fn align(self, w: &mut super::World, [x, y, z]: Cell, at: &mut super::Point) {
        let [nx, _, nz] = super::cell(*at);
        let (path, level) = if nx == x && nz == z {
            (self, y)
        } else {
            let Some([_, dy, _]) = self
                .edges()
                .find(|[dx, _, dz]| nx == x + dx && nz == z + dz)
            else {
                return;
            };
            let Some(next) = Self::in_world(w, [nx, y + dy, nz]) else {
                return;
            };
            (next, y + dy)
        };
        at[1] = level as f32 + 0.14 + path.height(at[0] - nx as f32, at[2] - nz as f32);
    }

    /// Geometry never needs to sample nearby chunks for a saved shape.
    /// Use at() for live connectivity, including redstone propagation.
    pub fn model(p: Cell, b: Block, read: impl FnMut(Cell) -> Block) -> Self {
        if let Some(shape) = b.rail_shape() {
            Self {
                links: [None; 4],
                bend: RailBend::from_neighbors(shape.ports()),
                shape,
            }
        } else {
            Self::at(p, b, read)
        }
    }

    pub fn at(p: Cell, b: Block, mut read: impl FnMut(Cell) -> Block) -> Self {
        let mut links = incoming(p, b, &mut read);
        let shape = if let Some(shape) = b.rail_shape() {
            // A T admits a third, loose arm. The cart chooses the proper
            // route at entry while the model shows the stored switch.
            if !junction(b, links) || shape.high().is_some() {
                for (i, edge) in links.iter_mut().enumerate() {
                    if edge.is_some_and(|dy| !shape.accepts(i, dy)) {
                        *edge = None;
                    } else if edge.is_none() && shape.accepts(i, 0) {
                        // A cart can approach the loose side of a switch
                        // even though its visible curve points away.
                        let q = side(p, i, 0);
                        let other = read(q);
                        if other.launch_id() == 66
                            && other.rail_shape().is_some_and(|s| s.high().is_none())
                            && junction(other, incoming(q, other, &mut read))
                        {
                            *edge = Some(0);
                        }
                    }
                }
            }
            shape
        } else {
            links = legacy(links, b);
            let hint = RailShape::straight(links[..2].iter().any(Option::is_some));
            if links.iter().flatten().count() > 2 {
                hint
            } else {
                RailShape::choose(b, links, hint, false)
            }
        };
        Self {
            links,
            bend: RailBend::from_neighbors(shape.ports()),
            shape,
        }
    }

    pub fn along_x(self) -> bool {
        let [east, west, _, _] = self.shape.ports();
        east && west
    }

    pub fn rise(self) -> Option<[i32; 2]> {
        self.shape.high().map(|i| CARDINAL[i])
    }

    pub fn height(self, x: f32, z: f32) -> f32 {
        match self.rise() {
            Some([dx, dz]) => 0.5 + (x - 0.5) * dx as f32 + (z - 0.5) * dz as f32,
            None => 0.,
        }
    }

    pub(crate) fn edges(self) -> impl Iterator<Item = Cell> {
        CARDINAL
            .into_iter()
            .zip(self.links)
            .filter_map(|([dx, dz], dy)| Some([dx, dy?, dz]))
    }
}
