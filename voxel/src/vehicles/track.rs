//! Resolve the track from the visible neighborhood every time. A ramp is the
//! lower rail, with a low edge at its floor and a high edge one block above it.
//! Block edits, chunk patches and old worlds thus need no new saved states.
use super::{Block, CARDINAL, Cell, RailBend, rail};
use crate::shape::supports_trail;

#[derive(Clone, Copy)]
pub struct RailPath {
    // Height of the adjacent rail's floor relative to ours, E W S N.
    pub(super) links: [Option<i32>; 4],
    pub bend: Option<RailBend>,
    remembered_x: bool,
}

fn exits([x, y, z]: Cell, b: Block, read: &mut impl FnMut(Cell) -> Block) -> [Option<i32>; 4] {
    let mut links = CARDINAL.map(|[dx, dz]| {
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
    });
    if b.launch_id() == 211 {
        // A single link overrides the stored axis. Ambiguous layouts and
        // isolated rails remember the builder's choice. A straight pair of
        // neighbors always remains a possible route.
        let x = links[..2].iter().any(Option::is_some);
        let z = links[2..].iter().any(Option::is_some);
        if x && z {
            if b.activator_along_x() {
                links[2..].fill(None);
            } else {
                links[..2].fill(None);
            }
        }
    }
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

impl RailPath {
    /// Seed a new activator with the player's axis, then let the actual
    /// supported exits select a straight route or a ramp.
    pub fn place_activator(w: &mut super::World, p: Cell, look: [f32; 3]) -> Block {
        let hint = Block::activator(look[0].abs() > look[2].abs(), None, false, false);
        Self::activator_shape(w, p, hint, false)
    }

    pub(crate) fn activator_shape(
        w: &mut super::World,
        p: Cell,
        block: Block,
        powered: bool,
    ) -> Block {
        let path = Self::at(p, block, |[x, y, z]| w.get(x, y, z));
        Block::activator(path.along_x(), path.rise(), powered, block.is_waterlogged())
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

    pub fn at([x, y, z]: Cell, b: Block, mut read: impl FnMut(Cell) -> Block) -> Self {
        let mut links = exits([x, y, z], b, &mut read);
        // Reject a side entry into another ramp or the unconnected face of
        // a straight-only track. No recursion or placement-order dependency.
        for (i, edge) in links.iter_mut().enumerate() {
            if let Some(dy) = *edge {
                let [dx, dz] = CARDINAL[i];
                let q = [x + dx, y + dy, z + dz];
                if exits(q, read(q), &mut read)[i ^ 1] != Some(-dy) {
                    *edge = None;
                }
            }
        }
        let bend = if b.launch_id() == 66 && !links.contains(&Some(1)) {
            RailBend::from_neighbors(links.map(|l| l.is_some()))
        } else {
            None
        };
        Self {
            links,
            bend,
            remembered_x: b.activator_along_x(),
        }
    }

    pub fn along_x(self) -> bool {
        (self.remembered_x || self.links[0].is_some() || self.links[1].is_some())
            && self.links[2..].iter().all(Option::is_none)
    }

    pub fn rise(self) -> Option<[i32; 2]> {
        self.links
            .iter()
            .position(|&d| d == Some(1))
            .map(|i| CARDINAL[i])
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
