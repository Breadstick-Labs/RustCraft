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
            [0, 13, 0],
            [29, 26, 28],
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
    // A shallow, overhanging cap and a stalk on four blunt roots.
    head(m, [0, 41, -2], [21, 16, 18], cap, Coat::PlainSpore);
    m.block([0, 21, 0], [14, 25, 12], stem);
    m.wrap(Coat::Stem);
    for s in [-1, 1] {
        for z in [-5, 5] {
            m.block([5 * s, 5, z], [8, 10, 8], root);
            m.wrap(Coat::Fleck);
        }
    }
    if charged {
        for at in [[-13, 34, -5], [11, 22, -6], [13, 43, 5], [-9, 17, 8]] {
            m.glow(at, [2, 2, 2], [147, 231, 255]);
        }
    }
}

fn cloud(m: &mut Model) {
    head(
        m,
        [0, 40, 0],
        [48, 36, 42],
        [224, 219, 210],
        Coat::CloudFace,
    );
    // Six loose rain streaks hang at different lengths.
    for (x, z, length) in [
        (-15, -12, 16),
        (0, -10, 21),
        (15, -12, 14),
        (-16, 10, 18),
        (1, 12, 12),
        (14, 10, 20),
    ] {
        m.block([x, 24 - length / 2, z], [6, length, 6], [170, 167, 177]);
    }
}

fn cinder(m: &mut Model) {
    head(
        m,
        [0, 35, 0],
        [17, 16, 16],
        [237, 159, 47],
        Coat::CinderFace,
    );
    m.glow([0, 20, 0], [7, 7, 7], [255, 179, 51]);
    for s in [-1, 1] {
        for (x, y, z) in [(12, 32, 2 * s), (7, 16 + 2 * s, -10), (6, 20 - 2 * s, 10)] {
            m.block([x * s, y, z], [4, 16, 4], [227, 130, 37]);
            m.wrap(Coat::CinderRod);
        }
    }
}

fn magma(m: &mut Model) {
    // A single hot seam between two dark slabs.
    m.block([0, 4, 0], [28, 8, 28], [71, 38, 42]);
    m.wrap(Coat::Fleck);
    m.glow([0, 9, 0], [26, 4, 26], [247, 98, 27]);
    head(m, [0, 19, 0], [28, 18, 28], [84, 43, 46], Coat::BasaltFace);
}

fn squid(m: &mut Model) {
    head(m, [0, 21, 0], [16, 18, 16], [53, 75, 112], Coat::InkFace);
    for s in [-1, 1] {
        // Each arm is a single straight square shaft.
        for (x, z, dx, y, dz) in [
            (3, -5, 4, 2, -9),
            (6, -2, 10, 4, -3),
            (6, 3, 9, 2, 5),
            (2, 5, 2, 3, 9),
        ] {
            m.taper([s * x, 14, z], [s * dx, y, dz], [3., 3.], [39, 57, 89]);
        }
    }
}

fn spider(m: &mut Model, cave: bool) {
    let (body, leg, face, eyes) = if cave {
        (
            [43, 80, 90],
            [29, 55, 68],
            Coat::PlainCaveSpider,
            [66, 185, 165],
        )
    } else {
        ([85, 60, 55], [58, 42, 44], Coat::PlainSpider, [192, 47, 39])
    };
    m.block([0, 9, 5], [15, 11, 17], body);
    m.wrap(Coat::Fleck);
    m.paint(Face::Top, Coat::Fleck);
    head(m, [0, 8, -7], [14, 8, 10], body, face);
    for s in [-1, 1] {
        // Only the small flat pupils catch light in a dark tunnel.
        m.glow([4 * s, 9, -12], [3, 2, 1], eyes);
        for (root, x, z) in [(-6, 16, -17), (-2, 20, -6), (3, 19, 6), (8, 15, 17)] {
            m.taper([5 * s, 9, root], [x * s, 0, z], [3., 2.4], leg);
        }
    }
}

fn silverfish(m: &mut Model) {
    let gray = [129, 148, 158];
    head(m, [0, 6, -10], [12, 10, 8], gray, Coat::IronFace);
    for (center, size, tint) in [
        ([0, 6, -2], [14, 12, 9], [151, 167, 174]),
        ([0, 5, 6], [11, 10, 7], gray),
        ([0, 4, 12], [7, 6, 6], [112, 130, 143]),
    ] {
        m.block(center, size, tint);
        m.sides(Coat::Fleck);
        m.paint(Face::Top, Coat::Fleck);
    }
    for s in [-1, 1] {
        m.taper([s, 4, 13], [5 * s, 5, 20], [2., 1.], gray);
    }
}
