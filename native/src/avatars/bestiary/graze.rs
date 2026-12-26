//! High necks, working animals and heavy chargers.
use super::*;

pub(super) fn herd(m: &mut Model) {
    let camel = matches!(m.kind, Camel | CamelHusk);
    let trader = m.kind == TraderLlama;
    let husk = m.kind == CamelHusk;
    let coat = match m.kind {
        Camel => 0xd5a056,
        CamelHusk => 0x827358,
        _ => [0xe1bd85, 0xfff7de, 0x925c3b, 0x8f8888][m.skin],
    };
    let cuff = shade(coat, -45);
    let h = if m.small { 11 } else { 14 };
    let z = if camel { 13 } else { 9 };
    m.paws([6, h, z], 5, coat, cuff);
    m.part(BODY, [0, h + 4, 0], [18, 10, 2 * z + 7], coat);
    m.part(BODY, [0, h + 1, 0], [16, 6, 2 * z + 5], shade(coat, -18));
    if camel {
        m.part(BODY, [0, h + 10, 2], [14, 5, 14], shade(coat, -15));
        m.part(BODY, [0, h + 12, 3], [10, 4, 9], coat);
        if husk {
            for f in [-7, -2, 3, 8] {
                m.pair(BODY, [9, h + 4, f], [2, 7, 3], 0xc9ba86);
            }
        }
    } else if trader {
        let rug = 0x244b9b;
        m.part(BODY, [0, h + 7, 1], [20, 7, 14], rug);
        m.pair(BODY, [10, h + 3, 1], [2, 3, 14], HONEY);
        m.pair(BODY, [10, h + 7, 1], [2, 4, 6], RED);
        m.pair(BODY, [10, h + 1, 6], [2, 4, 2], rug);
    } else {
        m.pair(BODY, [8, h + 1, 2], [3, 7, 8], shade(coat, 11));
    }
    let y = 27;
    let j = head([0, y - 3, -z - 2]);
    let w = if m.small { 16 } else { 13 };
    m.part(BODY, [0, (h + y) / 2, -z - 1], [11, y - h, 9], coat);
    m.part(j, [0, y, -z - 4], [w, 9, 10], coat);
    m.part(
        j,
        [0, y - 2, -z - 11],
        [10, 5, if camel { 11 } else { 6 }],
        shade(coat, 22),
    );
    m.pair(
        j,
        [3, y - 1, if camel { -z - 17 } else { -z - 14 }],
        [2, 1, 1],
        cuff,
    );
    m.eyes(
        j,
        [w / 2 - 1, y + 1, -z - 9],
        if husk { HONEY } else { SHELL },
    );
    m.pair(j, [6, y + 5, -z - 1], [4, 5, 3], cuff);
    m.pair(j, [6, y + 5, -z - 3], [2, 3, 1], ROSE);
    if trader {
        m.part(BODY, [0, y - 6, -z - 1], [12, 3, 10], RED);
        m.part(BODY, [0, y - 7, -z - 7], [4, 4, 2], HONEY);
    }
    m.part(tail([0, h + 6, z + 2]), [0, h + 4, z + 5], [4, 6, 4], cuff);
    if m.ornate {
        for f in [z - 2, -z + 2] {
            m.pair(BODY, [9, h + 6, f], [1, 3, 2], shade(coat, 29));
        }
        m.pair(j, [3, y + 3, -z - 9], [3, 1, 1], shade(coat, -30));
    }
}

pub(super) fn steed(m: &mut Model) {
    let skeleton = m.kind == SkeletonHorse;
    let revenant = m.kind == ZombieHorse;
    let coat = match m.kind {
        Mule => 0x8b6136,
        Donkey => 0x847c78,
        ZombieHorse => 0x5e8155,
        _ => 0xd5d3c4,
    };
    let mane = if skeleton { 0x82776c } else { shade(coat, -68) };
    let h = if m.small { 12 } else { 15 };
    m.paws([5, h, 10], if skeleton { 3 } else { 4 }, coat, mane);
    if skeleton {
        // Raise the spinal column to the rider's pelvis. Keep gaps
        // between the ribs visible under the narrower vertebrae.
        m.part(BODY, [0, h + 8, 0], [5, 6, 25], coat);
        for z in [-8, -4, 0, 4, 8] {
            m.part(BODY, [0, h + 11, z], [7, 2, 3], shade(coat, 15));
        }
        for z in [-8, -4, 0, 4, 8] {
            m.part(BODY, [0, h + 7, z], [15, 3, 2], coat);
            m.pair(BODY, [6, h + 3, z], [3, 9, 2], coat);
            m.pair(BODY, [5, h - 1, z], [5, 2, 2], shade(coat, -13));
        }
        m.part(BODY, [0, h, 0], [3, 2, 17], shade(coat, -26));
    } else {
        m.part(BODY, [0, h + 3, 0], [15, 12, 25], coat);
        m.part(BODY, [0, h - 1, 0], [14, 5, 20], shade(coat, 29));
        if revenant {
            for z in [-4, 1, 6] {
                m.pair(BODY, [7, h + 4, z], [2, 6, 2], 0xddcb8c);
            }
        }
    }
    m.part(BODY, [0, h + 8, -10], [9, 12, 9], coat);
    m.part(BODY, [0, h + 10, -6], [3, 10, 3], mane);
    let y = if m.small { 24 } else { 27 };
    let j = head([0, y - 2, -11]);
    m.part(j, [0, y, -14], [if m.small { 12 } else { 10 }, 9, 12], coat);
    m.part(
        j,
        [0, y - 4, -20],
        [9, 6, 10],
        if skeleton { coat } else { shade(coat, 42) },
    );
    m.pair(j, [3, y - 3, -25], [2, 2, 1], mane);
    m.pair(
        j,
        [4, y + 6, -11],
        [3, if revenant || skeleton { 5 } else { 9 }, 4],
        mane,
    );
    m.pair(
        j,
        [4, y + 6, -13],
        [1, 4, 1],
        if skeleton { IRON } else { ROSE },
    );
    m.eyes(
        j,
        [4, y, -20],
        if revenant {
            HONEY
        } else if skeleton {
            NAVY
        } else {
            SHELL
        },
    );
    if m.kind == Donkey {
        m.part(j, [0, y - 1, -20], [3, 6, 1], SHELL);
    }
    let t = tail([0, h + 7, 11]);
    m.part(t, [0, h + 3, 14], [3, 10, 4], mane);
    m.part(t, [0, h - 2, 16], [5, 8, 5], mane);
    if m.bonded {
        // A halter follows the head. A saddle is a separate, removable layer.
        m.part(j, [0, y - 4, -22], [10, 7, 2], EARTH);
        m.pair(j, [5, y - 2, -21], [2, 2, 3], HONEY);
        m.pair(j, [5, y - 1, -16], [1, 2, 9], EARTH);
    }
    if m.ornate {
        m.part(j, [0, y + 3, -17], [4, 4, 6], mane);
    }
}

