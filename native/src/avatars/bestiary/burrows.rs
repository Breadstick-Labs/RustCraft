//! Brush tails, masks, layered carapaces and long ears.
use super::*;

pub(super) fn stalk(m: &mut Model, find: u8) {
    let fox = m.kind == Fox;
    let wild = m.kind == Ocelot;
    let fur = match m.kind {
        Fox if m.skin == 1 => 0xe6edf6,
        Fox => 0xe57c39,
        Ocelot => 0xe5bb63,
        _ => [
            0x85644e, 0x292632, 0x8e969e, 0xe6cfb5, 0x99958d, 0xf2c989, 0xc8a68f, 0xd27642,
            0xe6cfaa, 0x363843, 0xf5efea,
        ][m.skin],
    };
    let mask = if fox || wild || matches!(m.skin, 0 | 3 | 4 | 7 | 9) {
        SHELL
    } else {
        shade(fur, -17)
    };
    let stripes = if m.skin == 3 { COPPER } else { shade(fur, -62) };
    let height = if m.small {
        9
    } else if fox {
        11
    } else {
        13
    };
    let y = if m.seated {
        22
    } else {
        height + if fox { 2 } else { 4 }
    };
    let j = head([0, y - 3, -11]);
    let width = if m.small {
        17
    } else if fox {
        19
    } else {
        13
    };
    if m.seated {
        // A raised chest over two straight forepaws, thighs tucked beside them.
        m.part(BODY, [0, height + 3, -5], [13, 11, 13], fur);
        m.part(BODY, [0, 9, 1], [13, 13, 12], fur);
        m.part(BODY, [0, 6, 6], [14, 11, 10], fur);
        m.part(BODY, [0, height - 1, -9], [8, 7, 6], mask);
        m.pair(BODY, [4, 7, -7], [4, 12, 4], fur);
        m.pair(BODY, [4, 2, -8], [4, 4, 6], mask);
        m.pair(BODY, [6, 5, 4], [6, 9, 10], fur);
        m.pair(BODY, [6, 2, 0], [5, 4, 9], mask);
    } else {
        m.paws([4, height, 10], 4, fur, if fox { COAL } else { mask });
        let span = if fox { 14 } else { 11 };
        m.part(BODY, [0, height + 3, 0], [span, 11, 28], fur);
        m.part(BODY, [0, height - 1, 0], [span - 2, 4, 25], mask);
    }
    // A single, continuous tabby band over the spine and both flanks.
    // The smaller spots of the ocelot belong to its painted coat.
    if m.kind == Cat && matches!(m.skin, 0 | 3 | 4 | 7) {
        for z in [-8, 0, 7] {
            let (mid, span) = if m.seated {
                (
                    match z {
                        -8 => height + 6,
                        0 => 13,
                        _ => 9,
                    },
                    if z > 0 { 15 } else { 14 },
                )
            } else {
                (height + 6, 12)
            };
            m.part(BODY, [0, mid, z], [span, 6, 3], stripes);
        }
    }
    m.part(j, [0, y, -16], [width, 12, 10], fur);
    m.part(j, [0, y - 3, -21], [width - 2, 4, 1], mask);
    if fox {
        m.part(j, [0, y - 2, -24], [7, 5, 7], mask);
        m.part(j, [0, y, -27], [4, 2, 2], COAL);
    } else {
        m.part(j, [0, y - 2, -22], [6, 4, 3], mask);
        m.part(j, [0, y - 1, -24], [3, 2, 1], 0xd7807e);
    }
    if fox && !m.small && find != 0 {
        muzzle(m, j, y - 4, find);
    }
    let ears = if fox { j } else { Joint(106, j.1) };
    let eyes = if fox { j } else { Joint(105, j.1) };
    m.pair(ears, [width / 2 - 2, y + 8, -15], [4, 5, 3], stripes);
    m.pair(
        ears,
        [width / 2 - 2, y + 7, -17],
        [2, 3, 1],
        if fox { SHELL } else { 0xcd8881 },
    );
    m.eyes(
        eyes,
        [width / 2 - 2, y + 1, -21],
        if fox {
            SHELL
        } else if wild || m.skin == 0 {
            0xa8bc62
        } else if matches!(m.skin, 2 | 6 | 8) {
            CYAN
        } else {
            HONEY
        },
    );

    if m.kind == Cat && m.bonded {
        m.part(BODY, [0, height + 4, -11], [13, 12, 3], m.collar);
        m.part(BODY, [0, height - 2, -10], [3, 3, 2], HONEY);
    }
    if m.seated {
        // Curl along the floor, clear of the rear paws.
        m.part(BODY, [0, 3, 13], [4, 4, 7], fur);
        m.part(BODY, [6, 2, 16], [11, 3, 3], stripes);
        m.part(BODY, [12, 2, 11], [4, 4, 11], fur);
        m.part(BODY, [12, 2, 4], [4, 4, 4], mask);
        return;
    }
    let t = tail([0, height + 5, 13]);
    if fox {
        let first = m.vertices.len();
        m.part(t, [0, height + 4, 21], [10, 10, 17], fur);
        m.part(t, [0, height + 4, 32], [9, 9, 7], mask);
        m.part(t, [0, height + 4, 36], [6, 6, 2], mask);
        m.tilt(first, t.1, [11, 0, 0]);
    } else {
        m.part(t, [0, height + 5, 18], [3, 3, 10], fur);
        let tip = Joint(100, t.1);
        let first = m.vertices.len();
        m.part(tip, [0, height + 5, 29], [3, 3, 13], fur);
        // The last stripe swings with the tip. Trim the half unit under
        // it so the two coats meet at z = 35, even in a grazing view.
        let seam = m.at[2] + m.unit[2] * 35.;
        for vertex in &mut m.vertices[first..] {
            vertex.pos[2] = vertex.pos[2].min(seam);
        }
        m.part(tip, [0, height + 5, 37], [3, 3, 4], stripes);
        m.tilt(
            first,
            [0, height + 5, 22],
            [if wild { -18 } else { -42 }, 0, 0],
        );
    }
}

