//! Player, held-item and moving entity geometry.
mod animals;
mod bestiary;
mod creatures;
pub(crate) mod display;
mod fish;
mod folk;
mod horse;
pub(crate) mod look;
mod ominous;
pub(crate) mod paint;
pub(crate) mod projectiles;
mod reef;
pub(crate) use bestiary::AXOLOTLS;
pub(crate) use reef::INKS as REEF_INKS;
pub(crate) mod rider;
pub(crate) mod rig;
mod shulker;
mod spyglass;
mod wild;
mod wings;
mod worn;

pub use creatures::CreatureModel;
use rustcraft_survival::life::{ActorView, Body};

/// A turntable needs subjects and a light clock, never a simulation,
/// resident allocator, spawn rolls or the actor's AI.
#[derive(Default)]
pub(crate) struct Cast {
    pub(crate) entities: Vec<ActorView>,
    #[cfg(all(test, feature = "item-studio"))]
    pub(crate) time: u64,
}

impl Cast {
    pub(crate) fn entity(&mut self, at: [f32; 3], body: Body, health: u16) {
        let mut subject = ActorView::staged(
            self.entities.len() as u64 + 1,
            at,
            body,
            rustcraft_survival::life::Form::Natural,
        );
        subject.health = health;
        self.entities.push(subject);
    }
}

use crate::terrain::{BRIGHT, Vertex};
use glam::Vec3;
use rustcraft_net::Peer;

/// One model unit is one skin texel. All faces are wound outwards,
/// with the explorer looking down -Z at zero yaw.
pub fn append_peer(vertices: &mut Vec<Vertex>, p: &Peer, layer: u32, stride: f32) {
    if let Some((head, foot)) = p.gesture.bed {
        let sleeping = Peer {
            session: 0,
            epoch: 0,
            gesture: Default::default(),
            name: String::new(),
            skin: None,
            feet: [0.; 3],
            swing: 0,
            sneak: false,
            pitch: 0.,
            yaw: 0.,
            held: None,
            offhand: None,
            weapon_pose: None,
            armor: p.armor,
        };
        let start = vertices.len();
        append_standing(vertices, &sleeping, layer, 0., 0.);
        // Rotate the entire articulated model around the mattress. Keep the
        // head at the pillow even if the player used the foot of the bed.
        let pillow = Vec3::from(head.map(|i| i as f32)) + Vec3::new(0.5, 0.85, 0.5);
        let forward = if foot == head {
            -Vec3::Z
        } else {
            (Vec3::from(head.map(|i| i as f32)) - Vec3::from(foot.map(|i| i as f32)))
                .normalize_or_zero()
        };
        let rotation = glam::Quat::from_rotation_y(forward.x.atan2(forward.z))
            * glam::Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        for vertex in &mut vertices[start..] {
            let local = Vec3::from(vertex.pos) - Vec3::Y * 1.5;
            vertex.pos = (pillow + rotation * local).to_array();
        }
        return;
    }
    if p.gesture.sitting {
        rider::sit(vertices, p, layer);
    } else {
        append_standing(vertices, p, layer, stride, p.yaw);
    }
}

pub(crate) fn append_standing(
    vertices: &mut Vec<Vertex>,
    p: &Peer,
    layer: u32,
    stride: f32,
    body_yaw: f32,
) {
    append_explorer(vertices, p, layer, stride, body_yaw, None, None);
}

// The face, headgear and raised spyglass share the gaze transform, including
// during interpolation between network snapshots and changes of rail grade.
type GazeParts = [std::ops::Range<usize>; 3];

