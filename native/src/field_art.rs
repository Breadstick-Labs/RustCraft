use crate::{avatars::cuboid, terrain::Vertex};
use eframe::egui::{self, Color32};
use glam::Vec3;
use rustcraft_survival::furnishings::Furnishings;

mod boards;
pub(crate) use boards::{board_trim, sign_board};
mod inscription;
pub use inscription::Inscription;

// Dye metadata runs from black to white, opposite to wool. Each row
// contains the bright stroke, its narrow outline and the ordinary paper tone.
const SIGN_INK: [(u32, u32, bool); 16] = [
    (0x000000, 0xf0ebcc, true),
    (0xff0000, 0x660000, true),
    (0x00ff00, 0x006600, true),
    (0x8b4513, 0x371b07, true),
    (0x0000ff, 0x000066, true),
    (0xa020f0, 0x400c60, true),
    (0x00ffff, 0x006666, false),
    (0xd3d3d3, 0x545454, false),
    (0x808080, 0x333333, true),
    (0xff69b4, 0x662a48, false),
    (0xbfff00, 0x4c6600, false),
    (0xffff00, 0x666600, false),
    (0x9ac0cd, 0x3d4c52, false),
    (0xff00ff, 0x660066, true),
    (0xff681f, 0x66290c, false),
    (0xffffff, 0x666666, false),
];

fn pigment(value: u32) -> Color32 {
    let [_, r, g, b] = value.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

#[derive(Clone, Copy)]
struct Ink {
    text: Color32,
    paper: Color32,
    focus: Color32,
}

impl Ink {
    fn for_face(dye: u8, glowing: bool) -> Self {
        let (fill, rim, ordinary_pale) = SIGN_INK[usize::from(dye)];
        let text = pigment(if !glowing && ordinary_pale && dye != 0 {
            rim
        } else {
            fill
        });
        // Keep the editor and HUD legible independently of the world background.
        let pale = if glowing {
            matches!(dye, 0 | 3 | 4 | 5)
        } else {
            ordinary_pale
        };
        let (paper, focus) = if pale {
            (
                Color32::from_rgb(255, 246, 223),
                Color32::from_rgb(255, 237, 173),
            )
        } else if glowing {
            // Red and gray luminous strokes require darker paper even on
            // the selected row. Keep their in-world pigment unchanged.
            (Color32::from_rgb(6, 5, 9), Color32::from_rgb(22, 17, 26))
        } else {
            (Color32::from_rgb(29, 24, 30), Color32::from_rgb(49, 44, 57))
        };
        Self { text, paper, focus }
    }
}

pub fn read_sign(ctx: &egui::Context, lines: &[String; 4], dye: u8, glowing: bool) {
    let ink = Ink::for_face(dye, glowing);
    egui::Area::new("placed sign text".into())
        .anchor(egui::Align2::CENTER_CENTER, [0., -60.])
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(ink.paper)
                .inner_margin(5)
                .show(ui, |ui| {
                    for line in lines.iter().filter(|s| !s.is_empty()) {
                        ui.colored_label(ink.text, line);
                    }
                });
        });
}
// Three-column strokes fit the fifteen-character board without a texture atlas.
fn glyph(ch: char) -> [u8; 5] {
    match ch.to_ascii_uppercase() {
        '0' => [7, 5, 5, 5, 7],
        '1' => [2, 6, 2, 2, 7],
        '2' => [6, 1, 2, 4, 7],
        '3' => [6, 1, 2, 1, 6],
        '4' => [5, 5, 7, 1, 1],
        '5' => [7, 4, 6, 1, 6],
        '6' => [3, 4, 7, 5, 7],
        '7' => [7, 1, 2, 2, 2],
        '8' => [7, 5, 7, 5, 7],
        '9' => [7, 5, 7, 1, 6],
        'A' => [2, 5, 7, 5, 5],
        'B' => [6, 5, 6, 5, 6],
        'C' => [3, 4, 4, 4, 3],
        'D' => [6, 5, 5, 5, 6],
        'E' => [7, 4, 6, 4, 7],
        'F' => [7, 4, 6, 4, 4],
        'G' => [3, 4, 5, 5, 3],
        'H' => [5, 5, 7, 5, 5],
        'I' => [7, 2, 2, 2, 7],
        'J' => [1, 1, 1, 5, 2],
        'K' => [5, 5, 6, 5, 5],
        'L' => [4, 4, 4, 4, 7],
        'M' => [5, 7, 7, 5, 5],
        'N' => [5, 7, 7, 7, 5],
        'O' => [2, 5, 5, 5, 2],
        'P' => [6, 5, 6, 4, 4],
        'Q' => [2, 5, 5, 3, 1],
        'R' => [6, 5, 6, 5, 5],
        'S' => [3, 4, 2, 1, 6],
        'T' => [7, 2, 2, 2, 2],
        'U' => [5, 5, 5, 5, 7],
        'V' => [5, 5, 5, 5, 2],
        'W' => [5, 5, 7, 7, 5],
        'X' => [5, 5, 2, 5, 5],
        'Y' => [5, 5, 2, 2, 2],
        'Z' => [7, 1, 2, 4, 7],
        ' ' => [0, 0, 0, 0, 0],
        '!' => [2, 2, 2, 0, 2],
        '?' => [6, 1, 2, 0, 2],
        '.' => [0, 0, 0, 0, 2],
        ',' => [0, 0, 0, 2, 4],
        '-' => [0, 0, 7, 0, 0],
        '/' => [1, 1, 2, 4, 4],
        ':' => [0, 2, 0, 2, 0],
        '+' => [0, 2, 7, 2, 0],
        _ => [7, 5, 2, 0, 2],
    }
}
// Greedy rectangles cover exactly the occupied cells, including the
// centered punctuation strokes. This keeps edged letters inexpensive.
fn strokes(ch: char, mut draw: impl FnMut([usize; 4])) {
    let mut rows = glyph(ch);
    for y in 0..5 {
        for x in 0..3 {
            let bit = 4 >> x;
            if rows[y] & bit == 0 {
                continue;
            }
            let mut width = 1;
            let mut mask = bit;
            while rows[y] & (bit >> width) != 0 {
                mask |= bit >> width;
                width += 1;
            }
            let mut height = 0;
            for row in &mut rows[y..] {
                if *row & mask != mask {
                    break;
                }
                *row &= !mask;
                height += 1;
            }
            draw([x, y, width, height]);
        }
    }
}

