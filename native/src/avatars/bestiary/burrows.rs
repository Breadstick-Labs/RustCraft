//! Brush tails, masks, layered carapaces and long ears.
use super::*;

pub(super) fn stalk(m: &mut Model, find: u8) {
    let fox = m.kind == Fox;
    let wild = m.kind == Ocelot;
    let fur = match m.kind {
        Fox if m.skin == 1 => 0xe6edf6,
        Fox => 0xd26c34,
        Ocelot => 0xd7a859,
        _ => [
            0xaa866a, 0x292632, 0x8e969e, 0xe6cfb5, 0x99958d, 0xf2c989, 0xc8a68f, 0xd27642,
            0xe6cfaa, 0x363843, 0xf5efea,
        ][m.skin],
    };
    let mask = if fox || wild || matches!(m.skin, 0 | 3 | 4 | 7 | 9) {
        SHELL
    } else {
        shade(fur, -17)
    };
    let stripes = if m.skin == 3 { COPPER } else { shade(fur, -62) };
    let height = if m.small { 10 } else { 13 };
    let y = if m.small || wild {
        23
    } else if m.seated {
        22
    } else {
        19
    };
    let j = head([0, y - 3, -9]);
    let width = if m.small || fox { 18 } else { 14 };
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
        m.paws([5, height, 8], 4, fur, if fox { EARTH } else { mask });
        m.part(BODY, [0, height + 3, 0], [13, 10, 23], fur);
        m.part(BODY, [0, height - 1, 0], [11, 4, 19], mask);
    }
    if wild || !fox && matches!(m.skin, 0 | 3 | 4 | 7) {
        for z in [-6, 0, 6] {
            let height = if m.seated && z >= 0 {
                if z == 0 { 7 } else { 4 }
            } else {
                height
            };
            m.pair(BODY, [6, height + 5, z], [2, 5, 3], stripes);
            m.part(BODY, [0, height + 8, z], [10, 1, 3], stripes);
            if wild {
                m.pair(BODY, [7, height + 1, z + 3], [1, 2, 2], EARTH);
            }
        }
    }
    m.part(j, [0, y, -13], [width, 11, 10], fur);
    m.part(j, [0, y - 3, -18], [width - 2, 5, 2], mask);
    m.part(j, [0, y - 2, -20], [6, 4, 5], mask);
    m.part(j, [0, y, -22], [4, 2, 2], if fox { COAL } else { ROSE });
    if fox && !m.small && find != 0 {
        muzzle(m, j, y - 4, find);
    }
    let ears = if fox { j } else { Joint(106, j.1) };
    let eyes = if fox { j } else { Joint(105, j.1) };
    m.pair(ears, [width / 2 - 2, y + 7, -13], [5, 6, 4], stripes);
    m.pair(ears, [width / 2 - 2, y + 6, -15], [3, 3, 1], ROSE);
    m.eyes(
        eyes,
        [width / 2 - 3, y + 1, -18],
        if fox {
            SHELL
        } else if matches!(m.skin, 2 | 6 | 8) {
            CYAN
        } else {
            HONEY
        },
    );
    if m.ornate {
        m.pair(j, [width / 2, y - 2, -19], [5, 1, 1], SHELL);
        m.pair(j, [width / 2 - 1, y - 4, -19], [4, 1, 1], shade(mask, -26));
        m.part(j, [1, y + 4, -18], [3, 3, 1], stripes);
    }
    if m.kind == Cat && m.bonded {
        m.part(BODY, [0, height + 4, -9], [15, 11, 3], m.collar);
        m.part(BODY, [0, height - 2, -10], [3, 3, 2], HONEY);
    }
    if m.seated {
        // Curl along the floor, clear of the rear paws.
        m.part(BODY, [0, 3, 13], [4, 4, 8], fur);
        m.part(BODY, [6, 2, 16], [11, 4, 4], stripes);
        m.part(BODY, [12, 2, 11], [4, 4, 11], fur);
        m.part(BODY, [12, 2, 4], [4, 4, 4], mask);
        return;
    }
    let t = tail([0, height + 4, 10]);
    if fox {
        m.part(t, [0, height + 4, 18], [10, 10, 16], fur);
        m.part(t, [0, height + 6, 27], [8, 8, 6], mask);
        m.part(t, [0, height + 8, 31], [5, 5, 3], mask);
    } else {
        m.part(t, [0, height + 5, 15], [4, 4, 10], fur);
        let tip = Joint(100, t.1);
        m.part(tip, [0, height + 10, 19], [4, 12, 4], stripes);
        m.part(tip, [0, height + 15, 17], [4, 4, 6], mask);
    }
}

