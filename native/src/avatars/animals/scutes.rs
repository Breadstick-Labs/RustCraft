//! A breastband and three scutes share the torso pivot. The hind plate
//! drops with the haunches on a seated wolf. Keep the collar visible.
use super::*;

pub(in crate::avatars) fn draw(
    vertices: &mut Vec<Vertex>,
    at: Point,
    ornate: bool,
    seated: bool,
    dye: Option<Rgb>,
    cracks: u8,
) {
    let first = vertices.len();
    let mut animal = Animal {
        vertices,
        at,
        young: false,
    };
    let (width, shoulder, crown, ruff, back) = if ornate {
        (8, 9, 29, -10, 13)
    } else {
        (6, 8, 26, -9, 13)
    };
    let base = dye.unwrap_or(if ornate {
        [197, 112, 89]
    } else {
        [216, 144, 114]
    });
    let plate = |rgb, factor, lift| {
        if dye.is_some() {
            Tint::Plate(rgb, factor, lift)
        } else {
            Tint::Solid(rgb)
        }
    };
    let shade = |q: u16| {
        plate(
            base.map(|x| (u16::from(x) * q / 100) as u8),
            (255 * q / 100) as u8,
            0,
        )
    };
    let lift = if ornate { 47 } else { 35 };
    let glint = plate(base.map(|x| x.saturating_add(lift)), 255, lift);
    let seam = [74, 41, 44];
    let gold = [253, 204, 112];

    // The plates fit over the two distinct shoulder profiles. Rivets are
    // on the sides, leaving the striped edge readable from a high camera.
    animal.part(
        [-shoulder - 1, 12, ruff],
        [shoulder + 1, crown - 1, -3],
        [132, 65, 53],
    );
    animal.part(
        [-shoulder - 2, 15, ruff + 1],
        [shoulder + 2, crown + 1, -2],
        shade(100),
    );
    animal.part(
        [-shoulder - 1, crown + 1, ruff + 1],
        [shoulder + 1, crown + 2, ruff + 3],
        glint,
    );
    animal.pair(
        [shoulder + 2, 17, ruff + 2],
        [shoulder + 3, 20, ruff + 5],
        gold,
    );
    animal.pair([shoulder + 2, 14, ruff + 1], [shoulder + 3, 16, -3], seam);

    let mid = if seated { 3 } else { 6 };
    let edge = if seated { 10 } else { 13 };
    animal.part([-width - 2, edge, -2], [width + 2, crown, mid], shade(86));
    animal.pair([width + 2, edge, mid - 1], [width + 3, edge + 2, mid], seam);
    animal.part([-width - 1, crown, -1], [width + 1, crown + 1, 1], glint);
    let fall = if seated { 8 } else { 1 };
    let top = crown - fall;
    animal.part(
        [-width - 1, edge - fall / 2, mid],
        [width + 1, top, back],
        shade(100),
    );
    animal.part(
        [-width - 1, top, mid],
        [width + 1, top + 1, mid + 2],
        shade(72),
    );
    animal.pair(
        [width + 1, top - 4, mid],
        [width + 2, top - 1, mid + 2],
        gold,
    );
    if ornate {
        animal.part([-4, crown, 2], [4, crown + 1, mid], shade(95));
        animal.part([-3, top, mid + 3], [3, top + 1, back - 1], glint);
    }
    // Step each split around an edge instead of drawing a flat decal.
    let split = [53, 34, 44];
    if cracks >= 1 {
        animal.part([-width - 2, crown, 1], [-width + 3, crown + 1, 2], split);
        animal.pair([width + 2, crown - 4, 1], [width + 3, crown, 2], split);
    }
    if cracks >= 2 {
        animal.part(
            [width - 2, top, back - 5],
            [width + 1, top + 1, back - 4],
            split,
        );
        animal.pair(
            [width + 1, top - 5, back - 5],
            [width + 2, top, back - 4],
            split,
        );
        animal.pair(
            [width + 1, top - 7, back - 4],
            [width + 2, top - 4, back - 3],
            split,
        );
        animal.pair([width + 2, crown - 7, 0], [width + 3, crown - 4, 1], split);
    }
    if cracks >= 3 {
        animal.part([-shoulder - 2, crown + 1, -5], [4, crown + 2, -4], split);
        animal.part([3, crown + 1, -4], [shoulder + 2, crown + 2, -3], split);
        animal.pair([shoulder + 2, 22, -5], [shoulder + 3, crown + 1, -4], split);
        animal.pair([shoulder + 2, 17, -4], [shoulder + 3, 22, -3], split);
        animal.pair([width + 2, edge, -1], [width + 3, crown - 7, 0], split);
    }
    animal.joint(first, 180);
}

#[test]
fn scutes_cover_both_torsos_and_cracks_share_only_matching_meshes() {
    use crate::avatars::CreatureModel;
    use rustcraft_survival::Stack;

    for ornate in [false, true] {
        for seated in [false, true] {
            let mut counts = vec![];
            for wear in 0..64 {
                let layer = |color| {
                    CreatureModel::wolf_armor(
                        Stack {
                            meta: color | wear,
                            ..Stack::one(703)
                        },
                        seated,
                    )
                };
                let model = layer(0u64);
                assert_eq!(model.batch(ornate).1, 0);
                let tint = layer(0x22ff81 << 13);
                assert_ne!(tint.batch(ornate).1, 0);
                assert!(tint != model);
                let mut mesh = vec![];
                tint.append_with_style(&mut mesh, [0.; 3], ornate);
                assert!(
                    mesh.iter()
                        .all(|v| v.tile == 180 && v.pos[1] > 0. && v.pos[1] <= 1.)
                );
                assert!(mesh.iter().any(|v| v.pos[2] > 0.35));
                assert!(mesh.iter().any(|v| v.pos[2] < -0.22));
                if matches!(wear, 0 | 4 | 20 | 44) {
                    assert!(counts.last().is_none_or(|(_, n)| *n < mesh.len()));
                    counts.push((model, mesh.len()));
                } else {
                    assert!(counts.last() == Some(&(model, mesh.len())));
                }
            }
            assert_eq!(counts.len(), 4);
        }
    }
}