fn lettering(
    v: &mut Vec<Vertex>,
    text: &str,
    origin: Vec3,
    normal: Vec3,
    hanging: bool,
    dye: u8,
    glowing: bool,
) {
    use rustcraft_survival::furnishings::Signs;
    let start = v.len();
    let ink = Ink::for_face(dye, glowing);
    let rgb = |c: Color32| [c.r(), c.g(), c.b()].map(|v| f32::from(v) / 255.);
    let fill = rgb(ink.text);
    let edge = rgb(if glowing {
        pigment(SIGN_INK[usize::from(dye)].1)
    } else {
        ink.paper
    });
    // On a dark board the pale outline is the only visible part of
    // glowing black ink. Keep it wide enough to survive projection,
    // leaving a gap between strokes separated by a single column.
    let padding = if glowing && dye == 0 { 0.42 } else { 0.16 };
    let width = Signs::columns(text) as f32;
    // Older strings can use all fifteen slots. Tighten the strokes
    // only when displaying an already saved line over the new limit.
    let pixel = if hanging {
        (0.76 / width.max(1.)).min(0.019)
    } else {
        0.014
    };
    let across = Vec3::Y.cross(normal) * pixel;
    let down = Vec3::NEG_Y * pixel;
    let mut cursor = origin - across * ((width - 1.) * 0.5);
    for ch in text.chars() {
        let advance = Signs::advance(ch);
        let start = if advance == 2 {
            cursor - across
        } else {
            cursor
        };
        cursor += across * advance as f32;
        strokes(ch, |[x, y, w, h]| {
            let corner = start + across * x as f32 + down * y as f32;
            let mut rect = |padding: f32, color, depth: f32| {
                let a = corner - (across + down) * padding - normal * depth;
                let b = a + down * (h as f32 + 2. * padding);
                let right = across * (w as f32 + 2. * padding);
                for point in [a, b, b + right, a, b + right, a + right] {
                    v.push(Vertex {
                        pos: point.to_array(),
                        color,
                        tile: u32::MAX,
                    });
                }
            };
            if glowing || dye != 0 {
                // Set the rim just behind the stroke so adjacent rectangles
                // never cover one another, even around a narrow corner.
                rect(padding, edge, 0.0015);
            }
            rect(0., fill, 0.);
        });
    }
    if glowing {
        // Mark only these strokes as self-lit. The board and adjacent terrain
        // continue to receive ordinary light, including in the dark.
        crate::avatars::projectiles::luminous(&mut v[start..]);
    }
}

