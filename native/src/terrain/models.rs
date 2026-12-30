//! Mesh inset shapes from the same sixteenth-block bounds used for picking.
//! Only remove faces whose entire footprint meets another solid surface.
use super::*;
use rustcraft_voxel::{
    lighting::ColumnLight,
    shape::{self, Bounds, Shape},
};

// A portable bed includes both cells and any raised bolster. A
// serialized Block::Bed in a world remains the original single cell.
pub(crate) fn bed_halves(id: u16, meta: u64) -> Option<[(Block, f32); 2]> {
    let foot = Block::from_item(if id == 355 { 26 } else { id }, meta)?.facing([0., 0., -1.]);
    let (_, head) = foot.bed_partner([0; 3])?;
    Some([(head, 0.), (foot, 16.)])
}

pub(crate) fn part_material(block: Block, part: &Bounds) -> Block {
    match (block.launch_id(), part.min[1], part.max[1]) {
        (92, 8.., _) if let Some((id, _)) = block.cake_candle() => {
            Block::from_launch_id(id).unwrap()
        }
        // The turn-down spans the entire width. The inset pillow
        // has an uncovered margin on all four sides in every pose.
        (26, 9, _) if part.min[0] != 0 && part.min[2] != 0 => Block::Wool,
        (26, _, 3 | 5) => Block::Planks,
        (117, _, _) if !super::brewing::bottle(part) => Block::BrewingStand,
        _ => block,
    }
}

/// Private to a single column rebuild. A wall or its neighbor can need the
/// same complete stack for both lighting passes and face culling. A run
/// is scanned only once when meshing a dense wall.
#[derive(Default)]
pub(super) struct WallCache(std::collections::HashMap<[i32; 3], shape::WallForm>);
impl WallCache {
    pub(super) fn form(
        &mut self,
        p: [i32; 3],
        read: &impl Fn([i32; 3]) -> Block,
    ) -> shape::WallForm {
        if let Some(&form) = self.0.get(&p) {
            return form;
        }
        let form = shape::wall_stack(p, read, |at, upper| {
            self.0.insert(at, upper);
        });
        self.0.insert(p, form);
        form
    }
    fn shape_at(&mut self, p: [i32; 3], block: Block, read: &impl Fn([i32; 3]) -> Block) -> Shape {
        if block.is_wall() {
            self.form(p, read).geometry(false)
        } else {
            shape::resolve(block, p, false, read)
        }
    }
}

// An opaque model or spawner can have zero skylight at its center even
// when the ground around its base is in direct sunlight. A weak local
// glow (the dragon egg) must not hide the daylight channel.
// Sample the exposed rim in the plane of the face, channel by channel.
pub(super) fn surface_light(
    p: [i32; 3],
    axis: usize,
    field: &ColumnLight,
    read: &impl Fn([i32; 3]) -> Block,
) -> u8 {
    let mut light = field.sample(p);
    if light >> 4 == 0 {
        let block = read(p);
        if !partial_block(block) || rustcraft_voxel::lighting::opacity(block) != 15 {
            return light;
        }
        for side in [(axis + 1) % 3, (axis + 2) % 3] {
            for offset in [-1, 1] {
                let mut q = p;
                q[side] += offset;
                let sample = field.sample(q);
                light = (light & 0xf0).max(sample & 0xf0) | (light & 15).max(sample & 15);
            }
        }
    }
    light
}

// Only the top is exposed. The caller routes water to the translucent
// pass and loose snow to the opaque pass, inside the same iron rim.
pub(super) fn basin_surface(
    mesh: &mut Vec<ColumnVertex>,
    fill: Block,
    pos: ChunkPos,
    [x, y, z]: [i32; 3],
    bounds: Bounds,
    light: u8,
) {
    let [left, _, near] = bounds.min;
    let [right, level, far] = bounds.max;
    let x = (pos.x * WIDTH as i32 + x) as f32;
    let z = (pos.z * WIDTH as i32 + z) as f32;
    let height = y as f32 + f32::from(level) / 16.;
    let tile = face_tile(fill, 1);
    let rgb = color(fill, 1, true);
    for (u, v) in [(left, near), (left, far), (right, far), (right, near)] {
        let point = [x + f32::from(u) / 16., height, z + f32::from(v) / 16.];
        mesh.push(ColumnVertex::new(point, rgb, tile, light, 0));
    }
}

fn covered(bounds: &Bounds, other: &[Bounds], axis: usize, positive: bool, plane: u8) -> bool {
    other.iter().any(|part| {
        let contact = if positive { part.min } else { part.max };
        contact[axis] == plane
            && [(axis + 1) % 3, (axis + 2) % 3]
                .into_iter()
                .all(|i| part.min[i] <= bounds.min[i] && part.max[i] >= bounds.max[i])
    })
}

// Leave each arm as wide as its node at the shoulder so the two
// internal caps are culled. Pull in only the corners on the cell
// boundary. Both columns then meet on the same eight-pixel square.
fn chorus_corner(point: [u8; 3]) -> [u8; 3] {
    if point.iter().any(|c| matches!(c, 0 | 16)) {
        point.map(|c| match c {
            3 => 4,
            13 => 12,
            _ => c,
        })
    } else {
        point
    }
}

fn bamboo_leaves(
    mesh: &mut Vec<ColumnVertex>,
    base: [i32; 3],
    stage: u8,
    [x, z]: [u8; 2],
    light: u8,
) {
    // Two crossing, double-sided leaf sprays. Faces stay inside their
    // source cell and meet the stalk even at the extreme offsets.
    for (a, b, center, plane) in [(0, 2, x, z), (2, 0, z, x)] {
        let tile = pack_tile(crate::textures::joinery::leaves(stage, center));
        for i in [0, 1, 2, 3, 3, 2, 1, 0] {
            let mut p = base.map(|v| v as f32);
            p[a] += f32::from(matches!(i, 1 | 2));
            p[1] += f32::from(i >= 2);
            p[b] += f32::from(plane) / 16.;
            mesh.push(ColumnVertex::new(p, [0.31, 0.54, 0.22], tile, light, 0));
        }
    }
}

// The player and redstone trails sink into exposed soft ground. Under
// another solid course the cut face runs right up to that course instead
// of leaving a two-pixel slit through a bank. This is visual only.
pub(super) fn buried_soil(block: Block, p: [i32; 3], read: &impl Fn([i32; 3]) -> Block) -> bool {
    if !matches!(block, Block::SoulSand | Block::Mud) {
        return false;
    }
    let above = read([p[0], p[1] + 1, p[2]]);
    visibility::solid(above) || shape::layer_height(above).is_some()
}