pub(super) fn dig(m: &mut Model) {
    if m.kind == Endermite {
        for (i, z) in [-10, -4, 2, 8, 14].into_iter().enumerate() {
            let w = [16, 20, 18, 14, 9][i];
            let j = if i == 0 {
                head([0, 11, -7])
            } else {
                tail([0, 12, z - 3])
            };
            m.part(
                j,
                [0, 12, z],
                [w, w, 7],
                shade(0x493760, if i % 2 == 0 { -14 } else { 6 }),
            );
            m.pair(j, [w / 2, 4, z], [4, 8, 3], NAVY);
            m.pair(j, [w / 2 - 2, 11 + w / 2, z], [3, 4, 4], 0x925bab);
            if i == 0 {
                m.pair(j, [4, 13, -14], [5, 3, 1], 0xf384fa);
            }
        }
        return;
    }
    if m.kind == Armadillo {
        m.paws([6, 8, 8], 5, 0xb5715a, EARTH);
        m.part(BODY, [0, 15, 0], [20, 20, 22], 0x80493e);
        // High dome, overlapping scutes and a darker scalloped lip.
        for (i, z) in [-9, -5, -1, 3, 7, 10].into_iter().enumerate() {
            let h = [16, 19, 21, 21, 19, 16][i];
            let shell = [0xaf644c, 0xc37b55, 0xb9674d, 0xcd8056, 0xb6684b, 0x9a5548][i];
            m.part(BODY, [0, h, z], [21, 18, 4], shell);
            m.pair(BODY, [10, h - 4, z], [3, 11, 4], shade(shell, -14));
            m.pair(BODY, [11, h - 8, z], [2, 3, 4], shade(shell, -37));
            m.part(BODY, [0, h + 9, z], [14, 1, 4], shade(shell, 14));
            if m.ornate {
                m.pair(BODY, [8, h + 8, z - 1], [3, 2, 1], shade(shell, 36));
            }
        }
        let j = head([0, 13, -10]);
        let width = if m.small { 15 } else { 13 };
        m.part(j, [0, 12, -15], [width, 11, 10], 0xce8162);
        m.part(j, [0, 9, -21], [7, 5, 6], 0xdf9a72);
        m.part(j, [0, 10, -24], [5, 3, 1], EARTH);
        m.pair(j, [5, 19, -14], [4, 7, 3], WINE);
        m.pair(j, [5, 20, -16], [2, 4, 1], 0xf29b85);
        m.eyes(j, [5, 14, -20], SHELL);
        let t = tail([0, 11, 10]);
        m.part(t, [0, 9, 14], [5, 4, 8], 0x995045);
        m.part(t, [0, 8, 19], [3, 3, 4], 0x743d39);
        return;
    }
    let fur = [
        0xa17b56, SHELL, 0x342937, SHELL, 0xeeb955, 0xa09789, SHELL, SHELL,
    ][m.skin];
    let patch = match m.skin {
        3 => 0x9a7154,
        6 => COAL,
        _ => shade(fur, -17),
    };
    let j = head([0, 16, -6]);
    m.part(BODY, [0, 11, 1], [15, 14, 19], fur);
    m.part(BODY, [0, 15, 12], [7, 7, 6], SHELL);
    for x in [-5, 5] {
        let rear = leg([x, 12, 7]);
        m.part(rear, [x, 8, 7], [8, 14, 10], patch);
        m.part(rear, [x, 2, 4], [7, 4, 13], fur);
        m.part(leg([x, 9, -6]), [x, 5, -6], [4, 10, 5], fur);
    }
    let size = if m.small { 19 } else { 15 };
    m.part(j, [0, 17, -10], [size, 12, 11], fur);
    m.part(j, [0, 15, -16], [7, 5, 3], SHELL);
    m.part(j, [0, 16, -18], [3, 2, 1], ROSE);
    for x in [-5, 5] {
        m.part(j, [x, 26, -8], [5, 12, 4], if x < 0 { patch } else { fur });
        m.part(
            j,
            [x, 27, -10],
            [3, 8, 1],
            if m.skin == 7 { WINE } else { ROSE },
        );
    }
    if matches!(m.skin, 3 | 6) {
        m.part(j, [-4, 20, -15], [7, 6, 2], patch);
    }
    m.eyes(j, [5, 18, -16], if m.skin == 7 { RED } else { SHELL });
}

pub(super) fn panda(m: &mut Model) {
    let fur = 0xf3e9d8;
    let ink = if m.skin == 4 { EARTH } else { COAL };
    let h = if m.small { 10 } else { 13 };
    let j = head([0, 21, -9]);
    m.paws([7, h, 10], 8, ink, ink);
    m.part(BODY, [0, h + 5, 1], [21, 15, 28], fur);
    m.part(BODY, [0, h + 5, -8], [22, 16, 7], ink);
    m.part(BODY, [0, h + 5, 16], [5, 5, 5], fur);
    let width = 22;
    m.part(j, [0, 22, -15], [width, 15, 13], fur);
    m.pair(j, [8, 30, -14], [6, 5, 5], ink);
    m.pair(j, [6, 23, -22], [7, 7, 2], ink);
    m.part(j, [0, 19, -23], [10, 6, 6], shade(fur, -18));
    m.part(j, [0, 21, -26], [5, 3, 1], COAL);
    let eye = if m.skin == 1 { 22 } else { 24 };
    m.eyes(j, [6, eye, -23], SHELL);
    match m.skin {
        1 => m.pair(j, [6, 23, -25], [5, 2, 1], ink),
        2 => m.pair(j, [4, 27, -23], [5, 2, 1], COAL),
        3 => m.part(j, [1, 17, -26], [4, 3, 1], ROSE),
        5 => m.part(j, [1, 19, -27], [2, 3, 1], REED),
        6 => m.pair(j, [4, 25, -25], [5, 2, 1], WINE),
        _ => {}
    }
    if m.ornate {
        m.pair(j, [9, 31, -17], [3, 2, 1], shade(ink, 43));
        m.pair(BODY, [10, h + 6, 5], [2, 4, 5], shade(fur, -23));
    }
}

// The center is gripped just under the nose. Use the same joint as
// the snout so the ends turn and pitch with the head.
fn muzzle(m: &mut Model, joint: Joint, y: i16, find: u8) {
    let mut part = |x, dy: i16, z: i16, size, dye| m.part(joint, [x, y + dy, -22 + z], size, dye);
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
