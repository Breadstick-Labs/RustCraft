//! Attach a small material swatch to the existing armor boxes before
//! animating them. UVs rotate with each body part, including during a meal.
use super::Vertex;

#[derive(Clone, Copy)]
pub(super) enum Finish {
    Solid(f32),
    Cap,
    Torso,
    Sleeve,
    Clasp,
    Leg,
    Boot,
}

/// The same silhouette and joint centers fit players and equipment displays.
pub(super) fn outline(mut plate: impl FnMut(usize, [f32; 3], [f32; 3], f32, Finish)) {
    use Finish::*;
    plate(0, [0., 31.6, 0.], [4.8, 1.25, 4.8], 24., Cap);
    plate(0, [0., 30.6, -4.85], [4.84, 0.32, 0.14], 24., Solid(0.63));
    plate(0, [0., 27.5, 4.5], [4.7, 3., 0.35], 24., Cap);
    // Keep all headgear contiguous for seated gaze interpolation.
    for side in [-1., 1.] {
        plate(0, [4.45 * side, 27.5, 0.], [0.38, 2.9, 4.6], 24., Cap);
        // Front returns frame the face without covering the eyes.
        plate(
            0,
            [4.02 * side, 27.25, -4.49],
            [0.81, 2.74, 0.25],
            24.,
            Solid(0.93),
        );
        plate(
            0,
            [4.02 * side, 25., -4.56],
            [0.82, 0.42, 0.24],
            24.,
            Solid(0.57),
        );
    }
    plate(1, [0., 18.38, 0.], [4.4, 5.97, 2.5], 18., Torso);
    plate(1, [0., 13.43, 0.], [4.48, 1.17, 2.55], 18., Solid(0.53));
    plate(1, [0., 13.43, -2.65], [1.14, 0.91, 0.15], 18., Clasp);
    plate(1, [0., 23.62, -2.59], [2.66, 0.76, 0.15], 18., Solid(0.73));
    for side in [-1., 1.] {
        plate(1, [6. * side, 22., 0.], [2.52, 2.4, 2.55], 23., Sleeve);
        plate(
            1,
            [6.15 * side, 24.56, 0.],
            [2., 0.42, 2.13],
            23.,
            Solid(1.12),
        );
        plate(
            1,
            [6. * side, 20., 0.],
            [2.58, 0.55, 2.63],
            23.,
            Solid(0.67),
        );
        plate(2, [2. * side, 8.1, 0.], [2.27, 4.2, 2.35], 12., Leg);
        plate(
            2,
            [2. * side, 6., -2.38],
            [1.65, 1.34, 0.23],
            12.,
            Solid(1.13),
        );
        plate(3, [2. * side, 2.25, 0.], [2.34, 2.24, 2.46], 12., Boot);
        plate(
            3,
            [2. * side, 1.5, -2.59],
            [2.37, 1.03, 0.7],
            12.,
            Solid(0.91),
        );
        plate(
            3,
            [2. * side, 0.47, -0.43],
            [2.43, 0.47, 2.92],
            12.,
            Solid(0.52),
        );
    }
}

