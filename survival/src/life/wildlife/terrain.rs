//! Terrain queries shared by perception, path searches and movement.
use super::*;

pub(super) fn above(mut p: Point, height: f32) -> Point {
    p[1] += height;
    p
}

pub(super) fn water(block: Block) -> bool {
    block.is_water()
}

pub(super) fn exposed(w: &mut World, feet: Point) -> bool {
    let [x, y, z] = cell(feet);
    use rustcraft_voxel::{ChunkPos, WIDTH, lighting::opacity};
    let column = w.column(ChunkPos::at(x, z));
    let local = |v: i32| v.rem_euclid(WIDTH as i32) as usize;
    // A solid glass roof stops movement but transmits sunlight. Check the
    // whole occupied column so seeking and ignition agree under tall trees.
    ((y + 2).max(0) as usize..column.occupied_height()).all(|level| {
        let block = column.get(local(x), level, local(z));
        opacity(block) == 0 || block == Block::Ice
    })
}

/// Visit every voxel traversed by the sight line, including thin diagonal crossings.
pub(super) fn clear_line(w: &mut World, start: Point, end: Point) -> bool {
    let mut p = cell(start);
    let dest = cell(end);
    let mut step = [0; 3];
    let mut edge = [f32::INFINITY; 3];
    let mut delta = [0.; 3];
    for axis in 0..3 {
        let d = end[axis] - start[axis];
        if p[axis] != dest[axis] {
            step[axis] = if d > 0. { 1 } else { -1 };
            let boundary = p[axis] + i32::from(d > 0.);
            edge[axis] = (boundary as f32 - start[axis]) / d;
            delta[axis] = d.abs().recip();
        }
    }
    // Every caller has a short perception range, never traverse unloaded paths to remote targets.
    for _ in 0..128 {
        if at(w, p).is_solid() {
            return false;
        }
        if p == dest {
            return true;
        }
        let axis = if edge[0] <= edge[1] && edge[0] <= edge[2] {
            0
        } else if edge[1] <= edge[2] {
            1
        } else {
            2
        };
        p[axis] += step[axis];
        edge[axis] = if p[axis] == dest[axis] {
            f32::INFINITY
        } else {
            edge[axis] + delta[axis]
        };
    }
    false
}

impl Mob {
    fn unsafe_cell(self, b: Block) -> bool {
        b == Block::Cactus
            || (!self.kind.fireproof()
                && matches!(b, Block::Fire | Block::Lava | Block::FlowingLava))
    }

    pub(super) fn eye_height(self) -> f32 {
        self.height() * 0.85
    }

    pub(super) fn pressure_body(self) -> rustcraft_voxel::machines::PressureBody {
        rustcraft_voxel::machines::PressureBody::Creature {
            radius: self.radius(),
            height: self.height(),
        }
    }

    pub(super) fn overlaps(self, other: Mob) -> bool {
        self.pressure_body()
            .overlaps(self.at, other.pressure_body(), other.at)
    }

    pub(super) fn height(self) -> f32 {
        use Creature::*;
        let adult = match self.kind {
            kind if kind.fish() => return schools::dimensions(kind, self.appearance).1,
            Horse => return horses::height(self.young),
            GlowSquid => return glow::size(self.young),
            Bee => return if self.young { 0.25 } else { 0.5 },
            Enderman => 2.7,
            _ if self.kind == Villager || self.infected => {
                return if self.young { 0.98 } else { 1.95 };
            }
            Zombie | Skeleton | Husk | Stray | Bogged | SnowGolem | Pigman => 1.8,
            Breeze => 1.77,
            Ghast => 1.9,
            Creeper | Blaze => 1.6,
            Spider | CaveSpider | Silverfish => 0.65,
            Chicken | Wolf | Squid | Slime | MagmaCube => 0.95,
            _ => 1.3,
        };
        if self.young { adult * 0.58 } else { adult }
    }

    pub(super) fn radius(self) -> f32 {
        use Creature::*;
        match self.kind {
            _ if self.kind == Villager || self.infected => {
                if self.young {
                    0.245
                } else {
                    0.3
                }
            }
            kind if kind.fish() => schools::dimensions(kind, self.appearance).0,
            Horse => horses::radius(self.young),
            GlowSquid => glow::size(self.young) * 0.5,
            Bee => {
                if self.young {
                    0.1375
                } else {
                    0.275
                }
            }
            _ if self.young => 0.18,
            Chicken | CaveSpider | Silverfish => 0.2,
            Ghast => 0.95,
            Spider | Slime | MagmaCube => 0.42,
            _ => 0.29,
        }
    }
}

