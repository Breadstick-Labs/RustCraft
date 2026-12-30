//! Original doors, rails and cutout panels. Keep their open pixels
//! transparent in the atlas so the same openings survive every view.
type Rgb = [u8; 3];

const STEEL: Rgb = [95, 97, 96];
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

pub(super) fn door(wood: bool, face: u32, x: u32, y: u32) -> Option<Rgb> {
    let species = if wood { 0 } else { 13 };
    let [r, g, b, a] = if face == 2 {
        super::joinery::edge(species, x, y)
    } else {
        super::joinery::panel(species, face == 1, false, x, y)
    };
    (a != 0).then_some([r, g, b])
}

pub(super) fn ladder(face: u32, x: u32, y: u32) -> Option<Rgb> {
    let a = x.min(15 - x);
    let wood = super::timber::plank(0, x, y);
    let grain = super::timber::log(0, 3, x, y);
    Some(match (face, a, y % 4) {
        (1, _, _) => wood,
        (2, _, _) => grain.map(|v| v.saturating_sub(43)),
        (_, 0, 1) => [195, 150, 86],
        (_, 0, 2) => [104, 72, 43],
        (_, 1, 1) => [86, 55, 36],
        (_, 1, 2) => [139, 93, 48],
        (_, 1, _) => grain.map(|v| v.saturating_sub(22)),
        (_, 2, _) => grain.map(|v| v.saturating_sub(8)),
        (_, _, 1) => wood.map(|v| v.saturating_add(26)),
        (_, _, 2) => wood.map(|v| v.saturating_sub(21)),
        _ => return None,
    })
}

pub(super) fn hatch(x: u32, y: u32) -> Option<Rgb> {
    let [r, g, b, a] = super::joinery::panel(0, true, true, x, y);
    (a != 0).then_some([r, g, b])
}

pub(super) fn bars(face: u32, x: u32, y: u32) -> Option<Rgb> {
    // Each pair of uprights meets a single flat link. Preserve the
    // bright and dark edges on the short face at the central join.
    let strong = matches!(x, 0 | 4 | 7 | 11);
    let post = strong || matches!(x, 3 | 8 | 12 | 15);
    let light = [179, 180, 176];
    let edge = [70, 73, 73];
    if face == 1 {
        return Some(if strong { light } else { [149, 151, 148] });
    }
    Some(match y {
        0 | 7 if strong => [198, 198, 188],
        0 | 7 if post => [136, 137, 131],
        0 | 7 => [154, 155, 150],
        15 if strong => [119, 121, 117],
        15 => STEEL,
        1 | 8 if post => edge,
        _ if strong => light,
        _ if post => STEEL,
        _ if face == 2 => [118, 120, 116],
        _ => return None,
    })
}

pub(super) fn pane(face: u32, x: u32, y: u32) -> Option<Rgb> {
    let light = [201, 228, 231];
    let shade = [162, 201, 209];
    Some(match (face, x, y) {
        (1, _, 7) | (1, 7, _) => light,
        (1, _, _) => [182, 214, 220],
        (2, 7, _) => shade,
        (2, _, _) => [142, 183, 195],
        (_, _, 0) | (_, 0, _) => light,
        (_, _, 15) | (_, 15, _) => shade,
        (_, 2..=4, _) if x + y == 7 => [196, 225, 227],
        (_, 11..=12, _) if x + y == 24 => [180, 211, 218],
        _ => return None,
    })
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
