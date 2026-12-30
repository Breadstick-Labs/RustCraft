//! Classic creatures use one painted face, broad fields of color and
//! plain limbs. Keep the silhouettes legible at inventory scale.
use super::{Coat, Creature, Face, Grid, Model, Rgb};

pub(super) fn draw(m: &mut Model, kind: Creature, charged: bool) {
    use Creature::*;
    match kind {
        Ghast => cloud(m),
        Blaze => cinder(m),
        MagmaCube => magma(m),
        Slime => jelly(m),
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
    // Keep the forehead flush with the face; the first break in the
    // silhouette is the neck, even when the body is primed.
    let start = m.vertices.len();
    head(m, [0, 41, 0], [16, 16, 16], cap, Coat::PlainSpore);
    m.joint(start, 86);
    let trunk = m.vertices.len();
    m.block([0, 22, 0], [13, 25, 10], stem);
    m.wrap(Coat::Stem);
    m.joint(trunk, 93);
    for s in [-1, 1] {
        for z in [-5, 5] {
            let start = m.vertices.len();
            m.block([4 * s, 5, z], [8, 10, 9], root);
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
    // The shorter outer tendrils leave the mouth clear. Sweep only the
    // tips back so that the whole fringe can sway beneath the bell.
    for (x, z, bottom, width, drift) in [
        (-33, -25, 13, 11., -3),
        (0, -28, 5, 10., 2),
        (32, -25, 10, 12., 4),
        (-30, 1, 5, 9., -4),
        (1, 0, 18, 12., -3),
        (31, 3, 8, 9., 0),
        (-30, 27, 12, 12., -2),
        (-2, 28, 8, 10., 3),
        (31, 28, 17, 10., 1),
    ] {
        m.bend(
            [
                [x, 48, z],
                [x + drift, 26, z + 1],
                [x + drift, bottom, z + 5],
            ],
            [width, width - 1., width * 0.68],
            [[210, 206, 206], [184, 179, 190]],
            None,
        );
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
    // Three offset orbits. The middle four counter-rotate through the
    // taller gaps in the outer bank; the light collects at the tips.
    for (i, (x, y, z, h)) in [
        (11, 41, 0, 14),
        (0, 38, 11, 13),
        (-11, 43, 0, 13),
        (0, 32, -11, 11),
        (7, 26, 7, 13),
        (-7, 24, 7, 12),
        (-7, 27, -7, 13),
        (7, 22, -7, 13),
        (5, 11, 2, 12),
        (-2, 14, 5, 11),
        (-5, 9, -2, 13),
        (2, 10, -5, 12),
    ]
    .into_iter()
    .enumerate()
    {
        let rod = m.vertices.len();
        m.block([x, y, z], [3, h, 3], [232, 145, 40]);
        m.wrap(Coat::CinderRod);
        m.element(rod, if (4..8).contains(&i) { 154 } else { 150 });
    }
}

fn jelly(m: &mut Model) {
    // The face belongs to the smaller solid core, behind the clear skin.
    m.block([0, 14, 0], [19, 21, 19], [127, 193, 83]);
    for s in [-1, 1] {
        m.block([s * 5, 16, -10], [5, 6, 2], [42, 87, 51]);
    }
    m.block([0, 9, -10], [4, 3, 2], [55, 108, 59]);
    let shell = m.vertices.len();
    head(
        m,
        [0, 15, 0],
        [28, 30, 28],
        [162, 228, 121],
        Coat::StillWater,
    );
    for v in &mut m.vertices[shell..] {
        v.translucent = true;
    }
}

fn magma(m: &mut Model) {
    // A continuous ember behind three narrow vents. The stone bands
    // follow the feet, stretching seam and cap of the jumping rig.
    let seam = m.vertices.len();
    m.glow([0, 12, 0], [26, 20, 26], [247, 98, 27]);
    m.element(seam, 164);
    for (y, height, joint) in [(3, 6, 162), (9, 4, 164), (15, 4, 164)] {
        let layer = m.vertices.len();
        m.block([0, y, 0], [28, height, 28], [71, 38, 42]);
        m.wrap(Coat::Fleck);
        m.element(layer, joint);
    }
    let top = m.vertices.len();
    head(m, [0, 24, 0], [28, 12, 28], [84, 43, 46], Coat::BasaltFace);
    m.element(top, 166);
}

fn squid(m: &mut Model) {
    head(m, [0, 22, 0], [11, 16, 11], [50, 82, 111], Coat::InkFace);
    // The visible arm span is nearly as long as the mantle. Leave a
    // channel between the arms so they separate cleanly in silhouette.
    for s in [-1, 1] {
        for (i, (x, z, dx, y, dz)) in [
            (2, -4, 1, 2, -4),
            (4, -1, 5, 1, -2),
            (4, 1, 4, 3, 1),
            (2, 4, 3, 2, 5),
        ]
        .into_iter()
        .enumerate()
        {
            let arm = m.vertices.len();
            let offset = i16::from(s > 0 && i % 2 == 0);
            m.taper(
                [s * x, 16, z],
                [s * dx, y + offset, dz],
                [2.3, 1.5],
                [39, 65, 93],
            );
            m.joint(arm, 225 + 4 * u32::from(s > 0) + i as u32);
        }
    }
}

fn spider(m: &mut Model, cave: bool) {
    let (body, legs, face) = if cave {
        (
            [43, 80, 90],
            [[42, 103, 111], [35, 70, 86]],
            Coat::PlainCaveSpider,
        )
    } else {
        (
            [85, 60, 55],
            [[107, 72, 56], [75, 49, 47]],
            Coat::PlainSpider,
        )
    };
    // A narrow waist separates the head from a higher, heavier abdomen.
    m.block([0, 8, -1], [11, 9, 13], legs[1]);
    m.block(
        [0, 10, 10],
        if cave { [16, 13, 18] } else { [18, 14, 18] },
        body,
    );
    m.wrap(Coat::Fleck);
    m.paint(Face::Top, Coat::Fleck);
    head(m, [0, 8, -12], [15, 12, 12], body, face);
    for s in [-1, 1] {
        // The eyes are emissive texels on the face. Only the two
        // mandibles project in front of it.
        m.taper([s * 4, 5, -17], [s * 3, 2, -19], [3., 1.3], legs[1]);
        for (root, knee, foot) in [
            (-5, [13, 13, -12], [16, 0, -16]),
            (-2, [17, 12, -5], [21, 0, -6]),
            (1, [17, 13, 5], [21, 0, 7]),
            (4, [13, 14, 12], [15, 0, 16]),
        ] {
            let start = m.vertices.len();
            let mirror = |[x, y, z]: Grid| [x * s, y, z];
            m.bend(
                [[4 * s, 8, root], mirror(knee), mirror(foot)],
                [3.2, 2.8, 1.6],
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
        ([0, 7, -5], [19, 14, 7], light),
        ([1, 6, 1], [17, 12, 6], steel),
        ([1, 5, 6], [13, 10, 5], dark),
        ([0, 4, 10], [8, 8, 4], steel),
        ([-1, 2, 14], [4, 4, 4], dark),
    ] {
        m.block(center, size, tint);
        m.sides(Coat::Fleck);
        m.paint(Face::Top, Coat::Fleck);
    }
    for s in [-1, 1] {
        for (z, y, width) in [(-5, 12, 9), (1, 10, 7), (6, 8, 5)] {
            m.taper([s * 4, y, z], [s * width, y + 5, z + 4], [2.2, 0.65], light);
        }
        m.taper([s, 3, 14], [s * 5, 4, 19], [1.7, 0.6], steel);
    }
}