fn collision_parts(w: &mut World, [x, y, z]: Cell, b: Block) -> rustcraft_voxel::shape::Shape {
    rustcraft_voxel::shape::resolve(b, [x, y, z], true, |p| at(w, p))
}

/// Horizontal overlap must last for a nonempty interval on both axes at
/// once. Face contact is free, even while sliding along a wall or floor.
fn crosses(
    low: Point,
    high: Point,
    delta: Point,
    base: Cell,
    part: rustcraft_voxel::shape::Bounds,
) -> bool {
    let (mut enter, mut exit) = (0f32, 1f32);
    for i in [1, 0, 2] {
        let a = base[i] as f32 + f32::from(part.min[i]) / 16.;
        let b = base[i] as f32 + f32::from(part.max[i]) / 16.;
        if delta[i] == 0. {
            if high[i] <= a || low[i] >= b {
                return false;
            }
        } else {
            let t0 = (a - high[i]) / delta[i];
            let t1 = (b - low[i]) / delta[i];
            enter = enter.max(t0.min(t1));
            exit = exit.min(t0.max(t1));
            if enter >= exit {
                return false;
            }
        }
    }
    true
}

impl Mob {
    /// Check the whole width at every point of a short horizontal move.
    /// A newborn also needs a safe route to its landing spot.
    pub(super) fn clear_slide(self, w: &mut World, target: Point, avoid_hazards: bool) -> bool {
        let delta: Point = std::array::from_fn(|i| target[i] - self.at[i]);
        // The normal maximum is 2.4 blocks. Bound the query even for an invalid direction.
        if delta[1] != 0. || !delta.iter().all(|d| d.abs() <= 3.) {
            return false;
        }
        let [x, y, z] = self.at;
        let r = self.radius();
        let low = [x - r, y, z - r];
        let high = [x + r, y + self.height(), z + r];
        if high[1] > HEIGHT as f32 {
            return false;
        }
        let [x0, y0, z0] = cell([x.min(target[0]) - r, y, z.min(target[2]) - r]);
        let [x1, y1, z1] = cell([x.max(target[0]) + r, high[1], z.max(target[2]) + r]);
        for x in x0..=x1 {
            for z in z0..=z1 {
                for y in y0 - 1..=y1 {
                    let b = w.get(x, y, z);
                    if b == Block::Air || (y < y0 && !b.tall_barrier()) {
                        continue;
                    }
                    let base = [x, y, z];
                    let obstacle = if avoid_hazards && self.unsafe_cell(b) {
                        Block::Stone
                    } else {
                        b
                    };
                    if collision_parts(w, base, obstacle)
                        .parts()
                        .iter()
                        .any(|part| crosses(low, high, delta, base, *part))
                    {
                        return false;
                    }
                }
            }
        }
        true
    }
}

impl Entity {
    /// Resistance scales attack impulses before the collision sweep.
    /// Mechanical pushes and route clearance still use the full body.
    pub(in crate::life) fn knockback(&mut self, w: &mut World, target: Point, terminal: bool) {
        let target = if self.glow_squid() {
            std::array::from_fn(|i| self.at[i] + (target[i] - self.at[i]) * 0.15)
        } else {
            target
        };
        self.displace(w, target, terminal);
    }

    /// Short horizontal displacement has no step-up or detour. Keep the
    /// original position if any part of the body would pass through terrain.
    pub(in crate::life) fn displace(&mut self, w: &mut World, target: Point, terminal: bool) {
        let Some(mob) = self.collision_body() else {
            return;
        };
        let splitting = terminal
            && matches!(
                self.body,
                Body::Creature(Creature::Slime | Creature::MagmaCube)
            );
        if mob.clear_slide(w, target, splitting) {
            self.at = target;
        }
    }

    pub(super) fn collision_body(&self) -> Option<Mob> {
        let (kind, young) = match self.body {
            // The defeat view retains its charge during the final sweep.
            Body::ChargedCreeper => (Creature::Creeper, false),
            Body::Creature(kind) => (kind, false),
            Body::Young(kind) => (kind, true),
            _ => return None,
        };
        Some(Mob {
            infected: self.zombie_villager().is_some(),
            appearance: self.fleece,
            ..Mob::unowned(kind, self.at, young)
        })
    }

    /// Bounds of visible flames, including young and variant bodies.
    pub fn flame_bounds(&self) -> Option<(f32, f32)> {
        if !self.on_fire() {
            return None;
        }
        if matches!(self.body, Body::SaddledPig) {
            return Some((0.32, 1.3));
        }
        self.collision_body().map(|m| (m.radius(), m.height()))
    }

