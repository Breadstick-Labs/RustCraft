//! Distinct hinges for the forewing, body and steering tail.
use super::*;

pub(super) fn wisp(m: &mut Model) {
    let dark = m.kind == Vex;
    let coat = if dark { 0x8293ab } else { 0x4abed4 };
    let glint = if dark { 0xebd4ff } else { 0x9afff7 };
    let j = head([0, 17, 0]);
    let width = if dark { 17 } else { 20 };
    m.part(j, [0, 22, 0], [width, 15, width - 1], coat);
    m.part(BODY, [0, 11, 0], [10, 10, 9], shade(coat, -22));
    m.part(BODY, [0, 9, -4], [4, 4, 2], glint);
    for s in [-1, 1] {
        // The main vein reaches behind the shoulder. Two independent
        // lobes leave air between the wing tips even when furled.
        let w = wing([5 * s, 13, 4]);
        let first = m.vertices.len();
        m.part(w, [9 * s, 14, 8], [10, 2, 8], shade(coat, 15));
        m.part(w, [19 * s, 16, 13], [17, 1, 11], glint);
        m.part(w, [15 * s, 10, 14], [13, 1, 9], coat);
        m.tilt(first, w.1, [-30, -16 * s, 12 * s]);
        for v in &mut m.vertices[first + 36..] {
            v.translucent = true;
        }
        let a = arm([6 * s, 14, 0]);
        m.part(a, [7 * s, 11, -2], [3, 8, 4], coat);
        m.part(a, [7 * s, 8, -5], [3, 3, 5], shade(coat, 14));
        if !dark {
            m.part(
                leg([3 * s, 6, 0]),
                [3 * s, 4, 1],
                [4, 6, 5],
                shade(coat, -11),
            );
        }
    }
    if dark {
        let blade = blade([6, 14, 0]);
        m.part(blade, [7, 9, -8], [2, 7, 3], EARTH);
        m.part(blade, [7, 12, -9], [8, 2, 3], NAVY);
        m.part(blade, [8, 19, -10], [4, 12, 2], IRON);
        m.part(blade, [8, 26, -10], [2, 2, 2], SHELL);
        let train = tail([0, 7, 2]);
        m.part(train, [0, 5, 2], [7, 5, 7], coat);
        m.part(train, [0, 2, 5], [4, 3, 6], coat);
        m.part(train, [0, 1, 9], [2, 2, 5], glint);
    } else {
        m.part(tail([0, 6, 3]), [0, 6, 8], [4, 2, 9], coat);
    }
}

