//! Original doors, rails and cutout panels. Keep their open pixels
//! transparent in the atlas so the same openings survive every view.
use super::grain;
type Rgb = [u8; 3];

const HONEY: Rgb = [209, 142, 74];
const TIMBER: Rgb = [149, 87, 42];
const DARK: Rgb = [77, 43, 31];
const STEEL: Rgb = [92, 107, 119];
const PIN: Rgb = [245, 184, 73];

// Set each warm pin into a joint so the open cells stay clear when
// viewed against grass. A lighter inner edge survives small slot sizes.
pub(super) fn spawner(x: u32, y: u32) -> Option<Rgb> {
    let (a, b) = (x.min(15 - x), y.min(15 - y));
    match (a, b) {
        (1, 1) | (5, 5) => Some(PIN),
        (1, 2) | (2, 1) => Some([185, 96, 43]),
        (0, _) | (_, 0) => Some([38, 49, 62]),
        (1, _) | (_, 1) if x == 1 || y == 1 => Some([124, 150, 158]),
        (1, _) | (_, 1) => Some(STEEL),
        (5, _) | (_, 5) => Some([65, 83, 97]),
        _ => None,
    }
}

pub(super) fn door(wood: bool, face: u32, x: u32, y: u32) -> Option<Rgb> {
    let (edge, trim, base, light) = if wood {
        (DARK, [107, 57, 30], TIMBER, HONEY)
    } else {
        ([53, 60, 72], STEEL, [147, 161, 168], [199, 211, 211])
    };
    if face == 2 {
        return Some(if x.is_multiple_of(5) { trim } else { base });
    }
    let a = x.min(15 - x);
    let b = y.min(15 - y);
    if face == 1 && (3..=6).contains(&a) && (3..=6).contains(&b) {
        return None;
    }
    let panel = if wood && grain(34, x, y / 5).is_multiple_of(4) {
        [169, 100, 50]
    } else {
        base
    };
    Some(match (x, y) {
        (1..=3, 2 | 13) => STEEL,
        (1, 3 | 14) => edge,
        (11..=13, 2..=4) if face == 0 => {
            if x == 13 || y == 4 {
                edge
            } else {
                PIN
            }
        }
        _ if a == 0 || b == 0 => edge,
        _ if a == 2 || b == 2 => trim,
        _ if a == 1 || b == 1 => {
            if x == 1 || y == 1 {
                light
            } else {
                base
            }
        }
        _ if face == 1 => {
            if x == 7 || y == 7 {
                light
            } else {
                trim
            }
        }
        _ if x == 3 || y == 3 => light,
        _ if x == 12 || y == 12 => trim,
        (7, _) if wood => trim,
        (8, _) if wood => [187, 110, 54],
        (4 | 11, 4 | 11) => light,
        _ => panel,
    })
}

pub(super) fn ladder(face: u32, x: u32, y: u32) -> Option<Rgb> {
    if face != 0 {
        return Some(if face == 1 { HONEY } else { [117, 69, 41] });
    }
    let a = x.min(15 - x);
    Some(match (a, y % 4) {
        (1, 1) => PIN,
        (1, 2) => [115, 69, 39],
        (0, _) => DARK,
        (1, _) => [191, 123, 63],
        (2, _) => TIMBER,
        (_, 1) => [240, 180, 100],
        (_, 2) => [171, 103, 52],
        _ => return None,
    })
}

pub(super) fn hatch(x: u32, y: u32) -> Option<Rgb> {
    let a = x.min(15 - x);
    let b = y.min(15 - y);
    if (3..=6).contains(&a) && (3..=6).contains(&b) {
        return None;
    }
    Some(match (x, y) {
        (2 | 13, 1) => PIN,
        (1..=3 | 12..=14, 1 | 2) => STEEL,
        (6..=9, 13) => DARK,
        (6..=9, 14) => PIN,
        _ if a == 0 || b == 0 => DARK,
        _ if x == 1 || y == 1 || x == 7 || y == 7 => HONEY,
        _ if a == 2 || b == 2 => [119, 65, 37],
        _ => TIMBER,
    })
}

pub(super) fn bars(face: u32, x: u32, y: u32) -> Option<Rgb> {
    if face != 0 {
        return Some(if face == 1 { [170, 183, 187] } else { STEEL });
    }
    let a = x.min(15 - x);
    let b = y.min(15 - y);
    let post = matches!(a, 0 | 3 | 4 | 7);
    Some(match (b, post) {
        // Carry the horizontal rails to the solid caps at both edges.
        (0 | 7, true) => [202, 202, 175],
        (0 | 7, false) => [153, 173, 182],
        (1, _) => [66, 80, 91],
        (_, true) if matches!(x, 0 | 3 | 7 | 11) => [170, 182, 187],
        (_, true) => STEEL,
        _ => return None,
    })
}

pub(super) fn pane(face: u32, x: u32, y: u32) -> Option<Rgb> {
    let light = [191, 234, 240];
    let shade = [123, 189, 205];
    match (face, x, y) {
        (1, _, _) | (0, 0, _) | (0, _, 0) => Some(light),
        (2, _, _) | (0, 15, _) | (0, _, 15) => Some(shade),
        _ if (x + y == 7 || x + y == 20) && (3..=12).contains(&x) && (2..=12).contains(&y) => {
            Some(light)
        }
        _ if x + y == 23 && (10..=12).contains(&x) => Some(shade),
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
}
