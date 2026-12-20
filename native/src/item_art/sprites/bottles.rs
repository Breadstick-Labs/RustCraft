//! The silhouette indicates delivery, the seal shows potency or duration,
//! and a small mark in the fluid distinguishes effects independently of hue.
use super::*;
use rustcraft_survival::alchemy::{self, Effect};

const BASES: [u16; 6] = [0, 16, 32, 64, 8192, 16384];

pub(super) fn variants() -> impl Iterator<Item = u16> {
    // Drinkable and splash forms. The combined flags are aliases.
    BASES.into_iter().chain(
        [0x2000, 0x4000]
            .into_iter()
            .flat_map(|form| (1..80).map(move |code| form + code))
            .filter(|&meta| alchemy::dose(meta).is_some()),
    )
}

enum Seal {
    Cork,
    Strong,
    Long,
}

struct Bottle {
    index: u32,
    splash: bool,
    seal: Seal,
    color: Rgb,
    mark: [&'static [u8; 5]; 4],
}

fn style(meta: u16) -> Bottle {
    use Effect::*;
    let Some(dose) = alchemy::dose(meta) else {
        let index = BASES.iter().position(|&m| m == meta).unwrap_or(4);
        return Bottle {
            index: index as u32,
            splash: meta == 16384,
            seal: Seal::Cork,
            color: [
                [49, 146, 231],
                [107, 94, 167],
                [210, 161, 66],
                [166, 86, 99],
                [100, 161, 165],
                [100, 161, 165],
            ][index],
            mark: match index {
                0 => [b".....", b".0...", b"...0.", b"....."],
                1 => [b"..0..", b".....", b".0.0.", b"....."],
                2 => [b".....", b".000.", b".000.", b"....."],
                3 => [b"...0.", b"..0..", b".0...", b"....."],
                _ => [b".....", b".....", b".0.0.", b"....."],
            },
        };
    };
    let (effect, color, mark) = match dose.effect {
        Regeneration => (0, [224, 68, 148], [b".0.0.", b"00000", b".000.", b"..0.."]),
        Speed => (1, [49, 189, 212], [b".0.0.", b"..0.0", b"..0.0", b".0.0."]),
        FireResistance => (2, [239, 127, 34], [b"..0..", b".00.0", b"00000", b".000."]),
        Poison => (3, [108, 173, 43], [b".000.", b"0.0.0", b"00000", b".0.0."]),
        Healing => (4, [220, 57, 61], [b"..0..", b".000.", b"..0..", b"..0.."]),
        Weakness => (5, [130, 121, 134], [b".....", b"00000", b".....", b".0.0."]),
        Strength => (6, [184, 63, 35], [b"..0..", b".000.", b"0.0.0", b".000."]),
        Slowness => (7, [91, 107, 162], [b"..0..", b"0.0.0", b".000.", b"..0.."]),
        Harming => (8, [142, 50, 159], [b"0...0", b".0.0.", b"..0..", b".0.0."]),
        WaterBreathing => (10, [34, 211, 173], [b".0..0", b"..00.", b"0..0.", b".00.."]),
        Hunger | Nausea => (9, [144, 104, 39], [b".000.", b".0...", b".000.", b".0..."]),
    };
    let (grade, seal) = if dose.amplifier > 0 {
        (1, Seal::Strong)
    } else if dose.ticks > 1 && meta & 64 != 0 {
        (2, Seal::Long)
    } else {
        (0, Seal::Cork)
    };
    Bottle {
        index: 6 + effect * 6 + u32::from(dose.splash) * 3 + grade,
        splash: dose.splash,
        color,
        mark,
        seal,
    }
}

pub(super) fn tile(meta: u16) -> u32 {
    // The gap at 192..204 holds records and charcoal.
    if alchemy::dose(meta).is_some_and(|d| d.effect == Effect::WaterBreathing) {
        return 268 + u32::from(meta & 64 != 0) + 2 * u32::from(meta & 0x4000 != 0);
    }
    let i = style(meta).index;
    if i < 16 { 176 + i } else { 204 + i - 16 }
}

pub(super) fn draw(c: &mut Sprite, stack: Stack, open: bool) {
    let b = style(stack.meta as u16);
    let glass = [
        [55, 81, 114],
        [108, 158, 184],
        [172, 222, 233],
        [249, 255, 249],
    ];
    let seal = match b.seal {
        Seal::Cork => [[98, 46, 38], [176, 98, 42], [243, 167, 80]],
        Seal::Strong => [[153, 79, 16], [255, 187, 25], [255, 254, 164]],
        Seal::Long => [[29, 83, 106], [36, 191, 161], [148, 255, 211]],
    };
    if stack.id == 374 {
        c.stamp(
            [2, 2],
            &[
                b"...332221...",
                b"...210001...",
                b"....2..1....",
                b"....3..1....",
                b"...32..21...",
                b"..32....21..",
                b".32......21.",
                b".32......10.",
                b".3......211.",
                b".21......30.",
                b"..22....110.",
                b"...3211210..",
                b"....11110...",
            ],
            &glass,
        );
        return;
    }
    if b.splash {
        c.stamp(
            [7, 1],
            &[b"...22..", b"..2110.", b"...1100", b"....00."],
            &seal,
        );
        c.stamp(
            [1, 2],
            &[
                b".......32....",
                b"......2310...",
                b"......21210..",
                b"....233..11..",
                b"..232..2211..",
                b".3221111110..",
                b"332......121.",
                b"32.........1.",
                b"21.........1.",
                b"21........30.",
                b".21......10..",
                b"..22111100...",
                b"....1000.....",
            ],
            &glass,
        );
    } else {
        if open {
            c.stamp([5, 2], &[b".3221."], &glass);
        } else {
            c.stamp([6, 1], &[b"2211", b"1110", b"0000"], &seal);
        }
        c.stamp(
            [2, 3],
            &[
                b"...332221...",
                b"...100000...",
                b"....3..1....",
                b"...32..21...",
                b"..32....21..",
                b".32......21.",
                b"33........21",
                b"31........11",
                b"21........30",
                b"12........10",
                b".211....110.",
                b"..21112100..",
            ],
            &glass,
        );
        if open {
            c.stamp([5, 3], &[b"300001", b"233211"], &glass);
        }
    }
    // Reserve the central five columns for the effect. The pale reflection
    // breaks at the meniscus, leaving the glyph clear even on a cyan dose.
    let fluid = [
        shade(b.color, 112),
        shade(b.color, 169),
        b.color,
        light(b.color, 83),
        glass[3],
        shade(b.color, 221),
        light(b.color, 174),
    ];
    c.stamp(
        [if b.splash { 2 } else { 3 }, 7],
        &[
            b"...6633...",
            b"..433323..",
            b".43222225.",
            b"3422222251",
            b"3225555510",
            b"1555555110",
            b"..115510..",
        ],
        &fluid,
    );
    c.stamp(
        [if b.splash { 5 } else { 6 }, 9],
        &b.mark,
        &[light(b.color, 218)],
    );
    match b.seal {
        Seal::Strong if b.splash => {
            c.stamp([9, 1], &[b".221.", b"..210", b"1..11", b".10.."], &seal)
        }
        Seal::Strong if open => c.stamp([5, 5], &[b"221110"], &seal),
        Seal::Strong => c.stamp([5, 1], &[b"221221", b"100010", b".1..1."], &seal),
        Seal::Long => c.stamp(
            [if b.splash { 6 } else { 5 }, 4],
            &[b"221111", b"20..01"],
            &seal,
        ),
        Seal::Cork => {}
    }
}

#[test]
fn effect_marks_stay_distinct_in_grayscale_on_both_bottle_shapes() {
    let mut labels = std::collections::HashMap::new();
    for meta in variants() {
        let Some(dose) = alchemy::dose(meta) else {
            continue;
        };
        let [x, y] = origin(Stack {
            meta: u64::from(meta),
            ..Stack::one(373)
        });
        let left = x + if dose.splash { 5 } else { 6 };
        let label = std::array::from_fn::<_, 20, _>(|i| {
            let (u, v) = (i as u32 % 5, i as u32 / 5);
            let [r, g, b, _] = sheet()[(left + u, y + 9 + v)].0;
            3 * u16::from(r) + 6 * u16::from(g) + u16::from(b) >= 1920
        });
        assert!(label.contains(&true));
        if let Some(effect) = labels.insert(label, dose.effect) {
            assert_eq!(effect, dose.effect);
        }
    }
}

#[test]
fn every_brew_has_the_art_of_its_actual_dose() {
    let atlas = sheet();
    let mut profiles = Vec::new();
    let mut art = std::collections::HashSet::new();
    for meta in BASES
        .into_iter()
        .chain((0..=u16::MAX).filter(|&m| alchemy::dose(m).is_some()))
    {
        let [x, y] = origin(Stack {
            meta: u64::from(meta),
            ..Stack::one(373)
        });
        let pixels: Vec<_> = (0..256)
            .map(|i| atlas[(x + i % 16, y + i / 16)].0)
            .collect();
        assert!(pixels.iter().any(|p| p[3] > 0), "missing {meta}");
        if let Some(dose) = alchemy::dose(meta) {
            if let Some((_, seen)) = profiles.iter().find(|(d, _)| *d == dose) {
                assert_eq!(seen, &[x, y], "alias {meta}");
                continue;
            }
            profiles.push((dose, [x, y]));
        }
        assert!(art.insert(pixels), "same art on different brews, {meta}");
    }
    assert_eq!(art.len(), 54);
}
