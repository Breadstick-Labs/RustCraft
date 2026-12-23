//! Attach a small material swatch to the existing armor boxes before
//! animating them. UVs rotate with each body part, including during a meal.
use super::Vertex;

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
                310..=313 => [0.26, 0.85, 0.79],
                rustcraft_survival::alchemy::SHELL => [0.24, 0.62, 0.30],
                _ => [0.98, 0.72, 0.21],
            };
            super::cuboid(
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
    super::cuboid(mesh, [0.; 3], 0., center, half, [1.; 3]);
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
}
