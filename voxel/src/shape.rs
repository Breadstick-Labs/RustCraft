//! Local bounds use sixteenths of a block. They are shared by collision,
//! picking and the mesh builder so partial blocks have a single definition.
use crate::Block;
use glam::Vec3;
mod garden;
mod signs;
mod statue;
mod walls;
pub use garden::{moss_edges, moss_supports};
pub use walls::{WallForm, WallGrowth, wall_stack};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bounds {
    pub min: [u8; 3],
    pub max: [u8; 3],
}
impl Bounds {
    pub(crate) const FULL: Self = Self {
        min: [0; 3],
        max: [16; 3],
    };
    pub fn overlaps(self, low: Vec3, high: Vec3) -> bool {
        let a = Vec3::from_array(self.min.map(|v| f32::from(v) / 16.));
        let b = Vec3::from_array(self.max.map(|v| f32::from(v) / 16.));
        a.cmplt(high).all() && b.cmpgt(low).all()
    }
    pub fn ray(self, origin: Vec3, dir: Vec3, reach: f32) -> Option<f32> {
        self.intersection(origin, dir, reach).map(|(t, _)| t)
    }
    pub(crate) fn intersection(self, origin: Vec3, dir: Vec3, reach: f32) -> Option<(f32, usize)> {
        self.sweep(origin, dir, reach, 0.)
    }
    pub(crate) fn sweep(
        self,
        origin: Vec3,
        dir: Vec3,
        reach: f32,
        radius: f32,
    ) -> Option<(f32, usize)> {
        let mut face = None;
        let (mut enter, mut exit) = (0f32, reach);
        for i in 0..3 {
            let lo = self.min[i] as f32 / 16. - radius;
            let hi = self.max[i] as f32 / 16. + radius;
            if dir[i].abs() < 0.000001 {
                if origin[i] < lo || origin[i] > hi {
                    return None;
                }
            } else {
                let a = (lo - origin[i]) / dir[i];
                let b = (hi - origin[i]) / dir[i];
                if a.min(b) > enter || (face.is_none() && a.min(b) == enter) {
                    face = Some(i);
                    enter = a.min(b);
                }
                exit = exit.min(a.max(b));
                if exit < enter {
                    return None;
                }
            }
        }
        Some((enter, face.unwrap_or(0)))
    }
}

#[derive(Clone, Copy)]
pub struct Shape {
    parts: [Bounds; 9],
    count: usize,
}
impl Shape {
    pub fn from_bounds(bounds: Bounds) -> Self {
        let mut shape = Self::empty();
        shape.add(bounds.min, bounds.max);
        shape
    }
    pub fn parts(&self) -> &[Bounds] {
        &self.parts[..self.count]
    }
    fn empty() -> Self {
        Self {
            parts: [Bounds::FULL; 9],
            count: 0,
        }
    }
    fn add(&mut self, min: [u8; 3], max: [u8; 3]) {
        self.parts[self.count] = Bounds { min, max };
        self.count += 1;
    }
    // The full half and partial layer do not overlap. Combine adjacent
    // quarters to keep straight stairs identical to the legacy two boxes.
    fn layer(&mut self, mut mask: u8, y: u8) {
        if mask == 15 {
            self.add([0, y, 0], [16, y + 8, 16]);
            return;
        }
        for (pair, x, z, width, depth) in [
            (3, 0, 0, 16, 8),
            (12, 0, 8, 16, 8),
            (5, 0, 0, 8, 16),
            (10, 8, 0, 8, 16),
        ] {
            if mask & pair == pair {
                self.add([x, y, z], [x + width, y + 8, z + depth]);
                mask ^= pair;
            }
        }
        while mask != 0 {
            let corner = mask.trailing_zeros() as u8;
            mask &= mask - 1;
            let (x, z) = (8 * (corner & 1), 8 * (corner >> 1));
            self.add([x, y, z], [x + 8, y + 8, z + 8]);
        }
    }

    pub fn bounds(&self) -> Option<Bounds> {
        self.parts().iter().copied().reduce(|a, b| Bounds {
            min: std::array::from_fn(|i| a.min[i].min(b.min[i])),
            max: std::array::from_fn(|i| a.max[i].max(b.max[i])),
        })
    }

    pub fn full(&self) -> bool {
        self.parts() == [Bounds::FULL]
    }
}
fn joins(block: Block, neighbor: Block, side: usize) -> bool {
    if neighbor.launch_id() == 4389 {
        return false;
    }
    if matches!(block.launch_id(), 160 | 226) {
        // New bars and colored panes join any pane, bar or wall, or the full
        // face toward the pane. A nearby post alone is not a wall.
        let offsets = [[-1, 0, 0], [1, 0, 0], [0, 0, -1], [0, 0, 1]];
        return neighbor.is_wall()
            || matches!(neighbor.launch_id(), 101 | 102 | 160 | 226)
            || (neighbor.is_solid()
                && !matches!(neighbor.launch_id(), 18 | 86 | 91 | 103 | 4256)
                && full_face(neighbor, offsets[side]));
    }
    if matches!(block.launch_id(), 101 | 102) {
        neighbor == block
            || neighbor == Block::Glass
            || (neighbor.is_solid()
                && !matches!(
                    neighbor.launch_id(),
                    85 | 107 | 113 | 203 | 213 | 214 | 249 | 254 | 4173 | 4235 | 4237..=4239 | 4309..=4316 | 4328 | 4354..=4366 | 4387 | 4388
                ))
    } else {
        let offsets = [[-1, 0, 0], [1, 0, 0], [0, 0, -1], [0, 0, 1]];
        neighbor.launch_id() == block.launch_id()
            // The projecting head keeps the existing arm and pickup
            // exclusion during a stroke, including at the shaft edge.
            || neighbor.launch_id() == 34
            || (neighbor.launch_id() == 107 && neighbor.rotation() % 2 == side / 2)
            || (neighbor.is_solid()
                && !neighbor.is_wall()
                && !matches!(
                    neighbor.launch_id(),
                    18 | 20 | 85 | 101 | 102 | 107 | 113 | 160 | 226 | 253 | 4227
                )
                && full_face(neighbor, offsets[side]))
    }
}
pub fn connected(b: Block) -> bool {
    b.stair().is_some()
        || b.is_wall()
        || matches!(
            b.launch_id(),
            85 | 101 | 102 | 107 | 113 | 160 | 189 | 226 | 4302
        )
}