pub(super) fn soar(m: &mut Model) {
    let night = m.kind == Phantom;
    let (coat, feathers, y) = if night {
        (0x304373, 0x7a82a6, 12)
    } else {
        (0x664640, 0xbf8061, 21)
    };
    let z = if night { -16 } else { -5 };
    let j = head([0, y - 3, z + 3]);
    let chin = if night { y - 3 } else { y };
    m.part(j, [0, chin, z], [15, 12, 13], coat);
    m.part(
        BODY,
        [0, y - 6, 3],
        [13, if night { 12 } else { 15 }, if night { 30 } else { 15 }],
        coat,
    );
    m.part(BODY, [0, y - 9, 1], [11, 10, 13], shade(coat, 25));
    if night {
        m.part(j, [0, chin - 3, z - 6], [13, 5, 6], NAVY);
        m.pair(j, [4, chin, z - 7], [4, 3, 1], 0x99fb49);
        m.pair(j, [5, chin - 4, z - 9], [2, 3, 1], SHELL);
        for f in [0, 5, 10] {
            m.part(BODY, [0, y + 2, f], [3, 6, 4], feathers);
        }
    } else {
        for side in [-1, 1] {
            let ear = m.vertices.len();
            m.part(j, [6 * side, y + 6, z + 2], [7, 9, 4], shade(coat, -27));
            m.part(j, [6 * side, y + 6, z], [4, 6, 1], ROSE);
            m.tilt(ear, [5 * side, y + 3, z + 1], [0, 0, -side * 13]);
        }
        m.part(j, [0, y - 2, z - 7], [4, 3, 3], EARTH);
    }
    for s in [-1, 1] {
        let w = wing([6 * s, y - 4, 1]);
        if !night {
            // Two panels, with the wrist nine units out from the shoulder.
            // A dark spar, warm membrane and scalloped trailing edge stay
            // together when the outer panel folds under the ear.
            let fan = Joint(108 + u8::from(s > 0), w.1);
            for (part, x, span, depth) in [(w, 10, 10, 18), (fan, 20, 10, 16), (fan, 29, 8, 11)] {
                m.part(part, [s * x, y - 4, depth / 2 - 6], [span, 1, depth], coat);
                m.part(part, [s * x, y - 3, -6], [span, 2, 2], shade(coat, -22));
                m.part(
                    part,
                    [s * (x + span / 2 - 1), y - 4, depth / 2 - 5],
                    [1, 2, depth + 2],
                    feathers,
                );
            }
        } else {
            let span = 16;
            for i in 0..3 {
                let x = s * (6 + span / 2 + i * span);
                let f = 1 + 2 * i * i;
                let chord = 27 - 7 * i;
                m.part(w, [x, y - 2 + i * 2, f], [span, 3, chord], coat);
                m.part(w, [x, y - 1 + i * 2, f - chord / 2], [span, 3, 2], feathers);
                m.part(
                    w,
                    [x, y - 2 + i * 2, f + chord / 2],
                    [span - 3, 2, 5],
                    shade(coat, -12),
                );
            }
        }
        if !night {
            let foot = leg([s * 4, 10, 3]);
            m.part(foot, [s * 4, 6, 3], [3, 8, 3], shade(coat, -18));
            m.part(foot, [s * 4, 2, 2], [3, 3, 4], COAL);
        }
    }
    let t = tail([0, y - 7, 9]);
    m.part(t, [0, y - 7, 15], [8, 5, 14], shade(coat, -18));
    if night {
        m.pair(t, [3, y - 8, 24], [5, 3, 10], feathers);
    }
}

pub(super) fn storm(m: &mut Model) {
    m.part(BODY, [0, 15, 0], [8, 20, 8], NAVY);
    // The two side shots start 1.3 blocks away from the centerline at
    // y + 2.2. Keep the ridge, cranium and yaw pivot on that same span.
    for side in [-1, 1] {
        let first = m.vertices.len();
        m.part(BODY, [side * 17, 21, 0], [36, 3, 6], 0x383343);
        m.part(BODY, [side * 19, 21, 0], [4, 4, 8], 0x514d5e);
        m.tilt(first, [0, 21, 0], [0, 0, -12 * side]);
    }
    for i in 0..4 {
        m.part(BODY, [0, 18 - i * 4, 0], [28 - i * 4, 2, 11], 0x454051);
        m.pair(BODY, [12 - i * 2, 18 - i * 4, -6], [4, 3, 4], COAL);
    }
    let t = tail([0, 7, 1]);
    for (y, z, w, pitch) in [
        (6, 2, 7, -24),
        (4, 7, 6, -39),
        (2, 13, 4, -62),
        (1, 20, 3, -83),
    ] {
        let first = m.vertices.len();
        m.part(t, [0, y, z], [w, 4, w], 0x453a4b);
        m.tilt(first, [0, y, z], [pitch, 0, 0]);
    }
    for s in [-1i16, 0, 1] {
        let x = s * 35;
        let y = if s == 0 { 27 } else { 18 };
        let j = if s == 0 {
            head([0, 23, 0])
        } else {
            Joint(106, [x, 20, 0])
        };
        let first = m.vertices.len();
        let width = if s == 0 { 26 } else { 18 };
        m.part(j, [x, y, 0], [width, 10, width - 1], 0x282531);
        let z = -width / 2;
        m.part(j, [x, y - 3, z], [width - 7, 3, 4], 0x483d52);
        for f in [-1, 1] {
            m.part(j, [x + f * width / 4, y + 1, z], [6, 2, 2], 0xe3fffd);
        }
        m.part(j, [x, y - 3, z - 2], [width - 11, 1, 1], 0xb3b2ac);
        m.tilt(first, [x, y, 0], [0, -s * 10, 0]);
    }
}

#[test]
fn side_heads_straddle_their_own_launch_positions() {
    {
        let mut vertices = Vec::new();
        draw(
            &mut vertices,
            [0.; 3],
            Wither,
            0,
            false,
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
