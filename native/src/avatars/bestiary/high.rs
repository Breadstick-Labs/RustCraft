//! Distinct hinges for the forewing, body and steering tail.
use super::*;

pub(super) fn wisp(m: &mut Model) {
    let dark = m.kind == Vex;
    let coat = if dark { 0x8293ab } else { 0x4abed4 };
    let glint = if dark { 0xebd4ff } else { 0x9afff7 };
    let j = head([0, 17, 0]);
    m.part(j, [0, 22, 0], [21, 17, 18], coat);
    m.part(j, [0, 22, -9], [18, 9, 2], shade(coat, -38));
    m.pair(j, [5, 22, -10], [5, 6, 2], SHELL);
    m.pair(j, [5, 21, -11], [3, 4, 1], if dark { WINE } else { CYAN });
    m.part(BODY, [0, 10, 0], [11, 11, 10], shade(coat, -22));
    m.part(BODY, [0, 9, -5], [6, 4, 2], glint);
    for s in [-1, 1] {
        let w = wing([5 * s, 13, 4]);
        m.part(w, [12 * s, 15, 8], [14, 8, 4], shade(coat, 15));
        m.part(w, [18 * s, 18, 10], [9, 7, 4], glint);
        m.part(w, [12 * s, 10, 9], [9, 4, 3], coat);
        let a = arm([6 * s, 14, 0]);
        m.part(a, [7 * s, 11, -2], [4, 8, 5], coat);
        m.part(a, [7 * s, 8, -5], [4, 4, 6], glint);
        m.part(
            leg([3 * s, 6, 0]),
            [3 * s, 4, 2],
            [4, 6, 5],
            shade(coat, -11),
        );
    }
    if dark {
        let blade = arm([6, 14, 0]);
        m.part(blade, [7, 9, -8], [2, 7, 3], EARTH);
        m.part(blade, [7, 12, -9], [8, 2, 3], NAVY);
        m.part(blade, [8, 19, -10], [4, 12, 2], IRON);
        m.part(blade, [8, 26, -10], [2, 2, 2], SHELL);
        m.pair(j, [4, 25, -11], [8, 2, 1], NAVY);
    } else {
        m.pair(j, [9, 28, 3], [4, 8, 4], glint);
        m.part(tail([0, 6, 3]), [0, 6, 8], [6, 4, 10], coat);
    }
    if m.ornate {
        m.part(j, [0, 28, -9], [5, 2, 1], glint);
        m.pair(j, [9, 18, -10], [2, 2, 2], glint);
    }
}

pub(super) fn soar(m: &mut Model) {
    let bird = m.kind == Parrot;
    let night = m.kind == Phantom;
    let coat = match m.kind {
        Bat => 0x664640,
        Phantom => 0x304373,
        _ => [0xd4443e, 0x397bce, 0x56a347, 0x3abbc4, 0xa9a8a9][m.skin],
    };
    let feathers = if bird {
        [HONEY, CYAN, 0x92d445, 0xf4ea7e, 0xdacec8][m.skin]
    } else if night {
        0x7a82a6
    } else {
        0xbf8061
    };
    let y = if night {
        12
    } else if m.seated {
        18
    } else {
        21
    };
    let z = if night { -16 } else { -5 };
    let j = head([0, y - 3, z + 3]);
    m.part(j, [0, y, z], [15, 12, 13], coat);
    m.part(
        BODY,
        [0, y - 6, 3],
        [13, if night { 12 } else { 15 }, if night { 30 } else { 15 }],
        coat,
    );
    m.part(BODY, [0, y - 9, 1], [11, 10, 13], shade(coat, 25));
    if night {
        m.part(j, [0, y - 3, z - 6], [12, 4, 4], NAVY);
        m.pair(j, [4, y, z - 7], [4, 3, 1], 0x99fb49);
        m.pair(j, [5, y - 4, z - 8], [2, 3, 1], SHELL);
        for f in [0, 5, 10] {
            m.part(BODY, [0, y + 2, f], [3, 6, 4], feathers);
        }
    } else if bird {
        m.pair(j, [5, y, z - 6], [6, 7, 2], SHELL);
        m.pair(j, [5, y + 1, z - 7], [3, 3, 1], COAL);
        m.part(j, [0, y, z - 8], [6, 4, 5], COAL);
        m.part(j, [0, y - 3, z - 9], [4, 4, 3], HONEY);
        m.part(j, [0, y + 7, z + 1], [6, 6, 5], feathers);
        m.part(j, [0, y + 10, z + 4], [4, 4, 4], coat);
    } else {
        m.pair(j, [7, y + 6, z + 2], [7, 10, 5], shade(coat, -27));
        m.pair(j, [7, y + 6, z - 1], [4, 6, 1], ROSE);
        m.eyes(j, [4, y, z - 7], SHELL);
        m.part(j, [0, y - 2, z - 7], [4, 3, 3], EARTH);
    }
    for s in [-1, 1] {
        let w = wing([6 * s, y - 4, 1]);
        if m.seated {
            m.part(BODY, [8 * s, 11, 4], [5, 12, 12], shade(coat, -19));
            m.part(BODY, [9 * s, 8, 7], [4, 7, 10], feathers);
            m.part(BODY, [8 * s, 6, 12], [4, 4, 7], 0x34588b);
        } else if bird {
            m.part(w, [10 * s, 14, 3], [7, 12, 11], shade(coat, -19));
            m.part(w, [11 * s, 12, 7], [7, 8, 10], feathers);
            m.part(w, [10 * s, 11, 13], [6, 6, 7], 0x34588b);
        } else if !night {
            // Two panels, with the wrist nine units out from the shoulder.
            // A dark spar, warm membrane and scalloped trailing edge stay
            // together when the outer panel folds under the ear.
            let fan = Joint(108 + u8::from(s > 0), w.1);
            for (part, x, span, depth) in [(w, 10, 10, 15), (fan, 19, 9, 12), (fan, 26, 6, 8)] {
                m.part(part, [s * x, y - 4, 2], [span, 2, depth], coat);
                m.part(
                    part,
                    [s * x, y - 3, 2 - depth / 2],
                    [span, 2, 2],
                    shade(coat, -22),
                );
                m.part(part, [s * x, y - 3, 3], [span - 2, 1, depth - 4], feathers);
                m.part(
                    part,
                    [s * (x + span / 2 - 1), y - 4, 2 + depth / 2],
                    [2, 2, 5],
                    shade(coat, -18),
                );
            }
        } else {
            let span = 16;
            for i in 0..3 {
                let x = s * (6 + span / 2 + i * span);
                let f = 2 + i * i;
                m.part(w, [x, y - 2 + i * 2, f], [span, 4, 17 - 3 * i], coat);
                m.part(w, [x, y - 1 + i * 2, f - 8 + i], [span, 3, 3], feathers);
                m.part(
                    w,
                    [x, y - 2 + i * 2, f + 9 - i],
                    [span - 3, 3, 5],
                    shade(coat, -12),
                );
            }
        }
        if !night {
            let foot = if m.seated { BODY } else { leg([s * 4, 10, 3]) };
            m.part(foot, [s * 4, 6, 3], [4, 8, 4], shade(coat, -18));
            m.part(
                foot,
                [s * 4, 2, 1],
                [4, 4, 7],
                if bird { EARTH } else { COAL },
            );
        }
    }
    if m.seated {
        m.part(BODY, [0, 7, 12], [9, 6, 11], shade(coat, -18));
        m.pair(BODY, [3, 3, 19], [5, 4, 11], feathers);
        return;
    }
    let t = tail([0, y - 7, 9]);
    m.part(t, [0, y - 7, 15], [8, 5, 14], shade(coat, -18));
    if bird || night {
        m.pair(t, [3, y - 8, 24], [5, 3, 10], feathers);
    }
    if m.ornate {
        m.pair(j, [6, y + 4, z - 7], [3, 2, 1], shade(coat, 35));
    }
}