struct Side {
    corner: [f32; 2],
    normal: [f32; 2],
    inset: f32,
    back: bool,
}

impl Side {
    fn crossed(&self, [x, _, z]: [f32; 3]) -> bool {
        // Same signed plane as Board::back_from. Use the normal already
        // computed for the mesh, including non-cardinal rotations.
        let dot = (x - self.corner[0] - 0.5) * self.normal[0]
            + (z - self.corner[1] - 0.5) * self.normal[1];
        (dot < -self.inset) != self.back
    }
}

/// Actors update at the simulation rate. A moving render camera can cross
/// a writing surface between updates, even while the world is paused.
#[derive(Default)]
pub(crate) struct BoardView {
    eye: Option<[f32; 3]>,
    sides: Vec<Side>,
    resident: boards::Batch,
    pending: boards::Batch,
    start: usize,
    tick: u64,
}

impl BoardView {
    pub fn invalidate(&mut self) {
        self.resident.clear();
    }

    /// A stable suffix can stay in the same buffer while unrelated actors
    /// update in front of it. Animated lines and paintings use the full path.
    pub fn retain(
        &mut self,
        start: usize,
        view: &Furnishings,
        world: &rustcraft_voxel::World,
        tick: u64,
        sample: impl Fn([f32; 3]) -> Option<u8>,
    ) -> bool {
        if view.signs.is_empty() || !view.lines.is_empty() || !view.paintings.is_empty() {
            self.invalidate();
            return false;
        }
        self.pending.read(view, world, sample);
        self.tick = tick;
        let same =
            self.start == start && !self.resident.is_empty() && self.pending == self.resident;
        std::mem::swap(&mut self.resident, &mut self.pending);
        same
    }

    pub fn append(
        &mut self,
        vertices: &mut Vec<Vertex>,
        view: &Furnishings,
        world: &rustcraft_voxel::World,
        fallback: [f32; 3],
        tick: u64,
        illuminate: impl Fn(&mut [Vertex], [f32; 3]),
    ) {
        self.start = vertices.len();
        self.tick = tick;
        self.sides.clear();
        let eye = *self.eye.get_or_insert(fallback);
        boards::append(
            vertices,
            view,
            world,
            eye,
            Some(&mut self.sides),
            &illuminate,
        );
        decorations(vertices, view, tick, illuminate);
    }

    pub fn face_camera(
        &mut self,
        vertices: &mut Vec<Vertex>,
        view: &Furnishings,
        world: &rustcraft_voxel::World,
        eye: [f32; 3],
        illuminate: impl Fn(&mut [Vertex], [f32; 3]),
    ) -> Option<usize> {
        if self.eye.replace(eye) == Some(eye) || !self.sides.iter().any(|side| side.crossed(eye)) {
            return None;
        }
        // Preserve the preexisting actors, lighting and submission order.
        self.invalidate();
        vertices.truncate(self.start);
        self.append(vertices, view, world, eye, self.tick, illuminate);
        Some(self.start)
    }
}

// Studio supplies its camera directly and needs no live crossing history.
#[cfg(any(test, feature = "item-studio"))]
pub fn mesh(
    vertices: &mut Vec<Vertex>,
    view: &Furnishings,
    world: &rustcraft_voxel::World,
    viewer: [f32; 3],
    tick: u64,
    illuminate: impl Fn(&mut [Vertex], [f32; 3]),
) {
    boards::append(vertices, view, world, viewer, None, &illuminate);
    decorations(vertices, view, tick, illuminate);
}