    pub(in crate::life) fn pressure_body(&self) -> rustcraft_voxel::machines::PressureBody {
        use rustcraft_voxel::machines::PressureBody;
        let Some(mob) = self.collision_body() else {
            return PressureBody::Loose;
        };
        mob.pressure_body()
    }
}

/// A natural spawn needs a solid, stable floor. Partial furniture,
/// treetops, hazards and luminous blocks can be walked on but are not
/// spawn sites. Soul sand supports the whole footprint at its actual height.
pub(super) fn spawn_floor(block: Block) -> bool {
    // A top slab carries the feet at the cell boundary. Any retained
    // water is below that face, outside the land creature's body.
    block == Block::SoulSand
        || block.is_upper_slab()
        || block.is_upper_stair()
        || (block.emission() == 0
            && rustcraft_voxel::lighting::opacity(block) == 15
            && block.launch_id() != 52
            && !matches!(block, Block::Bedrock | Block::Cactus)
            && rustcraft_voxel::shape::at(block, [Block::Air; 4], true).full())
}

pub(super) fn spawn_point(w: &mut World, p: Cell, kind: Creature) -> Option<Point> {
    let [x, y, z] = p;
    if y < 1 || y >= HEIGHT as i32 {
        return None;
    }
    let floor = w.get(x, y - 1, z);
    if !spawn_floor(floor)
        || !matches!(
            at(w, p),
            Block::Air
                | Block::SnowLayer
                | Block::GrassTuft
                | Block::TallGrass
                | Block::Fern
                | Block::Flower
                | Block::Rose
                | Block::BrownMushroom
                | Block::RedMushroom
        )
    {
        return None;
    }
    let top = if floor == Block::SoulSand {
        -0.125
    } else if at(w, p) == Block::SnowLayer {
        0.0625
    } else {
        0.
    };
    let feet = [x as f32 + 0.5, y as f32 + top, z as f32 + 0.5];
    let m = Mob::unowned(kind, feet, false);
    // Movement permits swimming and fireproof creatures in lava. Natural
    // land spawns need a dry, unobstructed body volume instead.
    let r = m.radius();
    let low = cell([feet[0] - r, feet[1], feet[2] - r]);
    let high = cell([feet[0] + r, feet[1] + m.height(), feet[2] + r]);
    for x in low[0]..=high[0] {
        for z in low[2]..=high[2] {
            for level in y..=high[1] {
                let b = w.get(x, level, z);
                if b.is_fluid()
                    || matches!(
                        b,
                        Block::Fire
                            | Block::NetherPortal
                            | Block::EndPortal
                            | Block::Cobweb
                            | Block::Cactus
                    )
                {
                    return None;
                }
            }
        }
    }
    fits(w, m, feet).then_some(feet)
}

/// Highest collision face touching the footprint between the two given heights.
/// Fences can extend half a block above their own cell.
pub(super) fn surface(w: &mut World, p: Point, radius: f32, low: f32, high: f32) -> Option<f32> {
    let [x, _, z] = p;
    let mut best = None;
    for ix in (x - radius).floor() as i32..=(x + radius).floor() as i32 {
        for iz in (z - radius).floor() as i32..=(z + radius).floor() as i32 {
            for iy in (low.floor() as i32 - 2..=high.floor() as i32).rev() {
                let b = w.get(ix, iy, iz);
                if b == Block::Air {
                    continue;
                }
                for part in collision_parts(w, [ix, iy, iz], b).parts() {
                    let top = iy as f32 + f32::from(part.max[1]) / 16.;
                    if top < low || top > high || best.is_some_and(|level| level >= top) {
                        continue;
                    }
                    if [(ix, 0), (iz, 2)].into_iter().all(|(n, axis)| {
                        p[axis] + radius > n as f32 + f32::from(part.min[axis]) / 16.
                            && p[axis] - radius < n as f32 + f32::from(part.max[axis]) / 16.
                    }) {
                        best = Some(top);
                    }
                }
            }
        }
    }
    best
}

