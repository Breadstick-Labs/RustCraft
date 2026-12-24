//! Coopered oak barrels and iron-stained cave deposits.
use super::{Look, Rgba, RgbaImage, builtin};

pub(crate) const FIRST: u32 = 2473;
pub(crate) const TOP: u32 = 2176;
pub(crate) const HEIGHT: u32 = 32;
const BARREL: u16 = 4250;
const ROCK: u16 = 4251;
const POINT: u16 = 4252;
const PORTRAIT: u32 = 20;

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&slot| slot <= PORTRAIT)
}

// Barrel side, lid, bottom, open mouth, then side with the lid pointing
// right, down and left. The cube preview uses the first three.
pub(crate) fn selector(id: u16, face: u32) -> Option<u32> {
    match id {
        BARREL => Some(FIRST + face.min(2)),
        ROCK => Some(FIRST + 7 + face.min(2)),
        POINT => Some(spike(false, 0)),
        _ => None,
    }
}

// The water surface is separate. The same rock remains visible beneath it.
pub(crate) fn spike(hanging: bool, thickness: u8) -> u32 {
    debug_assert!(thickness < 5);
    FIRST + 10 + 5 * u32::from(hanging) + u32::from(thickness)
}

pub(crate) fn icon(id: u16) -> Option<u32> {
    (id == POINT).then_some(FIRST + PORTRAIT)
}

pub(crate) fn source(id: u16, face: u32) -> u32 {
    match id {
        BARREL => 5 * 3 + face.min(2),
        ROCK => 3 + face.min(2),
        POINT => 3,
        _ => unreachable!(),
    }
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    match id {
        BARREL => [117, 85, 56],
        ROCK => [147, 110, 96],
        POINT => [142, 107, 93],
        _ => unreachable!(),
    }
}

// Alternating broad and narrow staves. Grain bends around two knots.
// The same cut runs under the plug and crosswise across the bottom.
const OAK: [&[u8; 16]; 16] = [
    b"5743866437547563",
    b"5743866437547553",
    b"5643865437647653",
    b"5643765437647653",
    b"5643755437547653",
    b"5743756437547643",
    b"6743767437546533",
    b"6743767437645353",
    b"6643866437645463",
    b"5643865437646563",
    b"5643754537647663",
    b"5543746437547663",
    b"5543757437547653",
    b"5643866436547653",
    b"5643865436547653",
    b"5743865437547553",
];

fn oak(x: u32, y: u32) -> usize {
    usize::from(OAK[y as usize][x as usize] - b'0')
}

fn cooper(slot: u32, x: u32, y: u32) -> usize {
    if slot == 0 || slot >= 4 {
        // Rolled iron hoops catch the light along one edge.
        return match y {
            2 | 12 => match x {
                2 | 11 => 13,
                1 | 3..=5 | 10 | 12 => 12,
                _ => 11,
            },
            3 | 13 => 10 + usize::from(matches!(x, 2 | 11)),
            4 | 14 => oak(x, y).saturating_sub(2).max(2),
            0 => oak(x, y) + 1,
            15 => oak(x, y) - 1,
            _ => oak(x, y),
        };
    }

    let u = x.min(15 - x);
    let v = y.min(15 - y);
    if slot == 2 {
        return if u.min(v) == 0 {
            oak(x, y) - 1
        } else {
            oak(y, x) - 1
        };
    }

    // Clip the inside corners of the rim. Recess the lid and line the
    // open mouth with a second, darker course of tapered stave ends.
    let depth = u.min(v).min((u + v).saturating_sub(2) / 2);
    let end = if u < v { oak(y, x) } else { oak(x, y) };
    match depth {
        0 => end,
        1 => (end + 1).min(8),
        2 => 2,
        _ if slot == 3 => match depth {
            3 => 1 + usize::from(end > 5),
            4 => 1,
            _ => 0,
        },
        _ => match (x, y) {
            (5..=6, 7) => 14,
            (5, 8) => 13,
            (6, 8) => 11,
            (4..=7, 7..=8) | (5..=6, 6 | 9) => 10,
            (5..=6, 10) => 3,
            _ => oak(x, 15 - y).clamp(4, 7),
        },
    }
}

// Offset shelves of pale flowstone over a darker porous matrix. Wrap
// both axes so the veins can continue across a wall or cave floor.
const DEPOSIT: [&[u8; 16]; 16] = [
    b"4456554434455554",
    b"4556654423445654",
    b"5455443355434544",
    b"5433323456523445",
    b"4445455544533344",
    b"4344665434445564",
    b"4334554344456765",
    b"5434443244555544",
    b"6543344355444335",
    b"5544355554333456",
    b"4434456543344555",
    b"3445444432445544",
    b"3455433434554654",
    b"4454334566644433",
    b"4444544555433234",
    b"4334654433455434",
];

