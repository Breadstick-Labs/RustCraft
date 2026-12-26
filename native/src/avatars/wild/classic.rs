//! Classic creatures use one painted face, broad fields of color and
//! plain limbs. Keep the silhouettes legible at inventory scale.
use super::{Coat, Creature, Face, Grid, Model, Rgb};

pub(super) fn draw(m: &mut Model, kind: Creature, charged: bool) {
    use Creature::*;
    match kind {
        Ghast => cloud(m),
        Blaze => cinder(m),
        MagmaCube => magma(m),
        Slime => head(
            m,
            [0, 15, 0],
            [28, 30, 28],
            [139, 199, 105],
            Coat::StillWater,
        ),
        Squid => squid(m),
        Spider | CaveSpider => spider(m, kind == CaveSpider),
        Silverfish => silverfish(m),
        Creeper => spore(m, charged),
        _ => unreachable!("non-wild creature {kind:?}"),
    }
}

fn head(m: &mut Model, center: Grid, size: Grid, color: Rgb, face: Coat) {
    m.block(center, size, color);
    m.paint(Face::Front, face);
    m.sides(Coat::Fleck);
    m.paint(Face::Back, Coat::Fleck);
    m.paint(Face::Top, Coat::Fleck);
}

fn spore(m: &mut Model, charged: bool) {
    let (cap, stem, root) = if charged {
        ([109, 198, 197], [59, 135, 143], [44, 87, 102])
    } else {
        ([137, 177, 83], [97, 144, 69], [71, 99, 54])
    };
    // A modest overhang keeps the spore distinct from the slender stalk.
    let start = m.vertices.len();
    head(m, [0, 41, 0], [16, 16, 16], cap, Coat::PlainSpore);
    m.block([0, 49, 0], [18, 3, 17], cap);
    m.wrap(Coat::Fleck);
    m.joint(start, 86);
    let trunk = m.vertices.len();
    m.block([0, 22, 0], [14, 26, 10], stem);
    m.wrap(Coat::Stem);
    m.joint(trunk, 93);
    for s in [-1, 1] {
        for z in [-5, 5] {
            let start = m.vertices.len();
            m.block([4 * s, 5, z], [7, 10, 8], root);
            m.wrap(Coat::Fleck);
            m.joint(start, 88 + u32::from(s * z > 0));
        }
    }
    if charged {
        super::crawlers::discharge(m);
    }
}

fn cloud(m: &mut Model) {
    let bell = m.vertices.len();
    // A broad bell inside the four-block selection box. The offset keeps
    // its face in line with the breath origin and its fringe above ground.
    head(
        m,
        [0, 83, 3],
        [98, 80, 82],
        [224, 219, 210],
        Coat::CloudFace,
    );
    m.glow([0, 59, -38], [12, 7, 2], [255, 114, 47]);
    m.element(bell, 140);
    let wisps = m.vertices.len();
    // Swept-back ends at different heights read as moving wisps.
    for arm in [
        [[-32, 48, -29], [-42, 19, -33], [-46, 6, -26]],
        [[-7, 49, -31], [-5, 16, -30], [2, 4, -22]],
        [[26, 48, -23], [38, 23, -19], [44, 11, -8]],
        [[-25, 48, 19], [-37, 23, 28], [-30, 13, 43]],
        [[2, 48, 4], [10, 23, 8], [6, 6, 18]],
        [[29, 49, 25], [42, 19, 33], [45, 8, 43]],
    ] {
        m.bend(arm, [11., 8., 5.], [[177, 173, 179], [155, 153, 169]], None);
    }
    m.element(wisps, 142);
}

fn cinder(m: &mut Model) {
    let mask = m.vertices.len();
    head(
        m,
        [0, 42, 0],
        [13, 15, 13],
        [237, 159, 47],
        Coat::CinderFace,
    );
    m.element(mask, 148);
    let heart = m.vertices.len();
    m.glow([0, 26, 0], [7, 7, 7], [255, 179, 51]);
    m.element(heart, 152);
    // Six rods in each bank, offset to let the light through.
    for s in [-1, 1] {
        for (x, y, z, h) in [
            (11, 39 + s, 0, 15),
            (5, 36 + s, 9, 13),
            (-5, 36 + s, 9, 13),
            (0, 15 + s, 10, 16),
            (9, 15 - s, 5, 16),
            (-9, 15 - s, 5, 16),
        ] {
            let rod = m.vertices.len();
            m.block([x * s, y, z * s], [2, h, 2], [227, 130, 37]);
            m.wrap(Coat::CinderRod);
            m.element(rod, if y > 24 { 150 } else { 154 });
        }
    }
}

