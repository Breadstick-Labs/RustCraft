//! Find a destination in the edited world before committing terrain writes.
use super::*;
use rustcraft_voxel::{Block::*, player::standing_on, realms::END_ARRIVAL};
use std::collections::BTreeSet;

fn ring(x: i32, z: i32, r: i32) -> impl Iterator<Item = [i32; 2]> {
    (-r..=r).flat_map(move |dx| {
        (-r..=r)
            .filter(move |dz| dx.abs().max(dz.abs()) == r)
            .map(move |dz| [x + dx, z + dz])
    })
}

// Preserve placed blocks, liquids, ores, dungeon fixtures and all other
// structures. Even the side landing strips must have a clear footprint.
fn fits(w: &mut World, origin: Cell, carve: bool, occupied: &BTreeSet<Cell>) -> bool {
    portals::gate_layout(origin).all(|(p, new)| {
        // Don't wall in a resident or start charging a field under their feet.
        if new != Air && occupied.contains(&p) {
            return false;
        }
        let old = w.get(p[0], p[1], p[2]);
        old == Air
            || old.vine_age().is_some() && w.edited_block(p).is_none()
            || matches!(
                old,
                CrimsonRoots | WarpedRoots | CrimsonFungus | WarpedFungus | NetherSprouts
            ) && w.edited_block(p).is_none()
            || old == Obsidian && new == Obsidian
            || (p[1] == origin[1] - 1 || carve)
                && w.edited_block(p).is_none()
                && matches!(
                    old,
                    Stone
                        | Grass
                        | Dirt
                        | Gravel
                        | Sand
                        | Netherrack
                        | SoulSand
                        | SoulSoil
                        | Snow
                        | SnowLayer
                        | CrimsonNylium
                        | WarpedNylium
                )
    })
}

#[test]
fn a_gate_can_use_natural_soul_soil_without_replacing_player_soil() {
    let seed = rustcraft_voxel::seed_from_text("paired");
    let mut world = World::with_generator(seed, Generator::NetherOres);
    let target = [-2, 99, 1];
    let landing = [-2, 40, 1];
    let residents = BTreeSet::new();
    assert_eq!(world.get(-2, 39, 1), SoulSoil);
    assert_eq!(gate_site(&mut world, target, &residents), Some(landing));
    // In the previous terrain this same footprint is made of soul sand.
    // A builder who converted the floor should retain their edits.
    let mut previous = World::with_generator(seed, Generator::TallNether);
    assert_eq!(previous.get(-2, 39, 1), SoulSand);
    assert!(previous.set(-2, 39, 1, SoulSoil));
    for carve in [false, true] {
        assert!(!fits(&mut previous, landing, carve, &residents));
    }
    assert_ne!(gate_site(&mut previous, target, &residents), Some(landing));
    assert_eq!(previous.get(-2, 39, 1), SoulSoil);
}

#[test]
fn a_wild_vine_tip_leaves_room_for_a_gate_but_a_planted_tip_stays_put() {
    let mut world = World::with_generator(
        rustcraft_voxel::seed_from_text("paired"),
        Generator::NetherGroves,
    );
    let at = [-2, 40, 1];
    let tip = [-3, 43, 2];
    let ignored = BTreeSet::new();
    assert_eq!(world.get(tip[0], tip[1], tip[2]), WeepingVines4);
    assert!(fits(&mut world, at, false, &ignored));
    world.set(tip[0], tip[1], tip[2], WeepingVines5);
    for carve in [false, true] {
        assert!(!fits(&mut world, at, carve, &ignored));
    }
    assert_ne!(gate_site(&mut world, at, &ignored), Some(at));
    assert_eq!(world.get(tip[0], tip[1], tip[2]), WeepingVines5);
}

// Try the closest valid level first. Equal distances still prefer the
// lower level, matching an ascending search with min_by_key.
fn nearest_levels(levels: std::ops::Range<i32>, y: i32) -> impl Iterator<Item = i32> {
    let first = y.clamp(levels.start, levels.end - 1);
    let steps = (first - levels.start).max(levels.end - 1 - first);
    std::iter::once(first).chain(
        (1..=steps)
            .flat_map(move |d| [first - d, first + d])
            .filter(move |h| levels.contains(h)),
    )
}