pub(super) fn storm(m: &mut Model) {
    m.part(BODY, [0, 15, 0], [8, 20, 8], NAVY);
    // The two side shots start 1.3 blocks away from the centerline at
    // y + 2.2. Keep the ridge, cranium and yaw pivot on that same span.
    m.part(BODY, [0, 20, 0], [70, 5, 8], 0x383343);
    for side in [-1, 1] {
        m.part(BODY, [side * 19, 20, 0], [5, 6, 10], 0x514d5e);
    }
    for i in 0..4 {
        m.part(BODY, [0, 18 - i * 4, 0], [28 - i * 4, 2, 11], 0x454051);
        m.pair(BODY, [12 - i * 2, 18 - i * 4, -6], [4, 3, 4], COAL);
    }
    let t = tail([0, 7, 1]);
    for i in 0..3 {
        m.part(t, [0, 6 - i * 2, 3 + i * 5], [7 - i, 4, 7], 0x453a4b);
    }
    for s in [-1i16, 0, 1] {
        let x = s * 35;
        let y = if s == 0 { 27 } else { 20 };
        let j = if s == 0 {
            head([0, 23, 0])
        } else {
            Joint(106, [x, 20, 0])
        };
        m.part(j, [x, y, 0], [20, 11, 17], 0x282531);
        m.part(j, [x, y - 3, -8], [13, 4, 5], 0x483d52);
        for f in [-4, 4] {
            m.part(j, [x + f, y + 1, -9], [6, 2, 2], 0xe3fffd);
        }
        m.part(j, [x, y - 3, -11], [9, 1, 1], CYAN);
        if m.ornate {
            m.part(j, [x - 5, y + 4, -9], [7, 1, 1], 0x615376);
        }
    }
}

#[test]
fn side_heads_straddle_their_own_launch_positions() {
    for ornate in [true, false] {
        let mut vertices = Vec::new();
        draw(
            &mut vertices,
            [0.; 3],
            Wither,
            0,
            false,
            ornate,
            crate::item_art::DYES[14],
        );
        let mut count = [0; 2];
        for v in &vertices {
            if v.tile & 255 != 106 {
                continue;
            }
            let bytes = v.tile.to_le_bytes();
            let x = f32::from(bytes[1] as i8) / 32.;
            let y = f32::from(bytes[2]) / 16.;
            assert!((x.abs() - 1.3).abs() <= 1. / 32. && (y - 2.2).abs() <= 1. / 32.);
            assert!((v.pos[0] - x).abs() < 0.42);
            count[usize::from(x > 0.)] += 1;
        }
        assert!(count[0] > 0 && count[0] == count[1]);
    }
}