pub(super) fn dig(m: &mut Model) {
    if m.kind == Endermite {
        // A dark, low dome. The feelers barely clear the leading plate.
        for (i, (z, w, h, d)) in [
            (-9, 16, 14, 8),
            (-1, 22, 21, 10),
            (7, 18, 16, 7),
            (12, 11, 10, 4),
        ]
        .into_iter()
        .enumerate()
        {
            let j = if i == 0 {
                head([0, 10, -7])
            } else {
                tail([0, 10, z - 3])
            };
            m.part(
                j,
                [0, h / 2 + 3, z],
                [w, h, d],
                [0x332344, 0x453056, 0x392850, 0x2c1e42][i],
            );
            m.pair(j, [w / 2, 3, z], [3, 6, 3], 0x251934);
            if i == 0 {
                m.pair(j, [4, 10, -13], [3, 3, 1], 0xa52954);
            }
        }
        return;
    }
    if m.kind == Armadillo {
        m.paws([6, 8, 8], 5, 0xba7665, 0x804942);
        m.part(BODY, [0, 14, 0], [18, 19, 24], 0x80493e);
        // Broad scutes wrap down to a step on either side of the belly.
        for (z, h, w, d, shell) in [
            (-11, 26, 20, 7, 0xb37164),
            (-4, 29, 22, 7, 0xc08170),
            (3, 30, 22, 7, 0xb87666),
            (10, 28, 21, 7, 0xc38271),
        ] {
            m.part(BODY, [0, h - 10, z], [w, 20, d], shell);
            m.pair(BODY, [w / 2 - 1, 11, z], [3, 10, d - 1], shade(shell, -15));
        }
        let j = head([0, 12, -12]);
        let width = if m.small { 15 } else { 13 };
        m.part(j, [0, 12, -15], [width, 12, 8], 0xb47262);
        let snout = m.vertices.len();
        m.part(j, [0, 11, -21], [6, 5, 9], 0xca8571);
        m.part(j, [0, 11, -26], [5, 4, 2], 0x90544e);
        m.tilt(snout, [0, 12, -18], [-35, 0, 0]);
        m.pair(j, [width / 2 + 1, 16, -17], [3, 5, 2], 0x925347);
        m.pair(j, [width / 2, 13, -19], [2, 2, 1], COAL);
        let t = tail([0, 11, 11]);
        m.part(t, [0, 9, 14], [5, 4, 8], 0x995045);
        m.part(t, [0, 8, 19], [3, 3, 4], 0x743d39);
        return;
    }
    let fur = [
        0xb08a61, SHELL, 0x342937, SHELL, 0xeeb955, 0xa09789, SHELL, SHELL,
    ][m.skin];
    let patch = match m.skin {
        3 => 0x9a7154,
        6 => COAL,
        _ => shade(fur, -17),
    };
    let j = head([0, 16, -6]);
    m.part(BODY, [0, 12, 1], [12, 12, 18], fur);
    m.part(BODY, [0, 15, 12], [7, 7, 6], SHELL);
    for x in [-5, 5] {
        let rear = leg([x, 12, 7]);
        m.part(rear, [x, 10, 9], [7, 14, 11], patch);
        m.part(rear, [x, 2, 5], [6, 4, 15], fur);
        m.part(leg([x, 9, -6]), [x, 5, -7], [4, 10, 4], fur);
    }
    let size = if m.small { 19 } else { 15 };
    m.part(j, [0, 17, -10], [size, 12, 11], fur);
    m.part(j, [0, 15, -16], [7, 5, 3], SHELL);
    m.part(j, [0, 16, -18], [3, 2, 1], ROSE);
    for x in [-5, 5] {
        let base = [x, 22, -8];
        let ear = m.vertices.len();
        m.part(j, [x, 28, -8], [4, 13, 3], if x < 0 { patch } else { fur });
        m.part(
            j,
            [x, 28, -10],
            [2, 9, 1],
            if m.skin == 7 { WINE } else { 0xc48c75 },
        );
        m.tilt(ear, base, if x < 0 { [12, 0, 8] } else { [23, 0, -11] });
    }
    if matches!(m.skin, 3 | 6) {
        m.part(j, [-4, 20, -15], [7, 6, 2], patch);
    }
    m.eyes(j, [5, 18, -16], if m.skin == 7 { RED } else { SHELL });
}

