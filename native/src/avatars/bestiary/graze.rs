//! High necks, working animals and heavy chargers.
use super::*;

pub(super) fn herd(m: &mut Model) {
    let camel = matches!(m.kind, Camel | CamelHusk);
    let trader = m.kind == TraderLlama;
    let husk = m.kind == CamelHusk;
    let coat = match m.kind {
        Camel => 0xe0ab52,
        CamelHusk => 0x625445,
        _ => [0xe5d1a7, 0xfff7de, 0x925c3b, 0x8f8888][m.skin],
    };
    let cuff = shade(coat, -45);
    let h = if m.small { 11 } else { 14 };
    let z = if camel { 13 } else { 9 };
    m.paws([6, h, z], 5, coat, cuff);
    m.part(BODY, [0, h + 4, 0], [18, 10, 2 * z + 7], coat);
    m.part(BODY, [0, h + 1, 0], [16, 6, 2 * z + 5], shade(coat, -18));
    if camel {
        // The two saddles straddle the high point of the hump.
        for (z, w, rise) in [
            (-6, 12, 2),
            (-2, 14, 4),
            (2, 14, 5),
            (6, 13, 4),
            (10, 11, 2),
        ] {
            m.part(BODY, [0, h + 9, z], [w, rise * 2, 4], coat);
        }
        if husk {
            for (z, length) in [(-6, 6), (-3, 8), (0, 5), (3, 7), (6, 4)] {
                m.pair(BODY, [9, h + 7 - length / 2, z], [1, length, 1], 0x827257);
            }
        }
    } else if trader {
        // The rug turns over the spine and the red and gold fringe
        // continues below a fitted carpet without covering the legs.
        let rug = 0x213f82;
        m.part(BODY, [0, h + 7, 1], [20, 7, 17], rug);
        m.pair(BODY, [9, h + 2, 1], [2, 3, 17], rug);
        m.pair(BODY, [9, h - 1, 1], [2, 2, 17], 0x97312d);
        for z in [-6, -3, 0, 3, 6, 9] {
            m.pair(BODY, [9, h - 3, z], [2, 2, 1], HONEY);
        }
    } else {
        m.pair(BODY, [8, h + 1, 2], [3, 7, 8], shade(coat, 11));
    }
    let y = if camel { 28 } else { 30 };
    let w = if m.small { 14 } else { 11 };
    let neck = m.vertices.len();
    m.part(BODY, [0, (h + y) / 2 + 1, -z - 1], [10, y - h + 2, 9], coat);
    if camel {
        // The neck springs forward from the breastbone.
        m.tilt(neck, [0, h, -z - 1], [-14, 0, 0]);
        m.part(BODY, [0, h + 3, -z - 1], [11, 8, 10], coat);
    }
    let face = if camel { -z - 7 } else { -z - 4 };
    let j = head([0, y - 3, face + 3]);
    m.part(j, [0, y, face], [w, if camel { 6 } else { 8 }, 10], coat);
    let tip = face - if camel { 9 } else { 7 };
    let length = if camel { 9 } else { 6 };
    m.part(
        j,
        [0, y - 2, tip],
        [8, 5, length],
        shade(coat, if camel { -8 } else { 12 }),
    );
    m.pair(j, [2, y - 1, tip - length / 2], [2, 1, 1], shade(coat, -94));
    m.pair(
        j,
        [w / 2, y + 1, face - 3],
        [1, 2, 2],
        if husk { 0xb2966c } else { COAL },
    );
    for s in [-1, 1] {
        let ear = m.vertices.len();
        let h = if camel { 3 } else { 5 };
        m.part(j, [4 * s, y + 2 + h / 2, face + 3], [3, h, 2], coat);
        m.tilt(
            ear,
            [4 * s, y + 2, face + 3],
            [if camel { 52 } else { 4 }, 0, -s * 9],
        );
    }
    if trader {
        // Collar and lead live on the neck. The halter follows the muzzle.
        m.part(BODY, [0, y - 6, -z - 1], [12, 3, 10], RED);
        m.part(BODY, [0, y - 9, -z - 7], [4, 7, 2], HONEY);
        m.part(j, [0, y + 1, face], [13, 2, 11], 0x223e75);
        m.part(j, [0, y - 2, tip + 1], [9, 6, 2], 0x244372);
        m.pair(j, [6, y - 1, face - 3], [1, 3, 6], 0xb2392a);
    }
    m.part(tail([0, h + 6, z + 2]), [0, h + 4, z + 5], [4, 6, 4], cuff);
}