/// West, east, north, south. Stair turns use only the four raw
/// neighbors and never ask for a neighbor's connections.
pub fn horizontal([x, y, z]: [i32; 3], mut read: impl FnMut([i32; 3]) -> Block) -> [Block; 4] {
    [[x - 1, y, z], [x + 1, y, z], [x, y, z - 1], [x, y, z + 1]].map(&mut read)
}

/// Normal fire clings to adjacent fuel above an open floor. Zero means
/// the usual crossed flame. Read offsets relative to the fire cell.
pub fn fire_faces(mut neighbor: impl FnMut([i32; 3]) -> Block) -> u8 {
    let down = [0, -1, 0];
    let floor = neighbor(down);
    if floor.feeds_fire() || full_face(floor, down) {
        return 0;
    }
    let mut faces = 0;
    for (i, offset) in Block::FACE_OFFSETS.into_iter().enumerate() {
        if offset != down && neighbor(offset).feeds_fire() {
            faces |= 1 << i;
        }
    }
    faces
}

fn face_panels(faces: u8) -> Shape {
    let mut shape = Shape::empty();
    for (i, offset) in Block::FACE_OFFSETS.into_iter().enumerate() {
        if faces & (1 << i) != 0 {
            shape.add(
                offset.map(|v| if v > 0 { 15 } else { 0 }),
                offset.map(|v| if v < 0 { 1 } else { 16 }),
            );
        }
    }
    shape
}

/// World and projected placement shapes share the same connection rules.
/// Posts see a neighboring stair as a wall only on its resolved full faces.
pub fn resolve(
    block: Block,
    cell: [i32; 3],
    collision: bool,
    mut read: impl FnMut([i32; 3]) -> Block,
) -> Shape {
    if !collision && block == Block::WallSign {
        return signs::original_wall(horizontal(cell, read));
    }
    if !collision && block.fire_age().is_some() {
        let faces = fire_faces(|d| read(std::array::from_fn(|i| cell[i] + d[i])));
        if faces != 0 {
            return face_panels(faces);
        }
    }
    if block.launch_id() == 189 {
        let edges = if collision {
            [0; 4]
        } else {
            moss_edges(block, cell, read)
        };
        return garden::carpet(block, edges);
    }
    if block == Block::ChorusPlant {
        let [x, y, z] = cell;
        return chorus(
            horizontal(cell, &mut read),
            read([x, y - 1, z]),
            read([x, y + 1, z]),
        );
    }
    if block.is_wall() {
        return walls::column(cell, collision, read);
    }
    let mut neighbors = [Block::Air; 4];
    if connected(block) {
        neighbors = horizontal(cell, &mut read);
        if block.stair().is_none() {
            for (b, offset) in
                neighbors
                    .iter_mut()
                    .zip([[-1, 0, 0], [1, 0, 0], [0, 0, -1], [0, 0, 1]])
            {
                if b.stair().is_some() {
                    let q = std::array::from_fn(|i| cell[i] + offset[i]);
                    *b = if full_face_with(*b, offset, horizontal(q, &mut read)) {
                        Block::Stone
                    } else {
                        Block::Air
                    };
                }
            }
        }
    }
    let mut shape = at(block, neighbors, collision);
    if block.launch_id() == 203 {
        // Stable across all heights, including a shoot growing into a stalk.
        let hash = crate::climate::hash(0x4ac6, cell[0].into(), 0, cell[2].into());
        for part in &mut shape.parts[..shape.count] {
            for (axis, bits) in [(0, hash), (2, hash >> 8)] {
                let shift = (bits % 9) as u8;
                part.min[axis] = part.min[axis] + shift - 4;
                part.max[axis] = part.max[axis] + shift - 4;
            }
        }
    }
    shape
}

/// Partition the space around the post and rails, or the single gap
/// next to a wooden hatch. These cells never overlap. The four edge
/// strips are split at an attached rail only when the rail is present.
pub fn fixture_water(block: Block, shape: &Shape) -> impl Iterator<Item = Bounds> {
    let mut free = [Bounds::default(); 20];
    let mut n = 0;
    let mut add = |min, max| {
        free[n] = Bounds { min, max };
        n += 1;
    };
    if matches!(block.launch_id(), 96 | 229 | 4275) {
        let panel = shape.parts()[0];
        let mut empty = Bounds::FULL;
        for axis in 0..3 {
            if panel.min[axis] > 0 {
                empty.max[axis] = panel.min[axis];
            }
            if panel.max[axis] < 16 {
                empty.min[axis] = panel.max[axis];
            }
        }
        add(empty.min, empty.max);
    } else if block.launch_id() == 85 {
        let post = shape.parts()[0];
        for (axis, forward) in [(0, false), (0, true), (2, false), (2, true)] {
            let across = 2 - axis;
            let mut lo = [0; 3];
            let mut hi = [16; 3];
            if axis == 0 {
                lo[2] = post.min[2];
                hi[2] = post.max[2];
            }
            if forward {
                lo[axis] = post.max[axis];
            } else {
                hi[axis] = post.min[axis];
            }
            let mut rails = shape.parts()[1..]
                .iter()
                .filter(move |r| r.min[axis] == lo[axis] && r.max[axis] == hi[axis]);
            if let Some(first) = rails.next() {
                let mut left = hi;
                left[across] = first.min[across];
                add(lo, left);
                let mut right = lo;
                right[across] = first.max[across];
                add(right, hi);
                lo[across] = first.min[across];
                hi[across] = first.max[across];
                for rail in std::iter::once(first).chain(rails) {
                    hi[1] = rail.min[1];
                    add(lo, hi);
                    lo[1] = rail.max[1];
                }
                hi[1] = 16;
            }
            add(lo, hi);
        }
    }
    free.into_iter().take(n)
}

/// Solid volume added by placing a stair or changing an adjacent turn.
pub fn octants(mask: u8) -> Shape {
    let mut result = Shape::empty();
    result.layer(mask & 15, 0);
    result.layer(mask >> 4, 8);
    result
}

/// Actual water volume in a stair, before clipping at the surface.
pub fn stair_water(block: Block, neighbors: [Block; 4]) -> Shape {
    let mut result = Shape::empty();
    if let Some(stair) = block.stair()
        && stair.wet
    {
        result.layer(
            15 ^ stair.quadrants(neighbors),
            if stair.upper { 0 } else { 8 },
        );
    }
    result
}