pub(super) fn plate(
    mesh: &mut Vec<Vertex>,
    id: u16,
    center: [f32; 3],
    half: [f32; 3],
    finish: Finish,
) {
    let dye = rustcraft_survival::trim::worn_dye(id);
    let (id, trim) = rustcraft_survival::trim::worn_piece(id);
    let Some(tile) = crate::item_art::armor_tile(id) else {
        return;
    };
    if let Some(rgb) = dye
        && !matches!(finish, Finish::Solid(_) | Finish::Clasp)
    {
        let tint = rgb.map(|v| f32::from(v) / 255.);
        super::emit_cuboid(mesh, [0.; 3], 0., center, half, tint);
        if let Some(style) = trim {
            inlay(mesh, style, center, half, finish);
        }
        return;
    }
    // Solid trim keeps the belt, knees and soles distinct from the fabric.
    let panel = match finish {
        Finish::Solid(tone) => {
            let tint = match id {
                298..=301 => [0.54, 0.31, 0.19],
                302..=305 => [0.44, 0.48, 0.54],
                306..=309 => [0.79, 0.84, 0.85],
                668..=671 => [0.39, 0.32, 0.41],
                725..=728 => [0.80, 0.45, 0.29],
                310..=313 => [0.26, 0.85, 0.79],
                rustcraft_survival::alchemy::SHELL => [0.24, 0.62, 0.30],
                _ => [0.98, 0.72, 0.21],
            };
            super::emit_cuboid(
                mesh,
                [0.; 3],
                0.,
                center,
                half,
                tint.map(|v| (v * tone).min(1.)),
            );
            return;
        }
        Finish::Cap => [0., 10., 10., 6.],
        Finish::Torso => [0., 0., 10., 10.],
        Finish::Sleeve => [10., 0., 6., 6.],
        Finish::Clasp => [15., 15., 1., 1.],
        Finish::Leg => [10., 0., 6., 8.],
        Finish::Boot => [10., 8., 6., 6.],
    };
    let start = mesh.len();
    super::emit_cuboid(mesh, [0.; 3], 0., center, half, [1.; 3]);
    let vertices = &mut mesh[start..];
    let [ox, oy] = [tile % 16, tile / 16].map(|n| (n * 16) as f32);
    for (i, face) in vertices.as_chunks_mut::<6>().0.iter_mut().enumerate() {
        let axis = i / 2;
        let side = if i % 2 == 0 { -1. } else { 1. };
        let u = if axis == 0 { 2 } else { 0 };
        let v = if axis == 1 { 2 } else { 1 };
        // Crop narrow faces in the original grid. A half-texel of trim
        // should not squeeze the entire width of the material into a line.
        let [x, y, w, h] = if axis == 1 && !matches!(finish, Finish::Clasp) {
            [0., 0., 10., 10.]
        } else {
            panel
        };
        let width = (half[u] * 2.).round().clamp(1., w);
        let height = (half[v] * 2.).round().clamp(1., h);
        let start = ox + x + ((w - width) * 0.5).floor();
        for vert in face {
            let horizontal = (vert.pos[u] - center[u]) * if axis == 0 { -side } else { side };
            let vertical = (vert.pos[v] - center[v]) * if axis == 1 { 1. } else { -1. };
            // Use the game's existing sprite sampler, in absolute texels.
            vert.tile = 480 | crate::terrain::BRIGHT;
            vert.color = [
                start + if horizontal > 0. { width - 0.01 } else { 0.01 },
                oy + y + if vertical > 0. { height - 0.01 } else { 0.01 },
                1.,
            ];
        }
    }

    if let Some(style) = trim {
        inlay(mesh, style, center, half, finish);
    }
}

pub(super) fn inlay<V: From<Vertex>>(
    mesh: &mut Vec<V>,
    style: rustcraft_survival::trim::Trim,
    center: [f32; 3],
    half: [f32; 3],
    finish: Finish,
) {
    let [_, r, g, b] = style.color().to_be_bytes();
    let tint = [r, g, b].map(|v| f32::from(v) / 255.);
    if style.template() != rustcraft_survival::trim::TIDE {
        if matches!(finish, Finish::Clasp | Finish::Solid(_))
            || matches!(finish, Finish::Cap) && half[1] >= 2.
        {
            return;
        }
        // Merge adjacent stitches into a single bar. Match the scale to
        // the smaller axis so even a narrow sleeve keeps its full design.
        let height = half[1].min(half[0]).min(3.) * 0.34;
        let width = (half[0] * 0.34).min(height * 1.8);
        for (y, row) in crate::item_art::engraving(style.template())
            .iter()
            .enumerate()
        {
            let mut x = 0;
            while x < row.len() {
                if row[x] != b'#' {
                    x += 1;
                    continue;
                }
                let start = x;
                while x < row.len() && row[x] == b'#' {
                    x += 1;
                }
                let dx = (start + x) as f32 * 0.5 - 2.5;
                let dy = 2. - y as f32;
                super::emit_cuboid(
                    mesh,
                    [0.; 3],
                    0.,
                    [center[0] + width * dx, center[1] + height * dy, center[2]],
                    [
                        width * (x - start) as f32 * 0.5,
                        height * 0.5,
                        half[2] + 0.055,
                    ],
                    tint,
                );
            }
        }
        return;
    }
    // Follow the plate's local axes before the avatar applies gait,
    // head pitch, or the seated rider's individual arm transforms.
    match finish {
        Finish::Torso | Finish::Leg | Finish::Boot | Finish::Sleeve => {
            let height = half[1]
                * if matches!(finish, Finish::Leg) {
                    0.55
                } else {
                    0.0
                };
            let width = half[0] / 5.;
            for (i, step) in [1., 0., -1., 0., 1.].into_iter().enumerate() {
                let x = center[0] + (i as f32 - 2.) * width * 2.;
                let y = center[1] + height + step * 0.56;
                super::emit_cuboid(
                    mesh,
                    [0.; 3],
                    0.,
                    [x, y, center[2]],
                    [width, 0.32, half[2] + 0.055],
                    tint,
                );
            }
        }
        Finish::Cap if half[1] < 2. => {
            super::emit_cuboid(
                mesh,
                [0.; 3],
                0.,
                center,
                [half[0] + 0.04, 0.36, half[2] + 0.04],
                tint,
            );
        }
        _ => {}
    }
}

