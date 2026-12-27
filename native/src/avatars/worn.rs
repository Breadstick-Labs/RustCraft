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

pub(super) fn plate(
    mesh: &mut Vec<Vertex>,
    id: u16,
    center: [f32; 3],
    half: [f32; 3],
    finish: Finish,
) {
    let (id, trim) = rustcraft_survival::trim::worn_piece(id);
    let Some(tile) = crate::item_art::armor_tile(id) else {
        return;
    };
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