/// Represent a single unplaced item. Panes and bars are sheets, and
/// wall attachments are centered until they have a supporting neighbor.
/// Fences show one segment with both rails so the item reads at slot size.
pub fn item(block: Block) -> Shape {
    // The slot and hand look toward the north. Keep the high side at
    // the back so both treads show, independent of placement facing.
    if let Some(stair) = block.stair() {
        return at(stair.block(0, false, false), [Block::Air; 4], false);
    }
    let mut shape = Shape::empty();
    match block.launch_id() {
        65 | 101 | 102 | 160 | 226 => shape.add([0, 0, 7], [16, 16, 9]),
        50 | 75 | 76 | 223 | 4176 => shape.add([7, 0, 7], [9, 11, 9]),
        _ if block.is_wall() => return walls::item(),
        85 | 113 => {
            shape = at(block, [block, block, Block::Air, Block::Air], false);
            // Draw the far rails behind the post in the inventory.
            shape.parts[..shape.count].sort_unstable_by_key(|b| b.min[0]);
        }
        _ => return at(block, [Block::Air; 4], false),
    }
    shape
}

/// Single, opaque boxes that cover the entire floor of a cell. Their
/// top surfaces can be merged at this height (in sixteenths).
pub const fn layer_height(block: Block) -> Option<u8> {
    if block.is_lower_slab() {
        return Some(8);
    }
    match block.launch_id() {
        4329 | 4332 | 4333 => Some(8),
        60 | 185 => Some(15),
        // The eighth layer is drawn as a full cube so buried faces are culled.
        78 if !matches!(block, Block::SnowLayer8) => Some(2 * block.snow_layers().unwrap()),
        171 | 188 => Some(1),
        189 if matches!(block, Block::PaleMossCarpet) => Some(1),
        88 | 156 => Some(14),
        116 => Some(12),
        120 => Some(END_FRAME_HEIGHT),
        _ => None,
    }
}

pub const END_FRAME_HEIGHT: u8 = 13;

/// The inserted Eye rises from the middle of the socket. The rim
/// stays at frame height so it is still possible to stand on an edge.
pub(crate) fn filled_frame() -> Shape {
    let mut shape = Shape::empty();
    shape.add([0; 3], [16, END_FRAME_HEIGHT, 16]);
    shape.add([4, END_FRAME_HEIGHT, 4], [12, 16, 12]);
    shape
}

/// The contained water is visible and pickable through the opening.
/// Keep it out of the solid shell used by collision and terrain meshes.
pub fn cauldron_water(block: Block) -> Option<Bounds> {
    block.cauldron_level()?;
    cauldron_contents(block)
}

/// Contents share a surface height but only water can fill a bottle.
pub fn cauldron_contents(block: Block) -> Option<Bounds> {
    let level = block.cauldron_fill()?;
    (level > 0).then_some(Bounds {
        min: [2, 5, 2],
        max: [14, 5 + 3 * level, 14],
    })
}

// A stair's back is the union of two rectangles. A bounding box alone
// would treat its open front and the narrow rod on a piston as full too.
pub fn full_face(base: Block, offset: [i32; 3]) -> bool {
    full_face_with(base, offset, [Block::Air; 4])
}

/// Offset points from the supported item to this base.
pub fn full_face_with(base: Block, offset: [i32; 3], neighbors: [Block; 4]) -> bool {
    let (depth, across, along) = match offset {
        [1 | -1, 0, 0] => (0, 1, 2),
        [0, 1 | -1, 0] => (1, 0, 2),
        [0, 0, 1 | -1] => (2, 0, 1),
        _ => return false,
    };
    // Honey retains full attachment faces despite its inset collision box.
    let shape = at(base, neighbors, base != Block::HoneyBlock);
    if shape.full() {
        return true;
    }
    let mut rows = [0u16; 16];
    for bounds in shape.parts() {
        let touches = if offset[depth] < 0 {
            bounds.max[depth] == 16
        } else {
            bounds.min[depth] == 0
        };
        if !touches {
            continue;
        }
        let bits = (1u32 << bounds.max[across].min(16)) - (1u32 << bounds.min[across].min(16));
        let from = usize::from(bounds.min[along].min(16));
        let to = usize::from(bounds.max[along].min(16));
        for row in &mut rows[from..to] {
            *row |= bits as u16;
        }
    }
    rows == [u16::MAX; 16]
}

/// The same floor rule for placement, slopes and redstone steps.
pub fn supports_trail(base: Block, part: Block) -> bool {
    base.is_solid()
        && match base.launch_id() {
            18 | 26 | 85 | 101 | 102 | 107 | 113 | 160 | 226 | 4173 => false,
            _ if base.is_wall() => false,
            88 | 156 => true,
            118 => matches!(part.launch_id(), 27 | 28 | 66 | 211),
            210 => matches!(part.launch_id(), 27 | 28 | 55 | 66 | 211),
            _ => full_face(base, [0, -1, 0]),
        }
}

/// Distance in sixteenths that dust sits below its saved cell. Only
/// these two recessed surfaces can support a redstone trail.
pub const fn wire_recess(base: Block) -> u8 {
    match base {
        Block::SoulSand | Block::Mud => 16 - layer_height(base).unwrap(),
        _ => 0,
    }
}

/// Passive signal transmission, dust steps and bat roosts use the same
/// resting shape. Machines additionally check for an open shulker lid.
pub fn conducts_redstone(b: Block) -> bool {
    use Block::*;
    match b {
        // Both recessed floors carry power in either direction.
        SoulSand | Mud => true,
        // Transparent conductors, including every spawner, vault and test pose.
        SlimeBlock | MangroveRoots | WetMangroveRoots | Barrier | WetBarrier => true,
        _ if b.is_shulker_box() || matches!(b.launch_id(), 52 | 4318 | 4319 | 4400) => true,
        Glowstone | SeaLantern | TintedGlass | RedstoneBlock | MovingPiston | DragonEgg => false,
        // Pistons, TNT and observers keep this rule in every orientation and state.
        _ if matches!(b.launch_id(), 29 | 33 | 46 | 4286) || b.copper_bulb().is_some() => false,
        _ => b.is_solid() && crate::lighting::opacity(b) == 15 && at(b, [Air; 4], true).full(),
    }
}

/// Does dust bridge this one-block step? A transparent riser can carry
/// power uphill, while a conductive one can also feed the lower wire.
pub(crate) fn wire_step(
    [x, y, z]: [i32; 3],
    [sx, _, sz]: [i32; 3],
    down: bool,
    mut read: impl FnMut([i32; 3]) -> Block,
) -> bool {
    let riser = read([sx, y, sz]);
    (!down || conducts_redstone(riser))
        && supports_trail(riser, Block::RedstoneWire)
        && supports_trail(read([x, y - 1, z]), Block::RedstoneWire)
        && !conducts_redstone(read([x, y + 1, z]))
}

