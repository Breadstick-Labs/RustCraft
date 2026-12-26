//! Legs, chitin and rooted creatures.
use super::{Coat, Face, Model};

pub(super) fn spider(m: &mut Model, cave: bool) {
    let (shell, joint, shadow, fang) = if cave {
        ([39, 85, 98], [44, 137, 138], [35, 46, 80], [163, 234, 137])
    } else {
        ([91, 58, 56], [163, 87, 49], [53, 35, 46], [237, 194, 139])
    };
    // The garden spider has a broad rosette. Its smaller cousin has a
    // narrow ridged abdomen and the same blue-green sheen as its fangs.
    m.block([0, 7, -1], [10, 8, 11], shadow);
    m.block(
        [0, 10, 8],
        if cave { [11, 10, 13] } else { [15, 11, 14] },
        shell,
    );
    let stripe = if cave {
        Coat::CaveStripe
    } else {
        Coat::OrbStripe
    };
    m.sides(stripe);
    m.paint(Face::Front, stripe);
    m.paint(
        Face::Back,
        if cave { Coat::CaveSpot } else { Coat::OrbSpot },
    );
    m.block(
        [0, 15, 8],
        if cave { [8, 4, 10] } else { [11, 4, 10] },
        shell,
    );
    m.paint(
        Face::Top,
        if cave { Coat::CaveRidge } else { Coat::Rosette },
    );
    m.wrap(stripe);

    m.block([0, 8, -7], [13, 8, 7], shadow);
    m.paint(
        Face::Front,
        if cave { Coat::CaveMask } else { Coat::OrbMask },
    );
    m.sides(if cave { Coat::CaveSpot } else { Coat::OrbSpot });
    m.paint(Face::Top, stripe);
    // Rear knees rise on the broad garden spider. The smaller cave
    // hunter braces its long front legs high and keeps a lower stance.
    let legs = if cave {
        [
            (-4, [10, 15, -11], [14, 6, -18], [12, 0, -20]),
            (-2, [13, 11, -5], [19, 5, -8], [20, 0, -7]),
            (1, [14, 9, 4], [18, 5, 7], [17, 0, 10]),
            (4, [10, 10, 11], [14, 4, 15], [14, 0, 18]),
        ]
    } else {
        [
            (-4, [9, 11, -10], [14, 5, -16], [13, 0, -18]),
            (-2, [14, 12, -4], [19, 6, -8], [20, 0, -7]),
            (1, [13, 13, 4], [17, 5, 7], [17, 0, 9]),
            (4, [10, 16, 11], [14, 6, 16], [11, 0, 18]),
        ]
    };
    for s in [-1, 1] {
        let mirror = |[x, y, z]: super::Grid| [x * s, y, z];
        for (root, knee, ankle, toe) in legs {
            let start = m.vertices.len();
            let (knee, ankle) = (mirror(knee), mirror(ankle));
            m.taper([4 * s, 7, root], knee, [3.6, 2.1], shell);
            let leg = if cave {
                Coat::TidalLeg
            } else {
                Coat::RussetLeg
            };
            m.bend(
                [knee, ankle, mirror(toe)],
                [2.1, 2.15, 1.25],
                [shell, shadow],
                Some(leg),
            );
            m.block(knee, [3, 3, 3], joint);
            m.joint(start, 222 + u32::from(matches!(root, -2 | 4) == (s > 0)));
        }
        m.glow([2 * s, 9, -11], [3, 3, 2], shadow);
        m.paint(Face::Front, if cave { Coat::Emerald } else { Coat::Garnet });
        m.block([3 * s, 5, -11], [3, 4, 3], shell);
        m.taper(
            [3 * s, 5, -12],
            [s, if cave { 1 } else { 2 }, -13],
            [2.2, 0.8],
            fang,
        );
        if cave {
            m.taper([4 * s, 12, 6], [7 * s, 18, 12], [3., 1.], joint);
        }
    }
}

pub(super) fn silverfish(m: &mut Model) {
    let ink = [35, 44, 63];
    let steel = [87, 112, 132];
    let silver = [162, 183, 188];
    let tusk = [236, 199, 130];
    // Short overlapping armor plates bend into a fan of three bristles.
    // The body, feelers and feet use a finer grid than the large spiders.
    m.block([0, 6, -9], [12, 9, 7], steel);
    m.paint(Face::Front, Coat::Snout);
    m.sides(Coat::Band);
    m.paint(Face::Top, Coat::Scale);
    for (p, size) in [
        ([0, 8, -4], [15, 10, 6]),
        ([0, 7, 0], [14, 9, 6]),
        ([1, 6, 4], [11, 8, 6]),
        ([1, 5, 8], [9, 5, 5]),
        ([0, 4, 11], [6, 5, 4]),
    ] {
        m.block(p, size, silver);
        m.paint(Face::Top, Coat::Scale);
        m.sides(Coat::Plate);
        m.paint(Face::Back, Coat::Band);
        m.paint(Face::Front, Coat::Band);
    }
    for s in [-1, 1] {
        for (z, dx) in [(-6, 10), (-1, 11), (4, 9)] {
            m.bend(
                [[4 * s, 5, z], [dx * s, 4, z - 1], [(dx + 1) * s, 0, z + 1]],
                [2.5, 2., 1.2],
                [steel, ink],
                None,
            );
        }
        m.eye([5 * s, 7, -12], [4, 4, 2], Coat::Amber);
        let height = 14;
        m.bend(
            [[3 * s, 9, -11], [6 * s, height, -16], [10 * s, height, -20]],
            [1.8, 1.4, 0.75],
            [steel, silver],
            None,
        );
        m.block([10 * s, height, -20], [1, 2, 1], tusk);
        m.taper([2 * s, 5, -12], [s, 3, -15], [2., 0.75], silver);
        m.taper([2 * s, 4, 11], [8 * s, 5, 19], [2.4, 0.65], silver);
    }
    m.taper([0, 4, 11], [-1, 7, 21], [2.8, 0.8], steel);
}