fn magma(m: &mut Model) {
    // A single hot seam between two dark slabs.
    let bottom = m.vertices.len();
    m.block([0, 4, 0], [28, 8, 28], [71, 38, 42]);
    m.wrap(Coat::Fleck);
    m.element(bottom, 162);
    let seam = m.vertices.len();
    m.glow([0, 9, 0], [27, 4, 27], [247, 98, 27]);
    m.element(seam, 164);
    let top = m.vertices.len();
    head(m, [0, 20, 0], [28, 20, 28], [84, 43, 46], Coat::BasaltFace);
    m.element(top, 166);
}

fn squid(m: &mut Model) {
    head(m, [0, 22, 0], [11, 16, 11], [50, 82, 111], Coat::InkFace);
    // The visible arm span is nearly as long as the mantle. Leave a
    // channel between the arms so they separate cleanly in silhouette.
    for s in [-1, 1] {
        for (i, (x, z, dx, y, dz)) in [
            (2, -4, 2, 1, -5),
            (4, -1, 6, 3, -2),
            (4, 1, 5, 2, 2),
            (2, 4, 2, 1, 6),
        ]
        .into_iter()
        .enumerate()
        {
            let arm = m.vertices.len();
            m.taper([s * x, 16, z], [s * dx, y, dz], [2.1, 1.9], [39, 65, 93]);
            m.joint(arm, 225 + 4 * u32::from(s > 0) + i as u32);
        }
    }
}

fn spider(m: &mut Model, cave: bool) {
    let (body, legs, face, eyes) = if cave {
        (
            [43, 80, 90],
            [[42, 103, 111], [35, 70, 86]],
            Coat::PlainCaveSpider,
            [66, 185, 165],
        )
    } else {
        (
            [85, 60, 55],
            [[107, 72, 56], [75, 49, 47]],
            Coat::PlainSpider,
            [192, 47, 39],
        )
    };
    // A narrow waist separates the head from a higher, heavier abdomen.
    m.block([0, 10, -1], [11, 10, 13], legs[1]);
    m.block(
        [0, 12, 10],
        if cave { [16, 13, 18] } else { [18, 14, 18] },
        body,
    );
    m.wrap(Coat::Fleck);
    m.paint(Face::Top, Coat::Fleck);
    head(m, [0, 10, -12], [14, 12, 12], body, face);
    for s in [-1, 1] {
        // Only the small flat pupils catch light in a dark tunnel.
        m.glow([4 * s, 11, -18], [3, 3, 1], eyes);
        if !cave {
            m.paint(Face::Front, Coat::AmberSlit);
        }
        for (root, knee, foot) in [
            (-5, [11, 9, -10], [15, 0, -17]),
            (-2, [14, 9, -5], [20, 0, -7]),
            (1, [14, 10, 4], [20, 0, 7]),
            (4, [11, 11, 10], [14, 0, 17]),
        ] {
            let start = m.vertices.len();
            let mirror = |[x, y, z]: Grid| [x * s, y, z];
            m.bend(
                [[4 * s, 10, root], mirror(knee), mirror(foot)],
                [3.2, 3., 2.7],
                legs,
                None,
            );
            m.joint(start, 222 + u32::from(matches!(root, -2 | 4) == (s > 0)));
        }
    }
}

fn silverfish(m: &mut Model) {
    let steel = [129, 148, 158];
    let light = [155, 170, 176];
    let dark = [106, 126, 141];
    // Graduated plates form a low, broad arch. Two short ridges break
    // the upper silhouette, with a pair of fine bristles at the tail.
    head(m, [0, 6, -12], [16, 12, 8], steel, Coat::IronFace);
    for (center, size, tint) in [
        ([0, 7, -5], [19, 14, 6], light),
        ([0, 6, 1], [17, 12, 6], steel),
        ([0, 5, 6], [13, 10, 4], dark),
        ([0, 4, 10], [9, 8, 4], steel),
        ([0, 3, 14], [6, 6, 4], dark),
    ] {
        m.block(center, size, tint);
        m.sides(Coat::Fleck);
        m.paint(Face::Top, Coat::Fleck);
    }
    m.block([0, 14, -4], [11, 6, 4], steel);
    m.block([0, 12, 2], [8, 4, 4], light);
    for s in [-1, 1] {
        m.taper([s, 3, 15], [5 * s, 4, 20], [2., 1.], steel);
    }
}