// Reuse the same skin, active arms, gestures and equipment while riding.
// The seated rig supplies the folded legs and each hand left on the reins.
pub(crate) fn append_explorer(
    vertices: &mut Vec<Vertex>,
    p: &Peer,
    layer: u32,
    stride: f32,
    body_yaw: f32,
    seat_lean: Option<glam::Quat>,
    walk_tick: Option<u64>,
) -> (GazeParts, usize) {
    let head_start = vertices.len();
    let seated = seat_lean.is_some();
    let gliding = p.armor[1] == 842 && p.gesture.gliding && !seated;
    let prone = gliding || p.gesture.crawling && !seated;
    let stride = if gliding { 0. } else { stride };
    let yaw = glam::Quat::from_rotation_y(-p.yaw);
    let body = glam::Quat::from_rotation_y(-body_yaw);
    let scale = 1.8 / 32.;
    let crouch = if p.sneak && !prone { 2. } else { 0. };
    let (hand, left) = crate::held::arm_angles(p, stride);
    let pitch = if gliding {
        p.pitch.clamp(-1.54, 1.54)
    } else {
        0.
    };
    let tilt = prone.then(|| body * glam::Quat::from_rotation_x(pitch - 1.4) * body.inverse());
    // The low rig is tilted around the torso after posing. Undo that tilt
    // for the scoped sight line, even when the shoulders lag behind a turn.
    let aim = yaw * glam::Quat::from_rotation_x(p.pitch);
    let sight = tilt.map_or(aim, |rotation| rotation.inverse() * aim);
    // Rotate around the resting head center. Pivoting at the neck while
    // looking up from a crawl would fold the head into the torso.
    let rest = if prone {
        yaw * glam::Quat::from_rotation_x(1.28)
    } else {
        aim
    };
    let center = Vec3::Y * 24. + rest * (Vec3::Y * 4.);
    let glass = spyglass::Raised::new(p, body, sight, center, seat_lean);
    let head = if glass.is_some() { sight } else { rest };
    let head_point =
        |local: Vec3| Vec3::from(p.feet) + (center - Vec3::Y * crouch + head * local) * scale;
    let joint_and_bend = |x: f32, pivot: f32, angle: f32| {
        if pivot == 23.
            && let Some(scope) = glass.filter(|g| g.left == (x < 0.))
        {
            (scope.shoulder, scope.arm)
        } else {
            (Vec3::Y * pivot, glam::Quat::from_rotation_x(angle))
        }
    };
    if let Some(block) = rustcraft_voxel::Block::from_launch_id(p.armor[0]).filter(|b| b.is_head())
    {
        crate::terrain::heads::portable(vertices, block, walk_tick, |v| {
            let local = (v - Vec3::new(8., 0., 8.)) * Vec3::new(-1.15, 1.15, -1.15);
            head_point(local - Vec3::Y * 4.)
        });
    } else {
        skin_box(vertices, layer, [8., 8., 8.], [0, 0], [32, 0], head_point);
    }
    let face = head_start..vertices.len();
    for (center, size, origin, outer, pivot, angle) in [
        ([0., 18., 0.], [8., 12., 4.], [16, 16], [16, 32], 18., 0.),
        ([6., 18., 0.], [4., 12., 4.], [40, 16], [40, 32], 23., hand),
        ([-6., 18., 0.], [4., 12., 4.], [32, 48], [48, 48], 23., left),
        ([2., 6., 0.], [4., 12., 4.], [0, 16], [0, 32], 12., -stride),
        ([-2., 6., 0.], [4., 12., 4.], [16, 48], [0, 48], 12., stride),
    ] {
        if seated && (pivot == 12. || pivot == 23. && rider::free_hand(p, center[0])) {
            continue;
        }
        let (joint, bend) = joint_and_bend(center[0], pivot, angle);
        let offset = if pivot > 12. {
            -Vec3::Y * crouch
        } else {
            Vec3::ZERO
        };
        if pivot == 23.
            && p.gesture.meal_tick.is_some()
            && (center[0] < 0.) == p.offhand.is_some_and(|s| s.active)
        {
            let elbow = offset + Vec3::new(center[0], 23., 0.) - bend * Vec3::Y * 5.;
            let mut forearm = crate::held::forearm(p, angle);
            if center[0] < 0. {
                forearm.y *= -1.;
                forearm.z *= -1.;
            }
            // Two six-texel sections keep the original sleeve and skin.
            // Reuse the original end caps at the new elbow joint.
            for (upper, part) in [(true, bend), (false, forearm)] {
                let start = vertices.len();
                let mid = if upper { 3. } else { -3. };
                skin_box(vertices, layer, [4., 6., 4.], origin, outer, |v| {
                    Vec3::from(p.feet) + body * (elbow + part * (v + Vec3::Y * mid)) * scale
                });
                if !upper {
                    for v in &mut vertices[start..] {
                        let base = if v.color[1] >= 32. { 32. } else { 16. };
                        if v.color[1] >= base + 4. {
                            v.color[1] += 6.;
                        }
                    }
                }
            }
            continue;
        }
        skin_box(vertices, layer, size, origin, outer, |local| {
            Vec3::from(p.feet)
                + body * (offset + joint + bend * (Vec3::from(center) + local - joint)) * scale
        });
    }
    let hat_start = vertices.len();
    if p.armor[0] == 4256 {
        // Fit the full cube over both skin layers. The carved front looks
        // down local -Z and turns about the same neck joint as the face.
        let start = vertices.len();
        miniature_block(
            vertices,
            [0.; 3],
            0.,
            rustcraft_voxel::Block::CarvedPumpkin,
            None,
        );
        for v in &mut vertices[start..] {
            v.pos = head_point(Vec3::from(v.pos) * (10. / 0.28)).to_array();
        }
    }
    let mut hat_end = vertices.len();
    let plate =
        |slot: usize, center: [f32; 3], half: [f32; 3], pivot: f32, finish: worn::Finish| {
            let angle = match pivot {
                12. => -center[0].signum() * stride,
                23. if center[0] > 0. => hand,
                23. => left,
                _ => 0.,
            };
            if seated && (slot >= 2 || slot == 1 && pivot == 23. && rider::free_hand(p, center[0]))
            {
                return;
            }
            let start = vertices.len();
            worn::plate(vertices, p.armor[slot], center, half, finish);
            if start == vertices.len() {
                return;
            }
            if slot == 0 {
                hat_end = vertices.len();
                for v in &mut vertices[start..] {
                    v.pos = head_point(Vec3::from(v.pos) - Vec3::Y * (pivot + 4.)).to_array();
                }
                return;
            }
            let (joint, bend) = joint_and_bend(center[0], pivot, angle);
            let offset = if pivot > 12. {
                -Vec3::Y * crouch
            } else {
                Vec3::ZERO
            };
            for v in &mut vertices[start..] {
                let pos = offset + joint + bend * (Vec3::from(v.pos) - joint);
                v.pos = (Vec3::from(p.feet) + body * pos * scale).to_array();
            }
        };
    worn::outline(plate);
    if p.armor[1] == 842 {
        wings::draw(vertices, gliding, |local| {
            Vec3::from(p.feet) + body * (local - Vec3::Y * crouch) * scale
        });
    }
    let mut eyepiece = 0..0;
    if let Some(scope) = glass.filter(|g| !g.left) {
        eyepiece = scope.draw(vertices, p, body, crouch);
    } else {
        crate::held::attach(vertices, p, body, hand, crouch);
    }
    // The portrait depth-sorts both hands together but uses separate block atlases.
    let left_start = vertices.len();
    if let Some(scope) = glass.filter(|g| g.left) {
        eyepiece = scope.draw(vertices, p, body, crouch);
    } else {
        crate::held::attach_left(vertices, p, body, left, crouch);
    }
    if let Some(tilt) = tilt {
        let waist = Vec3::from(p.feet) + Vec3::Y * (16. * scale);
        // A level glide or crawl puts the waist at the center of the low hull.
        // Raise the pivot for a steep dive so the head clears the ground.
        let drop =
            (16. * scale - rustcraft_voxel::player::PRONE_HEIGHT * 0.5) * (1. - pitch.sin().abs());
        let pivot = waist - Vec3::Y * drop;
        for vertex in &mut vertices[head_start..] {
            vertex.pos = (pivot + tilt * (Vec3::from(vertex.pos) - waist)).to_array();
        }
    }
    ([face, hat_start..hat_end, eyepiece], left_start)
}

