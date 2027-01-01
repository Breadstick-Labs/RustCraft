//! Terrain queries shared by perception, path searches and movement.
use super::*;

#[derive(Clone, Copy)]
pub(super) enum TerrainRead {
    Generate,
    Loaded,
}

impl TerrainRead {
    pub(super) fn get(self, w: &mut World, p: Cell) -> Option<Block> {
        match self {
            Self::Generate => Some(at(w, p)),
            Self::Loaded => w.loaded_block(p),
        }
    }

    fn collision(self, w: &mut World, p: Cell, b: Block) -> rustcraft_voxel::shape::Shape {
        // A connected shape can read outside the query's body or sight line.
        // At a missing boundary, keep those faces obstructed until it loads.
        rustcraft_voxel::shape::resolve(b, p, true, |q| self.get(w, q).unwrap_or(Block::Stone))
    }
}

impl Mob {
    pub(super) fn terrain_read(self) -> TerrainRead {
        if self.kind.is_display()
            || matches!(
                self.kind,
                Creature::CopperGolem
                    | Creature::Creaking
                    | Creature::Enderman
                    | Creature::Endermite
            )
            || self.patrolling
        {
            TerrainRead::Loaded
        } else {
            TerrainRead::Generate
        }
    }
}

pub(super) fn above(mut p: Point, height: f32) -> Point {
    p[1] += height;
    p
}

/// Aquatic residents swim through currents but cannot breathe there.
pub(super) fn breathable_water(block: Block) -> bool {
    block.is_water() && !block.is_bubble_column()
}

pub(super) fn water(block: Block) -> bool {
    block.is_water()
}

// Water animals start with 300 ticks of air. Once exhausted, each
// complete 20-tick interval costs two health. Keep the saved clock bounded.
pub(super) const DRY_LIMIT: u16 = 320;

pub(super) fn breathe_water(w: &World, me: Mob, dry: &mut u16, e: &mut Entity) -> bool {
    let wet = rustcraft_voxel::player::body_contact(e.at, me.radius(), me.height(), |p| {
        w.loaded_block(p).unwrap_or(Block::Stone)
    })
    .water;
    if wet {
        *dry = 0;
    } else {
        *dry += 1;
        if *dry >= DRY_LIMIT {
            *dry = DRY_LIMIT - 20;
            e.health = e.health.saturating_sub(2);
        }
    }
    wet
}