pub(super) fn steed(m: &mut Model) {
    let skeleton = m.kind == SkeletonHorse;
    let revenant = m.kind == ZombieHorse;
    let coat = match m.kind {
        Mule => 0x663c2d,
        Donkey => 0x8b8179,
        ZombieHorse => 0x596539,
        _ => 0xdad6c9,
    };
    let mane = if skeleton { 0x82776c } else { shade(coat, -68) };
    let h = if m.small { 12 } else { 15 };
    for x in [-5, 5] {
        for z in [-10, 10] {
            let hoof = leg([x, h, z]);
            let width = if skeleton { 3 } else { 4 };
            m.part(hoof, [x, h - 3, z], [width, 10, width + 1], coat);
            m.part(
                hoof,
                [x, 6, z],
                [width - 1, 9, width - 1],
                if skeleton { coat } else { shade(coat, -26) },
            );
            m.part(
                hoof,
                [x, 1, z],
                [width, 2, width + 1],
                if skeleton { 0x28242c } else { mane },
            );
        }
    }
    if skeleton {
        // Raise the spinal column to the rider's pelvis. Keep gaps
        // between the ribs visible under the narrower vertebrae.
        m.part(BODY, [0, h + 8, 0], [4, 4, 25], coat);
        for z in [-8, -4, 0, 4, 8] {
            m.part(BODY, [0, h + 10, z], [7, 3, 2], shade(coat, 15));
        }
        for z in [-8, -4, 0, 4, 8] {
            m.part(BODY, [0, h + 7, z], [14, 2, 2], coat);
            m.pair(BODY, [6, h + 3, z], [2, 9, 1], coat);
            m.pair(BODY, [5, h - 1, z], [4, 2, 1], shade(coat, -13));
        }
        m.part(BODY, [0, h, 0], [3, 2, 17], shade(coat, -26));
    } else {
        m.part(BODY, [0, h + 3, 0], [15, 12, 25], coat);
        m.part(BODY, [0, h - 1, 0], [14, 5, 20], shade(coat, 29));
        if revenant {
            for (z, length) in [(-4, 5), (-1, 7), (2, 4), (5, 6)] {
                m.pair(BODY, [8, h + 6 - length / 2, z], [1, length, 1], 0x9a9a60);
            }
        }
    }
    let neck = m.vertices.len();
    m.part(
        BODY,
        [0, h + 7, -10],
        [if skeleton { 5 } else { 8 }, 14, 9],
        coat,
    );
    if !skeleton {
        for (y, d) in [(5, 3), (9, 4), (13, 3)] {
            m.part(
                BODY,
                [0, h + y, -5],
                [3, 4, if revenant && y == 9 { 2 } else { d }],
                mane,
            );
        }
    }
    m.tilt(neck, [0, h + 2, -10], [-30, 0, 0]);
    let y = if m.small { 24 } else { 27 };
    let j = head([0, y - 2, -12]);
    let poll = m.vertices.len();
    let width = if m.small { 12 } else { 10 };
    m.part(j, [0, y, -15], [width, 9, 11], coat);
    m.part(
        j,
        [0, y - 2, -22],
        [if skeleton { 6 } else { 8 }, 6, 9],
        if revenant || skeleton {
            coat
        } else {
            shade(coat, 35)
        },
    );
    m.part(
        j,
        [0, y - 2, -26],
        [if skeleton { 5 } else { 7 }, 5, 3],
        if skeleton { coat } else { shade(coat, -17) },
    );
    m.pair(j, [2, y - 1, -28], [2, 2, 1], COAL);
    m.pair(j, [width / 2, y + 1, -18], [1, 2, 2], COAL);
    for s in [-1, 1] {
        let ear = m.vertices.len();
        let size = if revenant || skeleton { 4 } else { 8 };
        m.part(
            j,
            [s * 4, y + 4 + size / 2, -13],
            [2, size, 3],
            if skeleton { coat } else { mane },
        );
        m.tilt(ear, [s * 4, y + 4, -13], [16, 0, -s * 16]);
    }
    let t = tail([0, h + 7, 11]);
    if m.bonded {
        // A halter follows the head. A saddle is a separate, removable layer.
        m.part(j, [0, y - 2, -23], [9, 7, 2], EARTH);
        m.pair(j, [5, y - 2, -22], [2, 2, 3], HONEY);
        m.pair(j, [5, y - 2, -17], [1, 2, 9], EARTH);
    }
    m.tilt(poll, [0, y, -15], [-24, 0, 0]);
    let brush = m.vertices.len();
    m.part(
        t,
        [0, h + 3, 14],
        [3, 10, 4],
        if skeleton { coat } else { mane },
    );
    m.part(
        t,
        [0, h - 2, 15],
        [if skeleton { 2 } else { 4 }, 8, 4],
        mane,
    );
    m.tilt(brush, t.1, [-17, 0, 0]);
}

