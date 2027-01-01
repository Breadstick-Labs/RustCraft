//! Static board design shared by the furnishing and its portable model.
//! The block retains its rotation when empty, wet, or read from behind.
use super::{Vec3, Vertex, cuboid, lettering};
use rustcraft_survival::furnishings::Furnishings;
use rustcraft_voxel::{
    World,
    signs::{Board, Mount},
    wood,
};

/// Horizontal half extents used by both the board rim and the focus box.
pub(crate) fn board_trim(mount: Mount) -> [f32; 2] {
    if mount.hanging() {
        [0.434, 0.055]
    } else {
        [0.46, 0.043]
    }
}

// Cuboids have two triangles per face. Map the broad faces in board
// space before the viewer or wrist turns them. A standing sign and a
// suspended sign take different cuts from the same 16 x 16 tile.
fn writing_surface(vertices: &mut [Vertex], board: Board) {
    use crate::terrain::{BRIGHT, MINIATURE};
    let tile = crate::textures::timber::writing_tile(board.kind);
    let bottom = if board.mount.hanging() { 0. } else { 0.5 };
    for quad in vertices.as_chunks_mut::<6>().0.iter_mut().skip(4) {
        for (v, (u, t)) in
            quad.iter_mut()
                .zip([(0., 0.), (1., 0.), (1., 1.), (0., 0.), (1., 1.), (0., 1.)])
        {
            v.tile = tile | BRIGHT | MINIATURE;
            v.set_uv([u, bottom + 0.5 * t]);
        }
    }
}

/// Keep the board's pale center readable on dark timber. Match the
/// standing and wall oak trim on historical builds.
pub(crate) fn sign_board(vertices: &mut Vec<Vertex>, base: Vec3, yaw: f32, board: Board) {
    let kind = &wood::ALL[usize::from(board.kind)];
    let plank = crate::textures::joinery::pigment(kind.planks);
    let shade = |oak: [f32; 3], scale: f32| {
        if board.kind == 0 {
            oak
        } else {
            plank.map(|v| v * scale)
        }
    };
    let face = if board.kind == 0 {
        [0.76, 0.54, 0.32]
    } else {
        plank.map(|v| 0.28 + 0.72 * v)
    };
    let trim = shade([0.44, 0.27, 0.15], 0.69);
    let rim = if board.kind == 0 {
        [0.86, 0.64, 0.37]
    } else {
        face.map(|v| 0.16 + 0.84 * v)
    };
    let joint = shade([0.57, 0.37, 0.21], 0.86);
    let [width, depth] = board_trim(board.mount);
    if board.mount.hanging() {
        let start = vertices.len();
        cuboid(
            vertices,
            base.to_array(),
            yaw,
            [0., 0.31, 0.],
            [0.428, 0.272, 0.052],
            face,
        );
        writing_surface(&mut vertices[start..], board);
        for (at, half, color) in [
            ([0., 0.04, 0.], [width, 0.022, depth], trim),
            ([0., 0.58, 0.], [width, 0.022, depth], rim),
            ([0., 0.31, 0.], [0.43, 0.008, 0.055], joint),
        ] {
            cuboid(vertices, base.to_array(), yaw, at, half, color);
        }
        if board.mount == Mount::Bracket {
            cuboid(
                vertices,
                base.to_array(),
                yaw,
                [0., 0.9375, 0.],
                [0.5, 0.0625, 0.125],
                joint,
            );
        }
        for x in [-0.296, 0.296] {
            hanging_links(vertices, base, yaw, board.mount, x);
        }
        return;
    }
    if board.mount == Mount::Post {
        cuboid(
            vertices,
            base.to_array(),
            yaw,
            [0., 0.213, 0.],
            [0.054, 0.213, 0.038],
            crate::textures::joinery::sign_post(kind),
        );
    }
    // Tuck the pale writing surface inside the trim so their end faces
    // never coincide. The joint between lines two and three ends at the pegs.
    let start = vertices.len();
    cuboid(
        vertices,
        base.to_array(),
        yaw,
        [0., 0.65, 0.],
        [0.457, 0.218, 0.041],
        face,
    );
    writing_surface(&mut vertices[start..], board);
    let mut part = |offset, half, rgb| cuboid(vertices, base.to_array(), yaw, offset, half, rgb);
    part([0., 0.44, 0.], [width, 0.02, depth], trim);
    part([0., 0.859, 0.], [width, 0.021, depth], rim);
    part([0., 0.645, 0.], [0.437, 0.008, 0.043], joint);
    for x in [-0.437, 0.437] {
        part([x, 0.645, 0.], [0.016, 0.018, 0.045], [0.25, 0.23, 0.22]);
    }
}