#[test]
fn tide_inlay_follows_each_worn_piece_and_preserves_the_base_plate() {
    use rustcraft_survival::{
        Stack,
        life::{Explorer, Station},
        workshop::Kind,
    };
    for (id, surface) in [
        (310, Finish::Cap),
        (311, Finish::Torso),
        (312, Finish::Leg),
        (313, Finish::Boot),
        (725, Finish::Cap),
        (726, Finish::Torso),
        (727, Finish::Leg),
        (728, Finish::Boot),
    ] {
        let mut actor = Explorer::default();
        actor.station = Station::Workshop([0; 3], Kind::Smithing);
        actor.pack.grid.slots[..3].copy_from_slice(&[729, id, 266].map(|x| Some(Stack::one(x))));
        let gear = actor.workshop().unwrap().result;
        let mut copied = Vec::new();
        let mut plain = Vec::new();
        let draw =
            |mesh: &mut Vec<Vertex>, piece| plate(mesh, piece, [0.; 3], [2., 1.25, 2.], surface);
        draw(&mut plain, id);
        draw(&mut copied, gear.worn_appearance());
        assert_eq!(plain.len(), 36);
        assert!(copied.len() > plain.len());
        for (a, b) in plain.iter().zip(&copied) {
            assert_eq!((a.pos, a.tile, a.color), (b.pos, b.tile, b.color));
        }
        assert!(copied[36..].iter().any(|v| v.color[0] > v.color[2]));
    }
}

#[test]
fn new_dies_change_the_mesh_on_the_helmet_chest_and_both_lower_layers() {
    use rustcraft_survival::{
        Stack,
        life::{Explorer, Station},
        trim::TEMPLATES,
        workshop::Kind,
    };
    let mut actor = Explorer::default();
    actor.station = Station::Workshop([0; 3], Kind::Smithing);
    for (piece, finish) in [
        (310, Finish::Cap),
        (311, Finish::Torso),
        (312, Finish::Leg),
        (313, Finish::Boot),
    ] {
        let mut shapes = std::collections::BTreeSet::new();
        for id in TEMPLATES {
            actor.pack.grid.slots[..3]
                .copy_from_slice(&[id, piece, 266].map(|i| Some(Stack::one(i))));
            let gear = actor.workshop().unwrap().result;
            let mut mesh = Vec::new();
            plate(
                &mut mesh,
                gear.worn_appearance(),
                [0.; 3],
                [2., 1.25, 2.],
                finish,
            );
            assert!(mesh.len() > 36);
            let points: Vec<_> = mesh[36..].iter().map(|v| v.pos.map(f32::to_bits)).collect();
            assert!(shapes.insert(points), "duplicate {piece} + {id}");
        }
    }
}

#[test]
fn worn_leather_uses_the_same_palette_as_its_peer_word() {
    use rustcraft_survival::{Stack, trim::worn_dye};
    for (id, surface) in [
        (298, Finish::Cap),
        (299, Finish::Torso),
        (300, Finish::Leg),
        (301, Finish::Boot),
    ] {
        let piece = Stack::one(id).with_armor_tint([61, 68, 169]).unwrap();
        let word = piece.worn_appearance();
        assert_eq!(worn_dye(word), Some([60, 68, 170]));
        let mut mesh = Vec::new();
        plate(&mut mesh, word, [0.; 3], [4.; 3], surface);
        assert_eq!(mesh.len(), 36);
        let tint = [60., 68., 170.].map(|v| v / 255.);
        assert!(mesh.iter().any(|v| v.color == tint));
    }
}