pub(super) fn charge(m: &mut Model) {
    let beast = m.kind == Ravager;
    let cursed = m.kind == Zoglin;
    let coat = match m.kind {
        Ravager => 0x58524c,
        Zoglin => 0xd38981,
        _ => 0xca8165,
    };
    for x in [-7, 7] {
        for z in [-10, 10] {
            let j = leg([x, 12, z]);
            // End the shin at the top of the hoof. Both use the same
            // hinge, so their painted sides can meet without overlap.
            m.part(j, [x, 8, z], [7, 12, 7], coat);
            m.part(j, [x, 1, z], [7, 2, 8], 0x342e30);
            if beast {
                m.part(j, [x, 5, z], [8, 5, 8], 0x829897);
            }
        }
    }
    m.part(BODY, [0, 17, 0], [23, 16, 30], coat);
    let j = head([0, 19, -10]);
    let face = m.vertices.len();
    m.part(j, [0, 19, -16], [20, 17, 14], coat);
    if beast {
        m.part(j, [0, 15, -23], [17, 6, 8], shade(coat, -17));
        m.part(j, [0, 10, -23], [15, 5, 7], shade(coat, -7));
        m.pair(j, [6, 21, -23], [4, 2, 1], 0x607f68);
        m.pair(j, [6, 21, -24], [2, 2, 1], COAL);
        m.pair(j, [5, 23, -23], [10, 3, 2], shade(coat, -31));
        m.part(j, [0, 17, -26], [6, 12, 7], shade(coat, -22));
        for s in [-1, 1] {
            let root = [s * 9, 24, -17];
            let horn = m.vertices.len();
            m.part(j, [s * 9, 28, -17], [4, 9, 4], 0x605d57);
            m.part(j, [s * 9, 32, -19], [3, 3, 6], 0x79756d);
            m.tilt(horn, root, [-34, 0, -s * 46]);
        }
        for z in [-9, 10] {
            m.part(BODY, [0, 17, z], [25, 18, 5], 0x718080);
            m.pair(BODY, [10, 26, z], [6, 5, 6], 0x839c9a);
        }
        m.part(BODY, [0, 26, 1], [17, 3, 13], 0xa64e2a);
        m.pair(BODY, [12, 17, 1], [2, 13, 5], 0x78412f);
        return;
    }
    // Widen the wedge of the snout toward the temples. The tusks
    // share its nod and sweep outward from the mouth, not the ears.
    m.part(j, [0, 17, -25], [17, 13, 9], shade(coat, 6));
    m.part(j, [0, 16, -30], [16, 9, 3], shade(coat, -15));
    m.pair(j, [4, 17, -32], [3, 2, 1], shade(coat, -70));
    m.pair(j, [9, 22, -24], [3, 2, 1], SHELL);
    for s in [-1, 1] {
        let ear = m.vertices.len();
        m.part(j, [s * 12, 23, -14], [6, 5, 2], shade(coat, -12));
        m.tilt(ear, [s * 9, 23, -14], [0, -s * 32, -s * 31]);
        let tusk = m.vertices.len();
        let height = if m.small { 6 } else { 12 };
        m.part(j, [s * 11, 16 + height / 2, -24], [3, height, 4], 0xe9ce99);
        m.part(j, [s * 11, 17 + height, -24], [2, 3, 3], 0xffefc3);
        m.tilt(tusk, [s * 9, 15, -24], [14, 0, -s * 12]);
    }
    if cursed {
        m.part(j, [-8, 19, -25], [3, 7, 7], 0xe5d6bf);
        m.part(j, [-4, 21, -30], [6, 6, 2], 0xc8bda9);
    }
    m.tilt(face, j.1, [-18, 0, 0]);
    for (i, z) in [-11, -7, -3, 1, 5, 9].into_iter().enumerate() {
        let h = [7, 8, 7, 6, 5, 3][i];
        let start = m.vertices.len();
        m.part(
            BODY,
            [0, 25 + h / 2, z],
            [2, h, 2],
            if cursed && i == 4 { SHELL } else { 0x302834 },
        );
        m.tilt(start, [0, 25, z], [24, 0, 0]);
        if cursed {
            m.part(BODY, [-11, 21, z], [2, 10, 2], 0xe2d5b9);
            m.part(BODY, [-7, 25, z], [8, 2, 2], 0xd7cdbe);
            if (1..=4).contains(&i) {
                let rib = m.vertices.len();
                m.part(BODY, [12, 21, z + 1], [1, 7 + h / 2, 2], 0xe2d5b9);
                m.part(BODY, [8, 25, z + 1], [8, 2, 2], 0xd7cdbe);
                m.tilt(rib, [12, 25, z + 1], [9, 0, 0]);
            }
        }
    }
}