pub(crate) fn skin_box(
    vertices: &mut Vec<Vertex>,
    layer: u32,
    size: [f32; 3],
    origin: [u8; 2],
    outer: [u8; 2],
    transform: impl Fn(Vec3) -> Vec3,
) {
    let [w, h, d] = size;
    for ([u, v], inflate) in [(origin, 0.), (outer, if h == 8. { 0.5 } else { 0.23 })] {
        let u = u as f32;
        let v = v as f32;
        let half = Vec3::from(size) * 0.5 + Vec3::splat(inflate);
        let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z);
        for (normal, right, down, left, top, width, height, shade) in [
            (-z, -x, -y, u + d, v + d, w, h, 1.),
            (z, x, -y, u + d + w + d, v + d, w, h, 0.89),
            (x, -z, -y, u, v + d, d, h, 0.83),
            (-x, z, -y, u + d + w, v + d, d, h, 0.83),
            (y, -x, -z, u + d, v, w, d, 1.),
            (-y, -x, z, u + d + w, v, w, d, 0.65),
        ] {
            for (a, b) in [(0., 0.), (0., 1.), (1., 1.), (0., 0.), (1., 1.), (1., 0.)] {
                let local = half * (normal + right * (2. * a - 1.) + down * (2. * b - 1.));
                let world = transform(local);
                vertices.push(Vertex {
                    pos: world.to_array(),
                    color: [
                        left + 0.01 + a * (width - 0.02),
                        top + 0.01 + b * (height - 0.02),
                        shade,
                    ],
                    tile: (400 + layer) | BRIGHT,
                });
            }
        }
    }
}

pub(crate) fn miniature_block(
    out: &mut Vec<Vertex>,
    at: [f32; 3],
    yaw: f32,
    b: rustcraft_voxel::Block,
    bed_offset: Option<f32>,
) {
    portable_block(out, at, yaw, b, bed_offset, None);
}