pub(super) fn append(
    mesh: &mut Vec<ColumnVertex>,
    pos: ChunkPos,
    p: [i32; 3],
    block: Block,
    read: &impl Fn([i32; 3]) -> Block,
    field: &ColumnLight,
    walls: &mut WallCache,
) {
    let base = [
        pos.x * WIDTH as i32 + p[0],
        p[1],
        pos.z * WIDTH as i32 + p[2],
    ];
    if matches!(block, Block::NetherPortal | Block::EndPortal) {
        super::portals::append(mesh, base, block, field.sample(p), |dx, dz| {
            read([p[0] + dx, p[1], p[2] + dz])
        });
        return;
    }
    if let Some(turn) = block.end_frame_turn() {
        // A gold arrow at the forward rim stays visible with a filled socket.
        let light = field.sample(p).max(block.emission());
        let [x, y, z] = base.map(|v| v as f32);
        let rim = f32::from(shape::END_FRAME_HEIGHT) / 16.;
        for row in 0..3 {
            for (u, v) in [
                (7 - row, 1 + row),
                (7 - row, 2 + row),
                (9 + row, 2 + row),
                (9 + row, 1 + row),
            ] {
                let (mut a, mut b) = (u, v);
                for _ in 0..turn {
                    (a, b) = (16 - b, a);
                }
                let point = [x + a as f32 / 16., y + rim + 1. / 256., z + b as f32 / 16.];
                mesh.push(ColumnVertex::new(point, [1., 0.76, 0.24], 511, light, 0));
            }
        }
    }
    if matches!(block.launch_id(), 247 | 248) {
        super::tripwire::append(mesh, base, block, field.sample(p), p, read);
        return;
    }
    if block.resin_faces() != 0 || block.launch_id() == 4334 {
        super::resin::append(mesh, base, block, field.sample(p));
        return;
    }
    if block.is_flower_pot() {
        super::pots::append(mesh, base, block, field.sample(p));
        return;
    }
    if block.is_shulker_box() {
        super::shulker::append(mesh, base, p, block, field);
        return;
    }
    if block.is_chest() {
        super::chests::append(mesh, base, block, field.sample(p));
        return;
    }
    if block.is_aquatic_plant() {
        super::ocean::append(mesh, base, block, field.sample(p));
        return;
    }
    if block.launch_id() == 217 {
        super::reef::fan(mesh, base, block, field.sample(p));
        return;
    }
    if block == Block::Frogspawn {
        super::incubation::spawn(mesh, base, p, read, field.sample(p));
        return;
    }
    if block.launch_id() == 154 {
        super::lush::root_core(mesh, base, block, field.sample(p));
    }
    if block.is_garden() && super::lush::append(mesh, base, block, field.sample(p), p, read) {
        return;
    }
    // Bamboo uses world coordinates so a plant imported at a signed
    // chunk edge has the same offset as its ray target and collision.
    let shoot;
    let pod;
    let shape;
    let parts = if buried_soil(block, p, read) {
        &[Bounds {
            min: [0; 3],
            max: [16; 3],
        }][..]
    } else if let Some(age) = block.cocoa_age() {
        // The ray target covers just the pod. Two short segments bridge
        // the gap from its shoulder to the supporting jungle trunk.
        let stem = |mut min: [u8; 3], mut max: [u8; 3]| {
            for _ in 0..block.plant_turn().unwrap() {
                (min[0], min[2], max[0], max[2]) = (16 - max[2], min[0], 16 - min[2], max[0]);
            }
            Bounds { min, max }
        };
        pod = [
            walls.shape_at(p, block, read).parts()[0],
            stem([7, 12, 2 + age], [8, 14, 3 + age]),
            stem([7, 14, 0], [8, 15, 3 + age]),
        ];
        &pod[..]
    } else if block.launch_id() == 203 {
        let target = shape::resolve(block, base, false, |_| Block::Air).parts()[0];
        let center = [0, 2].map(|i| (target.min[i] + target.max[i]) / 2);
        let (thick, stage, _) = block.stalk().unwrap_or((false, 3, true));
        if stage > 0 {
            bamboo_leaves(mesh, base, stage, center, field.sample(p));
            if stage == 3 {
                return;
            }
        }
        let [x, z] = center;
        let width = 1 + u8::from(thick);
        shoot = [Bounds {
            min: [x - 1, 0, z - 1],
            max: [x + width, 16, z + width],
        }];
        &shoot[..]
    } else {
        shape = walls.shape_at(p, block, read);
        // A pot nested under another pot or a full block has no
        // visible neck. Keep only its inset body at that joint.
        if block.launch_id() == 4328 && {
            let above = read([p[0], p[1] + 1, p[2]]);
            above.launch_id() == 4328 || visibility::solid(above)
        } {
            shape.parts()
        } else {
            visual_parts(block, &shape)
        }
    };
    if block == Block::EnchantingTable
        && p[1] + 1 < field.max_y()
        && read([p[0], p[1] + 1, p[2]]).is_air()
    {
        let sample = field.sample(p);
        let light = (sample & 0xf0) | (sample & 15).max(block.emission());
        super::book::append(mesh, base, light);
    }
    if block.campfire_lit() {
        super::hearth::flame(mesh, base, block, field.sample(p));
    }
    if block.launch_id() == 117
        && p[1] + 1 < field.max_y()
        && read([p[0], p[1] + 1, p[2]]) == Block::Air
    {
        super::brewing::plume(mesh, base, field.sample(p));
    }
    // Give a pressed face a recessed shadow even from directly above.
    // The old stone devices have their own colored meshes.
    let pressed = matches!(block.launch_id(), 72 | 206..=208) && block.mining_state() != block;
    let sunk =
        block == Block::DownPolishedBlackstonePressurePlate || pressed && block.launch_id() != 206;
    let submerged_leaves = block.is_leaves() && block.is_waterlogged();
    let inset_wet_faces = matches!(
        block.launch_id(),
        154 | 221 | 226 | 227 | 254 | 4174 | 4175 | 4179..=4186 | 4200..=4216 | 4246 | 4247 | 4309..=4316 | 4373 | 4379
    ) && block.is_waterlogged();
    // Both motors share the same saved head. A matching base identifies
    // its exposed plate, including across a loaded column edge.
    let piston = block.head_direction().and_then(|d| {
        let owner = read(std::array::from_fn(|axis| p[axis] - d[axis]));
        (matches!(owner.launch_id(), 29 | 33) && owner.device_front() == Some(d))
            .then_some((owner, d))
    });
    for (part, inward) in mesh_parts(block, parts) {
        let material = part_material(block, part);
        for axis in 0..3 {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            for positive in [false, true] {
                // Flat, full-width tops go through the greedy terrain pass.
                if axis == 1
                    && positive
                    && !block.is_waterlogged()
                    && part.min[1] == 0
                    && shape::layer_height(block).is_some()
                {
                    continue;
                }
                let mut outside = p;
                outside[axis] += if positive { 1 } else { -1 };
                let plane = if positive {
                    part.max[axis]
                } else {
                    part.min[axis]
                };
                // Both the outside grille and its inner lining disappear
                // at a continuous joint. Water belongs to its own pass.
                if block.launch_id() == 227 {
                    let next = read(outside);
                    if next.launch_id() == 227 && next.variant() == block.variant() {
                        continue;
                    }
                }
                // A rotated carving and its hinged parts may expose any face.
                if !block.is_head() && plane == if positive { 16 } else { 0 } {
                    let neighbor = read(outside);
                    // Cutout materials retain the surface behind their holes.
                    if visibility::solid(neighbor)
                        || partial_block(neighbor)
                            && !neighbor.is_head()
                            && (neighbor == block
                                || matches!(block.launch_id(), 101 | 226)
                                    && matches!(neighbor.launch_id(), 101 | 226)
                                || !matches!(
                                    neighbor.launch_id(),
                                    52 | 4318
                                        | 4380
                                        | 4319
                                        | 64
                                        | 65
                                        | 71
                                        | 96
                                        | 101
                                        | 102
                                        | 111
                                        | 154
                                        | 160
                                        | 226
                                        ..=229 | 4275 | 4334 | 4374 | 4379
                                ))
                            && covered(
                                part,
                                visual_parts(neighbor, &walls.shape_at(outside, neighbor, read)),
                                axis,
                                positive,
                                16 - plane,
                            )
                    {
                        continue;
                    }
                } else if !block.is_head()
                    && !(block.launch_id() == 4288 && axis != 1)
                    && covered(part, parts, axis, positive, plane)
                {
                    continue;
                }
                let light = if rustcraft_voxel::lighting::opacity(block) == 15 {
                    let sample = surface_light(if inward { p } else { outside }, axis, field, read);
                    (sample & 0xf0) | (sample & 15).max(block.emission())
                } else {
                    field.sample(p)
                };
                if block == Block::Cactus && axis != 1 {
                    super::lush::spines(mesh, base, axis, positive, light);
                }
                let material = match piston {
                    Some((owner, d)) if matches!((d[axis], plane), (1, 16) | (-1, 0)) => owner,
                    _ => material,
                };
                // One arm terminates at the center post. Wrap its exposed
                // tip with the rim. A lone stained pane, an inside corner
                // and a straight run all retain the transparent center.
                let face = if matches!(material.launch_id(), 102 | 160)
                    && axis != 1
                    && part.min == [7, 0, 7]
                    && part.max == [9, 16, 9]
                    && parts.len() == 2
                {
                    2
                } else {
                    part_face(material, part, axis, positive)
                };
                let tile = part_tile(material, part, face);
                let facing = positive != inward;
                let mut rgb = color(material, axis, facing);
                if let Some(head) = block.head() {
                    rgb = super::heads::tint(head, part, rgb);
                }
                let order = if facing { [0, 1, 2, 3] } else { [0, 3, 2, 1] };
                let shade = if inward || pressed { 2 } else { 0 };
                for i in order {
                    let mut point = part.min;
                    point[axis] = plane;
                    if i == 1 || i == 2 {
                        point[u] = part.max[u];
                    }
                    if i >= 2 {
                        point[v] = part.max[v];
                    }
                    if block == Block::ChorusPlant {
                        point = chorus_corner(point);
                    }
                    let mut local = point.map(f32::from);
                    if matches!(material.launch_id(), 4200..=4216) {
                        local = super::candle_detail(part, local);
                    }
                    let mut xyz = std::array::from_fn(|i| base[i] as f32 + local[i] / 16.);
                    if block.launch_id() == 4290 {
                        let [x, y, z] = point.map(f32::from);
                        xyz[1] += super::lectern_rise(block, x, y, z) / 16.;
                    }
                    // Keep the one-texel pick surface. The contact itself
                    // travels half a texel, below the voxel shape grid.
                    if sunk && point[1] == 1 {
                        xyz[1] -= 1. / 32.;
                    }
                    // Coplanar rod ends and lattice faces shimmer through water.
                    // Recess only the normal by one packed step so the sides
                    // still reach the rim and neighboring rails still meet.
                    if inset_wet_faces && matches!(plane, 0 | 16) || block.wet_pot() && plane == 0 {
                        xyz[axis] += if positive { -1. / 256. } else { 1. / 256. };
                    }
                    if submerged_leaves {
                        for j in 0..3 {
                            xyz[j] += if point[j] == 0 { 1. / 256. } else { -1. / 256. };
                        }
                    }
                    let mut vertex = ColumnVertex::new(xyz, rgb, tile, light, shade);
                    if block.is_piston_head() {
                        // Faces on cell boundaries also belong to neighboring cubes.
                        // Carry the owning cell's parity in the low tint bits so
                        // only this head disappears while its stroke is drawn.
                        vertex.material |= 1 << 15;
                        for (channel, coord) in vertex.color_light.iter_mut().zip(base) {
                            *channel = (*channel & !1) | (coord as u8 & 1);
                        }
                    }
                    mesh.push(vertex);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::{Generator, World};

    #[test]
    fn chorus_joints_keep_their_contact_planes_in_every_direction() {
        let plant = Block::ChorusPlant;
        for mask in 0..64 {
            let shape = shape::resolve(plant, [0; 3], false, |p| {
                let axis = p.iter().position(|&d| d != 0).unwrap();
                let side = 2 * axis + usize::from(p[axis] > 0);
                if (mask >> side) & 1 == 1 {
                    plant
                } else {
                    Block::Air
                }
            });
            let mut seen = 0;
            for part in shape.parts() {
                for bits in 0..8 {
                    let corner = std::array::from_fn(|i| {
                        if (bits >> i) & 1 == 1 {
                            part.max[i]
                        } else {
                            part.min[i]
                        }
                    });
                    let p = chorus_corner(corner);
                    if let Some(axis) = corner.iter().position(|c| matches!(c, 0 | 16)) {
                        assert_eq!(p[axis], corner[axis]);
                        seen |= 1 << (2 * axis + usize::from(p[axis] == 16));
                        for i in [(axis + 1) % 3, (axis + 2) % 3] {
                            assert_eq!(p[i], if corner[i] == 3 { 4 } else { 12 });
                        }
                    } else {
                        assert_eq!(p, corner);
                    }
                }
            }

            assert_eq!(seen, mask);
        }
    }

    #[test]
    fn stacked_soft_ground_meets_the_next_course_but_exposed_tops_recess() {
        let (x, y, z) = (-520, 123, 520);
        let pos = ChunkPos::at(x, z);
        let mut world = World::with_generator(64, Generator::End);
        for soil in [Block::SoulSand, Block::Mud] {
            world.set(x, y, z, soil);
            for (cover, h) in [
                (Block::Air, 14),
                (Block::Water, 14),
                (Block::Stone, 16),
                (soil, 16),
            ] {
                world.set(x, y + 1, z, cover);
                let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
                let side = tile_index(face_tile(soil, 0));
                let mut walls = 0;
                for quad in mesh.as_chunks::<4>().0 {
                    let code = quad[0].material;
                    if u32::from((code & 511) | ((code >> 3) & 3584)) != side {
                        continue;
                    }
                    let heights = quad.map(|v| ((v.position()[1] - y as f32) * 16.) as i32);
                    if heights.contains(&0) {
                        assert_eq!(*heights.iter().max().unwrap(), h, "{soil:?} {cover:?}");
                        walls += 1;
                    }
                }
                assert_eq!(walls, 4);
                assert_eq!(shape::layer_height(soil), Some(14));
            }
        }
    }

    #[test]
    fn piston_plate_uses_only_its_own_motor_face_on_all_six_axes() {
        use glam::Vec3;
        let center = Vec3::new(-519.5, 123.5, 520.5);
        let pos = ChunkPos::at(-520, 520);
        let mut world = World::with_generator(64, Generator::End);
        for motor in [Block::Piston, Block::StickyPiston] {
            for d in [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z] {
                let [x, y, z] = (center - d).floor().as_ivec3().to_array();
                world.set(x, y, z, motor.facing(d.to_array()));
                world.set(-520, 123, 520, Block::piston_head(d.as_ivec3().to_array()));
                let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
                let mut plates = mesh.as_chunks::<4>().0.iter().filter(|q| {
                    let [a, b, c, _] = q.map(|v| Vec3::from(v.position()));
                    (b - a).cross(c - a) == d && (a + c) * 0.5 == center + d * 0.5
                });
                let plate = plates.next().unwrap();
                for vertex in plate {
                    assert_ne!(vertex.material & (1 << 15), 0);
                    assert_eq!(vertex.color_light.map(|c| c & 1)[..3], [0, 1, 0]);
                }
                let tile = plate[0].material & 511;
                assert_eq!(tile, motor.launch_id() * 3 + 1, "{motor:?} {d:?}");
                assert!(plates.next().is_none());
                // The motor behind the head no longer draws a second
                // contact plate. The driver shows a four-sided guide and
                // a central socket where the rod enters its base.
                for (face, n) in [(0, 4), (1, 1)] {
                    let guide = mesh
                        .iter()
                        .filter(|v| v.material & 511 == 36 * 3 + face)
                        .count();
                    assert_eq!(guide, 4 * n, "{motor:?} {d:?}");
                }
                // The narrow rod still has the original head material.
                assert!(
                    mesh.iter()
                        .any(|v| (102..105).contains(&(v.material & 511)))
                );
                world.set(x, y, z, Block::Air);
            }
        }
    }

    #[test]
    fn a_head_at_the_column_edge_requires_a_loaded_aligned_motor() {
        use Block::*;
        let pos = ChunkPos::at(-513, 512);
        let mut world = World::with_generator(64, Generator::End);
        world.set(-513, 123, 512, PistonHeadWest);
        for (owner, expected) in [
            (StickyPistonWest, 29 * 3 + 1),
            (PistonWest, 33 * 3 + 1),
            (StickyPistonEast, 34 * 3),
            (DispenserWest, 34 * 3),
        ] {
            world.set(-512, 123, 512, owner);
            let east = world.column(ChunkPos::at(-512, 512)).clone();
            for linked in [false, true, false] {
                let mut neighbors = [None; 8];
                neighbors[1] = linked.then_some(&east);
                let (mesh, _) = mesh_column(pos, world.column(pos), neighbors);
                let plate = mesh
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .find(|q| q.iter().all(|v| v.position()[0] == -513.))
                    .unwrap();
                assert_eq!(
                    plate[0].material & 511,
                    if linked { expected } else { 34 * 3 }
                );
            }
        }
    }

    #[test]
    fn end_frame_mark_points_to_its_builder_on_each_rim() {
        let mut w = World::with_generator(64, Generator::End);
        let pos = ChunkPos::at(-513, 512);
        for (dx, dz) in [(0., -1.), (1., 0.), (0., 1.), (-1., 0.)] {
            let frame = Block::EndPortalFrame.facing([-dx, 0., -dz]);
            w.set(-513, 123, 512, frame);
            let (mesh, _) = mesh_column(pos, w.column(pos), [None; 8]);
            let marks = mesh.iter().filter(|v| v.position()[1] > 123.8125);
            assert_eq!(marks.clone().count(), 12);
            for v in marks {
                let [x, y, z] = v.position();
                assert_eq!(y, 123.8125 + 1. / 256.);
                assert!((x + 512.5) * dx + (z - 512.5) * dz >= 0.25);
                assert_eq!(v.material & 511, 511);
            }
        }
    }

    #[test]
    fn meshing_resolves_a_wall_run_once_per_edit_even_across_chunk_edges() {
        use std::cell::Cell;
        for top in [Block::Torch, Block::Stone, Block::Air] {
            let calls = Cell::new(0);
            let read = |[x, y, z]: [i32; 3]| {
                calls.set(calls.get() + 1);
                match (x, y, z) {
                    (15, 126, 5) => top,
                    (14..=16, 3..=125, 5) => Block::WetBrickWall,
                    _ => Block::Air,
                }
            };
            let mut cache = WallCache::default();
            let first = cache.form([15, 3, 5], &read);
            let width = first.geometry(false).parts()[0].max[2];
            assert_eq!(width, if top == Block::Torch { 12 } else { 11 });
            let count = calls.get();
            assert!(count <= 5 * 124, "too many neighbor reads {count}");
            for y in (3..126).rev() {
                let form = cache.form([15, y, 5], &read);
                if y < 125 {
                    assert_eq!(form, first);
                }
            }
            assert_eq!(count, calls.get());
        }
    }

    #[test]
    fn a_built_wall_closes_the_edge_only_when_the_next_chunk_arrives() {
        for dry in Block::ALL
            .iter()
            .copied()
            .filter(|b| b.is_wall() && !b.is_waterlogged())
        {
            let wet = dry.with_waterlogged(true);
            let mut w = World::with_generator(64, Generator::End);
            let pos = ChunkPos::at(-513, 512);
            w.set(-513, 123, 512, wet);
            w.set(-512, 123, 512, dry);
            let east = w.column(ChunkPos::at(-512, 512)).clone();
            for linked in [false, true, false] {
                let mut neighbors = [None; 8];
                neighbors[1] = linked.then_some(&east);
                let (mesh, _) = mesh_column(pos, w.column(pos), neighbors);
                let split = mesh
                    .iter()
                    .position(ColumnVertex::translucent)
                    .unwrap_or(mesh.len());
                let (wall, water) = mesh.split_at(split);
                assert!(!wall.is_empty() && !water.is_empty());
                let tip = wall
                    .iter()
                    .map(|v| v.position()[0])
                    .reduce(f32::max)
                    .unwrap();
                assert_eq!(tip, if linked { -512. } else { -512.25 });
                assert!(
                    !wall
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .any(|q| q.iter().all(|v| v.position()[0] == -512.))
                );
                for face in 0..3 {
                    assert_eq!(
                        face_tile(wet, face),
                        face_tile(dry.wall_source().unwrap(), face)
                    );
                }
            }
        }
    }
    #[test]
    fn isolated_walls_and_controls_mesh_their_actual_pick_bounds() {
        let mut w = World::with_generator(64, Generator::End);
        let pos = ChunkPos::at(-513, 512);
        let p = [-513, 123, 512];
        let mut seen = 0;
        for b in Block::ALL
            .iter()
            .copied()
            .filter(|b| b.is_wall() || matches!(b.launch_id(), 72 | 178 | 179 | 206..=208))
        {
            assert!(partial_block(b));
            w.set(p[0], p[1], p[2], b);
            let (mesh, _) = mesh_column(pos, w.column(pos), [None; 8]);
            let form = shape::resolve(b, p, false, |q| if q == p { b } else { Block::Air });
            let parts = form.parts();
            assert!(!parts.is_empty());
            for axis in 0..3 {
                let low = parts.iter().map(|q| q.min[axis]).min().unwrap();
                let high = parts.iter().map(|q| q.max[axis]).max().unwrap();
                let values = mesh
                    .iter()
                    .filter(|v| !v.translucent())
                    .map(|v| (v.position()[axis] - p[axis] as f32) * 16.);
                assert_eq!(
                    values.clone().reduce(f32::min),
                    Some(f32::from(low)),
                    "{b:?} min {axis}"
                );
                assert_eq!(
                    values.reduce(f32::max),
                    Some(if b.plate_signal().is_some_and(|n| n != 0) && axis == 1 {
                        0.5
                    } else {
                        f32::from(high)
                    }),
                    "{b:?} max {axis}"
                );
            }
            if matches!(b.launch_id(), 72 | 206..=208) {
                let pressed = b.mining_state() != b;
                assert!(
                    mesh.iter()
                        .all(|v| (v.material >> 10) & 3 == if pressed { 2 } else { 0 })
                );
                let source = match b.launch_id() {
                    207 => Block::GoldBlock,
                    208 => Block::IronBlock,
                    _ => {
                        rustcraft_voxel::wood::get(b.variant().into())
                            .unwrap()
                            .planks
                    }
                };
                for face in 0..3 {
                    assert_eq!(source_tile(b, face), source_tile(source, face));
                    assert_eq!(face_tile(b, face), face_tile(source, face));
                }
            }
            seen += 1;
        }
        assert_eq!(seen, 37 * 2 + 24 + 2 + 370);
    }

    #[test]
    fn cages_keep_six_inward_panels_and_expose_their_neighbors() {
        use glam::Vec3;
        let mut world = World::with_generator(64, Generator::End);
        let pos = ChunkPos::at(8, 8);
        world.set(8, 122, 8, Block::Spawner);
        world.set(8, 121, 8, Block::Grass);
        world.set(9, 121, 8, Block::Grass);
        for (neighbor, outer, inner) in [
            (Block::Air, 5, 6),
            (Block::Stone, 4, 6),
            (Block::Slab, 5, 6),
            (Block::Spawner, 8, 12),
        ] {
            world.set(9, 122, 8, neighbor);
            let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
            let mut counts = [0; 2];
            let mut behind = 0;
            for quad in mesh.as_chunks::<4>().0 {
                let tile = u32::from(quad[0].material & 511);
                let [a, b, c, _] = quad.map(|v| Vec3::from(v.position()));
                let normal = (b - a).cross(c - a).normalize();
                if tile / 3 == 52 {
                    let center = Vec3::new(if a.x > 9. { 9.5 } else { 8.5 }, 122.5, 8.5);
                    let distance = normal.dot(a - center);
                    assert!(distance == 0.5 || distance == -7. / 16.);
                    counts[usize::from(distance < 0.)] += 1;
                } else if a.x == 9. && normal == -Vec3::X && tile == face_tile(neighbor, 0) {
                    behind += 1;
                }
            }
            assert_eq!(counts, [outer, inner], "{neighbor:?}");
            assert_eq!(
                behind,
                usize::from(matches!(neighbor, Block::Stone | Block::Slab))
            );
        }
    }

    #[test]
    fn the_ground_remains_visible_through_an_open_cage() {
        let mut world = World::with_generator(64, Generator::End);
        let pos = ChunkPos::at(-513, 512);
        world.set(-513, 121, 512, Block::Grass);
        for cover in [Block::Spawner, Block::Stone] {
            world.set(-513, 122, 512, cover);
            let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
            let floor = mesh
                .iter()
                .filter(|v| v.material & 511 == face_tile(Block::Grass, 1) as u16);
            if cover == Block::Spawner {
                let floor: Vec<_> = floor.collect();
                assert_eq!(floor.len(), 4);
                assert!(
                    floor
                        .iter()
                        .all(|v| v.position()[1] == 122. && v.color_light[3] >> 4 > 0)
                );
            } else {
                assert_eq!(floor.count(), 0);
            }
        }
    }

    #[test]
    fn basin_levels_add_only_an_upward_water_quad_inside_the_iron_walls() {
        let mut w = World::with_generator(64, Generator::End);
        let pos = ChunkPos::at(-513, 512);
        let mut dry = Vec::new();
        for level in 0..=3 {
            w.set(-513, 122, 512, Block::cauldron(level));
            let (mesh, _) = mesh_column(pos, w.column(pos), [None; 8]);
            let split = mesh
                .iter()
                .position(ColumnVertex::translucent)
                .unwrap_or(mesh.len());
            let (walls, water) = mesh.split_at(split);
            if level == 0 {
                assert!(water.is_empty());
                dry = walls.to_vec();
                continue;
            }
            assert_eq!(
                bytemuck::cast_slice::<_, u8>(walls),
                bytemuck::cast_slice::<_, u8>(&dry)
            );
            assert_eq!(water.len(), 4);
            let y = 122. + f32::from(5 + 3 * level) / 16.;
            for (vertex, [x, z]) in water
                .iter()
                .zip([[2., 2.], [2., 14.], [14., 14.], [14., 2.]])
            {
                assert_eq!(vertex.position(), [-513. + x / 16., y, 512. + z / 16.]);
                assert_eq!(vertex.material & 511, face_tile(Block::Water, 1) as u16);
                assert_eq!(vertex.color_light[3] >> 4, 15);
            }
        }
    }

    #[test]
    fn earthen_pots_nest_at_the_shoulder_and_water_stays_outside_the_neck() {
        let mut world = World::with_generator(64, Generator::End);
        let pos = ChunkPos::at(-513, 512);
        let collar = tile_index(face_tile(Block::DecoratedPot, 2));
        for wet in [false, true] {
            world.set(-513, 122, 512, Block::decorated_pot(3, wet, true));
            for above in [Block::Air, Block::DecoratedPot, Block::Stone, Block::Air] {
                world.set(-513, 123, 512, above);
                let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
                assert_eq!(mesh.iter().any(ColumnVertex::translucent), wet);
                let mut rim = Vec::new();
                for v in mesh {
                    let y = v.position()[1];
                    if v.translucent() {
                        assert!(y <= 123.);
                    } else if u32::from((v.material & 511) | ((v.material >> 3) & 3584)) == collar {
                        rim.push(y);
                    }
                }
                if above == Block::Stone {
                    assert!(rim.is_empty());
                } else {
                    let bottom = if above == Block::Air { 123. } else { 124. };
                    assert_eq!(rim.iter().copied().reduce(f32::min), Some(bottom));
                    assert_eq!(
                        rim.iter().copied().reduce(f32::max),
                        Some(bottom + 3. / 16.)
                    );
                }
            }
        }
    }

    #[test]
    fn lava_cauldron_has_a_recessed_opaque_surface() {
        let mut world = World::with_generator(64, Generator::End);
        let pos = ChunkPos::at(-513, 512);
        world.set(-513, 122, 512, Block::LavaCauldron);
        let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
        assert!(!mesh.iter().any(ColumnVertex::translucent));
        let mut corners = 0;
        for vertex in &mesh {
            if vertex.material & 511 == face_tile(Block::Lava, 1) as u16 {
                corners += 1;
                let [x, y, z] = vertex.position();
                assert_eq!(y, 122.875);
                assert_eq!((x + 512.5).abs(), 0.375);
                assert_eq!((z - 512.5).abs(), 0.375);
            }
        }
        assert_eq!(corners, 4);
    }

    #[test]
    fn powder_snow_covers_the_basin_and_never_enters_the_water_pass() {
        let mut world = World::with_generator(64, Generator::End);
        let pos = ChunkPos::at(-513, 512);
        let crest = crate::textures::powder::FIRST + 1;
        for fill in [
            Block::PowderSnow,
            Block::PowderCauldronOne,
            Block::PowderCauldronTwo,
            Block::PowderCauldronFull,
        ] {
            world.set(-513, 122, 512, fill);
            let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
            assert!(!mesh.iter().any(ColumnVertex::translucent));
            let patch: Vec<_> = mesh
                .iter()
                .filter(|v| {
                    let id = u32::from((v.material & 511) | ((v.material >> 3) & 3584));
                    id == crest
                })
                .collect();
            assert_eq!(patch.len(), 4, "{fill:?}");
            let level = fill.powder_level();
            let y = 122. + level.map_or(1., |n| f32::from(5 + 3 * n) / 16.);
            let edge = if level.is_some() { 0.375 } else { 0.5 };
            for vertex in patch {
                let [x, height, z] = vertex.position();
                assert_eq!(height, y);
                assert_eq!((x + 512.5).abs(), edge);
                assert_eq!((z - 512.5).abs(), edge);
            }
        }
    }

    #[test]
    fn egg_shell_and_ground_rim_receive_sky_alongside_the_eggs_own_light() {
        let mut w = World::with_generator(64, Generator::End);
        let pos = ChunkPos::at(-513, 512);
        w.set(-513, 121, 512, Block::Grass);
        w.set(-513, 122, 512, Block::DragonEgg);
        let (mesh, _) = mesh_column(pos, w.column(pos), [None; 8]);
        let mut rim = false;
        let mut shell = false;
        for face in mesh.as_chunks::<4>().0 {
            let v = face[0];
            let tile = v.material & 511;
            if tile == 2 * 3 + 1 {
                assert_eq!(v.color_light[3], 0xf1);
                rim = true;
            } else if tile / 3 == 122 && tile % 3 != 2 {
                assert_eq!(v.color_light[3], 0xf1);
                shell = true;
            }
        }
        assert!(rim && shell);
    }

    #[test]
    fn cactus_has_a_lit_sand_rim_and_no_buried_caps() {
        let mut w = World::with_generator(64, Generator::End);
        let pos = ChunkPos::at(-513, 512);
        w.set(-513, 121, 512, Block::Sand);
        for y in 122..=124 {
            w.set(-513, y, 512, Block::Cactus);
        }
        let (mesh, _) = mesh_column(pos, w.column(pos), [None; 8]);
        let faces: Vec<_> = mesh
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|q| (q[0].material & 511) / 3 == 81)
            .collect();
        let (mut caps, mut walls, mut spines) = (0, 0, 0);
        for face in faces {
            assert!(face.iter().all(|v| v.color_light[3] >> 4 == 15));
            if face[0].material & 511 == 81 * 3 {
                walls += 1;
            } else if face
                .iter()
                .all(|v| v.position()[1] == face[0].position()[1])
            {
                assert_eq!(face[0].position()[1], 125.);
                caps += 1;
            } else {
                let [a, b, c, d] = face.map(|v| v.position());
                assert_eq!(a[1], b[1]);
                assert_eq!(c[1], d[1]);
                assert_eq!((a[1] - c[1]).abs(), 1. / 16.);
                spines += 1;
            }
        }
        assert_eq!((walls, caps, spines), (12, 1, 12 * 2 * 2));
        let sand = mesh
            .as_chunks::<4>()
            .0
            .iter()
            .find(|q| q[0].material & 511 == 12 * 3 + 1)
            .unwrap();
        assert!(sand.iter().all(|v| v.color_light[3] >> 4 == 15));
        assert_eq!(
            sand.iter()
                .map(|v| v.position()[0])
                .fold(f32::INFINITY, f32::min),
            -513.
        );
    }

    #[test]
    fn full_width_layers_merge_at_their_pick_height_without_a_buried_floor() {
        for (block, top) in [
            (Block::SnowLayer, 1. / 8.),
            (Block::SnowLayer4, 0.5),
            (Block::SnowLayer7, 7. / 8.),
            (Block::SnowLayer8, 1.),
            (Block::Slab, 0.5),
            (Block::Farmland, 15. / 16.),
        ] {
            let mut world = World::with_generator(64, Generator::End);
            let pos = ChunkPos::at(-516, 514);
            for x in -516..=-514 {
                for z in 514..=516 {
                    world.set(x, 121, z, Block::Grass);
                    world.set(x, 122, z, block);
                }
            }
            let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
            let planes = |y: f32| {
                mesh.as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|quad| quad.iter().all(|v| v.position()[1] == y))
                    .count()
            };
            assert_eq!(planes(122.), 0, "{block:?} interior");
            assert_eq!(planes(122. + top), 1, "{block:?} top");
            world.set(-515, 122, 515, Block::Air);
            let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
            let floor = mesh
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|q| q.iter().all(|v| v.position()[1] == 122.))
                .count();
            assert_eq!(floor, 1, "{block:?} exposes only the missing cell");
        }
    }

    #[test]
    fn connected_glass_has_two_outer_rims_and_a_clear_span() {
        for pane in [Block::GlassPane, Block::BlueStainedGlassPane] {
            let mut w = World::with_generator(64, Generator::End);
            let pos = ChunkPos::at(5, 8);
            for x in 4..=6 {
                w.set(x, 122, 8, pane);
            }
            let (mesh, _) = mesh_column(pos, w.column(pos), [None; 8]);
            let mut rims = [0; 3];
            for face in mesh.as_chunks::<4>().0 {
                if face[0].material & 511 == 102 * 3 + 2
                    && face.iter().any(|v| v.position()[1] == 122.)
                    && face.iter().any(|v| v.position()[1] == 123.)
                {
                    let x = face[0].position()[0].floor() as usize;
                    rims[x - 4] += 1;
                }
            }
            assert_eq!(rims, [3, 0, 3], "{pane:?}");
        }
    }

    #[test]
    fn shared_faces_disappear_across_a_chunk_edge_but_inset_sides_remain() {
        for (block, inset) in [
            (Block::Cactus, true),
            (Block::Glass, false),
            (Block::GlassPane, false),
            (Block::IronBars, false),
            (Block::Slab, false),
        ] {
            let mut w = World::with_generator(64, Generator::End);
            let pos = ChunkPos::at(-513, 512);
            for x in [-513, -512] {
                w.set(x, 123, 512, block);
            }
            let east = w.column(ChunkPos::at(-512, 512)).clone();
            let mut neighbors = [None; 8];
            neighbors[1] = Some(&east);
            let (mesh, _) = mesh_column(pos, w.column(pos), neighbors);
            assert!(!mesh.is_empty());
            let planes = |x: f32| {
                mesh.as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|q| q.iter().all(|v| v.position()[0] == x))
                    .count()
            };
            assert_eq!(planes(-512.), 0, "{block:?} seam");
            assert_eq!(
                planes(-512. - 1. / 16.),
                usize::from(inset),
                "{block:?} inset"
            );
            if matches!(block, Block::GlassPane | Block::IronBars) {
                // No cap between a connected pane's central post and its arm.
                assert_eq!(planes(-513. + 9. / 16.), 0);
            }
        }
    }
}