/// Each climbing strand belongs to the lower dust cell. Use the same strips
/// for world geometry, selection and the authoritative mining ray.
pub fn wire_faces(
    [x, y, z]: [i32; 3],
    mut read: impl FnMut([i32; 3]) -> Block,
) -> impl Iterator<Item = Bounds> {
    [[1, 0], [-1, 0], [0, 1], [0, -1]]
        .into_iter()
        .filter_map(move |[dx, dz]| {
            let high = [x + dx, y + 1, z + dz];
            if read(high).launch_id() != 55 || !wire_step([x, y, z], high, false, &mut read) {
                return None;
            }
            let axis = if dx != 0 { 0 } else { 2 };
            let mut face = Bounds {
                min: [7, 0, 7],
                max: [9, 16, 9],
            };
            face.min[axis] = if dx + dz > 0 { 15 } else { 0 };
            face.max[axis] = face.min[axis] + 1;
            Some(face)
        })
}

fn chorus([west, east, north, south]: [Block; 4], below: Block, above: Block) -> Shape {
    let mut shape = Shape::empty();
    shape.add([3; 3], [13; 3]);
    for (face, b) in [west, east, below, above, north, south]
        .into_iter()
        .enumerate()
    {
        if matches!(b.launch_id(), 4301 | 4302) || (face == 2 && b == Block::EndStone) {
            let (mut low, mut high) = ([3; 3], [13; 3]);
            let axis = face / 2;
            (low[axis], high[axis]) = if face % 2 == 0 { (0, 3) } else { (13, 16) };
            shape.add(low, high);
        }
    }
    shape
}