fn gate_site(w: &mut World, [x, y, z]: Cell, occupied: &BTreeSet<Cell>) -> Option<Cell> {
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
    let limits = w.min_y() + 4..w.generator().logical_max_y() - 5;
    for [u, v] in positions() {
        if let Some(h) = nearest_levels(limits.clone(), y).find(|&h| {
            w.get(u, h, v) == Air
                && w.get(u, h - 1, v).is_solid()
                && fits(w, [u, h, v], false, occupied)
        }) {
            return Some([u, h, v]);
        }
    }
    // Solid Nether columns and high seas may have no walkable floor.
    // Try open space first and only then plain unmodified terrain.
    for carve in [false, true] {
        for [u, v] in positions() {
            if let Some(h) = nearest_levels(limits.clone(), y)
                .find(|&h| (carve || w.get(u, h, v) == Air) && fits(w, [u, h, v], carve, occupied))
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
            let column = w.column(rustcraft_voxel::ChunkPos::at(i, j));
            let end = column.min_y() + column.occupied_height() as i32;
            if let Some(p) = (w.min_y()..end)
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
                if let Some(h) = nearest_levels(w.min_y() + 2..w.max_y() - 1, y)
                    .find(|&h| (-1..=1).all(|i| w.get(u, h + i, v) == Air))
                {
                    self.change(w, [u, h - 1, v], Obsidian);
                    return [u as f32 + 0.5, h as f32, v as f32 + 0.5];
                }
            }
        }
        // Even a column filled to the build limit has air above it.
        safe_ground(w, [x, y, z]).unwrap_or([x as f32 + 0.5, w.max_y() as f32, z as f32 + 0.5])
    }

    fn gate_target(w: &World, from: Cell, to_nether: bool) -> Cell {
        let [x, y, z] = portals::scale_nether(from, to_nether);
        [
            x.clamp(-15_999_920, 15_999_920),
            y.clamp(w.min_y() + 4, w.generator().logical_max_y() - 6),
            z.clamp(-15_999_920, 15_999_920),
        ]
    }

    fn nearby_gate(p: Cell, target: Cell) -> bool {
        p[0].abs_diff(target[0]) <= 128 && p[2].abs_diff(target[2]) <= 128
    }

    fn build_link(
        &mut self,
        w: &mut World,
        target: Cell,
        occupied: &BTreeSet<Cell>,
    ) -> Option<Cell> {
        let p = gate_site(w, target, occupied)?;
        for (cell, b) in portals::gate_layout(p) {
            self.change(w, cell, b);
        }
        // Host preflight can rebuild an old entry before stale fields are pruned.
        if !self.gates.contains(&p) {
            self.gates.push(p);
        }
        Some(p)
    }

    /// The host calls this before closing the source inventory. On success
    /// arrive() will reuse the link, without a second construction search.
    pub fn ensure_gate(
        &mut self,
        w: &mut World,
        travel: Travel,
        residents: impl Iterator<Item = Point>,
    ) -> bool {
        let target = Self::gate_target(w, travel.from, travel.dest == Dimension::Nether);
        if self
            .gates
            .iter()
            .any(|&p| Self::nearby_gate(p, target) && portals::active_field(w, p).is_some())
        {
            return true;
        }
        let occupied = residents
            .flat_map(rustcraft_voxel::player::occupied_cells)
            .collect();
        self.build_link(w, target, &occupied).is_some()
    }

    fn gate_distance(p: Cell, target: Cell) -> i64 {
        p.into_iter()
            .zip(target)
            .map(|(a, b)| i64::from(a.abs_diff(b)).pow(2))
            .sum()
    }

    /// Guests can only use known, active links. They cannot build a new
    /// partner, load terrain or extinguish a partially loaded frame.
    pub(crate) fn loaded_partner(&self, w: &World, from: Cell) -> Option<[Cell; 6]> {
        let target = Self::gate_target(w, from, Dimension::of(w) == Dimension::Nether);
        self.gates
            .iter()
            .copied()
            .filter(|&p| Self::nearby_gate(p, target))
            .filter_map(|p| portals::loaded_field(w, p))
            .min_by_key(|cells| Self::gate_distance(cells[0], target))
    }

    pub(super) fn linked_landing(&mut self, w: &mut World, from: Cell, to_nether: bool) -> Point {
        let target = Self::gate_target(w, from, to_nether);
        let mut found = None;
        self.gates.retain(|&p| {
            if !Self::nearby_gate(p, target) {
                return true;
            }
            if portals::active_field(w, p).is_none() {
                for pos in portals::extinguish(w, p) {
                    self.environment.mark(pos);
                    self.environment.wake_in(w.generator(), self.time, pos);
                }
                return false;
            }
            if found
                .is_none_or(|old| Self::gate_distance(p, target) < Self::gate_distance(old, target))
            {
                found = Some(p);
            }
            true
        });
        let Some(pos) = found.or_else(|| self.build_link(w, target, &BTreeSet::new())) else {
            return safe_ground(w, target).unwrap_or_else(|| self.rescue_landing(w, target));
        };
        [pos[0] as f32 + 0.5, pos[1] as f32, pos[2] as f32 + 0.5]
    }
}