#[cfg(test)]
fn check_rod_ends(mesh: &[ColumnVertex], rod: Block, origin: [i32; 3]) {
    let facing = rod.rod_facing().unwrap();
    let axis = facing.iter().position(|&n| n != 0).unwrap();
    let inset = if rod.is_waterlogged() { 1. / 256. } else { 0. };
    for edge in [0., 1.] {
        let plane = origin[axis] as f32 + edge;
        let mut ends = 0;
        let mut sides = 0;
        for face in mesh.as_chunks::<4>().0 {
            if face[0].translucent() || face[0].position()[1] < origin[1] as f32 {
                continue;
            }
            let depths = face.map(|v| (v.position()[axis] - plane).abs());
            if depths == [inset; 4] {
                ends += 1;
            } else if depths.contains(&0.) {
                // All four walls must span the recessed face without a gap.
                assert_eq!(depths.iter().filter(|&&d| d == 0.).count(), 2, "{rod:?}");
                assert!(depths.iter().any(|&d| d > inset), "{rod:?}");
                sides += 1;
            }
        }
        assert_eq!((ends, sides), (1, 4), "{rod:?} at {edge}");
    }
}

#[test]
fn copper_insets_have_lit_rims_and_only_the_free_water_faces_in_a_real_column() {
    use crate::textures::copper;
    use rustcraft_voxel::{Generator, World};
    let mut w = World::with_generator(64, Generator::End);
    let (x, y, z) = (-517, 110, 516);
    let pos = ChunkPos::at(x, z);
    let mut count = 0;
    let mut rods = 0;
    for &b in Block::ALL.iter().filter(|b| b.is_copper_addition()) {
        w.set(x, y, z, b);
        let (mesh, _) = mesh_column(pos, w.column(pos), [None; 8]);
        let mut wet = 0;
        let mut faces = 0;
        let mut used = std::collections::BTreeSet::new();
        let mut min = [16u8; 3];
        let mut max = [0; 3];
        for q in mesh.as_chunks::<4>().0 {
            if q.iter().any(|v| v.position()[1] < y as f32) {
                continue;
            }
            let word = u32::from(q[0].material);
            let tile = (word & 511) | ((word >> 3) & 1536);
            if tile / 3 == 9 {
                assert!(b.is_waterlogged() && q.iter().all(ColumnVertex::translucent));
                wet += 1;
                if b.slab().is_some() {
                    for v in q {
                        let h = v.position()[1] - y as f32;
                        assert!(if b.is_lower_slab() {
                            h >= 0.5
                        } else {
                            h <= 0.5
                        });
                    }
                }
                continue;
            }
            if copper::index(tile).is_none() {
                continue;
            }
            assert!(q.iter().all(|v| !v.translucent()));
            let expected = (0..3).any(|f| copper::selector(b, f) == tile);
            assert!(expected, "{b:?} {tile}");
            used.insert(tile);
            faces += 1;
            for v in q {
                let xyz = v.position();
                for (axis, origin) in [x, y, z].into_iter().enumerate() {
                    let local = (xyz[axis] - origin as f32) * 16.;
                    assert!((0.0..=16.).contains(&local));
                    min[axis] = min[axis].min(local as u8);
                    max[axis] = max[axis].max(local as u8);
                }
                assert!(v.color_light[3] > 0, "{b:?}");
                if b.launch_id() == 223 {
                    assert_eq!(v.color_light[3] & 15, 14);
                }
            }
        }
        assert_eq!(wet > 0, b.is_waterlogged(), "{b:?}");
        assert!(faces > 0, "{b:?}");
        let occupied = shape::resolve(b, [x, y, z], false, |_| Block::Air)
            .bounds()
            .unwrap();
        if b.launch_id() == 223 {
            // A two-texel torch sits inside the wider pick target. Its
            // base steps one texel toward the supporting face.
            let support = b.support().unwrap();
            assert_eq!([min[1], max[1]], [occupied.min[1], occupied.max[1]]);
            for axis in [0, 2] {
                assert_eq!(min[axis], occupied.min[axis] + u8::from(support[axis] >= 0));
                assert_eq!(max[axis], occupied.max[axis] - u8::from(support[axis] <= 0));
            }
        } else {
            assert_eq!((min, max), (occupied.min, occupied.max), "{b:?}");
        }
        if b.launch_id() == 221 {
            check_rod_ends(&mesh, b, [x, y, z]);
            rods += 1;
            assert_eq!(faces, 11, "{b:?}");
            assert_eq!(wet, if b.is_waterlogged() { 6 } else { 0 });
            assert_eq!(used.len(), if b.rod_powered() { 2 } else { 3 });
        }
        if b.launch_id() == 223 {
            assert_eq!(used.len(), 3);
        }
        count += 1;
    }
    assert_eq!(count, 425 + 1024);
    assert_eq!(rods, 192);

    let rod = Block::LightningRod.with_waterlogged(true);
    w.set(x, y, z, rod);
    w.set(x, y + 1, z, Block::Water);
    let (mesh, _) = mesh_column(pos, w.column(pos), [None; 8]);
    check_rod_ends(&mesh, rod, [x, y, z]);
    assert!(!mesh.as_chunks::<4>().0.iter().any(|face| {
        face[0].translucent() && face.iter().all(|v| v.position()[1] == (y + 1) as f32)
    }));
}