// A four-rooted powder pod. The charged form splits its husk, exposing
// a bright seam under the moss, and carries forked arcs between the leaves.
pub(super) fn seedpod(m: &mut Model, charged: bool) {
    let (bark, leaf, moss, bud, spark) = if charged {
        (
            [40, 62, 97],
            [34, 127, 151],
            [55, 175, 173],
            [135, 235, 212],
            [126, 231, 255],
        )
    } else {
        (
            [70, 61, 38],
            [48, 108, 62],
            [98, 157, 63],
            [165, 204, 72],
            [255, 183, 64],
        )
    };
    let hollow = [25, 40, 44];

    for s in [-1, 1] {
        for z in [-1, 1] {
            let start = m.vertices.len();
            m.taper([3 * s, 11, 2 * z], [6 * s, 3, 5 * z], [4.5, 5.], bark);
            m.wrap(Coat::Reed);
            m.block([6 * s, 2, 6 * z], [6, 4, 7], leaf);
            m.wrap(Coat::Root);
            m.block([5 * s, 1, 10 * z], [3, 2, 3], bark);
            m.block([8 * s, 1, 9 * z], [2, 2, 3], moss);
            m.joint(start, 88 + u32::from(s * z > 0));
        }
        let start = m.vertices.len();
        m.taper([5 * s, 16, 1], [9 * s, 27, 5], [3.8, 5.], moss);
        m.wrap(Coat::Leaf);
        m.joint(start, 93);
    }
    let trunk = m.vertices.len();
    m.block([0, 11, 0], [10, 9, 9], bark);
    m.wrap(Coat::Reed);
    m.block([0, 17, 0], [14, 8, 13], leaf);
    m.wrap(Coat::Husk);
    m.joint(trunk, 93);
    let seam = m.vertices.len();
    m.glow([0, 21, 0], [12, 4, 10], spark);
    m.glow([0, 19, -7], [4, 5, 2], spark);
    m.paint(Face::Front, Coat::Seed);
    m.joint(seam, 94);
    let trunk = m.vertices.len();
    m.block([0, 24, 0], [15, 4, 14], moss);
    m.wrap(Coat::Husk);
    m.block([0, 27, 0], [10, 4, 9], bark);
    m.wrap(Coat::Reed);

    m.joint(trunk, 93);
    // Inlaid amber eyes under a hood of overlapping leaves.
    let start = m.vertices.len();
    m.block([0, 33, 0], [16, 11, 16], leaf);
    m.sides(Coat::Moss);
    m.paint(Face::Back, Coat::Moss);
    m.block([0, 33, -8], [14, 10, 3], hollow);
    m.paint(Face::Front, Coat::BarkMask);
    m.block([0, 39, 0], [19, 5, 21], moss);
    m.wrap(Coat::Eaves);
    m.block([-1, 43, 2], [14, 4, 12], moss);
    m.wrap(Coat::Husk);
    m.paint(Face::Top, Coat::Moss);
    m.taper([-2, 44, 1], [-6, 50, 2], [4., 1.8], leaf);
    m.wrap(Coat::Leaf);
    m.taper([1, 44, 1], [8, 48, 4], [5., 2.], bud);
    m.wrap(Coat::Leaf);
    for s in [-1, 1] {
        m.block([3 * s, 34, -10], [4, 4, 2], hollow);

        m.taper([7 * s, 37, -7], [6 * s, 28, -10], [4., 1.7], moss);
        m.wrap(Coat::Leaf);
    }
    m.joint(start, 87);
    let start = m.vertices.len();
    for s in [-1, 1] {
        m.glow([3 * s, 34, -11], [2, 3, 1], spark);
        m.paint(Face::Front, Coat::Seed);
    }
    m.joint(start, 90);
    if charged {
        discharge(m);
    }
}

pub(super) fn discharge(m: &mut Model) {
    let spark = [155, 235, 255];
    let blue = [65, 165, 255];
    let violet = [102, 102, 255];
    for s in [-1, 1] {
        let start = m.vertices.len();
        let a = [13 * s, 27 + 2 * s, 5 * s];
        let b = [10 * s, 30 + 2 * s, s];
        let c = [14 * s, 39 + 2 * s, -5 * s];
        let d = [13 * s, 32 + s, -9];
        for (from, to, widths, color) in [
            ([6 * s, 19, 3], a, [0.6, 1.6], blue),
            (a, b, [1.3, 0.9], spark),
            (b, c, [1.9, 0.7], blue),
            (c, [8 * s, 37 + 2 * s, -4 * s], [1.4, 0.5], spark),
            (b, d, [1., 0.7], violet),
            (d, [10 * s, 30 + s, -12], [0.8, 0.2], spark),
        ] {
            m.taper(from, to, widths, color);
            m.ignite();
        }
        m.joint(start, 91);
        let start = m.vertices.len();
        m.glow([14 * s, 33 + 2 * s, 6], [1, 2, 1], spark);
        m.glow([10 * s, 23 + s, -8], [1, 1, 1], blue);
        m.joint(start, 92);
    }
}