fn portable_block(
    out: &mut Vec<Vertex>,
    at: [f32; 3],
    yaw: f32,
    b: rustcraft_voxel::Block,
    bed_offset: Option<f32>,
    pot_faces: Option<[u16; 4]>,
) {
    let shape = rustcraft_voxel::shape::item(b);
    let parts = crate::terrain::portable_parts(b, &shape);
    let height = parts.iter().map(|part| part.max[1]).max().unwrap_or(16);
    let height = if b.campfire_lit() { 16 } else { height };
    let (center, scale) = if b == rustcraft_voxel::Block::ChorusPlant {
        (Vec3::splat(8.), 0.28 / 16.)
    } else if b.launch_id() == 4381 {
        // The loose shell spins about its own center, slightly enlarged.
        (Vec3::splat(8.), 0.28 / 9.)
    } else if b.shelf().is_some() {
        // A detached bracket no longer has a supporting wall. Spin it
        // around its own center, not the center of the former block cell.
        let part = parts[0];
        let center = Vec3::from(part.min.map(f32::from)) + Vec3::from(part.max.map(f32::from));
        (center * 0.5, 0.28 / 16.)
    } else if let Some(offset) = bed_offset {
        let y = if b.is_straw_bed() { 4. } else { 5. };
        (Vec3::new(8., y, 16. - offset), 0.28 * 0.7 / 16.)
    } else if b.is_wood_shelf() {
        let right = Vec3::from(b.shelf_right().map(|v| v as f32));
        (Vec3::splat(8.) - right.cross(Vec3::Y) * 5.5, 0.28 / 16.)
    } else {
        (Vec3::new(8., f32::from(height) / 2., 8.), 0.28 / 16.)
    };
    // A portable button is small enough to disappear against the hand.
    let scale = if matches!(b.launch_id(), 178 | 206) {
        1.5 * scale
    } else {
        scale
    };
    let turn = glam::Quat::from_rotation_y(-yaw);
    if b.is_head() {
        let scale = scale
            * if matches!(b.launch_id(), 4321 | 4322) {
                1.15
            } else {
                1.65
            };
        crate::terrain::heads::portable(out, b, None, |v| {
            Vec3::from(at) + turn * (v - center) * scale
        });
        return;
    }
    if b.campfire_lit() {
        crate::terrain::hearth::miniature(out, b, at, turn, scale);
    }
    if let Some(faces) = pot_faces {
        crate::terrain::sherds::panels(out, faces, |p| {
            Vec3::from(at) + turn * (p - center) * scale
        });
    }
    for (part, inward) in crate::terrain::mesh_parts(b, parts) {
        let b = crate::terrain::part_material(b, part);
        let start = out.len();
        let low = Vec3::from(part.min.map(f32::from));
        let high = Vec3::from(part.max.map(f32::from));
        // Partial pieces sample the texels they occupy in a block.
        // Build those faces in the original grid before rotating them.
        // The chart wraps a corner and the loom threads cross the lip.
        // Keep world-space orientation on these full cubes too.
        let crop = matches!(b.launch_id(), 4291..=4293)
            || b.automation().is_some()
            || rustcraft_voxel::Block::is_logic_item(b.launch_id())
            || part.min != [0; 3]
            || part.max != [16; 3];
        let tint = crate::terrain::color(b, 1, true);
        let mid = (low + high) * 0.5;
        let half = (high - low) * 0.5;
        if crop {
            cuboid(out, [0.; 3], 0., mid.to_array(), half.to_array(), tint);
        } else {
            cuboid(
                out,
                at,
                yaw,
                ((mid - center) * scale).to_array(),
                (half * scale).to_array(),
                tint,
            );
        }
        for (i, face) in out[start..].as_chunks_mut::<6>().0.iter_mut().enumerate() {
            // Cuboid axes cycle XYZ. Rotate X faces into UV order so
            // directional textures stay upright as the wrist turns.
            if i < 2 {
                let original = *face;
                let order = if i == 0 {
                    [1, 2, 5, 1, 5, 0]
                } else {
                    [5, 0, 1, 5, 1, 2]
                };
                *face = order.map(|k| original[k]);
            }
            let side = crate::terrain::part_face(b, part, i / 2, i % 2 == 1);
            if inward {
                face.reverse();
            }
            let tile = if b == rustcraft_voxel::Block::StructureBlock {
                crate::terrain::pack_tile(crate::textures::logic::BLANK)
            } else {
                crate::terrain::part_tile(b, part, side)
            } | crate::terrain::MINIATURE
                | BRIGHT;
            for v in face {
                if crop {
                    if b.launch_id() == 4290 {
                        let [x, y, z] = v.pos;
                        v.pos[1] += crate::terrain::lectern_rise(b, x, y, z);
                    }
                    v.project_face(i / 2);
                    if matches!(b.launch_id(), 4200..=4216) {
                        v.pos = crate::terrain::candle_detail(part, v.pos);
                    }
                    if b.launch_id() == 4328 && part.min[1] >= 16 && i / 2 != 1 {
                        // The raised pot collar samples the next repeat.
                        v.color[1] -= 1.;
                    }
                    v.pos =
                        (Vec3::from(at) + turn * (Vec3::from(v.pos) - center) * scale).to_array();
                }
                v.tile = tile;
            }
        }
    }
}

// Carry thin cutouts upright. The placed shape still follows its supports.
pub(crate) fn portable_cutout(block: rustcraft_voxel::Block) -> bool {
    crate::terrain::plant(block)
        || block == rustcraft_voxel::Block::SculkVein
        || matches!(block.launch_id(), 4389..=4391)
}