#[test]
fn copper_rod_foot_culls_against_the_support_on_each_of_six_faces() {
    use crate::textures::copper;
    use rustcraft_voxel::{Generator, World};
    let mut w = World::with_generator(64, Generator::End);
    let p = [-517, 110, 516];
    let pos = ChunkPos::at(p[0], p[2]);
    for d in [
        [0, -1, 0],
        [0, 1, 0],
        [1, 0, 0],
        [-1, 0, 0],
        [0, 0, 1],
        [0, 0, -1],
    ] {
        let [x, y, z] = std::array::from_fn(|i| p[i] + d[i]);
        let mounted = Block::WeatheredLightningRod.attached(d).unwrap();
        for b in [mounted, mounted.with_waterlogged(true)] {
            w.set(p[0], p[1], p[2], b);
            w.set(x, y, z, Block::Stone);
            let (mesh, _) = mesh_column(pos, w.column(pos), [None; 8]);
            let faces = mesh
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|q| {
                    let word = u32::from(q[0].material);
                    copper::index((word & 511) | ((word >> 3) & 1536)).is_some()
                })
                .count();
            assert_eq!(faces, 10, "{b:?}");
        }
        w.set(x, y, z, Block::Air);
    }
}

#[test]
fn copper_grates_drop_only_matching_wax_and_age_faces_even_underwater() {
    use crate::textures::copper;
    use rustcraft_voxel::{Generator, World};
    let mut w = World::with_generator(64, Generator::End);
    let p = [-517, 110, 516];
    let pos = ChunkPos::at(p[0], p[2]);
    let grate = |n: u64| {
        Block::from_item(227, n % 8)
            .unwrap()
            .with_waterlogged(n >= 8)
    };
    for axis in 0..3 {
        let mut neighbor = p;
        neighbor[axis] += 1;
        let [x, y, z] = neighbor;
        let mut hidden = 0;
        for left in 0..16 {
            w.set(p[0], p[1], p[2], grate(left));
            for right in 0..16 {
                w.set(x, y, z, grate(right));
                let (mesh, _) = mesh_column(pos, w.column(pos), [None; 8]);
                let mut faces = 0;
                let mut sides = [0usize; 4];
                let mut caps = [0usize; 4];
                let mut seam = [0; 2];
                let mut water = 0;
                for quad in mesh.as_chunks::<4>().0 {
                    let word = u32::from(quad[0].material);
                    let tile = (word & 511) | ((word >> 3) & 1536);
                    if tile / 3 == 9 && quad.iter().all(|v| v.position()[1] >= p[1] as f32) {
                        assert!(quad.iter().all(ColumnVertex::translucent));
                        water += 1;
                        continue;
                    }
                    let Some(n) = copper::index(tile) else {
                        continue;
                    };
                    assert!((40..48).contains(&n));
                    let coords = quad.map(|v| v.position());
                    let cap = coords.iter().all(|at| at[1] == coords[0][1]);
                    assert_eq!(n >= 44, cap);
                    let count = if cap { &mut caps } else { &mut sides };
                    count[n as usize % 4] += 1;
                    assert!(
                        quad.iter()
                            .all(|v| !v.translucent() && v.color_light[3] > 0)
                    );
                    if coords
                        .iter()
                        .all(|at| (at[axis] - neighbor[axis] as f32).abs() <= 1. / 16.)
                    {
                        seam[usize::from(((word >> 10) & 3) > 0)] += 1;
                    }
                    faces += 1;
                }
                let hides = left % 8 == right % 8;
                hidden += usize::from(hides);
                assert_eq!(
                    faces,
                    if hides { 20 } else { 24 },
                    "axis {axis} {left} / {right}"
                );
                assert_eq!(
                    seam,
                    if hides { [0, 0] } else { [2, 2] },
                    "axis {axis} {left} / {right}"
                );
                for grade in 0..4 {
                    let uses = usize::from(left % 4 == grade) + usize::from(right % 4 == grade);
                    assert_eq!(
                        sides[grade as usize],
                        uses * if hides && axis != 1 { 6 } else { 8 }
                    );
                    assert_eq!(
                        caps[grade as usize],
                        uses * if hides && axis == 1 { 2 } else { 4 }
                    );
                }
                assert_eq!(water > 0, left >= 8 || right >= 8);
            }
        }
        assert_eq!(hidden, 32);
        w.set(x, y, z, Block::Air);
    }
}