/// Two elongated steel loops with a narrow edge-on link between them.
/// Rotate in local space first so the tops meet over a narrow support.
fn hanging_links(out: &mut Vec<Vertex>, base: Vec3, yaw: f32, mount: Mount, x: f32) {
    let end = if mount == Mount::Bracket { 0.875 } else { 1. };
    let rise: f32 = end - 0.59;
    let run = if mount == Mount::Converging { -x } else { 0. };
    let len = rise.hypot(run);
    let (s, c) = yaw.sin_cos();
    let right = Vec3::new(c, 0., s);
    let side = Vec3::new(-s, 0., c);
    let up = (right * run + Vec3::Y * rise) / len;
    let across = up.cross(side);
    let from = base + right * x + Vec3::Y * 0.59;
    let begin = out.len();
    let mid = len * 0.5;
    for (y, h) in [(mid * 0.42, mid * 0.42), (mid * 1.58, mid * 0.42)] {
        for dx in [-0.024, 0.024] {
            cuboid(
                out,
                [0.; 3],
                0.,
                [dx, y, 0.],
                [0.011, h, 0.012],
                [0.32, 0.33, 0.36],
            );
        }
        for dy in [h - 0.012, 0.012 - h] {
            cuboid(
                out,
                [0.; 3],
                0.,
                [0., y + dy, 0.],
                [0.013, 0.012, 0.012],
                [0.52, 0.54, 0.57],
            );
        }
    }
    // Paired rails in depth thread the face-on links without clipping.
    for dz in [-0.023, 0.023] {
        cuboid(
            out,
            [0.; 3],
            0.,
            [0., mid, dz],
            [0.011, mid * 0.43, 0.011],
            [0.42, 0.44, 0.47],
        );
    }
    for dy in [-1., 1.] {
        cuboid(
            out,
            [0.; 3],
            0.,
            [0., mid + dy * (mid * 0.43 - 0.01), 0.],
            [0.011, 0.01, 0.012],
            [0.52, 0.54, 0.57],
        );
    }
    for v in &mut out[begin..] {
        let [a, b, d] = v.pos;
        v.pos = (from + across * a + up * b + side * d).to_array();
    }
}

/// Exact inputs to the resident board vertices, in submission order. Keep
/// both faces so an edit can also add or remove a camera crossing plane.
#[derive(Default, PartialEq)]
pub(super) struct Batch {
    panels: Vec<Panel>,
    text: String,
}

#[derive(PartialEq)]
struct Panel {
    cell: [i32; 3],
    board: Board,
    light: Option<u8>,
    dyes: [u8; 2],
    glow: [bool; 2],
    line_ends: [Option<[usize; 4]>; 2],
}

impl Batch {
    pub fn clear(&mut self) {
        self.panels.clear();
        self.text.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.panels.is_empty()
    }