pub fn miniature(out: &mut Vec<Vertex>, at: [f32; 3], yaw: f32, s: rustcraft_survival::Stack) {
    let block = crate::item_art::model_block(s)
        .filter(|_| s.id > 0 && !crate::item_art::sprite_block(s.id));
    if let Some(b) = block.filter(|&b| !portable_cutout(b)) {
        if let Some(banner) = b.banner() {
            crate::terrain::pennants::miniature(out, at, yaw, banner, s);
            return;
        }
        if crate::machine_art::special(b) {
            let turn = glam::Quat::from_rotation_y(-yaw);
            let size = match b.launch_id() {
                69 => 0.35,
                77 => 0.42,
                _ => 0.28,
            };
            out.extend(crate::machine_art::portable(b).iter().map(|v| Vertex {
                pos: (Vec3::from(at) + turn * Vec3::from(v.pos) * size).to_array(),
                ..*v
            }));
            return;
        }
        if matches!(s.id, 64 | 71) {
            door(out, at, yaw, b);
            return;
        }
        if b.is_bed()
            && let Some(halves) = crate::terrain::bed_halves(s.id, s.meta)
        {
            for (block, offset) in halves {
                miniature_block(out, at, yaw, block, Some(offset));
            }
        } else {
            let pose = crate::item_art::item_pose(b);
            let faces = if s.id == 4328 {
                s.pot_faces(pose.storage_turn())
            } else {
                None
            };
            portable_block(out, at, yaw, pose, None, faces);
        }
        return;
    }
    if s.id == 724 {
        let start = out.len();
        crate::ending::crystal(out, [0.; 3], yaw);
        for vertex in &mut out[start..] {
            vertex.pos = (Vec3::from(at) + Vec3::from(vertex.pos) * 0.211).to_array();
        }
        return;
    }
    // Dropped sprites bob above the floor. Both sides share
    // the same atlas as the hotbar, with the same cutouts and variant colors.
    let [u, v] = crate::item_art::sprite_origin(s).map(|n| n as f32);
    let right = Vec3::new(yaw.cos(), 0., yaw.sin()) * 0.41;
    if let Some(image) = crate::item_art::painted_item(s) {
        crate::item_art::painted_runs(&image, |left, right_edge, y, rgb| {
            let color = rgb.map(|c| f32::from(c) / 255.);
            let (l, r) = (left as f32 / 16., right_edge as f32 / 16.);
            let (top, bottom) = (1. - y as f32 / 16., 1. - (y + 1) as f32 / 16.);
            for side in [1., -1.] {
                for (a, b) in [
                    (l, bottom),
                    (r, bottom),
                    (r, top),
                    (l, bottom),
                    (r, top),
                    (l, top),
                ] {
                    let pos =
                        Vec3::from(at) + right * (a - 0.5) * side + Vec3::Y * (b - 0.5) * 0.41;
                    out.push(Vertex {
                        pos: pos.to_array(),
                        color,
                        tile: u32::MAX,
                    });
                }
            }
        });
        return;
    }
    let tile = block.map_or(480, |b| {
        // A tall plant's lower block contains only the stem. Use the same
        // whole plant portrait in a hand, a dropped stack and a slot.
        let face = crate::textures::meadow::icon(b.launch_id())
            .or_else(|| crate::textures::pale::icon(b.launch_id()))
            .or_else(|| crate::textures::ancient::icon(b.launch_id()))
            .or_else(|| crate::textures::geodes::icon(b.launch_id()))
            .or_else(|| crate::textures::rime::icon(b.launch_id()))
            .or_else(|| crate::textures::sulfur::icon(b.launch_id()))
            .or_else(|| crate::textures::staves::icon(b.launch_id()))
            .map(crate::terrain::pack_tile)
            .unwrap_or_else(|| crate::terrain::face_tile(b, 0));
        face | crate::terrain::MINIATURE
    });
    for side in [1., -1.] {
        for (a, b) in [(0., 0.), (1., 0.), (1., 1.), (0., 0.), (1., 1.), (0., 1.)] {
            let pos = Vec3::from(at) + right * (a - 0.5) * side + Vec3::Y * (b - 0.5) * 0.41;
            out.push(Vertex {
                pos: pos.to_array(),
                color: block.map_or(
                    [u + 0.01 + a * 15.98, v + 0.01 + (1. - b) * 15.98, 1.],
                    |b| crate::terrain::color(b, 1, true),
                ),
                tile: tile | BRIGHT,
            });
        }
    }
}