pub fn at(block: Block, neighbors: [Block; 4], collision: bool) -> Shape {
    let mut shape = Shape::empty();
    let id = block.launch_id();
    if block.is_air() || id == 4390 {
        return shape;
    }
    if !collision && block == Block::StructureVoid {
        shape.add([5; 3], [11; 3]);
        return shape;
    }
    // Feet sink through the top layer. The selection and rendered faces
    // continue to reach the full depth, including for a single layer.
    if collision && let Some(count) = block.snow_layers() {
        if count > 1 {
            shape.add([0; 3], [16, 2 * (count - 1), 16]);
        }
        return shape;
    }
    if !block.is_solid() && collision && !matches!(id, 64 | 71 | 96 | 111 | 228 | 229 | 4275) {
        return shape;
    }
    if block == Block::ChorusPlant {
        return chorus(neighbors, Block::Air, Block::Air);
    }
    if let Some((_, bottom, _)) = block.scaffolding() {
        // The controller resolves one-way decks during descent. Ordinary
        // picking reaches through the open frame between the four uprights.
        // Emit from bottom to top for the inventory painter.
        if bottom {
            shape.add([0; 3], [16, 2, 16]);
        }
        let base = if bottom { 2 } else { 0 };
        for x in [0, 14] {
            for z in [0, 14] {
                shape.add([x, base, z], [x + 2, 14, z + 2]);
            }
        }
        shape.add([0, 14, 0], [16, 16, 16]);
        return shape;
    }
    if let Some((turn, large)) = block.shelf() {
        let (margin, depth, bottom) = if large { (0, 14, 4) } else { (2, 8, 6) };
        let (mut lo, mut hi) = ([margin, bottom, margin], [16 - margin, 10, 16 - margin]);
        let axis = if turn % 2 == 0 { 2 } else { 0 };
        (lo[axis], hi[axis]) = if matches!(turn, 0 | 3) {
            (16 - depth, 16)
        } else {
            (0, depth)
        };
        shape.add(lo, hi);
        return shape;
    }
    if id == 4334 {
        for face in block.sculk_faces() {
            shape.add(
                face.map(|d| if d > 0 { 15 } else { 0 }),
                face.map(|d| if d < 0 { 1 } else { 16 }),
            );
        }
        return shape;
    }
    if block.is_garden() {
        return garden::shape(block, neighbors, collision);
    }
    if let Some(mask) = block.lichen_faces() {
        for (bit, face) in Block::LICHEN_FACES.into_iter().enumerate() {
            if mask & (1 << bit) != 0 {
                shape.add(
                    face.map(|v| if v > 0 { 15 } else { 0 }),
                    face.map(|v| if v < 0 { 1 } else { 16 }),
                );
            }
        }
        return shape;
    }
    match id {
        4381 => shape.add([5, 5, 5], [11, 11, 11]),
        4373 => shape.add([3, 0, 3], [13, 10, 13]),
        4374 => shape.add([0, 0, 0], [16, 1, 16]),
        4375 => shape.add([1, 0, 2], [15, 16, 14]),
        4376 if matches!(block.turtle_eggs(), Some((1, _))) => shape.add([3, 0, 3], [12, 7, 12]),
        4376 => shape.add([1, 0, 1], [15, 7, 15]),
        _ => {}
    }
    if matches!(id, 4373..=4376 | 4381) {
        return shape;
    }
    if let Some(count) = block.pickle_count() {
        let margin = [6, 3, 2, 2][usize::from(count - 1)];
        shape.add(
            [margin, 0, margin],
            [16 - margin, if count == 4 { 7 } else { 6 }, 16 - margin],
        );
        return shape;
    }
    if matches!(id, 4279 | 4280 | 4282 | 4283) {
        let height = match block {
            Block::Seagrass => 12,
            Block::TallSeagrassUpper => 14,
            _ if id == 4279 => 9,
            _ => 16,
        };
        let margin = if id >= 4282 { 2 } else { 0 };
        shape.add([margin, 0, margin], [16 - margin, height, 16 - margin]);
        return shape;
    }
    if let Some(coral) = block.coral()
        && let Some(anchor) = coral.support()
    {
        // Selection only. The support offset fixes the back of a wall fan.
        match anchor {
            [0, 0, 1] => shape.add([0, 4, 5], [16, 12, 16]),
            [-1, 0, 0] => shape.add([0, 4, 0], [11, 12, 16]),
            [0, 0, -1] => shape.add([0, 4, 0], [16, 12, 11]),
            [1, 0, 0] => shape.add([5, 4, 0], [16, 12, 16]),
            _ if id == 215 => shape.add([2, 0, 2], [14, 15, 14]),
            _ => shape.add([2, 0, 2], [14, 4, 14]),
        }
        return shape;
    }
    if let Some(pose) = block.copper_statue() {
        return statue::statue(pose);
    }
    if let Some(banner) = block.banner() {
        // The fabric may overlap the next cell, but only the anchored
        // cell is selectable. A wall panel hangs from its upper cell.
        match (banner.wall, banner.rotation) {
            (false, _) => shape.add([4, 0, 4], [12, 16, 12]),
            (true, 0) => shape.add([0, 0, 0], [16, 13, 2]),
            (true, 4) => shape.add([14, 0, 0], [16, 13, 16]),
            (true, 8) => shape.add([0, 0, 14], [16, 13, 16]),
            (true, _) => shape.add([0, 0, 0], [2, 13, 16]),
        }
        return shape;
    }
    if let Some(sign) = block.sign() {
        return signs::board(sign, collision);
    }
    if let Some((count, _)) = block.candle() {
        // Selection and collision enclose the cluster, excluding flames.
        match count {
            1 => shape.add([7, 0, 7], [9, 6, 9]),
            2 => shape.add([5, 0, 6], [11, 6, 9]),
            3 => shape.add([5, 0, 6], [10, 6, 11]),
            _ => shape.add([5, 0, 5], [11, 6, 10]),
        }
        return shape;
    }
    if block.is_campfire() {
        shape.add([0; 3], [16, 7, 16]);
        return shape;
    }
    if let Some(hanging) = block.lantern_hanging() {
        let y = u8::from(hanging);
        shape.add([5, y, 5], [11, y + 7, 11]);
        shape.add([6, y + 7, 6], [10, y + 9, 10]);
        return shape;
    }
    if let Some(axis) = block.chain_axis() {
        let mut lo = [6; 3];
        let mut hi = [10; 3];
        lo[axis] = 0;
        hi[axis] = 16;
        shape.add(lo, hi);
        return shape;
    }
    if block.propagule() {
        let start = block.hanging_propagule().map_or(0, |age| 12 - 3 * age);
        shape.add([7, start, 7], [9, 16, 9]);
        return shape;
    }
    if let Some(stair) = block.stair() {
        let y = if stair.upper { 8 } else { 0 };
        shape.add([0, y, 0], [16, y + 8, 16]);
        shape.layer(stair.quadrants(neighbors), 8 - y);
        return shape;
    }
    if block.is_upper_slab() {
        shape.add([0, 8, 0], [16; 3]);
        return shape;
    }
    if let Some(h) = layer_height(block) {
        shape.add([0; 3], [16, h, 16]);
        return shape;
    }
    match id {
        0 => {}
        26 if !collision && block != Block::Bed => {
            shape.add([0, 3, 0], [16, 9, 16]);
            let end = if block.is_bed_head() { 0 } else { 13 };
            for x in [0, 13] {
                shape.add([x, 0, end], [x + 3, 3, end + 3]);
            }
            if block.is_bed_head() {
                shape.add([1, 9, 1], [15, 10, 8]);
            }
        }
        4173 if !collision && block.is_bed_head() => {
            shape.add([0, 0, 0], [16, 9, 16]);
            shape.add([1, 9, 1], [15, 10, 8]);
        }
        4296..=4298 => {
            shape.add([2, 0, 2], [14, 4, 14]);
            shape.add([4, 4, 3], [12, 5, 13]);
            shape.add([6, 5, 4], [10, 10, 12]);
            shape.add([3, 10, 0], [13, 16, 16]);
        }
        4299 => {
            // Rotate the uprights around the axle before the whole assembly turns.
            let mount = block.workshop_pose().unwrap().0;
            let mut part = |[x, y, z]: [u8; 3], [a, b, c]: [u8; 3]| match mount {
                1 => shape.add([x, z, 16 - b], [a, c, 16 - y]),
                2 => shape.add([x, 16 - b, z], [a, 16 - y, c]),
                _ => shape.add([x, y, z], [a, b, c]),
            };
            for x in [2, 12] {
                part([x, 0, 6], [x + 2, 7, 10]);
                part([x - 1, 7, 5], [x + 3, 13, 11]);
            }
            part([4, 4, 2], [12, 16, 14]);
        }
        26 | 149 | 4173 => shape.add([0, 0, 0], [16, 9, 16]),
        27 | 28 | 66 | 211 => shape.add([0, 0, 0], [16, 2, 16]),
        34 => {
            let d = block.head_direction().unwrap_or([0, 1, 0]);
            let axis = d.iter().position(|&v| v != 0).unwrap();
            let mut plate = Bounds::FULL;
            let mut rod = Bounds {
                min: [6; 3],
                max: [10; 3],
            };
            if d[axis] > 0 {
                plate.min[axis] = 12;
                rod.min[axis] = 0;
                rod.max[axis] = 12;
            } else {
                plate.max[axis] = 4;
                rod.min[axis] = 4;
                rod.max[axis] = 16;
            }
            shape.add(plate.min, plate.max);
            shape.add(rod.min, rod.max);
        }
        50 | 75 | 76 | 223 | 4176 if block.support().is_some_and(|face| face[1] == 0) => {
            shape.add([6, 4, 0], [10, 15, 4])
        }
        50 | 75 | 76 | 223 | 4176 => shape.add([6, 0, 6], [10, 11, 10]),
        4235 | 4237..=4239 | 4387 => {
            let (height, inset) = match id {
                4387 => (8, 3),
                4239 => (3, 4),
                4238 => (4, 3),
                4237 => (5, 3),
                _ => (7, 3),
            };
            let mut lo = [inset; 3];
            let mut hi = [16 - inset; 3];
            for (axis, delta) in block
                .amethyst_facing()
                .or_else(|| block.ice_crystal_facing())
                .unwrap()
                .into_iter()
                .enumerate()
            {
                if delta > 0 {
                    lo[axis] = 0;
                    hi[axis] = height;
                } else if delta < 0 {
                    lo[axis] = 16 - height;
                    hi[axis] = 16;
                }
            }
            shape.add(lo, hi);
        }
        4249 | 4252 | 4388 => {
            let (down, thickness) = block.spike_profile().unwrap();
            let (foot, neck, length) = match thickness {
                0 => (3, 1, 11),
                1 => (3, 2, 16),
                2 => (4, 3, 16),
                3 => (5, 4, 16),
                _ => (6, 5, 16),
            };
            for (a, b, r) in [(0, 7, foot), (7, length, neck)] {
                let (low, high) = if down { (16 - b, 16 - a) } else { (a, b) };
                shape.add([8 - r, low, 8 - r], [8 + r, high, 8 + r]);
            }
        }
        221 | 4177 => {
            let facing = block
                .rod_facing()
                .or_else(|| block.end_rod_facing())
                .unwrap();
            let mut lo = [6; 3];
            let mut hi = [10; 3];
            for (axis, delta) in facing.iter().enumerate() {
                if *delta != 0 {
                    lo[axis] = 0;
                    hi[axis] = 16;
                }
            }
            shape.add(lo, hi);
        }
        54 | 239..=241 => {
            let mut min = [1, 0, 1];
            let mut max = [15, 14, 15];
            if let Some((delta, _)) = block.chest_partner([0; 3]) {
                for axis in [0, 2] {
                    match delta[axis] {
                        1 => max[axis] = 16,
                        -1 => min[axis] = 0,
                        _ => {}
                    }
                }
            }
            shape.add(min, max);
        }
        4273 | 4274 => {
            let (min, max) = [
                ([6, 0, 0], [10, 10, 10]),
                ([6, 0, 6], [16, 10, 10]),
                ([6, 0, 6], [10, 10, 16]),
                ([0, 0, 6], [10, 10, 10]),
            ][usize::from(block.plant_turn().unwrap())];
            shape.add(min, max);
        }
        59 => shape.add([0, 0, 0], [16, block.wheat_age().unwrap() * 2 + 1, 16]),
        104 | 105 => shape.add(
            [7, 0, 7],
            [9, 2 + 2 * block.young_stem_age().unwrap_or(7), 9],
        ),
        180 | 4255 => shape.add([0, 0, 0], [16, block.crop_age().unwrap() + 2, 16]),
        4367 => shape.add([0, 0, 0], [16, 2 + 2 * block.beetroot_age().unwrap(), 16]),
        4368 => match block {
            Block::PitcherCrop => shape.add([5, 0, 5], [11, 3, 11]),
            Block::PitcherCrop1 => shape.add([3, 0, 3], [13, 14, 13]),
            Block::PitcherCrop3Upper => shape.add([3, 0, 3], [13, 11, 13]),
            _ => shape.add([3, 0, 3], [13, 16, 13]),
        },
        4369 => shape.add([2, 0, 2], [14, 16, 14]),
        4371 => shape.add(
            [0, 0, 0],
            [16, 6 + 4 * block.torchflower_age().unwrap(), 16],
        ),
        4253 => match block.sweet_berry_age().unwrap() {
            0 => shape.add([3, 0, 3], [13, 8, 13]),
            1 | 2 => shape.add([1, 0, 1], [15, 16, 15]),
            _ => shape.add([0, 0, 0], [16, 16, 16]),
        },
        4254 => {
            let a = block.cocoa_age().unwrap();
            let mut min = [6 - a, 7 - 2 * a, 1];
            let mut max = [10 + a, 12, 5 + 2 * a];
            for _ in 0..block.plant_turn().unwrap() {
                (min[0], min[2], max[0], max[2]) = (16 - max[2], min[0], 16 - min[2], max[0]);
            }
            shape.add(min, max);
        }
        64 | 71 | 228 => {
            if block.is_open_door() && block.left_hinge() {
                shape.add([13, 0, 0], [16, 16, 16]);
            } else if block.is_open_door() {
                shape.add([0, 0, 0], [3, 16, 16]);
            } else {
                shape.add([0, 0, 0], [16, 16, 3]);
            }
        }
        65 => shape.add([0, 0, 0], [16, 16, 2]),
        247 => shape.add([5, 0, 0], [11, 10, 6]),
        // Selection rounds up to sixteenths. Entity contact uses the exact 5/32 top.
        248 if block.tripwire_attached() => shape.add([0, 1, 0], [16, 3, 16]),
        248 => shape.add([0, 0, 0], [16, 8, 16]),
        69 if block.mounted_control() => match block.support().unwrap()[1] {
            -1 => shape.add([4, 0, 3], [12, 10, 13]),
            1 => shape.add([4, 6, 3], [12, 16, 13]),
            _ => shape.add([4, 3, 6], [12, 13, 16]),
        },
        69 => shape.add([4, 0, 4], [12, 10, 12]),
        70 | 72 | 179 | 207 | 208 => shape.add([1, 0, 1], [15, 1, 15]),
        77 if !block.mounted_control() => shape.add([5, 0, 5], [11, 2, 11]),
        77 | 178 | 206 => {
            let depth = if block.control_powered() { 1 } else { 2 };
            match block.support().unwrap()[1] {
                -1 => shape.add([5, 0, 6], [11, depth, 10]),
                1 => shape.add([5, 16 - depth, 6], [11, 16, 10]),
                _ => shape.add([5, 6, 16 - depth], [11, 10, 16]),
            }
        }
        55 if block.is_wire_dot() => shape.add([3, 0, 3], [13, 1, 13]),
        111 | 55 => shape.add([0, 0, 0], [16, 1, 16]),
        81 => shape.add([1, 0, 1], [15, 16, 15]),
        203 if block == Block::BambooShoot => shape.add([4, 0, 4], [12, 12, 12]),
        203 => {
            let r = if !collision && block.stalk().is_some_and(|(thick, _, _)| thick) {
                3
            } else {
                2
            };
            shape.add([8 - r, 0, 8 - r], [8 + r, 16, 8 + r]);
        }
        _ if block.is_wall() => return walls::single(neighbors, collision),
        85 | 101 | 102 | 113 | 160 | 226 => {
            let fence = matches!(id, 85 | 113);
            let h = if collision && fence { 24 } else { 16 };
            let l = if fence { 6 } else { 7 };
            let r = 16 - l;
            shape.add([l, 0, l], [r, h, r]);
            let linked = [0, 1, 2, 3].map(|side| joins(block, neighbors[side], side));
            // Preserve the original standalone cross for legacy bars and
            // clear panes. Copper and stained glass keep only the center post.
            let cross = matches!(id, 101 | 102) && !linked.iter().any(|v| *v);
            for (i, arm) in linked.iter().enumerate() {
                if *arm || cross {
                    let mut a = [l, 0, l];
                    let mut b = [r, h, r];
                    let axis = if i < 2 { 0 } else { 2 };
                    if i % 2 == 0 {
                        a[axis] = 0;
                        b[axis] = l;
                    } else {
                        a[axis] = r;
                        b[axis] = 16;
                    }
                    if fence && !collision {
                        a[2 - axis] = 7;
                        b[2 - axis] = 9;
                        for height in [5, 12] {
                            a[1] = height;
                            b[1] = height + 3;
                            shape.add(a, b);
                        }
                    } else {
                        shape.add(a, b);
                    }
                }
            }
        }
        92 => {
            let slices = block.cake_slices().unwrap();
            shape.add([15 - 2 * slices, 0, 1], [15, 8, 15]);
            if block.cake_candle().is_some() {
                // A single centered candle. The wick and flame are visual only.
                shape.add([7, 8, 7], [9, 14, 9]);
            }
        }
        4285 => shape.add([0, 0, 0], [16, 6, 16]),
        93 | 94 | 4284 => shape.add([0, 0, 0], [16, 2, 16]),
        96 | 229 | 4275 if block.is_open_trapdoor() => shape.add([0, 0, 0], [16, 16, 3]),
        96 | 229 | 4275 if block.is_upper_hatch() => shape.add([0, 13, 0], [16, 16, 16]),
        96 | 229 | 4275 => shape.add([0, 0, 0], [16, 3, 16]),
        107 if collision => shape.add([0, 0, 6], [16, 24, 10]),
        107 => {
            let a = 2 * (block.rotation() % 2);
            let dip = if neighbors[a].is_wall() || neighbors[a + 1].is_wall() {
                3
            } else {
                0
            };
            for x in [0, 13] {
                shape.add([x, 0, 6], [x + 3, 16 - dip, 10]);
            }
            if block.is_open_gate() {
                for x in [0, 13] {
                    shape.add([x, 4 - dip, 0], [x + 3, 14 - dip, 6]);
                }
            } else {
                for y in [4, 11] {
                    shape.add([3, y - dip, 7], [13, y + 3 - dip, 9]);
                }
                // The two gate leaves meet at the center. Keep this narrow
                // rail selectable without changing the movement barrier.
                shape.add([7, 7 - dip, 7], [9, 11 - dip, 9]);
            }
        }
        117 => {
            shape.add([1, 0, 1], [15, 2, 15]);
            shape.add([7, 2, 7], [9, 14, 9]);
        }
        210 => {
            // The rim supports a rail. An item in the throat is below a
            // solid cover and still reachable by the intake.
            shape.add([0, 10, 0], [16, 11, 16]);
            shape.add([0, 11, 0], [2, 16, 16]);
            shape.add([14, 11, 0], [16, 16, 16]);
            shape.add([2, 11, 0], [14, 16, 2]);
            shape.add([2, 11, 14], [14, 16, 16]);
            shape.add([4, 4, 4], [12, 10, 12]);
            let (min, max) = match block.outlet() {
                Some([0, 0, -1]) => ([6, 4, 0], [10, 8, 4]),
                Some([0, 0, 1]) => ([6, 4, 12], [10, 8, 16]),
                Some([-1, 0, 0]) => ([0, 4, 6], [4, 8, 10]),
                Some([1, 0, 0]) => ([12, 4, 6], [16, 8, 10]),
                _ => ([6, 0, 6], [10, 4, 10]),
            };
            shape.add(min, max);
        }
        4288 => {
            use crate::BellMount::*;
            shape.add([4, 4, 4], [12, 6, 12]);
            shape.add([5, 6, 5], [11, 13, 11]);
            match block.bell_state().unwrap().1 {
                Floor => {
                    shape.add([0, 0, 4], [4, 16, 12]);
                    shape.add([12, 0, 4], [16, 16, 12]);
                    shape.add([4, 13, 7], [12, 15, 9]);
                }
                Ceiling => shape.add([7, 13, 7], [9, 16, 9]),
                SingleWall => shape.add([7, 13, 0], [9, 15, 13]),
                DoubleWall => shape.add([7, 13, 0], [9, 15, 16]),
            }
        }
        4290 => {
            shape.add([0; 3], [16, 2, 16]);
            shape.add([4, 2, 4], [12, 14, 12]);
            shape.add([0, 10, 0], [16, 14, 8]);
            shape.add([0, 12, 8], [16, 16, 16]);
        }
        4289 => {
            let level = block.compost_level().unwrap().min(7);
            let floor = if level == 0 { 2 } else { 1 + 2 * level };
            shape.add([0; 3], [16, floor, 16]);
            shape.add([0, floor, 0], [2, 16, 16]);
            shape.add([14, floor, 0], [16, 16, 16]);
            shape.add([2, floor, 0], [14, 16, 2]);
            shape.add([2, floor, 14], [14, 16, 16]);
        }
        118 => {
            shape.add([0, 0, 0], [16, 5, 16]);
            shape.add([0, 5, 0], [2, 16, 16]);
            shape.add([14, 5, 0], [16, 16, 16]);
            shape.add([2, 5, 0], [14, 16, 2]);
            shape.add([2, 5, 14], [14, 16, 16]);
        }
        4317 => shape.add([4, 0, 4], [12, 8, 12]),
        4320..=4326 => {
            let head = block.head().unwrap();
            let min = if head.wall {
                match head.rotation {
                    0 => [4, 4, 0],
                    4 => [8, 4, 4],
                    8 => [4, 4, 8],
                    _ => [0, 4, 4],
                }
            } else {
                [4, 0, 4]
            };
            shape.add(min, min.map(|n| n + 8));
        }
        4187 | 4188 => shape.add([3, 0, 3], [13, 10, 13]),
        4192 | 4199 => shape.add([0, 0, 0], [16, 3, 16]),
        4193 | 4195 => shape.add([2, 0, 2], [14, 8, 14]),
        4189..=4191 | 4194 | 4196..=4198 => shape.add([2, 0, 2], [14, 16, 14]),
        106 | 4308 if block != Block::Vines => {
            return face_panels(block.resin_faces() | block.vine_faces());
        }
        250 | 4305 | 4306 | 4370 => shape.add([5, 0, 5], [11, 10, 11]),
        4354..=4366 => shape.add([0, 0, 11], [16, 16, 16]),
        4328 => shape.add([1, 0, 1], [15, 16, 15]),
        249 => shape.add([5, 0, 5], [11, 6, 11]),
        238 if collision => shape.add([1, 0, 1], [15; 3]),
        _ => shape.add([0; 3], [16; 3]),
    }
    for _ in 0..block.rotation() {
        for part in &mut shape.parts[..shape.count] {
            let [x, y, z] = part.min;
            let [a, b, c] = part.max;
            part.min = [16 - c, y, x];
            part.max = [16 - z, b, a];
        }
    }
    shape
}
#[test]
fn single_panes_and_ladders_are_centered_sheets_while_held() {
    for id in [65, 101, 102, 160, 226] {
        let block = Block::from_launch_id(id).unwrap();
        let held = item(block);
        assert_eq!(held.parts().len(), 1);
        assert_eq!(
            held.bounds(),
            Some(Bounds {
                min: [0, 0, 7],
                max: [16, 16, 9]
            })
        );
    }
    assert_eq!(item(Block::Slab).bounds().unwrap().max[1], 8);
}