fn decorations(
    vertices: &mut Vec<Vertex>,
    view: &Furnishings,
    tick: u64,
    illuminate: impl Fn(&mut [Vertex], [f32; 3]),
) {
    for (p, painting) in &view.paintings {
        let start = vertices.len();
        let normal = Vec3::new(
            f32::from(painting.normal[0]),
            0.,
            f32::from(painting.normal[1]),
        );
        let base = Vec3::from_array(p.map(|v| v as f32)) + Vec3::splat(0.5) - normal * 0.478;
        // The bevel catches light along the top and the left of the frame.
        // Work in wall coordinates so a side wall has the same handedness.
        let yaw = -normal.x.atan2(normal.z);
        let tangent = Vec3::new(normal.z, 0., -normal.x);
        let mut rail =
            |offset, half, color| cuboid(vertices, base.to_array(), yaw, offset, half, color);
        rail([0.; 3], [0.49, 0.49, 0.018], [0.25, 0.15, 0.095]);
        for side in [-1., 1.] {
            let edge = if side > 0. {
                [0.73, 0.48, 0.24]
            } else {
                [0.46, 0.26, 0.13]
            };
            rail([0., side * 0.456, 0.023], [0.47, 0.018, 0.009], edge);
            rail([-side * 0.456, 0., 0.023], [0.018, 0.437, 0.009], edge);
        }
        let panel = crate::item_art::panels::Panel::Painting(painting.motif);
        for (u, v) in [(0., 1.), (1., 1.), (1., 0.), (0., 1.), (1., 0.), (0., 0.)] {
            let point = base
                + normal * 0.019
                + tangent * ((u - 0.5) * 0.855)
                + Vec3::Y * ((0.5 - v) * 0.855);
            let mut vertex = Vertex {
                pos: point.to_array(),
                tile: 0,
                color: [0.; 3],
            };
            panel.map(&mut vertex, [u * 16., v * 16.]);
            vertices.push(vertex);
        }
        illuminate(&mut vertices[start..], p.map(|v| v as f32 + 0.5));
    }
    for line in view.lines.values() {
        let vertex_start = vertices.len();
        let pos = line.position(tick);
        cuboid(
            vertices,
            pos,
            0.,
            [0., 0.03, 0.],
            [0.07, 0.07, 0.07],
            [0.91, 0.88, 0.74],
        );
        cuboid(
            vertices,
            pos,
            0.,
            [0., 0.12, 0.],
            [0.05, 0.04, 0.05],
            [0.87, 0.22, 0.13],
        );
        let end = Vec3::from_array(pos);
        let start = Vec3::from_array(line.hand);
        let len = end.distance(start);
        if len > 0.01 && len < 36. {
            let mut prior = start;
            for i in 1..=8 {
                let u = i as f32 / 8.;
                let next = start.lerp(end, u) - Vec3::Y * (u * (1. - u) * 0.7);
                crate::ending::spar(vertices, prior, next, 0.009, [0.64, 0.64, 0.63]);
                prior = next;
            }
        }
        illuminate(&mut vertices[vertex_start..], pos);
    }
}

#[test]
fn inscription_extents_fit_trim_even_for_old_lines_and_fallback_strokes() {
    use rustcraft_survival::furnishings::Signs;
    let mut out = Vec::new();
    // Unknown glyphs occupy the same three columns as a capital.
    assert_eq!(glyph('水'), glyph('☂'));
    for c in ['!', '.', ':', ',', ' ', 'A', 'W', '水', '☂'] {
        let mut strokes = glyph(c).into_iter().fold(0, |a, b| a | b);
        if c == ' ' {
            assert_eq!(strokes, 0);
            continue;
        }
        while strokes & 1 == 0 {
            strokes >>= 1;
        }
        let width = (u8::BITS - strokes.leading_zeros()) as usize;
        assert_eq!(width + 1, Signs::advance(c));
    }
    for hanging in [false, true] {
        for normal in [
            Vec3::Z,
            Vec3::NEG_Z,
            Vec3::X,
            Vec3::NEG_X,
            Vec3::new(1., 0., 1.).normalize(),
        ] {
            for line in [
                "WWWWWWWWWWWWWWW",
                "水水水水水水水水水水水水水水水",
                "ABCDEFGH..!!",
                "!.,:!.,:!.,:!!!",
            ] {
                out.clear();
                lettering(&mut out, line, Vec3::ZERO, normal, hanging, 0, false);
                assert!(!out.is_empty());
                for v in &out {
                    let p = Vec3::from(v.pos);
                    assert!((p.dot(normal)).abs() < 1e-5);
                    assert!(
                        p.dot(Vec3::Y.cross(normal)).abs() < if hanging { 0.38 } else { 0.421 }
                    );
                    assert!(p.y <= 0. && p.y >= if hanging { -0.0951 } else { -0.0701 });
                }
            }
        }
    }
}

#[test]
fn ordinary_ink_survives_the_active_row_and_small_reading_panel() {
    check_readability(false);
}

#[test]
fn glowing_ink_survives_the_active_row_and_small_reading_panel() {
    check_readability(true);
}