#[test]
fn copper_posts_join_iron_and_carry_their_own_textures_on_opposite_sides() {
    use rustcraft_voxel::{Generator, World};
    let mut w = World::with_generator(64, Generator::End);
    let (x, y, z) = (-517, 110, 516);
    let pos = ChunkPos::at(x, z);
    for meta in 0..8 {
        for wet in [false, true] {
            let b = Block::from_item(226, meta).unwrap().with_waterlogged(wet);
            w.set(x, y, z, b);
            for mask in 0u32..16 {
                for (index, (dx, dz)) in [(-1, 0), (1, 0), (0, -1), (0, 1)].into_iter().enumerate()
                {
                    w.set(
                        x + dx,
                        y,
                        z + dz,
                        if mask & (1 << index) != 0 {
                            Block::IronBars
                        } else {
                            Block::Air
                        },
                    );
                }
                let (mesh, _) = mesh_column(pos, w.column(pos), [None; 8]);
                let mut arms = 0;
                let mut edge = 0;
                let mut iron = 0;
                for quad in mesh.as_chunks::<4>().0 {
                    let word = u32::from(quad[0].material);
                    let tile = (word & 511) | ((word >> 3) & 1536);
                    if (1512..1520).contains(&tile) {
                        assert_eq!(tile % 4, meta as u32 % 4);
                        assert!(
                            quad.iter()
                                .all(|v| !v.translucent() && v.color_light[3] > 0)
                        );
                        if tile < 1516 {
                            arms += 1;
                        } else {
                            edge += 1;
                        }
                    } else if tile / 3 == 101 {
                        iron += 1;
                    }
                }
                assert!(edge >= 2);
                assert_eq!(iron > 0, mask != 0);
                assert_eq!(arms, 2 * mask.count_ones(), "{b:?} {mask}");
            }
        }
    }
}

