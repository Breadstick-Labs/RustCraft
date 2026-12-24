//! Original doors, rails and cutout panels. Keep their open pixels
//! transparent in the atlas so the same openings survive every view.
type Rgb = [u8; 3];

const HONEY: Rgb = [197, 147, 91];
const TIMBER: Rgb = [163, 111, 65];
const RECESS: Rgb = [126, 84, 52];
const DARK: Rgb = [96, 62, 42];
const BRASS: Rgb = [224, 170, 86];
const STEEL: Rgb = [92, 107, 119];
const PIN: Rgb = [245, 184, 73];

// Set each warm pin into a joint so the open cells stay clear when
// viewed against grass. A lighter inner edge survives small slot sizes.
pub(super) fn spawner(x: u32, y: u32) -> Option<Rgb> {
    let (a, b) = (x.min(15 - x), y.min(15 - y));
    let scale = ((x * 7 + y * 11 + x * y) % 5) as u8 * 3;
    let blue = |v: u8| Some([v + scale, v + 11 + scale, v + 23 + scale]);
    match (a, b) {
        (5, 5) => Some(PIN),
        (1, 1) => Some([130, 80, 49]),
        (1, 2) | (2, 1) => Some([78, 55, 50]),
        (0, _) | (_, 0) => blue(18),
        (1, _) | (_, 1) if x == 1 || y == 1 => blue(62),
        (1, _) | (_, 1) => blue(34),
        (5, _) if b < 4 => blue(28),
        (5, _) | (_, 5) => blue(44),
        _ => None,
    }
}

// Shared four-light opening. The three outer texels wrap onto the
// exposed ends of an open hatch and must remain completely solid.
fn opening(a: u32, b: u32) -> bool {
    (3..=6).contains(&a) && (3..=6).contains(&b)
}

pub(super) fn door(wood: bool, face: u32, x: u32, y: u32) -> Option<Rgb> {
    let (edge, trim, base, light) = if wood {
        (DARK, RECESS, TIMBER, HONEY)
    } else {
        (
            [69, 80, 88],
            [104, 117, 125],
            [149, 161, 166],
            [192, 202, 203],
        )
    };
    let a = x.min(15 - x);
    let b = y.min(15 - y);
    if face == 2 {
        // A three-texel end cap runs along either axis after rotation.
        return Some(if a.min(b) == 0 { trim } else { base });
    }
    let upper = face == 1;
    if upper && opening(a, b) {
        return None;
    }
    // Continue the two stiles through the waist. The halves share one
    // broad rail, with the outer edge only at the head and sill.
    let end = if upper { y } else { 15 - y };
    Some(match (x, y) {
        (2, 2 | 13) => [148, 154, 149],
        (1 | 3, 2 | 13) => [70, 80, 85],
        (1, 3 | 14) => edge,
        (11, 2) if !upper => [245, 207, 124],
        (11..=12, 2..=3) if !upper => BRASS,
        (11..=13, 2..=4) if !upper => edge,
        _ if a == 0 || end == 0 => edge,
        _ if x == 1 || (upper && end == 1) => light,
        _ if x == 14 || b < 2 => base,
        _ if a == 2 || b == 2 => trim,
        // Crossing bars in the window pick up light on the same edges.
        _ if upper && (x == 7 || y == 7) => light,
        _ if upper => base,
        _ if x == 3 || y == 3 => light,
        _ if x == 12 || y == 12 => trim,
        // The bottom is a pair of vertical boards or one rolled plate.
        (7, _) if wood => RECESS,
        (8, _) if wood => [186, 134, 76],
        (5, 4..=8) | (10, 8..=11) if wood => [149, 99, 58],
        (6, 9..=11) | (9, 5..=7) if wood => [178, 126, 71],
        (4 | 11, 4 | 11) if !wood => trim,
        (4..=10, 5) if !wood => [163, 175, 179],
        _ => base,
    })
}

pub(super) fn ladder(face: u32, x: u32, y: u32) -> Option<Rgb> {
    if face != 0 {
        return Some(if face == 1 { HONEY } else { RECESS });
    }
    let a = x.min(15 - x);
    Some(match (a, y % 4) {
        (1, 1) => BRASS,
        (1, 2) => RECESS,
        (0, _) => DARK,
        (1, _) => [184, 134, 78],
        (2, _) => TIMBER,
        (_, 1) => [213, 162, 96],
        (_, 2) => [157, 105, 60],
        _ => return None,
    })
}