#[cfg(test)]
fn check_readability(glowing: bool) {
    let channel = |byte: u8| {
        let v = f32::from(byte) / 255.;
        if v < 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance =
        |c: Color32| 0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b());
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(320., 320.));
    let lines = ["WWWWWWWWWWWWWWW", "Harbor", "Return", "123456789012345"].map(String::from);
    let ctx = egui::Context::default();
    let mut colors = std::collections::HashSet::new();
    for dye in 0..16 {
        let ink = Ink::for_face(dye, glowing);
        assert!(colors.insert(ink.text.to_array()));
        if dye == 15 {
            assert_eq!(ink.text, Color32::WHITE);
        }
        for surface in [ink.paper, ink.focus] {
            let a = luminance(surface) + 0.05;
            let b = luminance(ink.text) + 0.05;
            assert!(a.max(b) / a.min(b) >= 4.5);
        }
        let mut shown = Vec::new();
        for _ in 0..3 {
            shown.clear();
            let frame = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ctx| {
                    read_sign(ctx, &lines, dye, glowing);
                },
            );
            for shape in frame.shapes {
                if let egui::Shape::Text(text) = shape.shape {
                    let rect = text.visual_bounding_rect();
                    if screen.contains_rect(rect) && shape.clip_rect.expand(1.).contains_rect(rect)
                    {
                        shown.push(text.galley.text().to_owned());
                    }
                }
            }
        }
        assert_eq!(shown, lines);
    }
}

#[test]
fn merged_strokes_cover_each_original_pixel_once_even_for_edged_glyphs() {
    let mut pixels = 0;
    let mut rectangles = 0;
    let mut largest = 0;
    let mut largest_edged = 0;
    for c in "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ !?.,-/:+水".chars() {
        let mut mask = [0u8; 5];
        let mut count = 0;
        strokes(c, |[x, y, w, h]| {
            assert!(w != 0 && h != 0 && x + w <= 3 && y + h <= 5);
            for row in &mut mask[y..y + h] {
                for col in x..x + w {
                    let bit = 4 >> col;
                    assert_eq!(*row & bit, 0);
                    *row |= bit;
                }
            }
            count += 1;
        });
        assert_eq!(mask, glyph(c));
        let before: u32 = mask.iter().map(|v| v.count_ones()).sum();
        pixels += before;
        rectangles += count;
        largest = largest.max(before);
        largest_edged = largest_edged.max(count * 2);
    }
    assert!(rectangles * 2 <= pixels);
    assert!(largest_edged <= largest);
}

#[test]
fn each_species_retains_contrast_with_lit_strokes_and_a_fine_edge() {
    use rustcraft_voxel::{
        signs::{Board, Mount},
        wood,
    };
    let brightness = |rgb: [f32; 3]| {
        let [r, g, b] = rgb.map(|channel| {
            if channel < 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        });
        r * 0.2126 + g * 0.7152 + b * 0.0722 + 0.05
    };
    let ratio = |rgb1, rgb2| {
        let (a, b) = (brightness(rgb1), brightness(rgb2));
        a.max(b) / a.min(b)
    };
    let mut mesh = Vec::new();
    let sheet = crate::textures::timber::board_sheet(&crate::textures::original());
    for kind in wood::ALL {
        for mount in [Mount::Post, Mount::Converging] {
            let hanging = mount.hanging();
            let board = Board {
                kind: kind.meta,
                mount,
                rotation: 0,
                wet: false,
            };
            mesh.clear();
            sign_board(&mut mesh, Vec3::ZERO, 0., board);
            // Identify the large front face by depth. Edge trim, hinges
            // and the narrow middle joint each have a different plane.
            let plane = if hanging { 0.052 } else { 0.041 };
            let face = mesh
                .as_chunks::<6>()
                .0
                .iter()
                .find(|q| q.iter().all(|v| (v.pos[2] - plane).abs() < 0.00001))
                .unwrap();
            let tile = crate::textures::timber::writing_tile(kind.meta);
            assert!(face.iter().all(|v|crate::terrain::tile_index(v.tile)==crate::terrain::tile_index(tile)));
            let slot =
                crate::textures::timber::board_index(crate::terrain::tile_index(tile)).unwrap();
            let paper = (0..128)
                .map(|i| {
                    let [r, g, b, _] = sheet[(
                        slot % 16 * 16 + i % 16,
                        slot / 16 * 16 + i / 16 + 8 * u32::from(hanging),
                    )]
                        .0;
                    [r, g, b].map(|v| f32::from(v) / 255.)
                })
                .collect::<Vec<_>>();
            for dye in 0..16 {
                mesh.clear();
                lettering(&mut mesh, ".", Vec3::ZERO, Vec3::Z, hanging, dye, false);
                let fill = mesh.last().unwrap().color;
                let rim = mesh[0].color;
                if dye == 0 {
                    assert_eq!(mesh.len(), 6);
                    assert!(
                        paper.iter().all(|&face| ratio(fill, face) > 3.),
                        "{}",
                        kind.name
                    );
                } else {
                    assert_eq!(mesh.len(), 12);
                    assert!(ratio(fill, rim) > 4.5, "{} {dye}", kind.name);
                    assert!(
                        paper
                            .iter()
                            .all(|&face| ratio(fill, face).max(ratio(rim, face)) > 2.4),
                        "{} {dye}",
                        kind.name
                    );
                }
                if dye == 15 {
                    assert_eq!(fill, [1.; 3]);
                }
                assert!(mesh.iter().all(|v| v.tile == u32::MAX));
            }
        }
    }
}