    pub fn read(
        &mut self,
        view: &Furnishings,
        world: &World,
        sample: impl Fn([f32; 3]) -> Option<u8>,
    ) {
        self.clear();
        for (p, board, foot) in placements(view, world) {
            self.panels.push(Panel {
                cell: *p,
                board,
                light: sample(foot.to_array()),
                dyes: [false, true].map(|back| view.signs.dye(p, back)),
                glow: [false, true].map(|back| view.signs.glowing(p, back)),
                line_ends: [false, true].map(|back| {
                    view.signs.face(p, back).map(|lines| {
                        lines.each_ref().map(|line| {
                            self.text.push_str(line);
                            self.text.len()
                        })
                    })
                }),
            });
        }
    }
}

fn placements<'a>(
    view: &'a Furnishings,
    world: &'a World,
) -> impl Iterator<Item = (&'a [i32; 3], Board, Vec3)> {
    view.signs.keys().filter_map(move |p| {
        let block = world.loaded_block(*p).or_else(|| world.edited_block(*p))?;
        let board = view.board(*p, block)?;
        let foot = Vec3::from(p.map(|v| v as f32)) + Vec3::new(0.5, 0., 0.5);
        Some((p, board, foot))
    })
}

pub(super) fn append(
    vertices: &mut Vec<Vertex>,
    view: &Furnishings,
    world: &World,
    viewer: [f32; 3],
    mut planes: Option<&mut Vec<super::Side>>,
    illuminate: &impl Fn(&mut [Vertex], [f32; 3]),
) {
    for (p, board, foot) in placements(view, world) {
        let normal = Vec3::from(board.normal());
        let base = foot - normal * board.inset();
        let start = vertices.len();
        sign_board(vertices, base, (-normal.x).atan2(normal.z), board);
        let back = board.back_from(*p, viewer);
        if let Some(planes) = planes.as_deref_mut()
            && [false, true].into_iter().any(|reverse| {
                view.signs
                    .face(p, reverse)
                    .is_some_and(|rows| rows.iter().any(|s| !s.is_empty()))
            })
        {
            planes.push(super::Side {
                corner: [p[0] as f32, p[2] as f32],
                normal: [normal.x, normal.z],
                inset: board.inset(),
                back,
            });
        }
        if let Some(lines) = view.signs.face(p, back) {
            let side = if back { -normal } else { normal };
            let dye = view.signs.dye(p, back);
            let glow = view.signs.glowing(p, back);
            let (depth, top, step) = if board.mount.hanging() {
                (0.059, 0.535, 0.126)
            } else {
                (0.047, 0.82, 0.094)
            };
            for (row, line) in lines.iter().enumerate().filter(|(_, s)| !s.is_empty()) {
                let at = base + side * depth + Vec3::Y * (top - row as f32 * step);
                lettering(vertices, line, at, side, board.mount.hanging(), dye, glow);
            }
        }
        // Actor lighting samples above its argument. Give it the foot of
        // this cell so a hanging sign never samples the beam above it.
        illuminate(&mut vertices[start..], foot.to_array());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::Block;
    #[test]
    fn standing_sign_posts_use_the_source_material_at_every_turn() {
        let mut count = 0;
        let mut mesh = Vec::new();
        for board in Block::ALL
            .iter()
            .filter_map(|b| b.sign())
            .filter(|b| b.mount == Mount::Post)
        {
            let wood = &wood::ALL[usize::from(board.kind)];
            let rgb = match wood.origin {
                Block::Log => [0.41, 0.26, 0.15],
                Block::BambooBlock => crate::textures::joinery::pigment(Block::BambooPlanks),
                log => crate::textures::timber::pigment(log),
            };
            mesh.clear();
            sign_board(
                &mut mesh,
                Vec3::ZERO,
                f32::from(board.rotation) * std::f32::consts::PI / 8.,
                board,
            );
            let foot = mesh.iter().filter(|v| v.pos[1] == 0.);
            assert!(foot.clone().next().is_some());
            for v in foot {
                assert_eq!(v.color, rgb.map(|c| c * 0.84), "{board:?}");
            }
            count += 1;
        }
        assert_eq!(count, wood::ALL.len() * 16 * 2);
    }

    #[test]
    fn turns_and_reverse_writing_follow_the_board_without_mutating_it() {
        let p = [3, 110, -3];
        let center = Vec3::new(3.5, 110., -2.5);
        let mut world = World::new(251);
        let f = Furnishings {
            signs: serde_json::from_value(serde_json::json!([[
                p,{"front":[".","","",""], "back":["","","","!"], "dyes":[1,4]}
            ]]))
            .unwrap(),
            ..Furnishings::default()
        };
        let mut mesh = Vec::new();
        for &b in Block::ALL.iter().filter(|b| b.is_sign()) {
            world.set(p[0], p[1], p[2], b);
            let s = b.sign().unwrap();
            let n = Vec3::from(s.normal());
            let wall = s.mount == Mount::Wall;
            let origin = if wall {
                center - n * (7. / 16.)
            } else {
                center
            };
            let size = crate::machine_art::portable(b).len();
            for use_back in [false, true] {
                let side = if use_back { -n } else { n };
                let eye = if use_back { center - n } else { center + n };
                mesh.clear();
                append(&mut mesh, &f, &world, eye.to_array(), None, &|v, at| {
                    assert!(!v.is_empty());
                    assert_eq!(at, center.to_array());
                });
                // One edged rectangle for '.', two for the stroke and dot of '!'.
                assert_eq!(mesh.len(), size + if use_back { 24 } else { 12 }, "{b:?}");
                for (i, v) in mesh[size..].iter().enumerate() {
                    let edge = i % 12 < 6;
                    let color = if edge {
                        [255., 246., 223.].map(|v| v / 255.)
                    } else if use_back {
                        [0., 0., 0.4]
                    } else {
                        [0.4, 0., 0.]
                    };
                    assert_eq!(v.color, color);
                    let local = Vec3::from(v.pos) - origin;
                    let depth = if s.mount.hanging() { 0.059 } else { 0.047 }
                        - if edge { 0.0015 } else { 0. };
                    assert!((local.dot(side) - depth).abs() < 0.0001, "{b:?}");
                    assert_eq!(
                        local.y < if s.mount.hanging() { 0.31 } else { 0.65 },
                        use_back
                    );
                }
            }
        }
        world.set(p[0], p[1], p[2], Block::Air);
        mesh.clear();
        append(&mut mesh, &f, &world, [0.; 3], None, &|_, _| panic!());
        assert!(mesh.is_empty());
    }
    #[test]
    fn legacy_wall_support_and_blank_reverse_are_respected() {
        let p = [0, 110, 0];
        let mut w = World::new(123);
        let mut f = Furnishings::default();
        f.signs
            .insert(p, [".".into(), String::new(), String::new(), String::new()]);
        let mut v = Vec::new();
        w.set(0, 110, 0, Block::WallSign);
        for [x, z] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
            f.attachments.insert(p, [x, 110, z]);
            v.clear();
            let center = Vec3::new(0.5, 110., 0.5);
            let toward_support = Vec3::new(x as f32, 0., z as f32);
            append(
                &mut v,
                &f,
                &w,
                (center - toward_support).to_array(),
                None,
                &|_, _| {},
            );
            let point = Vec3::from(v.last().unwrap().pos) - center;
            assert!((point.dot(toward_support) - (7. / 16. - 0.047)).abs() < 0.0001);
            v.clear();
            append(
                &mut v,
                &f,
                &w,
                (center + toward_support).to_array(),
                None,
                &|_, _| {},
            );
            assert_eq!(v.len(), crate::machine_art::portable(Block::WallSign).len());
        }
        w.set(0, 110, 0, Block::StandingSign);
        v.clear();
        append(&mut v, &f, &w, [0., 110., -1.], None, &|_, _| {});
        assert_eq!(
            v.len(),
            crate::machine_art::portable(Block::StandingSign).len()
        );
    }
}