// A door is a two-cell model with an independent texture on each half.
// Keep the pair one item tall, centered around the hand or pickup.
fn door(out: &mut Vec<Vertex>, at: [f32; 3], yaw: f32, block: rustcraft_voxel::Block) {
    let scale = 0.28 / 32.;
    for (panel, y) in [(0, -8.), (1, 8.)] {
        let start = out.len();
        cuboid(
            out,
            at,
            yaw,
            [0., y * scale, 0.],
            [8. * scale, 8. * scale, 1.5 * scale],
            crate::terrain::color(block, 1, true),
        );
        for (i, face) in out[start..].as_chunks_mut::<6>().0.iter_mut().enumerate() {
            let index = if i / 2 == 2 { panel } else { 2 };
            let tile = crate::terrain::face_tile(block, index) | crate::terrain::MINIATURE | BRIGHT;
            for v in face {
                v.tile = tile;
            }
        }
    }
}

#[test]
fn portable_doors_have_a_full_upper_and_lower_panel() {
    for id in [64, 71] {
        let mut mesh = Vec::new();
        miniature(&mut mesh, [0.; 3], 0., rustcraft_survival::Stack::one(id));
        for panel in 0..=1 {
            let faces = mesh
                .as_chunks::<6>()
                .0
                .iter()
                .filter(|f| f[0].tile & 511 == 3 * u32::from(id) + panel);
            assert_eq!(faces.clone().count(), 2);
            for face in faces {
                assert!((face[2].pos[1] - face[0].pos[1] - 0.14).abs() < 0.00001);
                assert_eq!(face[0].pos[1] < 0., panel == 0);
            }
        }
    }
}

#[test]
fn carried_cage_has_a_recessed_inward_lattice_as_it_turns() {
    for yaw in [0., 1.2] {
        let mut mesh = Vec::new();
        miniature(&mut mesh, [0.; 3], yaw, rustcraft_survival::Stack::one(52));
        assert_eq!(mesh.len(), 72);
        for (index, triangle) in mesh.as_chunks::<3>().0.iter().enumerate() {
            let [a, b, c] = triangle.map(|v| Vec3::from(v.pos));
            let distance = (b - a).cross(c - a).normalize().dot(a);
            let expected = if index < 12 { 0.14 } else { -0.14 * 7. / 8. };
            assert!((distance - expected).abs() < 0.00001);
        }
    }
}

#[test]
fn miniature_beds_have_a_wooden_frame_and_keep_both_halves_as_they_turn() {
    use rustcraft_survival::Stack;
    use rustcraft_voxel::Block;
    for meta in 0..16 {
        let stack = Stack {
            id: 26,
            meta,
            count: 1,
        };
        let mut model = vec![];
        miniature(&mut model, [0.; 3], 0., stack);
        assert_eq!(model.len(), 10 * 36, "{meta}");
        for (material, pieces) in [(Block::Planks, 6), (Block::Wool, 1), (Block::Bed, 3)] {
            let tile = crate::terrain::face_tile(material, 1);
            assert_eq!(
                model.iter().filter(|v| v.tile & 511 == tile).count(),
                6 * pieces
            );
        }
        let bounds = model.iter().map(|v| Vec3::from(v.pos));
        let high = bounds.clone().fold(Vec3::splat(f32::MIN), Vec3::max);
        let low = bounds.fold(Vec3::splat(f32::MAX), Vec3::min);
        let size = high - low;
        assert!((size.z - size.x * 2.).abs() < 0.0001);
        assert!((high + low).length() < 0.0001);
        let mut turned = vec![];
        miniature(&mut turned, [1., 2., 3.], 1.2, stack);
        assert_eq!(turned.len(), model.len());
        for (a, b) in model.iter().zip(turned) {
            assert_eq!(a.color, b.color);
            assert_eq!(a.tile, b.tile);
        }
    }
}

#[test]
fn miniature_texels_follow_the_piece_during_rotation() {
    use rustcraft_survival::Stack;
    let mut first = Vec::new();
    let mut turned = Vec::new();
    for id in [34, 44, 53, 54, 90, 92, 96, 101, 102, 118, 119] {
        first.clear();
        turned.clear();
        miniature(&mut first, [0.; 3], 0., Stack::one(id));
        miniature(&mut turned, [1., 2., 3.], 1.2, Stack::one(id));
        assert_eq!(first.len(), turned.len());
        for (a, b) in first.iter().zip(&turned) {
            assert_eq!(a.color, b.color);
            let [u, v, tag] = a.color;
            assert!(
                (0.0..=1.).contains(&u) && (0.0..=1.).contains(&v) && tag < 0.,
                "{id}"
            );
        }
        if id == 44 {
            // Slab sides use the lower eight rows. Their top keeps
            // the entire square, even after the hand has turned it.
            for (index, face) in first.as_chunks::<6>().0.iter().enumerate() {
                let high = face.iter().map(|v| v.color[1]).fold(0., f32::max);
                assert_eq!(high, if index / 2 == 1 { 1. } else { 0.5 });
            }
        }
    }
}