#[test]
fn portable_fences_show_a_straight_run_and_isolated_posts_stay_unconnected() {
    for id in [85, 113] {
        let block = Block::from_launch_id(id).unwrap();
        let held = item(block);
        assert_eq!(held.parts().len(), 5);
        let run = at(block, [block, block, Block::Air, Block::Air], false);
        assert!(run.parts().iter().all(|p| held.parts().contains(p)));
        assert!(held.parts().is_sorted_by_key(|b| b.min[0]));
        assert_eq!(at(block, [Block::Air; 4], false).parts().len(), 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ray_passes_over_slab_and_between_fence_posts() {
        let slab = at(Block::Slab, [Block::Air; 4], true);
        assert!(
            slab.parts()[0]
                .ray(Vec3::new(-1., 0.7, 0.5), Vec3::X, 5.)
                .is_none()
        );
        assert_eq!(
            slab.parts()[0].ray(Vec3::new(-1., 0.25, 0.5), Vec3::X, 5.),
            Some(1.)
        );
        let fence = at(
            Block::Fence,
            [Block::Air, Block::Fence, Block::Air, Block::Air],
            true,
        );
        assert_eq!(fence.parts().len(), 2);
        assert_eq!(fence.parts()[1].max, [16, 24, 10]);
        assert_eq!(at(Block::Cauldron, [Block::Air; 4], true).parts().len(), 5);
    }
}

#[test]
fn boundary_ray_uses_the_intersected_face() {
    assert_eq!(
        Bounds::FULL.intersection(Vec3::new(0.5, 1., 0.5), -Vec3::Y, 5.),
        Some((0., 1))
    );
    assert_eq!(
        Bounds::FULL.intersection(Vec3::new(0.5, 0.5, 0.), Vec3::Z, 5.),
        Some((0., 2))
    );
}

#[test]
fn four_way_fence_has_two_rails_per_side_and_solid_collision() {
    let n = [Block::Fence; 4];
    assert_eq!(at(Block::Fence, n, false).parts().len(), 9);
    assert_eq!(at(Block::Fence, n, true).parts().len(), 5);
}

#[test]
fn stained_panes_follow_the_same_sixteenth_bounds_for_every_pick_and_collision() {
    use Block::*;
    for color in 0..16 {
        let block = Block::from_item(160, color).unwrap();
        let joining = [WhiteStainedGlassPane, RedStainedGlass, IronBars, GlassPane];
        for mask in 0..16u8 {
            let neighbors = std::array::from_fn(|i| {
                if mask & (1 << i) == 0 {
                    Air
                } else {
                    joining[i]
                }
            });
            let selection = at(block, neighbors, false);
            assert_eq!(selection.parts(), at(block, neighbors, true).parts());
            assert_eq!(selection.parts().len(), 1 + mask.count_ones() as usize);
            assert_eq!(
                selection.parts()[0],
                Bounds {
                    min: [7, 0, 7],
                    max: [9, 16, 9]
                }
            );
            let bounds = selection.bounds().unwrap();
            assert_eq!(
                bounds.min,
                [
                    if mask & 1 > 0 { 0 } else { 7 },
                    0,
                    if mask & 4 > 0 { 0 } else { 7 }
                ]
            );
            assert_eq!(
                bounds.max,
                [
                    if mask & 2 > 0 { 16 } else { 9 },
                    16,
                    if mask & 8 > 0 { 16 } else { 9 }
                ]
            );
        }
        for wall in [Glass, Stone, BlueStainedGlass, BlackStainedGlassPane] {
            assert_eq!(at(block, [wall; 4], false).parts().len(), 5);
        }
        for post in [Fence, Slab, Leaves, Water] {
            assert_eq!(at(block, [post; 4], false).parts().len(), 1);
        }
        assert!(!supports_trail(block, RedstoneWire));
        let cube = Block::from_item(253, color).unwrap();
        assert!(supports_trail(cube, RedstoneWire));
        assert!(!conducts_redstone(cube));
        let step = |p: [i32; 3]| match p {
            [0, 0, 0] => Stone,
            [1, 1, 0] => cube,
            _ => Air,
        };
        assert!(wire_step([0, 1, 0], [1, 1, 0], false, step));
        assert!(!wire_step([0, 1, 0], [1, 1, 0], true, step));
    }
}

#[test]
fn copper_lattice_support_and_conduction_are_independent() {
    use Block::*;
    for m in 0..8 {
        for wet in [false, true] {
            for id in [219, 226, 227] {
                let b = Block::from_item(id, m).unwrap().with_waterlogged(wet);
                assert_eq!(conducts_redstone(b), id == 219, "{b:?}");
                assert_eq!(supports_trail(b, RedstoneWire), id != 226, "{b:?}");
                assert_eq!(supports_trail(b, Rail), id != 226, "{b:?}");
            }
        }
    }
}

#[test]
fn dust_can_descend_conductive_risers_in_their_placed_poses() {
    use Block::*;
    for (riser, descends) in [
        (SoulSand, true),
        (Mud, true),
        (SlimeBlock, true),
        (WetMangroveRoots, true),
        (TrialBreezeSpawner, true),
        (OminousCustomTrialCooldown, true),
        (OminousEjectingVaultWest, true),
        (ShulkerBoxWest, true),
        (TestOptionalFailed, true),
        (PistonNorth, false),
        (StickyPistonEast, false),
        (UnstableTnt, false),
        (Glass, false),
    ] {
        let step = |p: [i32; 3]| match p {
            [0, 0, 0] => Stone,
            [1, 1, 0] => riser,
            _ => Air,
        };
        assert!(wire_step([0, 1, 0], [1, 2, 0], false, step), "{riser:?}");
        assert_eq!(
            wire_step([0, 1, 0], [1, 2, 0], true, step),
            descends,
            "{riser:?}"
        );
    }
}

#[test]
fn blocking_sunlight_does_not_imply_redstone_conduction() {
    use Block::*;
    for (block, conducts) in [
        (SeaLantern, false),
        (TintedGlass, false),
        (Prismarine, true),
    ] {
        assert!(at(block, [Air; 4], true).full());
        assert_eq!(crate::lighting::opacity(block), 15);
        assert_eq!(conducts_redstone(block), conducts);
    }
}

#[test]
fn straight_stems_can_be_picked_at_each_height_without_blocking_movement() {
    for stem in [Block::PumpkinStem, Block::MelonStem] {
        for age in 0..=7 {
            let crop = stem.stem_at(age);
            let picked = at(crop, [Block::Air; 4], false);
            assert_eq!(
                picked.parts(),
                &[Bounds {
                    min: [7, 0, 7],
                    max: [9, 2 + age * 2, 9]
                }]
            );
            assert!(at(crop, [Block::Air; 4], true).parts().is_empty());
        }
    }
}