#[test]
fn a_paused_camera_crossing_a_board_changes_only_the_field_mesh() {
    use rustcraft_voxel::{
        Block, World,
        signs::{Board, Mount},
    };
    let p = [0, 110, 1];
    let mut world = World::new(79);
    let mut view = Furnishings {
        signs: serde_json::from_value(serde_json::json!([[
            p, {"front":[".","","",""], "back":["!","","",""], "dyes":[1,4]}
        ]]))
        .unwrap(),
        ..Default::default()
    };
    let mut boards = BoardView::default();
    let mut out = Vec::new();
    let post = Board {
        kind: 1,
        mount: Mount::Post,
        rotation: 0,
        wet: false,
    };
    let actor = Vertex {
        pos: [5.; 3],
        color: [0.; 3],
        tile: 8,
    };
    let front = [0.5, 110., 2.5];
    let behind = [0.5, 111.62, -1.18];
    for mount in [
        Mount::Post,
        Mount::Wall,
        Mount::Parallel,
        Mount::Converging,
        Mount::Bracket,
    ] {
        let board = Board {
            mount,
            rotation: if mount == Mount::Bracket { 12 } else { 0 },
            ..post
        };
        world.set(0, 110, 1, board.block().unwrap());
        out.clear();
        out.push(actor);
        boards.append(&mut out, &view, &world, front, 23, |_, _| {});
        assert_eq!(boards.sides.len(), 1);
        let mut last = false;
        for eye in [
            behind,
            behind,
            [31., 112., 1.06],
            [31., 112., 1.0625],
            [31., 112., 1.49],
            [31., 112., 1.5],
            front,
        ] {
            let back = board.back_from(p, eye);
            let changed = boards.face_camera(&mut out, &view, &world, eye, |_, _| {});
            assert_eq!(changed, (back != last).then_some(1));
            let mut expected = vec![actor];
            mesh(&mut expected, &view, &world, eye, 23, |_, _| {});
            assert_eq!(
                bytemuck::cast_slice::<_, u8>(&out),
                bytemuck::cast_slice::<_, u8>(&expected)
            );
            last = back;
        }
    }
    // A replacement owns its own lines. Blank and removed signs need
    // no camera work. A board with writing only on the far side still does.
    for (block, line, count) in [
        (Block::Air, "A", 0),
        (Block::StandingSign, "", 0),
        (Block::StandingSign, "B", 1),
    ] {
        world.set(0, 110, 1, block);
        let mut lines: [String; 4] = Default::default();
        lines[0] = line.into();
        view.signs.insert(p, lines);
        out.clear();
        boards.append(&mut out, &view, &world, front, 27, |_, _| {});
        assert_eq!(boards.sides.len(), count);
        if count == 0 {
            assert_eq!(
                boards.face_camera(&mut out, &view, &world, behind, |_, _| panic!()),
                None
            );
        } else {
            assert_eq!(
                boards.face_camera(&mut out, &view, &world, front, |_, _| {}),
                Some(0)
            );
        }
    }
}