pub(super) fn fits(w: &mut World, me: Mob, p: Point) -> bool {
    let r = me.radius();
    let low = [p[0] - r, p[1], p[2] - r];
    let high = [p[0] + r, p[1] + me.height(), p[2] + r];
    if high[1] > HEIGHT as f32 {
        return false;
    }
    let [x0, y0, z0] = cell(low);
    let [x1, y1, z1] = cell(high);
    for x in x0..=x1 {
        for z in z0..=z1 {
            for y in y0 - 1..=y1 {
                let b = w.get(x, y, z);
                if b == Block::Air || (y < y0 && !b.tall_barrier()) {
                    continue;
                }
                if me.unsafe_cell(b) {
                    return false;
                }
                let base = [x, y, z];
                if collision_parts(w, base, b).parts().iter().any(|part| {
                    (0..3).all(|i| {
                        low[i] < base[i] as f32 + f32::from(part.max[i]) / 16.
                            && high[i] > base[i] as f32 + f32::from(part.min[i]) / 16.
                    })
                }) {
                    return false;
                }
            }
        }
    }
    true
}

/// A walkable landing must have support below its center, foot and head clearance,
/// and a safe surface. The same checks apply to teleports and detours.
pub(super) fn landing(
    w: &mut World,
    me: Mob,
    mut dest: Point,
    down: f32,
    up: f32,
) -> Option<Point> {
    let low = dest[1] - down;
    let high = dest[1] + up;
    let y = surface(w, dest, me.radius(), low, high)?;
    surface(w, dest, 0.001, low, high)?;
    dest[1] = y;
    let floor = at(w, cell(above(dest, -0.01)));
    if matches!(floor.launch_id(), 81 | 85 | 107 | 113)
        || at(w, cell(dest)).is_fluid()
        || !fits(w, me, dest)
    {
        return None;
    }
    Some(dest)
}

pub(super) fn floor_here(w: &mut World, me: Mob) -> Option<f32> {
    surface(w, me.at, me.radius(), me.at[1] - 0.3, me.at[1] + 0.001)
}

#[test]
fn land_creatures_settle_on_full_and_partial_surfaces() {
    let mut w = World::new(7);
    let mut life = Life::default();
    life.entity([0.5, 118.3, 0.5], Body::Creature(Creature::Pig), 10);
    let mut pig = Mob::snapshot(&life.entities[0], &life.environment, false, 0).unwrap();
    for (block, height) in [
        (Block::Stone, 117.),
        (Block::Slab, 116.5),
        (Block::GreenCarpet, 116.0625),
    ] {
        w.set(0, 116, 0, block);
        pig.at[1] = 118.3;
        for _ in 0..16 {
            pig.at[1] = floor_here(&mut w, pig).unwrap_or(pig.at[1] - 0.24);
        }
        assert_eq!(pig.at[1], height);
        assert!(fits(&mut w, pig, pig.at));
        pig.at[1] -= 0.1;
        assert!(!fits(&mut w, pig, pig.at));
    }
}

#[test]
fn step_spawn_floors_require_a_full_top_and_dry_headroom() {
    let mut w = World::new(7);
    for &floor in Block::ALL
        .iter()
        .filter(|b| b.slab().is_some() || b.stair().is_some())
    {
        w.set(0, 115, 0, floor);
        for obstruction in [
            Block::Air,
            Block::Water,
            Block::UpperSlab,
            Block::WetUpperSlab,
        ] {
            w.set(0, 117, 0, obstruction);
            let spawn = spawn_point(&mut w, [0, 116, 0], Creature::Zombie);
            let clear =
                obstruction == Block::Air && !floor.is_lower_slab() && !floor.is_lower_stair();
            assert_eq!(
                spawn,
                clear.then_some([0.5, 116., 0.5]),
                "{floor:?} {obstruction:?}"
            );
        }
    }
}

#[test]
fn carpet_keeps_the_ground_out_of_the_natural_spawn_pool() {
    let mut w = World::new(7);
    w.set(0, 115, 0, Block::Grass);
    assert!(spawn_point(&mut w, [0, 116, 0], Creature::Pig).is_some());
    for meta in 0..16 {
        w.set(0, 116, 0, Block::from_item(171, meta).unwrap());
        for y in [116, 117] {
            assert_eq!(spawn_point(&mut w, [0, y, 0], Creature::Pig), None);
        }
    }
}

#[test]
fn copper_lattice_never_supplies_natural_spawn_floor() {
    let mut w = World::new(216);
    for m in 0..8 {
        for wet in [false, true] {
            for id in [219, 226, 227] {
                let floor = Block::from_item(id, m).unwrap().with_waterlogged(wet);
                w.set(0, 115, 0, floor);
                assert_eq!(spawn_floor(floor), id == 219);
                let feet = spawn_point(&mut w, [0, 116, 0], Creature::Zombie);
                assert_eq!(feet.is_some(), id == 219, "{floor:?}");
            }
        }
    }
}