#[test]
fn sculk_veins_have_two_sides_per_support_and_wet_drums_hold_water_above_the_base() {
    use crate::textures::sculk;
    use rustcraft_voxel::{Generator, World};
    let mut world = World::with_generator(42, Generator::End);
    let pos = ChunkPos::at(-495, 515);
    let mut checked = 0;
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4329..=4334))
    {
        world.set(-495, 120, 515, b);
        let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
        let mut faces = 0;
        let mut water = 0;
        for q in mesh.as_chunks::<4>().0 {
            if q[0].position()[1] < 120. {
                continue;
            }
            if q[0].translucent() {
                water += 1;
                assert!(b.launch_id() == 4334 || q.iter().all(|v| v.position()[1] >= 120.5));
                continue;
            }
            let key = q[0].material;
            let tile = u32::from((key & 511) | ((key >> 3) & 3584));
            assert!(sculk::index(tile).is_some(), "{b:?} {tile}");
            faces += 1;
        }
        assert_eq!(water > 0, b.is_waterlogged(), "{b:?}");
        if b.launch_id() == 4334 {
            assert_eq!(faces, b.sculk_faces().count() * 2, "{b:?}");
            let mut panels = mesh
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|q| q[0].position()[1] >= 120. && !q[0].translucent());
            for (i, d) in Block::FACE_OFFSETS.into_iter().enumerate() {
                if !b.sculk_faces().any(|face| face == d) {
                    continue;
                }
                let axis = i / 2;
                let plane =
                    [-495., 120., 515.][axis] + if d[axis] < 0 { 1. / 64. } else { 63. / 64. };
                let front = panels.next().unwrap();
                let back = panels.next().unwrap();
                for (a, z) in front.iter().zip(back.iter().rev()) {
                    assert_eq!(a.position()[axis], plane, "{b:?} {d:?}");
                    assert_eq!(a.position(), z.position(), "{b:?} {d:?}");
                }
            }
            assert!(panels.next().is_none());
        } else if matches!(b.launch_id(), 4329 | 4332 | 4333) {
            assert!(faces >= 38, "{b:?} {faces}");
        } else {
            assert_eq!(faces, 6);
        }
        checked += 1;
    }
    assert_eq!(checked, 163);
}