#[test]
fn miniatures_keep_block_shapes_and_item_atlas_coordinates() {
    use rustcraft_survival::Stack;
    let mut v = vec![];
    // Face UVs in the shader count up from the bottom. Item sheet rows
    // count down from the top. Both types must put the stem at the bottom.
    for id in [38, 260] {
        miniature(&mut v, [0.; 3], 0., Stack::one(id));
        assert_eq!(v.len(), 12);
        for face in v.as_chunks::<6>().0 {
            assert!(face[0].pos[1] < face[2].pos[1]);
            if id == 260 {
                assert!(face[0].color[1] > face[2].color[1]);
            }
        }
        v.clear();
    }
    miniature(&mut v, [0.; 3], 0., Stack::one(53));
    assert_eq!(v.len(), 72);
    v.clear();
    miniature(&mut v, [0.; 3], 0., Stack::one(264));
    let [x, y] = crate::item_art::sprite_origin(Stack::one(264));
    assert_eq!(v.len(), 12);
    assert!(v.iter().all(|a| (a.tile & 511) == 480
        && a.color[0] as u32 / 16 == x / 16
        && a.color[1] as u32 / 16 == y / 16));
}

pub(crate) fn cuboid(
    vertices: &mut Vec<Vertex>,
    feet: [f32; 3],
    yaw: f32,
    offset: [f32; 3],
    half: [f32; 3],
    color: [f32; 3],
) {
    emit_cuboid(vertices, feet, yaw, offset, half, color)
}

fn emit_cuboid<V: From<Vertex>>(
    vertices: &mut Vec<V>,
    feet: [f32; 3],
    yaw: f32,
    offset: [f32; 3],
    half: [f32; 3],
    color: [f32; 3],
) {
    let (s, c) = yaw.sin_cos();
    for axis in 0..3 {
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        for sign in [-1., 1.] {
            for (a, b) in [
                (-1., -1.),
                (1., -1.),
                (1., 1.),
                (-1., -1.),
                (1., 1.),
                (-1., 1.),
            ] {
                let mut corner = Vec3::from(offset);
                corner[axis] += half[axis] * sign;
                corner[u] += half[u] * a * sign;
                corner[v] += half[v] * b;

                let pos = Vec3::from(feet)
                    + Vec3::new(
                        c * corner.x - s * corner.z,
                        corner.y,
                        s * corner.x + c * corner.z,
                    );
                vertices.push(
                    Vertex {
                        tile: u32::MAX,
                        pos: pos.to_array(),
                        color: color.map(|x| x * if axis == 1 && sign > 0. { 1. } else { 0.84 }),
                    }
                    .into(),
                );
            }
        }
    }
}