pub(super) fn charge(m: &mut Model) {
    let beast = m.kind == Ravager;
    let cursed = m.kind == Zoglin;
    let coat = match m.kind {
        Ravager => 0x6e6961,
        Zoglin => 0x94846d,
        _ => 0xb37161,
    };
    m.paws([7, 12, 10], 7, coat, shade(coat, -49));
    m.part(BODY, [0, 17, 0], [23, 16, 30], coat);
    let j = head([0, 19, -10]);
    m.part(j, [0, 19, -16], [20, 17, 14], coat);
    m.part(j, [0, 16, -25], [14, 8, 8], shade(coat, 22));
    m.pair(j, [4, 16, -29], [3, 3, 1], COAL);
    m.pair(j, [11, 23, -14], [6, 4, 5], shade(coat, -28));
    m.eyes(j, [6, 22, -23], if cursed { RED } else { HONEY });
    m.pair(j, [5, 24, -23], [10, 2, 2], shade(coat, -54));
    if beast {
        m.pair(j, [10, 27, -18], [5, 6, 5], 0x474245);
        m.pair(j, [12, 31, -19], [4, 5, 5], IRON);
        m.part(j, [0, 18, -28], [6, 10, 7], shade(coat, -32));
        m.part(BODY, [0, 17, -7], [25, 18, 4], IRON);
        m.part(BODY, [0, 26, 4], [20, 4, 16], EARTH);
        m.pair(BODY, [12, 16, 4], [3, 11, 4], WINE);
    } else {
        let height = if m.small { 4 } else { 10 };
        m.pair(j, [8, 16, -26], [4, height, 4], SHELL);
        m.pair(j, [9, 16 + height / 2, -27], [3, 4, 3], 0xffe2a4);
        for z in [-9, -4, 1, 6, 11] {
            m.part(BODY, [0, 26, z], [4, 7, 4], COAL);
            if cursed {
                m.part(BODY, [-11, 18, z], [3, 11, 3], SHELL);
            }
        }
        if cursed {
            m.part(j, [-7, 18, -23], [6, 6, 2], SHELL);
        }
    }
    if m.ornate {
        m.pair(BODY, [11, 20, 9], [2, 4, 5], shade(coat, 23));
        m.pair(j, [9, 19, -22], [3, 3, 3], shade(coat, -23));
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
            if m.ornate {
                m.pair(BODY, [x + 3, 18, 9], [2, 1, 1], 0x5c3725);
                for z in [5, 13] {
                    m.pair(BODY, [x, 17, z], [6, 7, 1], EARTH);
                    m.pair(BODY, [x, 22, z], [6, 1, 1], EARTH);
                }
            }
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
            if m.ornate {
                for z in [-3, 1, 5] {
                    m.pair(BODY, [12, 15, z], [1, 1, 2], HONEY);
                }
            }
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
            if m.ornate {
                m.pair(j, [10, 32, 0], [1, 2, 16], 0x158e8a);
                m.pair(j, [12, 30, 4], [2, 2, 2], HONEY);
            }
        }
        Harness::Saddle { ridden } if m.kind.camel() => {
            // Two pads either side of the hump, a broad blanket and a
            // separate girth for each rider. Both looks use the same rig.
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
                if m.ornate {
                    m.pair(BODY, [11, 21, z + 3], [1, 2, 2], 0xe5b653);
                    m.pair(BODY, [11, 21, z - 3], [1, 2, 2], 0xe5b653);
                }
            }
        }
        Harness::Saddle { ridden } => {
            // Rider support points are in thirty-seconds of a block. The
            // working animals instead have their own height and shoulder width.
            let y = |v: f32| (v / (32. * m.unit[1])).round() as i16;
            let x = |v: f32| (v / (32. * m.unit[0])).round() as i16;
            let seat = y(39.);
            let sole = y(if ridden {
                super::super::rider::sole(m.ornate)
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
            if m.ornate {
                m.pair(BODY, [8, 19, 2], [2, 2, 2], HONEY);
                m.part(BODY, [0, seat + 1, 1], [12, 1, 7], 0x48302a);
            }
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
            m.part(j, [0, 31, -15], [11, 3, 11], plate);
            m.part(j, [0, 29, -20], [4, 5, 2], plate);
            m.pair(j, [5, 28, -16], [2, 6, 6], plate);
            if m.ornate {
                m.part(j, [0, 31, -21], [2, 3, 1], edge);
                for z in [-7, 0, 7] {
                    m.pair(BODY, [9, 21, z], [1, 2, 2], edge);
                }
            }
        }
    }
}