pub(super) fn exposed(w: &mut World, feet: Point) -> bool {
    let [x, y, z] = cell(feet);
    // The scan starts above the head. Each roof cell must pass sunlight
    // all the way through, even if its own upper face is sunlit.
    crate::environment::upper_blocks(w, [x, y.saturating_add(2), z])
        .all(|(_, block)| rustcraft_voxel::lighting::passes_sky(block) || block == Block::Ice)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ray {
    Sight,
    Device,
    Shaped,
    Claws,
}

/// Visit every voxel traversed by the sight line, including thin diagonal crossings.
pub(super) fn clear_line(w: &mut World, start: Point, end: Point) -> bool {
    trace(w, start, end, Ray::Sight, TerrainRead::Generate)
}

pub(super) fn loaded_sight(w: &mut World, start: Point, end: Point) -> bool {
    trace(w, start, end, Ray::Shaped, TerrainRead::Loaded)
}

pub(super) fn loaded_line(w: &mut World, start: Point, end: Point) -> bool {
    trace(w, start, end, Ray::Sight, TerrainRead::Loaded)
}

// A solid cage is the target of the ray, not an intervening obstruction.
pub(super) fn sees_device(w: &mut World, start: Point, end: Point) -> bool {
    trace(w, start, end, Ray::Device, TerrainRead::Generate)
}

pub(super) fn sees_loaded_device(w: &mut World, start: Point, end: Point) -> bool {
    trace(w, start, end, Ray::Device, TerrainRead::Loaded)
}

/// Thin cover may occlude just part of the view through a doorway.
pub(super) fn archer_sight(w: &mut World, start: Point, end: Point) -> bool {
    trace(w, start, end, Ray::Shaped, TerrainRead::Generate)
}

// A feline can strike prey across doors and fences once its claws can reach.
pub(super) fn claws_clear(w: &mut World, start: Point, end: Point) -> bool {
    trace(w, start, end, Ray::Claws, TerrainRead::Generate)
}

impl Life {
    pub(crate) fn dragon_sight(w: &mut World, start: Point, end: Point) -> bool {
        archer_sight(w, start, end)
    }
}
fn trace(w: &mut World, start: Point, end: Point, ray: Ray, read: TerrainRead) -> bool {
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
    // A 100-block spyglass ray can cross more than 128 cells diagonally.
    // Only read loaded paths at that range. Keep ordinary AI rays bounded.
    let cells = if matches!(read, TerrainRead::Loaded) {
        224
    } else {
        128
    };
    for _ in 0..cells {
        if ray == Ray::Device && p == dest {
            return match read {
                TerrainRead::Generate => true,
                TerrainRead::Loaded => w.loaded_block(p).is_some(),
            };
        }
        let Some(block) = read.get(w, p) else {
            return false;
        };
        // The source retained by copper profiles does not fill the sight gap.
        // A grate still has a full collision face, even when it transmits light.
        if ray == Ray::Shaped || matches!(block.launch_id(), 224..=226) {
            let local: Point = std::array::from_fn(|i| start[i] - p[i] as f32);
            let direction: Point = std::array::from_fn(|i| end[i] - start[i]);
            if read
                .collision(w, p, block)
                .parts()
                .iter()
                .any(|part| part.ray(local.into(), direction.into(), 1.).is_some())
            {
                return false;
            }
        } else if block.is_solid()
            && !(ray == Ray::Claws && matches!(block.launch_id(), 64 | 71 | 85 | 107 | 113 | 228))
        {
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
            || (!self.kind.fireproof() && (b.campfire_lit() || b.is_fire() || b.is_lava()))
    }

    pub(super) fn archer(self) -> bool {
        matches!(
            self.kind,
            Creature::Skeleton | Creature::Stray | Creature::Bogged | Creature::Parched
        )
    }

    pub(super) fn eye_height(self) -> f32 {
        if let Some(size) = self.cube_size() {
            return f32::from(size) * 0.325;
        }
        if self.kind.is_display() {
            return if self.form.display_pose() == form::DisplayPose::Crouching {
                self.kind.species().adult[2] - 0.35
            } else {
                self.kind.species().adult[2]
            };
        }
        if self.young && self.infected {
            0.67
        } else if self.kind == Creature::Pig && self.young {
            0.40625
        } else if self.archer()
            || self.tusked()
            || self.hunter()
            || self.salvo()
            || matches!(
                self.kind,
                Creature::Guardian
                    | Creature::Bat
                    | Creature::LanternMoth
                    | Creature::Dolphin
                    | Creature::Armadillo
                    | Creature::Allay
                    | Creature::Llama
                    | Creature::TraderLlama
                    | Creature::SnowGolem
                    | Creature::IronGolem
                    | Creature::PolarBear
                    | Creature::Panda
                    | Creature::Rabbit
                    | Creature::Wolf
                    | Creature::Parrot
                    | Creature::Phantom
                    | Creature::Silverfish
                    | Creature::ElderGuardian
                    | Creature::Warden
                    | Creature::Evoker
                    | Creature::Illusioner
                    | Creature::Wither
            )
        {
            self.kind.species().dimensions(self.young)[2]
        } else {
            self.height() * 0.85
        }
    }

    pub(super) fn touches_powder(self, w: &World) -> bool {
        // Exclude touching faces. A head or a shoulder in snow counts even
        // when the center of the feet is clear. Never generate a neighbor.
        // Keep the extent until after flooring. At distant coordinates a
        // single-precision sum can round a clear shoulder onto the next cell.
        const INSET: f64 = 0.00001;
        let [x, y, z] = self.at.map(f64::from);
        let r = f64::from(self.radius()) - INSET;
        let floor = |v: f64| v.floor() as i32;
        let [x0, y0, z0] = [x - r, y + INSET, z - r].map(floor);
        let [x1, y1, z1] = [x + r, y + f64::from(self.height()) - INSET, z + r].map(floor);
        for x in x0..=x1 {
            for z in z0..=z1 {
                for y in y0..=y1 {
                    let p = [x, y, z];
                    if w.loaded_block(p).or_else(|| w.edited_block(p)) == Some(Block::PowderSnow) {
                        return true;
                    }
                }
            }
        }
        false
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

    /// Keep navigation, displacement, pressure contacts, targeting and
    /// spawn clearance on one body. Fish can inflate or change size and
    /// an infected villager keeps the villager envelope until it recovers.
    fn bounds(self) -> (f32, f32) {
        if let Some(size) = self.cube_size() {
            let side = f32::from(size) * 0.52;
            return (side * 0.5, side);
        }
        if self.kind.is_display() && self.form.display_pose() == form::DisplayPose::Crouching {
            let [width, height, _] = self.kind.species().adult;
            return (width / 2., height - 0.3);
        }
        if self.kind.fish() {
            return schools::dimensions(self.kind, self.form);
        }
        let kind = if self.infected {
            Creature::Villager
        } else {
            self.kind
        };
        let [width, height, _] = kind.species().dimensions(self.young);
        (width * 0.5, height)
    }

    pub(super) fn height(self) -> f32 {
        self.bounds().1
    }

    pub(super) fn radius(self) -> f32 {
        self.bounds().0
    }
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
    /// A flying newborn can emerge above or below a parent in a narrow pen.
    /// The entire column swept by its body must be clear, including thin faces.
    pub(super) fn clear_birth_path(self, w: &mut World, target: Point) -> bool {
        if self.at[1] == target[1] {
            return self.clear_slide(w, target, true);
        }
        let [x, y, z] = self.at;
        if x != target[0] || z != target[2] || (target[1] - y).abs() > 4. {
            return false;
        }
        let feet = [x, y.min(target[1]), z];
        let top = y.max(target[1]) + self.height();
        fits_to(w, self, feet, top, self.terrain_read())
    }

    /// Check the whole width at every point of a short horizontal move.
    /// A newborn also needs a safe route to its landing spot.
    pub(super) fn clear_slide(self, w: &mut World, target: Point, avoid_hazards: bool) -> bool {
        self.slide_with(w, target, avoid_hazards, self.terrain_read())
    }

    pub(super) fn slide_with(
        self,
        w: &mut World,
        target: Point,
        avoid_hazards: bool,
        read: TerrainRead,
    ) -> bool {
        let delta: Point = std::array::from_fn(|i| target[i] - self.at[i]);
        // The normal maximum is 2.4 blocks. Bound the query even for an invalid direction.
        if delta[1] != 0. || !delta.iter().all(|d| d.abs() <= 3.) {
            return false;
        }
        let [x, y, z] = self.at;
        let r = self.radius();
        let low = [x - r, y, z - r];
        let high = [x + r, y + self.height(), z + r];
        if high[1] > w.max_y() as f32 {
            return false;
        }
        let [x0, y0, z0] = cell([x.min(target[0]) - r, y, z.min(target[2]) - r]);
        let [x1, y1, z1] = cell([x.max(target[0]) + r, high[1], z.max(target[2]) + r]);
        for x in x0..=x1 {
            for z in z0..=z1 {
                for y in y0 - 1..=y1 {
                    let Some(b) = read.get(w, [x, y, z]) else {
                        return false;
                    };
                    if b == Block::Air || (y < y0 && !b.tall_barrier()) {
                        continue;
                    }
                    let base = [x, y, z];
                    let obstacle = if avoid_hazards && self.unsafe_cell(b) {
                        Block::Stone
                    } else {
                        b
                    };
                    if read
                        .collision(w, base, obstacle)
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

impl crate::life::Actor {
    /// Resistance scales attack impulses before the collision sweep.
    /// Mechanical pushes and route clearance still use the full body.
    pub(in crate::life) fn knockback(&mut self, w: &mut World, target: Point, terminal: bool) {
        if matches!(self.body, Body::Creature(Creature::Shulker)) {
            return;
        }
        let scale = if self.glow_squid() {
            0.15
        } else if matches!(self.body, Body::Creature(k) | Body::Young(k) if k.nautilus()) {
            0.7
        } else {
            1.
        };
        let target = if scale < 1. {
            std::array::from_fn(|i| self.at[i] + (target[i] - self.at[i]) * scale)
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
        if mob.kind.is_display() {
            return;
        }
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
            Body::Creature(kind) => (kind, false),
            Body::Young(kind) => (kind, true),
            _ => return None,
        };
        Some(Mob {
            infected: self.zombie_villager().is_some(),
            form: self.form,
            ..Mob::unowned(kind, self.at, young)
        })
    }

    /// Gusts may reach the edge of the active area. Keep even connected
    /// fence and pane reads on the loaded side of that boundary.
    pub(in crate::life) fn wind_slide(&mut self, w: &mut World, [dx, dz]: [f32; 2]) {
        let Some(mob) = self.collision_body() else {
            return;
        };
        if mob.kind == Creature::Shulker || mob.kind.is_display() {
            return;
        }
        let [x, y, z] = self.at;
        for n in (1..=8).rev() {
            let scale = n as f32 / 8.;
            let target = [x + dx * scale, y, z + dz * scale];
            if mob.slide_with(w, target, false, TerrainRead::Loaded) {
                self.at = target;
                break;
            }
        }
    }

    /// Aim originates at the eyes, independent of the direction of travel.
    pub(in crate::life) fn gaze_height(&self) -> f32 {
        match self.body {
            Body::Creature(
                Creature::Skeleton | Creature::Stray | Creature::Bogged | Creature::Parched,
            ) => 1.74,
            Body::Creature(Creature::Pig) => 0.765,
            Body::Young(Creature::Pig) => 0.40625,
            _ => self.collision_body().map_or(1., |m| m.eye_height()),
        }
    }
}

impl ActorView {
    /// Physical height of this particular resident. Name-tag poses use
    /// the same changing dimensions as targeting and collision checks.
    pub fn body_height(&self) -> Option<f32> {
        self.collision_body().map(Mob::height)
    }

    /// Bounds of visible flames, including young and variant bodies.
    pub fn flame_bounds(&self) -> Option<(f32, f32)> {
        if !self.on_fire() {
            return None;
        }
        if self.saddled() {
            return Some((0.32, 1.3));
        }
        self.collision_body().map(|m| (m.radius(), m.height()))
    }
}

impl Actor {
    pub(in crate::life) fn pressure_body(&self) -> rustcraft_voxel::machines::PressureBody {
        use rustcraft_voxel::machines::PressureBody;
        let Some(mob) = self.collision_body() else {
            return if matches!(self.body, Body::Drop(_)) {
                PressureBody::Pickup
            } else {
                PressureBody::Loose
            };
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
            && !matches!(block, Block::Bedrock | Block::Cactus | Block::TintedGlass)
            && rustcraft_voxel::shape::at(block, [Block::Air; 4], true).full())
}

pub(super) fn open_for_spawn(occupant: Block) -> bool {
    occupant.is_meadow()
        || occupant.launch_id() == 250 && occupant != Block::WitherRose
        || matches!(
            occupant,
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
}

pub(super) fn spawn_point(w: &mut World, p: Cell, kind: Creature) -> Option<Point> {
    spawn_point_for(w, p, Mob::unowned(kind, center(p), false))
}

pub(super) fn spawn_point_for(w: &mut World, p: Cell, mut m: Mob) -> Option<Point> {
    let kind = m.kind;
    let [x, y, z] = p;
    if y <= w.min_y() || y >= w.max_y() {
        return None;
    }
    let floor = w.get(x, y - 1, z);
    let occupant = at(w, p);
    let open = open_for_spawn(occupant);
    let on_mud = kind == Creature::Frog && floor == Block::Mud;
    let on_ice = kind == Creature::PolarBear && floor == Block::Ice;
    if !(on_mud || on_ice || spawn_floor(floor)) || !open {
        return None;
    }
    let top = if on_mud || floor == Block::SoulSand {
        -0.125
    } else {
        0.
    };
    let feet = [x as f32 + 0.5, y as f32 + top, z as f32 + 0.5];
    m.at = feet;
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
                    || b.is_fire()
                    || matches!(
                        b,
                        Block::NetherPortal | Block::EndPortal | Block::Cobweb | Block::Cactus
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
    surface_contact(w, p, radius, low, high).map(|(top, _)| top)
}

// Use the same footprint for the landing height and its material. When
// several faces are level, prefer the block under the animal's center.
pub(super) fn surface_contact(
    w: &mut World,
    p: Point,
    radius: f32,
    low: f32,
    high: f32,
) -> Option<(f32, Block)> {
    surface_contact_read(w, p, radius, low, high, TerrainRead::Generate)
}

pub(super) fn surface_contact_read(
    w: &mut World,
    p: Point,
    radius: f32,
    low: f32,
    high: f32,
    read: TerrainRead,
) -> Option<(f32, Block)> {
    let [x, _, z] = p;
    let mut best = None;
    for ix in (x - radius).floor() as i32..=(x + radius).floor() as i32 {
        for iz in (z - radius).floor() as i32..=(z + radius).floor() as i32 {
            for iy in (low.floor() as i32 - 2..=high.floor() as i32).rev() {
                let b = read.get(w, [ix, iy, iz])?;
                if b == Block::Air {
                    continue;
                }
                for part in read.collision(w, [ix, iy, iz], b).parts() {
                    let top = iy as f32 + f32::from(part.max[1]) / 16.;
                    let center = ix == x.floor() as i32 && iz == z.floor() as i32;
                    if top < low
                        || top > high
                        || best.is_some_and(|(level, _)| level > top || (level == top && !center))
                    {
                        continue;
                    }
                    if [(ix, 0), (iz, 2)].into_iter().all(|(n, axis)| {
                        p[axis] + radius > n as f32 + f32::from(part.min[axis]) / 16.
                            && p[axis] - radius < n as f32 + f32::from(part.max[axis]) / 16.
                    }) {
                        best = Some((top, b));
                    }
                }
            }
        }
    }
    best
}

pub(super) fn fits(w: &mut World, me: Mob, p: Point) -> bool {
    fits_read(w, me, p, me.terrain_read())
}

pub(super) fn fits_read(w: &mut World, me: Mob, p: Point, read: TerrainRead) -> bool {
    fits_to(w, me, p, p[1] + me.height(), read)
}

fn fits_to(w: &mut World, me: Mob, p: Point, top: f32, read: TerrainRead) -> bool {
    clear_except(w, me, p, top, read, |_, _| false)
}

// A widening body can use the intersecting faces to find a clear center.
// Missing terrain, hazards and the world ceiling always block the probe.
pub(super) fn clear_except(
    w: &mut World,
    me: Mob,
    p: Point,
    top: f32,
    read: TerrainRead,
    mut accept: impl FnMut(Cell, &rustcraft_voxel::shape::Bounds) -> bool,
) -> bool {
    let r = me.radius();
    let low = [p[0] - r, p[1], p[2] - r];
    let high = [p[0] + r, top, p[2] + r];
    if high[1] > w.max_y() as f32 {
        return false;
    }
    let [x0, y0, z0] = cell(low);
    let [x1, y1, z1] = cell(high);
    for x in x0..=x1 {
        for z in z0..=z1 {
            for y in y0 - 1..=y1 {
                let Some(b) = read.get(w, [x, y, z]) else {
                    return false;
                };
                if b == Block::Air || (y < y0 && !b.tall_barrier()) {
                    continue;
                }
                if me.unsafe_cell(b) {
                    return false;
                }
                let base = [x, y, z];
                if read.collision(w, base, b).parts().iter().any(|part| {
                    (0..3).all(|i| {
                        low[i] < base[i] as f32 + f32::from(part.max[i]) / 16.
                            && high[i] > base[i] as f32 + f32::from(part.min[i]) / 16.
                    }) && !accept(base, part)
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
pub(super) fn landing(w: &mut World, me: Mob, dest: Point, down: f32, up: f32) -> Option<Point> {
    walking_landing(w, me, dest, down, up, false)
}

/// Underwater support belongs to navigation only. Spawning and
/// teleportation still require dry feet.
pub(super) fn walking_landing(
    w: &mut World,
    me: Mob,
    dest: Point,
    down: f32,
    up: f32,
    submerged: bool,
) -> Option<Point> {
    walking_landing_read(w, me, dest, down, up, submerged, me.terrain_read())
}

pub(super) fn walking_landing_read(
    w: &mut World,
    me: Mob,
    mut dest: Point,
    down: f32,
    up: f32,
    submerged: bool,
    read: TerrainRead,
) -> Option<Point> {
    let low = dest[1] - down;
    let high = dest[1] + up;
    let y = if let Some(y) = light_floor(w, me.kind, dest, low) {
        y
    } else {
        // Rails can extend above their own cell. Testing just below the
        // contact plane would mistake the top half of a fence for air.
        let (y, support) = surface_contact_read(w, dest, me.radius(), low, high, read)?;
        if matches!(support.launch_id(), 81 | 85 | 107 | 113) {
            return None;
        }
        surface_contact_read(w, dest, 0.001, low, high, read)?;
        y
    };
    dest[1] = y;
    let floor = read.get(w, cell(above(dest, -0.01)))?;
    let feet = read.get(w, cell(dest))?;
    if matches!(floor.launch_id(), 81 | 85 | 107 | 113)
        || me.kind == Creature::Goat && (floor == Block::PowderSnow || feet == Block::PowderSnow)
        || feet.is_fluid() && !(submerged && feet.is_water())
        || !fits_read(w, me, dest, read)
    {
        return None;
    }
    Some(dest)
}

pub(super) fn on_lava(w: &World, p: Point) -> bool {
    matches!(
        w.loaded_block(cell(above(p, -0.01))),
        Some(b) if b.is_lava()
    )
}

// Some creatures can walk on surfaces that have no collision for other bodies.
pub(super) fn light_floor(w: &mut World, kind: Creature, p: Point, low: f32) -> Option<f32> {
    if kind == Creature::Strider {
        let surface = p[1].floor();
        return (surface >= low && on_lava(w, [p[0], surface, p[2]])).then_some(surface);
    }
    if !matches!(
        kind,
        Creature::Silverfish | Creature::Frostbite | Creature::Endermite
    ) {
        return None;
    }
    let [x, y, z] = cell(p);
    (y as f32 >= low && w.get(x, y - 1, z) == Block::PowderSnow).then_some(y as f32)
}

pub(super) fn floor_here(w: &mut World, me: Mob) -> Option<f32> {
    light_floor(w, me.kind, me.at, me.at[1] - 0.3)
        .or_else(|| floor_contact(w, me).map(|(top, _)| top))
}

pub(super) fn step_vibrates(w: &mut World, me: Mob, to: Point) -> bool {
    if cell(me.at) == cell(to) {
        return false;
    }
    // One side of a wide foot can walk along a slab while its center is
    // above a lower carpet. Only the surface touching the foot counts.
    let y = to[1];
    surface_contact_read(
        w,
        to,
        me.radius(),
        y - 0.001,
        y + 0.001,
        TerrainRead::Loaded,
    )
    .is_some_and(|(_, b)| !b.dampens_vibrations())
}

pub(super) fn floor_contact(w: &mut World, me: Mob) -> Option<(f32, Block)> {
    surface_contact_read(
        w,
        me.at,
        me.radius(),
        me.at[1] - 0.3,
        me.at[1] + 0.001,
        me.terrain_read(),
    )
}

#[test]
fn a_step_uses_the_slab_at_the_edge_of_the_footprint() {
    let mut w = World::new(7);
    let cow = Mob::unowned(Creature::Cow, [4.875, 116.5, 3.95], false);
    let to = [4.875, 116.5, 4.05];
    for (center, edge, audible) in [
        (Block::WhiteCarpet, Block::Slab, true),
        (Block::SnowLayer2, Block::BlackWoolSlab, false),
    ] {
        for z in 3..=4 {
            w.set(4, 115, z, Block::Stone);
            w.set(4, 116, z, center);
            w.set(5, 116, z, edge);
        }
        assert_eq!(landing(&mut w, cow, to, 1., 1.), Some(to));
        assert_eq!(step_vibrates(&mut w, cow, to), audible);
        assert!(!step_vibrates(&mut w, cow, cow.at));
        assert!(!step_vibrates(&mut w, cow, above(to, 0.1)));
    }
}

#[test]
fn a_bobbing_follower_cannot_climb_onto_a_fence_from_the_water() {
    let mut w = World::new(7);
    w.set(0, 115, 0, Block::Water);
    w.set(1, 115, 0, Block::Fence);
    let dest = [1.5, 116.1, 0.5];
    for kind in [Creature::Wolf, Creature::Cow] {
        let me = Mob::unowned(kind, [0.5, 116.1, 0.5], false);
        assert_eq!(
            surface_contact(&mut w, dest, me.radius(), 115., 117.),
            Some((116.5, Block::Fence))
        );
        assert_eq!(landing(&mut w, me, dest, 1.25, 1.001), None);
        w.set(1, 115, 0, Block::Stone);
        assert_eq!(
            landing(&mut w, me, dest, 1.25, 1.001),
            Some([1.5, 116., 0.5])
        );
        w.set(1, 115, 0, Block::Fence);
    }
}

#[test]
fn silverfish_cross_powder_snow_while_pigs_sink() {
    let mut w = World::new(7);
    w.set(0, 116, 0, Block::PowderSnow);
    w.set(0, 115, 0, Block::Stone);
    let feet = [0.5, 117., 0.5];
    let bug = Mob::unowned(Creature::Silverfish, feet, false);
    assert_eq!(floor_here(&mut w, bug), Some(117.));
    assert_eq!(landing(&mut w, bug, feet, 1.25, 1.), Some(feet));
    assert_eq!(
        floor_here(&mut w, Mob::unowned(Creature::Pig, feet, false)),
        None
    );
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
fn sea_lanterns_exclude_monsters_even_when_the_floor_has_a_full_face() {
    use Block::*;
    let mut w = World::new(71);
    for floor in [
        Prismarine,
        PrismarineBricks,
        DarkPrismarine,
        SeaLantern,
        Glowstone,
    ] {
        w.set(0, 115, 0, floor);
        for kind in [Creature::Zombie, Creature::Slime] {
            assert_eq!(
                spawn_point(&mut w, [0, 116, 0], kind).is_some(),
                matches!(floor, Prismarine | PrismarineBricks | DarkPrismarine),
                "{kind:?} on {floor:?}"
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

#[test]
fn copper_sight_follows_the_opening_on_either_side_of_a_post() {
    let mut w = World::new(216);
    for m in 0..8 {
        for wet in [false, true] {
            for id in [226, 227] {
                let b = Block::from_item(id, m).unwrap().with_waterlogged(wet);
                w.set(16, 115, 0, b);
                for x in [16.25, 16.5, 16.75] {
                    let start = [x, 115.5, -0.5];
                    let end = [x, 115.5, 1.5];
                    let gap = id == 226 && x != 16.5;
                    assert_eq!(clear_line(&mut w, start, end), gap, "{b:?} x={x}");
                    assert_eq!(clear_line(&mut w, end, start), gap);
                    assert_eq!(arrows::contact(&mut w, start, [0., 0., 2.]).is_none(), gap);
                }
            }
        }
    }
}

#[test]
fn copper_arrow_and_sight_follow_the_arm_gained_from_a_stair_corner() {
    let mut w = World::new(216);
    w.set(16, 115, 0, Block::WetWaxedWeatheredCopperBars);
    w.set(15, 115, 0, Block::CutCopperStairsNorth);
    let start = [16.25, 115.5, -0.5];
    for (turn, closed) in [
        (Block::WetWaxedCutCopperStairsEast, true),
        (Block::Air, false),
    ] {
        w.set(15, 115, 1, turn);
        let hit = arrows::contact(&mut w, start, [0., 0., 2.]);
        assert_eq!(hit.map(|h| h.support), closed.then_some([16, 115, 0]));
        assert_eq!(clear_line(&mut w, start, [16.25, 115.5, 1.5]), !closed);
    }
}

#[test]
fn copper_profiles_leave_only_unoccupied_layers_visible() {
    let mut w = World::new(216);
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 224 | 225))
    {
        w.set(16, 115, 0, b);
        let upper = b.is_upper_slab() || b.is_upper_stair();
        for y in [115.25, 115.75] {
            let open = !b.is_double_slab() && (y < 115.5) == upper;
            // Trace across the low tread, perpendicular to the rise.
            let (start, delta) = match b.stair().map(|s| s.facing) {
                Some(0) => ([15.5, y, 0.75], [2., 0., 0.]),
                Some(1) => ([16.25, y, -0.5], [0., 0., 2.]),
                Some(2) => ([15.5, y, 0.25], [2., 0., 0.]),
                _ => ([16.75, y, -0.5], [0., 0., 2.]),
            };
            let end = std::array::from_fn(|i| start[i] + delta[i]);
            assert_eq!(clear_line(&mut w, start, end), open, "{b:?} y={y}");
            assert_eq!(arrows::contact(&mut w, start, delta).is_none(), open);
        }
    }
}

/// Check a proposed body against loaded collision shapes only. Treat
/// an absent column as a boundary for flight and swimming decisions.
pub(super) fn loaded_space(w: &World, p: Point, r: f32, height: f32) -> bool {
    let body = rustcraft_voxel::machines::PressureBody::Creature { radius: r, height };
    let low = [p[0] - r, p[1], p[2] - r];
    let high = [p[0] + r, p[1] + height, p[2] + r];
    if low[1] < w.min_y() as f32 || high[1] > w.max_y() as f32 {
        return false;
    }
    let [x0, y0, z0] = cell(low);
    let [x1, y1, z1] = cell(high);
    for x in x0..=x1 {
        for z in z0..=z1 {
            for y in (y0 - 1).max(w.min_y())..=y1.min(w.max_y() - 1) {
                let q = [x, y, z];
                let Some(b) = w.loaded_block(q) else {
                    return false;
                };
                if b == Block::Air || (y < y0 && !b.tall_barrier()) {
                    continue;
                }
                let s = rustcraft_voxel::shape::resolve(b, q, true, |n| {
                    w.loaded_block(n).unwrap_or(Block::Stone)
                });
                if body.intersects_shape(p, q, &s) {
                    return false;
                }
            }
        }
    }
    true
}
