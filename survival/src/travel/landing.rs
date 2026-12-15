//! Find a destination in the edited world before committing terrain writes.
use super::*;
use rustcraft_voxel::{Block::*, HEIGHT, player::standing_on, realms::END_ARRIVAL};

fn ring(x: i32, z: i32, r: i32) -> impl Iterator<Item = [i32; 2]> {
    (-r..=r).flat_map(move |dx| {
        (-r..=r)
            .filter(move |dz| dx.abs().max(dz.abs()) == r)
            .map(move |dz| [x + dx, z + dz])
    })
}

// Preserve placed blocks, liquids, ores, dungeon fixtures and all other
// structures. Even the side landing strips must have a clear footprint.
fn fits(w: &mut World, origin: Cell, carve: bool) -> bool {
    portals::gate_layout(origin).all(|(p, new)| {
        let old = w.get(p[0], p[1], p[2]);
        old == Air
            || old == Obsidian && new == Obsidian
            || (p[1] == origin[1] - 1 || carve)
                && w.edited_block(p).is_none()
                && matches!(
                    old,
                    Stone | Grass | Dirt | Gravel | Sand | Netherrack | SoulSand | Snow | SnowLayer
                )
    })
}

fn gate_site(w: &mut World, [x, y, z]: Cell) -> Option<Cell> {
    // A usable natural floor or a clear apron just above one is preferable
    // to a floating platform. Never carve a player's edits to make a link.
    let positions = || {
        [0, 1, 2, 4, 8, 16].into_iter().flat_map(|r| {
            [
                [r, 0],
                [-r, 0],
                [0, r],
                [0, -r],
                [r, r],
                [r, -r],
                [-r, r],
                [-r, -r],
            ]
            .into_iter()
            .take(if r == 0 { 1 } else { 8 })
            .map(move |[dx, dz]| [x + dx, z + dz])
        })
    };
    let heights = || 4..HEIGHT as i32 - 5;
    for [u, v] in positions() {
        if let Some(h) = heights()
            .filter(|&h| {
                w.get(u, h, v) == Air && w.get(u, h - 1, v).is_solid() && fits(w, [u, h, v], false)
            })
            .min_by_key(|h| h.abs_diff(y))
        {
            return Some([u, h, v]);
        }
    }
    // Solid Nether columns and high seas may have no walkable floor.
    // Try open space first and only then plain unmodified terrain.
    for carve in [false, true] {
        for [u, v] in positions() {
            if let Some(h) = heights()
                .filter(|&h| (carve || w.get(u, h, v) == Air) && fits(w, [u, h, v], carve))
                .min_by_key(|h| h.abs_diff(y))
            {
                return Some([u, h, v]);
            }
        }
    }
    None
}

fn safe_ground(w: &mut World, [x, y, z]: Cell) -> Option<Point> {
    for r in 0..=3 {
        for [i, j] in ring(x, z, r) {
            if let Some(p) = (0..HEIGHT as i32)
                .filter_map(|h| standing_on(w, [i, h, j]))
                .min_by_key(|p| (p[1] as i32).abs_diff(y))
            {
                return Some(p);
            }
        }
    }
    None
}

impl Life {
    pub(super) fn end_landing(&mut self, w: &mut World) -> Point {
        let [x, y, z] = END_ARRIVAL;
        for i in x - 2..=x + 2 {
            for j in z - 2..=z + 2 {
                if w.get(i, y - 1, j) == Air {
                    self.change(w, [i, y - 1, j], Obsidian);
                }
            }
        }
        // Prefer a free neighboring tile to putting a visitor inside or
        // on top of a chest. A covered platform can also have a safe roof.
        for r in 0..=2 {
            for [i, j] in ring(x, z, r) {
                if let Some(feet) = standing_on(w, [i, y - 1, j]) {
                    return feet;
                }
            }
        }
        if let Some(feet) = safe_ground(w, END_ARRIVAL) {
            return feet;
        }
        // A completely flooded or obstructed pad must not send a traveler
        // into the void. Only add support in an existing air pocket.
        self.rescue_landing(w, [x, y, z])
    }

    fn rescue_landing(&mut self, w: &mut World, [x, y, z]: Cell) -> Point {
        // Most callers have found a clear exit already. Keep the last-resort
        // scan local even for malformed saves that filled the normal area.
        for r in 0..=8 {
            for [u, v] in ring(x, z, r) {
                if let Some(h) = (2..HEIGHT as i32 - 1)
                    .filter(|&h| (-1..=1).all(|i| w.get(u, h + i, v) == Air))
                    .min_by_key(|h| h.abs_diff(y))
                {
                    self.change(w, [u, h - 1, v], Obsidian);
                    return [u as f32 + 0.5, h as f32, v as f32 + 0.5];
                }
            }
        }
        // Even a column filled to the build limit has air above it.
        safe_ground(w, [x, y, z]).unwrap_or([x as f32 + 0.5, HEIGHT as f32, z as f32 + 0.5])
    }

    pub(super) fn linked_landing(&mut self, w: &mut World, from: Cell, to_nether: bool) -> Point {
        let [x, y, z] = portals::scale_nether(from, to_nether);
        let target = [
            x.clamp(-15_999_920, 15_999_920),
            y.clamp(4, 122),
            z.clamp(-15_999_920, 15_999_920),
        ];
        let distance = |p: Cell| {
            p.into_iter()
                .zip(target)
                .map(|(a, b)| i64::from(a.abs_diff(b)).pow(2))
                .sum::<i64>()
        };
        let mut found = None;
        self.gates.retain(|&p| {
            if p[0].abs_diff(target[0]) > 128 || p[2].abs_diff(target[2]) > 128 {
                return true;
            }
            if portals::active_field(w, p).is_none() {
                for pos in portals::extinguish(w, p) {
                    self.environment.mark(pos);
                    self.environment.wake(self.time, pos);
                }
                return false;
            }
            if found.is_none_or(|old| distance(p) < distance(old)) {
                found = Some(p);
            }
            true
        });
        let pos = if let Some(p) = found {
            p
        } else if let Some(p) = gate_site(w, target) {
            for (cell, b) in portals::gate_layout(p) {
                self.change(w, cell, b);
            }
            self.gates.push(p);
            p
        } else {
            return safe_ground(w, target).unwrap_or_else(|| self.rescue_landing(w, target));
        };
        [pos[0] as f32 + 0.5, pos[1] as f32, pos[2] as f32 + 0.5]
    }
}