pub(super) fn panda(m: &mut Model) {
    let fur = 0xf0f0eb;
    let ink = if m.skin == 4 { EARTH } else { 0x211f29 };
    let h = if m.small { 10 } else { 13 };
    let j = head([0, 21, -9]);
    m.paws([7, h, 10], 8, ink, ink);
    m.part(BODY, [0, h + 5, 1], [21, 15, 28], fur);
    m.part(BODY, [0, h + 5, -9], [22, 16, 10], ink);
    m.part(BODY, [0, h + 5, 16], [5, 5, 5], fur);
    let width = 20;
    m.part(j, [0, 21, -15], [width, 17, 11], fur);
    m.pair(j, [7, 30, -14], [5, 5, 5], ink);
    m.pair(j, [6, 22, -21], [7, 8, 1], ink);
    m.part(j, [0, 18, -22], [9, 7, 4], shade(fur, -18));
    m.part(j, [0, 20, -24], [5, 3, 1], COAL);
    let eye = if m.skin == 1 { 21 } else { 23 };
    m.eyes(j, [6, eye, -22], SHELL);
    match m.skin {
        1 => m.pair(j, [6, 22, -23], [5, 2, 1], ink),
        2 => m.pair(j, [4, 26, -22], [5, 2, 1], COAL),
        3 => m.part(j, [1, 16, -24], [4, 3, 1], ROSE),
        5 => m.part(j, [1, 18, -25], [2, 3, 1], REED),
        6 => m.pair(j, [4, 24, -23], [5, 2, 2], WINE),
        _ => {}
    }
}

// The center is gripped just under the nose. Use the same joint as
// the snout so the ends turn and pitch with the head.
fn muzzle(m: &mut Model, joint: Joint, y: i16, find: u8) {
    let mut part = |x, dy: i16, z: i16, size, dye| m.part(joint, [x, y + dy, -26 + z], size, dye);
    match find {
        1 => {
            part(0, -2, 0, [5, 5, 3], 0x137963);
            part(0, -2, -1, [3, 4, 2], 0x34d491);
            part(-1, -1, -2, [2, 1, 1], 0xacf5c4);
        }
        2 => {
            part(0, -2, 0, [5, 4, 4], 0xead0ab);
            part(0, 0, 0, [3, 2, 3], 0xf9eeda);
        }
        3 => {
            part(0, -1, 0, [2, 4, 2], 0x755140);
            part(1, -3, 0, [5, 3, 3], 0xc49574);
            part(3, -3, 0, [2, 2, 3], 0xf5cead);
        }
        4 => {
            part(0, -2, 0, [7, 4, 2], 0x995e42);
            part(0, -2, -1, [4, 5, 1], 0xd99862);
        }
        5 => {
            part(0, 0, 0, [14, 1, 1], 0xbe8828);
            for i in 1..=3 {
                part(2 * i, 0, 0, [1, 2 + i % 2, 2], 0xf4c84a);
            }
        }
        6 => {
            part(0, -2, 0, [8, 4, 2], 0x773a25);
            part(0, -4, 0, [6, 2, 2], 0xa14e2c);
            part(0, -1, -1, [7, 1, 1], 0xc5834d);
        }
        7 => {
            part(0, 0, 0, [12, 1, 1], 0x988675);
            part(-2, 1, 0, [7, 2, 2], 0xe7e2d7);
            part(-4, 2, 0, [4, 2, 1], 0xfcfaf2);
            part(-2, -1, 0, [5, 1, 1], 0xc6cdde);
        }
        _ => {}
    }
}