fn deposit(x: u32, y: u32) -> usize {
    usize::from(DEPOSIT[y as usize % 16][x as usize % 16] - b'0')
}

// Half widths measured from the support toward the point. A repeated
// middle segment flares out by one pixel on either side.
const PROFILE: [[u8; 16]; 6] = [
    [3, 3, 3, 3, 2, 2, 2, 2, 1, 1, 1, 0, 0, 0, 0, 0],
    [3, 3, 3, 3, 2, 2, 3, 3, 3, 2, 2, 2, 2, 2, 2, 2],
    [4, 4, 4, 4, 4, 3, 3, 4, 4, 3, 3, 3, 3, 3, 3, 3],
    [5, 5, 5, 4, 4, 5, 5, 5, 5, 5, 4, 4, 5, 5, 4, 4],
    [6, 6, 6, 6, 5, 5, 5, 6, 6, 5, 5, 5, 5, 5, 5, 5],
    [0, 6, 6, 6, 5, 5, 4, 4, 4, 3, 3, 3, 2, 2, 1, 0],
];

fn point(slot: u32, x: u32, y: u32) -> Option<usize> {
    let shape = if slot == PORTRAIT {
        5
    } else {
        slot as usize % 5
    };
    let t = if slot >= 15 { y } else { 15 - y };
    let profile = &PROFILE[shape];
    let mut radius = u32::from(profile[t as usize]);
    if x < 8 && radius >= 2 && (3..14).contains(&t) {
        radius = u32::from(profile[t as usize - 2]);
    }
    let distance = 8 - x.min(15 - x);
    if distance > radius {
        return None;
    }
    // Long flutes under the overhang, with calcite building up on the
    // projecting ridges. Favor lighter edges on the narrowing tip.
    let grain = deposit(x + 2 * shape as u32, t);
    let flute = [2, 4, 6, 5, 3, 5, 8, 6, 2, 3, 6, 4, 2, 4, 2, 2][x as usize];
    let mut value = if grain <= 3 {
        grain + usize::from(x < 8)
    } else {
        (2 * flute + grain) / 3
    };
    if grain >= 6 {
        value += 1;
    }
    if distance == radius && radius > 2 {
        value = value.saturating_sub(1);
    }
    if radius == 1 && x < 8 {
        value += 1;
    }
    Some(value)
}