#[test]
fn glowing_strokes_and_outlines_keep_their_own_light_on_both_board_sizes() {
    for hanging in [false, true] {
        for dye in 0..16 {
            let mut signs = vec![];
            lettering(&mut signs, ".", Vec3::ZERO, Vec3::Z, hanging, dye, false);
            let plain = signs.len();
            assert_eq!(plain, if dye == 0 { 6 } else { 12 });
            lettering(&mut signs, ".", Vec3::ZERO, Vec3::Z, hanging, dye, true);
            let (fill, edge, _) = SIGN_INK[usize::from(dye)];
            assert_eq!(signs.len(), plain + 12);
            for light in [0, 15, 240, 255] {
                for (i, v) in signs.iter_mut().enumerate() {
                    v.light(light);
                    assert_eq!(v.tile & 511 == 510, i >= plain);
                    if i >= plain {
                        let expected = if i < plain + 6 { edge } else { fill };
                        let [_, r, g, b] = expected.to_be_bytes();
                        assert_eq!(v.color, [r, g, b].map(|v| f32::from(v) / 255.));
                    }
                }
            }
        }
    }
}

#[test]
fn black_glow_keeps_a_visible_border_without_joining_adjacent_letters() {
    for hanging in [false, true] {
        let mut mesh = Vec::new();
        lettering(&mut mesh, "..", Vec3::ZERO, Vec3::Z, hanging, 0, true);
        // Each period is one square of ink with a rim behind it. At reading
        // distance a stroke covers about 2.4 screen pixels on a 480p view.
        assert_eq!(mesh.len(), 24);
        let stroke = mesh[8].pos[0] - mesh[6].pos[0];
        for i in [0, 1, 2, 5] {
            for axis in [0, 1] {
                let rim = (mesh[i].pos[axis] - mesh[i + 6].pos[axis]).abs();
                assert!(rim * 2.4 >= stroke, "subpixel outline at corner {i}");
            }
        }
        assert!(mesh[2].pos[0] < mesh[12].pos[0]);
    }
}

#[test]
fn board_uploads_require_same_placement_text_lighting_and_prefix() {
    use rustcraft_survival::furnishings::FishingLine;
    use rustcraft_voxel::{Block, World};

    let mut world = World::new(79);
    let cell = [0, 110, 1];
    world.set(0, 110, 1, Block::StandingSign);
    let front = [0.5, 110., 3.];
    let rear = [0.5, 110., -3.];
    let mut view = Furnishings::default();
    view.signs.insert(
        cell,
        ["A".into(), "BC".into(), String::new(), String::new()],
    );
    let mut state = BoardView::default();
    let mut out = vec![];
    let mut frame = |view: &Furnishings, prefix, light, expected| {
        out.clear();
        out.resize(
            prefix,
            Vertex {
                pos: [1.; 3],
                color: [0.; 3],
                tile: 1,
            },
        );
        let keep = state.retain(prefix, view, &world, 15, |_| light);
        assert_eq!(keep, expected);
        if !keep {
            state.append(&mut out, view, &world, front, 15, |vertices, _| {
                if let Some(key) = light {
                    for v in vertices {
                        v.light(key);
                    }
                }
            });
        }
    };
    frame(&view, 0, None, false);
    frame(&view, 0, None, true);
    frame(&view, 6, None, false);
    frame(&view, 6, Some(0x43), false);
    frame(&view, 6, Some(0x43), true);
    // Same concatenated text, different row boundaries.
    view.signs.insert(
        cell,
        ["AB".into(), "C".into(), String::new(), String::new()],
    );
    frame(&view, 6, Some(0x43), false);
    assert!(view.signs.receive_glow(vec![(cell, [true, false])]));
    frame(&view, 6, Some(0x43), false);
    view.lines.insert(
        1,
        FishingLine {
            hand: front,
            float: rear,
            cast: 1,
            nibble: 26,
        },
    );
    frame(&view, 6, None, false);
    frame(&view, 6, None, false);
    view.lines.clear();
    frame(&view, 6, None, false);
    frame(&view, 6, None, true);
    assert_eq!(out.len(), 6);
    assert_eq!(
        state.face_camera(&mut out, &view, &world, rear, |_, _| {}),
        Some(6)
    );
    let mut reference = out[..6].to_vec();
    mesh(&mut reference, &view, &world, rear, 15, |_, _| {});
    assert_eq!(
        bytemuck::cast_slice::<_, u8>(&out),
        bytemuck::cast_slice::<_, u8>(&reference)
    );
    assert!(!state.retain(6, &view, &world, 15, |_| None));
    world.set(0, 110, 1, Block::Air);
    assert!(!state.retain(6, &view, &world, 15, |_| None));
}