pub(super) fn tack(m: &mut Model, layer: super::super::creatures::Harness) {
    use super::super::creatures::Harness;
    match layer {
        Harness::Flight { .. } => {}
        Harness::Chest => {
            // Two wooden panniers behind the stirrups, with a leather
            // bridge across the rump. The fittings follow the torso.
            // Llama straps sit outside both the trader's rug and a dyed carpet.
            let (x, y, strap) = if matches!(m.kind, Llama | TraderLlama) {
                (15, 25, 7)
            } else {
                (10, 24, 5)
            };
            m.part(BODY, [0, y, 9], [2 * x - 3, 1, 4], EARTH);
            m.pair(BODY, [x - 2, 22, 9], [2, strap, 4], EARTH);
            m.pair(BODY, [x, 17, 9], [5, 7, 10], 0x955932);
            m.pair(BODY, [x, 21, 9], [6, 2, 11], 0xd4974e);
            m.pair(BODY, [x + 3, 19, 9], [1, 3, 2], HONEY);
        }
        Harness::Carpet(color) => {
            let [r, g, b] = crate::item_art::DYES[usize::from(color)];
            let field = u32::from_be_bytes([0, r, g, b]);
            let hem = shade(field, -35);
            let thread = if u16::from(r) + 2 * u16::from(g) + u16::from(b) > 550 {
                NAVY
            } else {
                SHELL
            };
            // The decorated drape lies over a trader's narrower blue cloth.
            // Keep its hem clear of the moving knees on both rigs.
            m.part(BODY, [0, 24, 1], [23, 2, 16], field);
            m.pair(BODY, [11, 20, 1], [2, 9, 16], field);
            m.pair(BODY, [11, 15, 1], [2, 2, 16], hem);
            m.pair(BODY, [12, 17, 1], [1, 1, 16], thread);
            for z in [-5, 7] {
                m.pair(BODY, [12, 21, z], [1, 7, 1], hem);
                m.pair(BODY, [11, 13, z], [2, 2, 2], HONEY);
            }
            let (a, b) = if color % 2 == 0 { (3, 5) } else { (5, 3) };
            m.pair(BODY, [12, 21, 1], [1, a, b], thread);
            m.pair(BODY, [13, 21, 1], [1, 1, 1], hem);
        }
        Harness::Saddle { ridden } if m.kind == Strider => {
            let j = head([0, 19, 0]);
            m.part(j, [0, 32, 0], [20, 2, 17], 0x49292e);
            m.part(j, [0, 34, 0], [16, 2, 13], 0xb3663d);
            m.part(j, [0, 35, 6], [17, 2, 2], 0xd09859);
            m.pair(j, [12, 27, 1], [2, 12, 4], 0x67382c);
            m.pair(
                j,
                [13, 22, 1],
                [2, 3, 5],
                if ridden { HONEY } else { SHELL },
            );
        }
        Harness::Saddle { ridden } if m.kind.camel() => {
            // Two pads either side of the hump, a broad blanket and a
            // separate girth for each rider.
            let hide = 0x764029;
            m.part(BODY, [0, 23, 1], [20, 2, 27], 0xa54e30);
            m.pair(BODY, [10, 20, 1], [2, 8, 27], 0x21666b);
            m.pair(BODY, [10, 16, 1], [2, 1, 27], HONEY);
            for z in [-7, 10] {
                m.part(BODY, [0, 24, z], [17, 2, 9], hide);
                m.part(BODY, [0, 25, z + 4], [15, 2, 2], 0xc28c56);
                m.pair(BODY, [11, 18, z], [1, 11, 2], hide);
                m.pair(
                    BODY,
                    [11, 14, z],
                    [2, 2, 4],
                    if ridden { HONEY } else { SHELL },
                );
            }
        }
        Harness::Saddle { ridden } => {
            // Rider support points are in thirty-seconds of a block. The
            // working animals instead have their own height and shoulder width.
            let y = |v: f32| (v / (32. * m.unit[1])).round() as i16;
            let x = |v: f32| (v / (32. * m.unit[0])).round() as i16;
            let seat = y(39.);
            let sole = y(if ridden {
                super::super::rider::sole()
            } else {
                19.
            });
            let span = x(if ridden { 15.5 } else { 16.5 });
            let hide = 0x7b402c;
            m.part(BODY, [0, seat, 1], [16, 2, 12], hide);
            m.part(BODY, [0, seat + 1, 6], [15, 2, 3], 0xae7954);
            m.part(BODY, [0, seat + 1, -4], [13, 2, 2], 0xc68e57);
            m.pair(BODY, [8, 17, 2], [1, 12, 3], EARTH);
            m.pair(
                BODY,
                [span, (seat + sole) / 2, -1],
                [1, seat - sole, 2],
                0x503430,
            );
            m.pair(
                BODY,
                [span, sole - 1, -1],
                [if ridden { 4 } else { 2 }, 1, 4],
                IRON,
            );
        }
        Harness::Armor { material, dye } => {
            let (plate, cloth, edge) = super::super::horse::colors(material, dye);
            let j = head([0, 25, -11]);
            m.part(BODY, [0, 21, 0], [16, 6, 23], cloth);
            m.pair(BODY, [8, 17, 1], [1, 7, 22], cloth);
            m.pair(BODY, [8, 21, 1], [2, 6, 22], plate);
            m.pair(BODY, [8, 16, 1], [2, 1, 22], edge);
            m.part(BODY, [0, 19, -12], [14, 7, 3], plate);
            m.part(BODY, [0, 19, -14], [4, 4, 2], edge);
            let guard = m.vertices.len();
            m.part(j, [0, 31, -15], [11, 3, 11], plate);
            m.part(j, [0, 29, -20], [4, 5, 2], plate);
            m.pair(j, [5, 28, -16], [2, 6, 6], plate);
            m.tilt(guard, [0, 27, -15], [-24, 0, 0]);
        }
    }
}
