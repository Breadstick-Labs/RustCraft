//! Keep the boat on the visible waterline. Check the deck and rider
//! together so a safe launch cannot later slip under a low bridge.
use super::*;
use crate::player::{block_shape, standing_on};
use glam::{IVec3, Vec3};

const HALF_WIDTH: f32 = 0.43;
const SEAT: f32 = 0.45;

pub fn boat_position(w: &mut World, [x, y, z]: Cell) -> Point {
    waterline(w, [x as f32 + 0.5, y as f32, z as f32 + 0.5])
}

fn waterline(w: &mut World, p: Point) -> Point {
    [p[0], (w.water_surface(p) - 0.04).max(p[1] + 0.01), p[2]]
}

fn seat([x, y, z]: Point) -> Point {
    [x, y + SEAT, z]
}

pub(super) fn close(a: Point, b: Point) -> bool {
    (a[1] - b[1]).abs() < 1. && (a[0] - b[0]).hypot(a[2] - b[2]) < 2. * HALF_WIDTH
}

/// Check every touched column before uprooting anything. A pad behind
/// a wall or a blocked bridge must remain in place.
pub(super) fn room(w: &mut World, at: Point, moving: bool) -> Option<Vec<Cell>> {
    let [cx, cy, cz] = cell(at);
    if !w.get(cx, cy, cz).is_water() || w.get(cx, cy + 1, cz).is_water() {
        return None;
    }
    let low = Vec3::from(at) - Vec3::new(HALF_WIDTH, 0., HALF_WIDTH);
    let high = Vec3::from(at) + Vec3::new(HALF_WIDTH, SEAT + 1.8, HALF_WIDTH);
    let mut pads = vec![];
    for x in low.x.floor() as i32..=high.x.floor() as i32 {
        for z in low.z.floor() as i32..=high.z.floor() as i32 {
            for y in cy - 1..=high.y.floor() as i32 {
                let block = w.get(x, y, z);
                if y < cy && !matches!(block.launch_id(), 85 | 107 | 113) {
                    continue;
                }
                match block {
                    Block::Air | Block::SnowLayer => continue,
                    Block::Fire
                    | Block::Lava
                    | Block::FlowingLava
                    | Block::NetherPortal
                    | Block::EndPortal => return None,
                    Block::LilyPad if moving && y == cy + 1 && w.get(x, cy, z).is_water() => {
                        pads.push([x, y, z]);
                        continue;
                    }
                    _ if block.is_water() && y <= cy + 1 => continue,
                    _ if block.is_water() => return None,
                    _ => {}
                }
                let p = IVec3::new(x, y, z);
                if block_shape(w, p, block, true)
                    .parts()
                    .iter()
                    .any(|s| s.overlaps(low - p.as_vec3(), high - p.as_vec3()))
                {
                    return None;
                }
            }
        }
    }
    Some(pads)
}

impl Fleet {
    /// Aim an unoccupied boat toward its lead. The ordinary sail step
    /// still accounts for the current, collisions and the water surface.
    pub fn tow(&mut self, id: u64, to: Point) {
        let Some(boat) = self
            .crafts
            .iter_mut()
            .find(|b| b.view.id == id && b.view.kind == VehicleKind::Boat && b.rider.is_none())
        else {
            return;
        };
        let [x, _, z] = boat.view.at;
        let (dx, dz) = (to[0] - x, to[2] - z);
        let distance = dx.hypot(dz);
        if distance > 2.5 {
            boat.dir = [dx / distance, dz / distance];
            boat.speed = ((distance - 2.5) * 0.10).min(0.3);
        } else {
            boat.speed *= 0.75;
        }
    }

    pub fn boat_over(&self, [x, y, z]: Cell) -> bool {
        self.views().any(|v| {
            v.kind == VehicleKind::Boat
                && v.at[1].floor() as i32 == y
                && (v.at[0] - (x as f32 + 0.5)).abs() < 0.5 + HALF_WIDTH
                && (v.at[2] - (z as f32 + 0.5)).abs() < 0.5 + HALF_WIDTH
        })
    }

    /// Terrain may have changed since launch. Do not issue a ticket if
    /// this passenger would already be inside a solid block.
    pub fn board_boat(&mut self, w: &mut World, id: u64, time: u64) -> Option<(u64, Point)> {
        let boat = self
            .views()
            .find(|v| v.id == id && v.kind == VehicleKind::Boat)?;
        room(w, boat.at, false)?;
        Some((self.board(id, time)?, seat(boat.at)))
    }

    /// Prefer a nearby bank in the direction of view. In open water,
    /// leave the passenger at deck height without a jump into the ceiling.
    pub fn boat_exit(&self, w: &mut World, ticket: u64, look: Point) -> Option<Point> {
        let boat = self
            .crafts
            .iter()
            .find(|v| v.rider == Some(ticket) && v.view.kind == VehicleKind::Boat)?;
        let at = boat.view.at;
        let [x, y, z] = cell(at);
        let mut sides = CARDINAL;
        let facing = |[dx, dz]: [i32; 2]| dx as f32 * look[0] + dz as f32 * look[2];
        sides.sort_by(|a, b| facing(*b).total_cmp(&facing(*a)));
        for [dx, dz] in sides {
            for floor in [y, y + 1, y - 1] {
                if let Some(feet) = standing_on(w, [x + dx, floor, z + dz])
                    && (feet[1] - at[1]).abs() <= 1.0
                {
                    return Some(feet);
                }
            }
        }
        Some(seat(at))
    }
}

impl Vehicle {
    pub(super) fn sail(
        &mut self,
        w: &mut World,
        boats: &mut [(u64, Point)],
        mut uproot: impl FnMut(&mut World, Cell),
    ) {
        let at = self.view.at;
        let flow = w.water_current(at, 0.).unwrap_or_default();
        let next = [
            at[0] + self.dir[0] * self.speed + flow[0] * 0.07,
            at[1],
            at[2] + self.dir[1] * self.speed + flow[2] * 0.07,
        ];
        let [x, y, z] = cell(next);
        let Some(mut level) = (y - 1..=y + 1).rev().find(|&h| w.get(x, h, z).is_water()) else {
            self.speed = 0.;
            return;
        };
        // A saved boat from a deeper launch can start several cells
        // underwater. Follow its continuous column, never jump a barrier.
        if x == at[0].floor() as i32 && z == at[2].floor() as i32 {
            while level + 1 < crate::HEIGHT as i32 && w.get(x, level + 1, z).is_water() {
                level += 1;
            }
        }
        let dest = waterline(w, [next[0], level as f32, next[2]]);
        if dest == at {
            self.speed *= 0.975;
            return;
        }
        if boats
            .iter()
            .any(|&(id, p)| id != self.view.id && close(dest, p) && d2(dest, p) <= d2(at, p))
        {
            self.speed = 0.;
            return;
        }
        let Some(pads) = room(w, dest, next != at) else {
            self.speed = 0.;
            return;
        };
        for p in pads {
            uproot(w, p);
        }
        self.view.at = dest;
        self.speed *= 0.975;
        if let Some((_, p)) = boats.iter_mut().find(|(id, _)| *id == self.view.id) {
            *p = dest;
        }
    }
}