pub(super) fn hatch(x: u32, y: u32) -> Option<Rgb> {
    let a = x.min(15 - x);
    let b = y.min(15 - y);
    if opening(a, b) {
        return None;
    }
    Some(match (x, y) {
        (2 | 13, 1) => BRASS,
        (1..=3 | 12..=14, 1) => STEEL,
        (1..=3 | 12..=14, 2) => [70, 80, 85],
        (6..=9, 13) => DARK,
        (6 | 9, 14) => [183, 130, 68],
        (7 | 8, 14) => BRASS,
        _ if a == 0 || b == 0 => DARK,
        _ if a == 2 || b == 2 => RECESS,
        _ if x == 1 || y == 1 || x == 7 || y == 7 => HONEY,
        _ => TIMBER,
    })
}

pub(super) fn bars(face: u32, x: u32, y: u32) -> Option<Rgb> {
    if face == 1 {
        return Some([166, 178, 183]);
    }
    // The solid two-texel end material also appears on the central
    // post. Carry both rails across that join in connected runs.
    let post = matches!(x.min(15 - x), 0 | 3 | 4 | 7);
    Some(match y {
        0 | 7 if post => [186, 194, 194],
        0 | 7 => [150, 164, 171],
        8 | 15 => [103, 118, 128],
        1 | 14 => [70, 82, 92],
        _ if face == 2 => STEEL,
        _ if matches!(x, 0 | 3 | 7 | 11) => [156, 169, 175],
        _ if post => STEEL,
        _ => return None,
    })
}

pub(super) fn pane(face: u32, x: u32, y: u32) -> Option<Rgb> {
    // Use the glass block's blue-green edges with shorter glints at
    // either end of the connected sheet.
    let light = [187, 227, 233];
    let shade = [143, 196, 210];
    match (face, x, y) {
        (1, _, _) => Some(light),
        (2, _, _) => Some(shade),
        (_, 0 | 15, 0 | 15) => Some([125, 180, 195]),
        (_, 0, _) | (_, _, 0) => Some(light),
        (_, 15, _) | (_, _, 15) => Some(shade),
        _ if (x + y == 7 || x + y == 20) && (3..=12).contains(&x) && (2..=12).contains(&y) => {
            Some([214, 241, 243])
        }
        _ if x + y == 23 && (10..=12).contains(&x) => Some([173, 214, 228]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openings_have_empty_centers_and_framed_edges() {
        for x in [3, 8, 12] {
            for y in [3, 8, 12] {
                assert!(spawner(x, y).is_none());
                assert!(spawner(5, y).is_some());
                assert!(spawner(x, 10).is_some());
            }
        }
        for wood in [true, false] {
            assert!(door(wood, 1, 5, 5).is_none());
            assert!(door(wood, 0, 5, 5).is_some());
            assert!(door(wood, 1, 7, 7).is_some());
        }
        for x in [4, 11] {
            for y in [4, 11] {
                assert!(hatch(x, y).is_none());
            }
        }
        for (x, y) in [(2, 2), (5, 5), (9, 9), (13, 13)] {
            assert!(bars(0, x, y).is_none());
            assert!(bars(1, x, y).is_some());
            assert!(bars(0, x, 0).is_some() && bars(0, x, 15).is_some());
        }
        assert!(pane(0, 7, 7).is_none());
        assert!(pane(0, 15, 7).is_some());
        assert!(ladder(0, 8, 7).is_none());
        assert!(ladder(0, 8, 6).is_some());
    }

    #[test]
    fn two_door_halves_share_a_rail_and_line_up_with_the_hatch_cutouts() {
        let window = |v| matches!(v, 3..=6 | 9..=12);
        for x in 0..16 {
            for wood in [true, false] {
                assert_eq!(door(wood, 1, x, 15), door(wood, 0, x, 0));
                for y in 0..16 {
                    let through = window(x) && window(y);
                    assert_eq!(door(wood, 1, x, y).is_none(), through);
                    assert_eq!(hatch(x, y).is_none(), through);
                    assert!(door(wood, 0, x, y).is_some());
                    assert!(door(wood, 2, x, y).is_some());
                }
            }
        }
    }

    #[test]
    fn connected_rails_cross_the_central_post_and_all_caps_stay_solid() {
        for x in [7, 8] {
            for y in [0, 1, 7, 8, 14, 15] {
                assert_eq!(bars(0, x, y), bars(2, x, y));
            }
        }
        for face in [1, 2] {
            for x in 0..16 {
                for y in 0..16 {
                    assert!(bars(face, x, y).is_some());
                    assert!(pane(face, x, y).is_some());
                    assert!(ladder(face, x, y).is_some());
                }
            }
        }
    }
}