#[test]
fn village_materials_survive_all_world_poses_and_miniatures() {
    use crate::textures::village;
    use rustcraft_voxel::{Generator, World};
    use std::collections::BTreeSet;
    let mut world = World::with_generator(64, Generator::End);
    let (x, y, z) = (-517, 110, 516);
    let pos = ChunkPos::at(x, z);
    let mut poses = 0;
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4288..=4290))
    {
        world.set(x, y, z, b);
        let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
        let mut placed = BTreeSet::new();
        let mut heights = BTreeSet::new();
        for v in mesh {
            let tile = u32::from((v.material & 511) | ((v.material >> 3) & 3584));
            if village::index(tile).is_none() {
                continue;
            }
            placed.insert(tile);
            if tile == village::selector(b, 2) && b.compost_level().is_some() {
                heights.insert(((v.position()[1] - y as f32) * 16.) as u8);
            }
        }
        if let Some(level) = b.compost_level() {
            assert_eq!(
                heights,
                BTreeSet::from([if level == 0 { 2 } else { 1 + level.min(7) * 2 }])
            );
        }
        let mut model = Vec::new();
        crate::avatars::miniature_block(&mut model, [0.; 3], 0.3, b, None);
        let carried = model
            .iter()
            .map(|v| tile_index(v.tile))
            .collect::<BTreeSet<_>>();
        assert!(!placed.is_empty(), "{b:?}");
        assert_eq!(placed, carried, "{b:?}");
        assert_eq!(
            crate::item_art::material_stack(b),
            rustcraft_survival::Stack::one(b.launch_id())
        );
        poses += 1;
    }
    assert_eq!(poses, 57);
}