pub fn append_entity(vertices: &mut Vec<Vertex>, e: &rustcraft_survival::life::ActorView) {
    use rustcraft_survival::life::Body;
    match e.body {
        Body::Shot { .. }
        | Body::Missile { .. }
        | Body::Thrown { .. }
        | Body::ShulkerBullet { .. } => projectiles::draw(vertices, e),
        Body::Vehicle(kind, yaw) => crate::machine_art::vehicle(vertices, e.at, yaw, kind),
        Body::OminousItem { load, age, delay } => {
            ominous::preview(vertices, e.at, load, age, delay)
        }
        Body::FallingBlock { .. } | Body::PrimedTnt(_) => {
            let (id, flash) = match e.body {
                Body::FallingBlock { id, .. } => (id, false),
                Body::PrimedTnt(ticks) => (46, (ticks / 5) % 2 == 0),
                _ => unreachable!(),
            };
            let start = vertices.len();
            let mut stack = rustcraft_survival::Stack::one(id);
            if id == 252 {
                stack.meta = u64::from(e.falling_variant());
            }
            miniature(vertices, [0.; 3], 0., stack);
            for vertex in &mut vertices[start..] {
                vertex.pos = (Vec3::from(e.at) + Vec3::from(vertex.pos) * (0.98 / 0.28)).to_array();
                if flash {
                    vertex.tile = u32::MAX;
                    vertex.color = [1., 0.93, 0.78];
                }
            }
        }
        Body::Drop(s) => miniature(vertices, [e.at[0], e.at[1] + 0.2, e.at[2]], 0.6, s),

        Body::Creature(_) | Body::Young(_) => {
            CreatureModel::of(e)
                .expect("creature body")
                .append(vertices, e.at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_survival::life::{ActorView, Body, Creature};
    use std::collections::HashMap;

    #[test]
    fn small_split_bodies_retain_their_own_layers_and_stay_inside_their_target() {
        {
            for kind in [Creature::Slime, Creature::MagmaCube] {
                let at = Vec3::new(-10.5, 64.125, 16.25);
                let mut parts = Vec::new();
                CreatureModel::Adult(kind, 0).build(&mut parts, at.to_array());
                let split = parts.len();
                CreatureModel::Young(kind, 0).build(&mut parts, at.to_array());
                let (adult, small) = parts.split_at(split);
                assert_eq!(small.len() % 36, 0);
                // Verify the painted front vertices on the shell.
                assert!(
                    small
                        .as_chunks::<36>()
                        .0
                        .iter()
                        .any(|cube| cube[24..30].iter().all(|v| v.marking != 0)),
                    "missing face for {kind:?}"
                );

                assert_eq!(adult.len(), small.len());
                for (a, b) in adult.iter().zip(small) {
                    let offset = Vec3::from(b.pos) - at;
                    assert!(offset.abs_diff_eq((Vec3::from(a.pos) - at) * 0.5, 1e-5));
                    assert!(offset.x.abs().max(offset.z.abs()) <= 0.3);
                    assert!((0. ..=0.55).contains(&offset.y));
                    assert_eq!(a.color, b.color);
                    assert_eq!(a.tile, b.tile);
                    assert!(
                        (b.tile & 255) > 1,
                        "split bodies cannot receive a walking leg joint"
                    );
                }
            }
        }
    }

    #[test]
    fn shared_creature_models_preserve_shape_and_fleece() {
        let mut e = ActorView::staged(
            1,
            [0.; 3],
            rustcraft_survival::life::Body::Creature(rustcraft_survival::life::Creature::Sheep),
            rustcraft_survival::life::Form::Natural,
        );
        e.health = 8;
        let mut models = HashMap::<CreatureModel, Vec<Vertex>>::new();
        for body in [
            Body::Creature(Creature::Sheep),
            Body::Young(Creature::Sheep),
            Body::Creature(Creature::Slime),
            Body::Young(Creature::Slime),
            Body::Creature(Creature::MagmaCube),
            Body::Young(Creature::MagmaCube),
            Body::Creature(Creature::Pig),
            Body::Young(Creature::Pig),
            Body::Creature(Creature::Creeper),
        ]
        .into_iter()
        .map(|b| (b, false))
        .chain([
            (Body::Creature(Creature::Pig), true),
            (Body::Creature(Creature::Creeper), true),
        ]) {
            let (body, special) = body;
            e.body = body;
            e.set_saddled(special);
            e.set_powered(special);
            use rustcraft_survival::life::Form;
            let forms: Vec<_> = match body {
                Body::Creature(Creature::Sheep) | Body::Young(Creature::Sheep) => (0..16)
                    .flat_map(|dye| [false, true].map(|shorn| Form::Wool { dye, shorn }))
                    .collect(),
                Body::Creature(Creature::Pig) | Body::Young(Creature::Pig) => (0..3)
                    .flat_map(|coat| {
                        (0..3).map(move |voice| Form::breed(Creature::Pig, coat, voice))
                    })
                    .collect(),
                Body::Creature(k @ (Creature::Slime | Creature::MagmaCube))
                | Body::Young(k @ (Creature::Slime | Creature::MagmaCube)) => (1..=4)
                    .filter(|&n| n != 3 || k == Creature::Slime)
                    .map(|units| Form::Cube { units })
                    .collect(),
                _ => vec![Form::Natural],
            };
            for form in forms {
                e.form = form;
                e.at = [5.25, 64.125, -8.5];
                let mut direct = Vec::new();
                append_entity(&mut direct, &e);
                let at = Vec3::from(e.at);
                let key = CreatureModel::of(&e).unwrap();
                let model = models.entry(key).or_insert_with(|| {
                    let mut local = Vec::new();
                    key.append(&mut local, [0.; 3]);
                    local
                });
                assert!(!model.is_empty());
                assert_eq!(model.len(), direct.len());
                for (local, world) in model.iter().zip(direct) {
                    assert_eq!(local.color, world.color);
                    assert_eq!(local.tile, world.tile);
                    assert!((Vec3::from(local.pos) + at).abs_diff_eq(Vec3::from(world.pos), 1e-5));
                }
            }
        }
        // Voice and bonding bits cannot create additional coats. Each coat
        // must be cached independently for adults, young and saddled pigs.
        for coat in 0..=2 {
            assert!(models.contains_key(&CreatureModel::Adult(Creature::Pig, coat)));
            assert!(models.contains_key(&CreatureModel::Young(Creature::Pig, coat)));
            assert!(models.contains_key(&CreatureModel::SaddledPig(coat)));
        }
        // Exactly one geometry per physical size, independent of jump
        // phase, including the size-three slime from trial chambers.
        for kind in [Creature::Slime, Creature::MagmaCube] {
            for (size, key) in [
                (1, CreatureModel::Young(kind, 0)),
                (2, CreatureModel::Adult(kind, 0)),
                (3, CreatureModel::Adult(kind, 3)),
                (4, CreatureModel::Adult(kind, 4)),
            ] {
                e.body = Body::Creature(kind);
                let allowed = size != 3 || kind == Creature::Slime;
                assert_eq!(e.set_cube_size(size), allowed);
                assert_eq!(models.contains_key(&key), allowed);
                if allowed {
                    assert!(CreatureModel::of(&e) == Some(key));
                }
            }
        }
        assert_eq!(models.len(), 2 * 32 + 3 * 3 + 3 + 2 + 2 + 2);
    }
}