fn paint(slot: u32, story: bool, x: u32, y: u32) -> Option<Rgba<u8>> {
    let color = if slot < 7 {
        let ramp: [u32; 15] = if story {
            [
                0x241523, 0x39202a, 0x522e2c, 0x703930, 0x90502e, 0x9e6639, 0xb48147, 0xce9851,
                0xf8c573, 0xffdd92, 0x281f30, 0x413744, 0x575462, 0x9a9a9c, 0xffeabb,
            ]
        } else {
            [
                0x170f10, 0x2c1b17, 0x493023, 0x603e25, 0x79502d, 0x916336, 0xa57643, 0xbc9259,
                0xd4a86e, 0xebc680, 0x292328, 0x3a3432, 0x514d4a, 0x858482, 0xe3dbbc,
            ]
        };
        ramp[cooper(slot, x, y)]
    } else {
        let ramp: [u32; 9] = if story {
            [
                0x422936, 0x5a3641, 0x784749, 0x875854, 0xa87261, 0xb88569, 0xc79575, 0xe9bd94,
                0xffdfaf,
            ]
        } else {
            [
                0x382b2a, 0x523732, 0x6c4943, 0x805e55, 0x906b5d, 0xa07b69, 0xb18f77, 0xc7a78d,
                0xe4c4a7,
            ]
        };
        let shade = match slot {
            7 => deposit(x, y),
            8 => deposit(y + 6, 16 - x),
            9 => deposit(x + 9, y + 5),
            _ => point(slot, x, y)?,
        };
        ramp[if story && shade == 5 { 4 } else { shade }]
    };
    let [_, r, g, b] = color.to_be_bytes();
    Some(Rgba([r, g, b, 255]))
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut art = RgbaImage::new(256, HEIGHT);
    for slot in 0..=PORTRAIT {
        let parent = match slot {
            0..=2 => source(BARREL, slot),
            3 => source(BARREL, 1),
            4..=6 => source(BARREL, 0),
            7..=9 => source(ROCK, slot - 7),
            _ => source(POINT, 0),
        };
        let look = builtin(pack, parent / 3, parent % 3);
        for x in 0..16 {
            for y in 0..16 {
                let (u, v) = match slot {
                    4 => (y, 15 - x),
                    5 => (15 - x, 15 - y),
                    6 => (15 - y, x),
                    _ => (x, y),
                };
                let Some(mut pixel) = paint(slot, look == Some(Look::Storybook), u, v) else {
                    continue;
                };
                if look.is_none() {
                    let edit = pack[(parent % 16 * 16 + u, parent / 16 * 16 + v)];
                    let base = super::pixel(parent / 3, parent % 3, u, v);
                    for c in 0..3 {
                        let delta = (i32::from(edit[c]) - i32::from(base[c])) * i32::from(edit[3])
                            / (4 * 255);
                        pixel[c] = (i32::from(pixel[c]) + delta).clamp(0, 255) as u8;
                    }
                }
                art[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = pixel;
            }
        }
    }
    art
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(slot: u32, x: u32, y: u32) -> (u32, u32) {
        (slot % 16 * 16 + x, slot / 16 * 16 + y)
    }

    #[test]
    fn reserved_tiles_and_both_looks_have_distinct_routes() {
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FIRST + 21), None);
        for id in [4249, 4253] {
            assert_eq!(selector(id, 0), None);
            assert_eq!(icon(id), None);
        }
        assert_eq!(icon(4250), None);
        assert_eq!(icon(4251), None);
        assert_eq!(icon(4252).and_then(index), Some(20));
        for face in 0..3 {
            assert_eq!(selector(4250, face).and_then(index), Some(face));
            assert_eq!(selector(4251, face).and_then(index), Some(7 + face));
            assert_eq!(selector(4252, face).and_then(index), Some(10));
        }
        let mut seen = std::collections::HashSet::new();
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            assert_eq!(art.dimensions(), (256, 32));
            for slot in 0..32 {
                let tile: Vec<_> = (0..256).map(|i| art[at(slot, i % 16, i / 16)]).collect();
                if slot > 20 {
                    assert!(tile.iter().all(|p| p.0 == [0; 4]));
                } else {
                    assert!(
                        tile.iter()
                            .all(|p| p[3] == 255 || slot >= 10 && p.0 == [0; 4])
                    );
                    assert!(seen.insert(tile), "{look:?} duplicate {slot}");
                }
            }
        }
    }

    #[test]
    fn barrel_hoops_turn_with_the_grain_and_the_open_lid_keeps_its_rim() {
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            let sample = |s, x, y| art[at(s, x, y)];
            for y in 0..16 {
                for x in 0..16 {
                    let side = sample(0, x, y);
                    assert_eq!(side, sample(4, 15 - y, x));
                    assert_eq!(side, sample(5, 15 - x, 15 - y));
                    assert_eq!(side, sample(6, y, 15 - x));
                    if !(3..13).contains(&x) || !(3..13).contains(&y) {
                        assert_eq!(sample(1, x, y), sample(3, x, y));
                    }
                    if matches!(y, 3 | 13) {
                        assert!(side[0] < 80);
                    }
                }
            }
            assert!(sample(1, 5, 7)[1] > 200);
            assert!(sample(3, 5, 7)[1] < 60);
            assert!(sample(3, 7, 7)[0] < sample(3, 7, 3)[0]);
        }
    }

    #[test]
    fn cutouts_meet_at_the_neck_and_keep_a_continuous_core() {
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            for hanging in [false, true] {
                for (shape, (foot, neck, rows)) in [
                    (6, 2, 11),
                    (6, 4, 16),
                    (8, 6, 16),
                    (10, 8, 16),
                    (12, 10, 16),
                ]
                .into_iter()
                .enumerate()
                {
                    let slot = index(spike(hanging, shape as u8)).unwrap();
                    for t in 0..16 {
                        let y = if hanging { t } else { 15 - t };
                        let solid = |x| art[at(slot, x, y)][3] == 255;
                        assert_eq!(solid(7) && solid(8), t < rows);
                        let width = (0..16).filter(|&x| solid(x)).count();
                        if t == 0 {
                            assert_eq!(width, foot);
                        }
                        if t == rows - 1 {
                            assert_eq!(width, neck);
                        }
                        if t >= rows {
                            assert_eq!(width, 0);
                        }
                    }
                }
            }
            for y in 0..16 {
                let width = (0..16).filter(|&x| art[at(20, x, y)][3] == 255).count();
                match y {
                    0 | 15 => assert_eq!(width, 0),
                    1..=3 => assert_eq!(width, 12),
                    14 => assert_eq!(width, 2),
                    _ => assert!(width >= 2),
                }
            }
        }
    }

    #[test]
    fn pack_edits_follow_the_rotated_side_without_painting_the_lid() {
        let mut pack = Look::Classic.terrain();
        let mut expected = sheet(&pack);
        assert_eq!(sheet(&RgbaImage::new(256, 384)), expected);
        pack[at(15, 4, 6)] = Rgba([0, 0, 0, 255]);
        let altered = sheet(&pack);
        for pos in [at(0, 4, 6), at(4, 9, 4), at(5, 11, 9), at(6, 6, 11)] {
            assert!(altered[pos][0] < expected[pos][0]);
            expected[pos] = altered[pos];
        }
        assert_eq!(altered, expected);
    }
}