#[test]
fn power_models_match_pick_bounds_light_and_water_on_every_mount() {
    use crate::textures::power;
    use rustcraft_voxel::{Generator, World};
    let mut world = World::with_generator(64, Generator::End);
    let (x, y, z) = (-517, 110, 516);
    let pos = ChunkPos::at(x, z);
    let mut count = 0;
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 75 | 76 | 4275..=4277))
    {
        world.set(x, y, z, b);
        let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
        let mut water = false;
        let mut used = std::collections::BTreeSet::new();
        let mut min = [16; 3];
        let mut max = [0; 3];
        for q in mesh.as_chunks::<4>().0 {
            if q.iter().any(|v| v.position()[1] < y as f32) {
                continue;
            }
            let word = u32::from(q[0].material);
            let tile = (word & 511) | ((word >> 3) & 3584);
            if tile / 3 == 9 {
                assert!(q.iter().all(ColumnVertex::translucent));
                water = true;
                continue;
            }
            assert!(power::index(tile).is_some(), "{b:?} {tile}");
            used.insert(tile);
            for v in q {
                assert!(!v.translucent());
                assert_eq!(v.color_light[3] & 15, b.emission(), "{b:?}");
                for (axis, origin) in [x, y, z].into_iter().enumerate() {
                    let local = ((v.position()[axis] - origin as f32) * 16.) as u8;
                    min[axis] = min[axis].min(local);
                    max[axis] = max[axis].max(local);
                }
            }
        }
        let shape = shape::resolve(b, [x, y, z], false, |_| Block::Air)
            .bounds()
            .unwrap();
        assert_eq!((min, max), (shape.min, shape.max), "{b:?}");
        assert_eq!(water, b.is_waterlogged(), "{b:?}");
        assert_eq!(
            used,
            (0..3)
                .map(|face| power::selector(b, face).unwrap())
                .collect(),
            "{b:?}"
        );
        count += 1;
    }
    assert_eq!(count, 77);
}

#[test]
fn sensor_column_and_miniatures_share_the_same_face_sets_and_heights() {
    use crate::textures::sensors;
    use rustcraft_voxel::{Generator, World};
    use std::collections::BTreeSet;
    let mut world = World::with_generator(64, Generator::End);
    let (x, y, z) = (-517, 110, 516);
    let pos = ChunkPos::at(x, z);
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4284..=4287))
    {
        world.set(x, y, z, b);
        let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
        let mut top = 0.;
        let mut placed = BTreeSet::new();
        for v in mesh {
            let tile = u32::from((v.material & 511) | ((v.material >> 3) & 3584));
            if sensors::index(tile).is_none() {
                continue;
            }
            assert!(!v.translucent());
            placed.insert(tile);
            top = f32::max(top, v.position()[1] - y as f32);
        }
        let expected = match b.launch_id() {
            4284 => 8.,
            4285 => 6.,
            _ => 16.,
        };
        assert_eq!(top, expected / 16., "{b:?}");
        let mut model = Vec::new();
        crate::avatars::miniature_block(&mut model, [0.; 3], 0.3, b, None);
        let carried = model
            .iter()
            .map(|v| tile_index(v.tile))
            .collect::<BTreeSet<_>>();
        assert_eq!(placed, carried, "{b:?}");
    }
}

#[test]
fn effigy_eyes_track_the_nose_and_never_face_backward_even_underwater() {
    use crate::textures::effigy;
    use rustcraft_voxel::{Generator, World};
    let mut world = World::with_generator(64, Generator::End);
    let (x, y, z) = (-517, 110, 516);
    let pos = ChunkPos::at(x, z);
    let mut count = 0;
    for &b in Block::ALL {
        let Some(s) = b.copper_statue() else {
            continue;
        };
        count += 1;
        world.set(x, y, z, b);
        let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
        let (axis, positive) = [(2, false), (0, true), (2, true), (0, false)][usize::from(s.turn)];
        let origin = [x, y, z][axis] as f32;
        let mut eyes = 0;
        let mut water = false;
        let mut seen = [false; 4];
        for quad in mesh.as_chunks::<4>().0 {
            if quad.iter().any(|v| v.position()[1] < y as f32) {
                continue;
            }
            let word = u32::from(quad[0].material);
            let tile = (word & 511) | ((word >> 3) & 3584);
            if quad[0].translucent() {
                water = true;
                continue;
            }
            let index = effigy::index(tile).expect("unexpected fallback material");
            assert_eq!(index / 4, u32::from(s.finish % 4 * 4 + s.pose));
            seen[(index % 4) as usize] = true;
            if index.is_multiple_of(4) {
                let plane = quad[0].position()[axis];
                assert!(quad.iter().all(|v| v.position()[axis] == plane));
                // The seated and running figures lean one texel farther
                // forward. Check the full eight-texel face above the arms.
                let inset = if matches!(s.pose, 1 | 2) { 4. } else { 5. };
                let front = if positive { 16. - inset } else { inset };
                let width = |v: &ColumnVertex| v.position()[2 - axis];
                let lo = quad.iter().map(width).fold(f32::INFINITY, f32::min);
                let hi = quad.iter().map(width).fold(f32::NEG_INFINITY, f32::max);
                if plane == origin + front / 16. && hi - lo == 0.5 {
                    eyes += 1;
                }
            }
        }
        assert_eq!((eyes, water, seen), (1, s.wet, [true; 4]), "{b:?}");
    }
    assert_eq!(count, 256);
}

#[test]
fn relic_world_mesh_keeps_the_half_cube_and_inward_cage_faces() {
    use rustcraft_voxel::{Generator, World};
    let mut w = World::with_generator(64, Generator::End);
    let pos = ChunkPos::at(8, 8);
    for b in [
        Block::HeavyCore,
        Block::HeavyCore.with_waterlogged(true),
        Block::TrialBreezeSpawner.trial_pose(false, 2),
        Block::vault(2, true, 1),
    ] {
        w.set(8, 122, 8, b);
        let (mesh, _) = mesh_column(pos, w.column(pos), [None; 8]);
        let mut count = 0;
        for v in mesh {
            let tile = u32::from((v.material & 511) | ((v.material >> 3) & 3584));
            if crate::textures::relic::index(tile).is_none() {
                continue;
            }
            count += 1;
            if b.launch_id() == 4317 {
                let [x, y, z] = v.position();
                assert!([8.25, 8.75].contains(&x) && [8.25, 8.75].contains(&z));
                assert!([122., 122.5].contains(&y));
            }
        }
        assert_eq!(count, if b.launch_id() == 4317 { 24 } else { 48 }, "{b:?}");
    }
}

#[test]
fn channel_art_keeps_the_prism_opaque_and_shell_under_water() {
    use crate::textures::channel;
    use rustcraft_voxel::{Generator, World};
    let mut world = World::with_generator(64, Generator::End);
    let pos = ChunkPos::at(8, 8);
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4380 | 4381))
    {
        world.set(8, 122, 8, b);
        let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
        let n = mesh.partition_point(|v| !v.translucent());
        assert!(mesh[..n].iter().all(|v| !v.translucent()));
        assert!(mesh[n..].iter().all(ColumnVertex::translucent));
        let mut counts = [0; 6];
        let mut water = false;
        for v in mesh {
            let tile = u32::from((v.material & 511) | ((v.material >> 3) & 3584));
            water |= matches!(tile / 3, 8 | 9);
            if let Some(slot) = channel::index(tile) {
                counts[slot as usize] += 1;
                assert_eq!(v.translucent(), slot == 0);
                if slot >= 3 {
                    let [x, y, z] = v.position();
                    for c in [x - 8., y - 122., z - 8.] {
                        assert!([5. / 16., 11. / 16.].contains(&c));
                    }
                }
            }
        }
        assert_eq!(water, b == Block::WetConduit);
        assert_eq!(
            counts,
            if b.launch_id() == 4380 {
                [24, 20, 24, 0, 0, 0]
            } else {
                [0, 0, 0, 16, 4, 4]
            },
            "{b:?}"
        );
    }
}
